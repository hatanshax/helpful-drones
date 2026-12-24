class_name Person extends Node3D
## One human being: the body, what it is doing, and what it holds on to. Looks along +x.

const FOLDER := "res://assets/people/"
## Warmth of skin, clothes and equipment to a thermal camera.
const HEAT := { head = 0.72, body = 0.53, hair = 0.47, helmet = 0.30, visor = 0.36, gear = 0.28, far = 0.60 }
## Distance beyond which the simple mesh does, seen with a wide lens.
const NEAR := 32.0
## Bent down as far as people still walk: how much lower the hips and the crown are, m, and how far each part of the back
## leans forward and the neck and the head back again, rad.
const HIPS := 0.28
const CROWN := 0.50
const BEND := { "Spine" = 0.30, "Spine1" = 0.36, "Spine2" = 0.30, "Neck" = -0.25, "Head" = -0.35 }
const LIMBS := [["L Thigh", "L Calf", "L Foot"], ["R Thigh", "R Calf", "R Foot"], ["L UpperArm", "L Forearm", "L Hand"], ["R UpperArm", "R Forearm", "R Hand"]]

static var _notes := {}

var size := 1.0
var height := 1.7
var clip := ""

var _build := ""
var _player := AnimationPlayer.new()
var _near: Array[GeometryInstance3D] = []
var _far: Array[GeometryInstance3D] = []
var _rate := 1.0
var _phase := 0.0
var _buoy: Node3D
var _bones: Skeleton3D
## How far they are bent down, 0 to 1, and how far they mean to.
var _bent := 0.0
var _duck := 0.0


func _init(look: String, phase := randf()) -> void:
	if not _notes:
		_notes = (load(FOLDER + "people.json") as JSON).data
	if not look in _notes.people:
		push_warning("nobody looks like " + look)
		look = "man_a"
	name = look
	_phase = phase
	size = _notes.people[look].size
	height = _notes.people[look].height
	_build = _notes.people[look].build
	var body: Node3D = (load(FOLDER + look + ".gltf") as PackedScene).instantiate()
	Solid.adopt(body, HEAT, 0.5)
	add_child(body)
	for part: GeometryInstance3D in body.find_children("*", "GeometryInstance3D", true, false):
		part.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
		(_far if part.name.ends_with("_far") else _near).append(part)
		part.visible = true
	_bones = body.find_children("*", "Skeleton3D", true, false)[0]
	body.add_child(_player)
	_player.add_animation_library("", load(FOLDER + "clips_%s.gltf" % _build))
	_player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	focus(1.0)


## Shows detail farther away when a camera has zoomed in by some factor.
func focus(zoom: float) -> void:
	for part in _near:
		part.visibility_range_end = NEAR * zoom
	for part in _far:
		part.visibility_range_begin = NEAR * zoom


## Takes up a clip. `pace` is the speed over ground for those that walk.
func act(what: String, pace := 0.0) -> void:
	var note: Dictionary = _notes.clips[what]
	_rate = clampf(pace / (note.speed[_build] * size), 0.3, 2.2) if "speed" in note else 1.0
	if what == clip:
		return
	_player.play(what, 0.35 if clip else 0.0)
	clip = what
	if note.loops:
		# Nobody breathes in step with their neighbour.
		_player.seek(_phase * note.seconds[_build], true)


## Shows a certain part of a clip, 0 to 1.
func pose(what: String, share: float) -> void:
	act(what)
	_rate = 0.0
	_player.seek(clampf(share, 0.0, 1.0) * _notes.clips[what].seconds[_build], true)


## Where there is only so much height, they bend down in time.
func stoop(room: float) -> void:
	_duck = clampf((height + 0.05 - room) / (CROWN * size), 0.0, 1.0)


func step(span: float) -> void:
	_player.advance(span * _rate)
	_bent = move_toward(_bent, _duck, span * 2.2)
	if _bent > 0.0:
		_bend(smoothstep(0.0, 1.0, _bent))


## Hips, back and head go down; hands and feet stay where the clip has them.
func _bend(share: float) -> void:
	var limbs := LIMBS.map(func(l: Array) -> Array: return l.map(_bone))
	var ends := limbs.map(func(l: Array) -> Transform3D: return _whole(l[2]))
	var left := _whole(limbs[0][0]).origin - _whole(limbs[1][0]).origin
	left = Vector3(left.x, 0.0, left.z).normalized()
	var ahead := left.cross(Vector3.UP)
	var hips := _bone("Pelvis")
	var lower := -(Vector3.UP + ahead * 0.5) * HIPS * share
	_bones.set_bone_pose_position(hips, _bones.get_bone_pose_position(hips) + _whole(_bones.get_bone_parent(hips)).basis.inverse() * lower)
	for part: String in BEND:
		_turn(_bone(part), Basis(left, BEND[part] * share))
	for i in limbs.size():
		_reach(limbs[i], ends[i], ahead if i < 2 else -ahead)


## Moves the two halves of a leg or an arm so that foot or hand gets to a place. The joint between them points `out`.
func _reach(limb: Array, goal: Transform3D, out: Vector3) -> void:
	var top := _whole(limb[0]).origin
	var middle := _whole(limb[1]).origin
	var a := top.distance_to(middle)
	var b := middle.distance_to(_whole(limb[2]).origin)
	var far := clampf(top.distance_to(goal.origin), absf(a - b) + 0.01, a + b - 0.002)
	var way := top.direction_to(goal.origin)
	var aside := middle - top + out * 0.2
	aside = (aside - way * aside.dot(way)).normalized()
	var along := (a * a - b * b + far * far) / (2.0 * far)
	_aim(limb[0], limb[1], top + way * along + aside * sqrt(maxf(a * a - along * along, 0.0)))
	_aim(limb[1], limb[2], top + way * far)
	_turn(limb[2], goal.basis * _whole(limb[2]).basis.inverse())


## Turns a bone so that the next one begins in the direction of a point.
func _aim(bone: int, next: int, at: Vector3) -> void:
	var from := _whole(bone).origin
	_turn(bone, Basis(Quaternion(from.direction_to(_whole(next).origin), from.direction_to(at))))


## Turns a bone about its joint, as seen from outside.
func _turn(bone: int, by: Basis) -> void:
	var above := _whole(_bones.get_bone_parent(bone)).basis
	_bones.set_bone_pose_rotation(bone, (above.inverse() * by * above * Basis(_bones.get_bone_pose_rotation(bone))).get_rotation_quaternion())


## Where a bone is in the body. The skeleton itself only knows that once a frame.
func _whole(bone: int) -> Transform3D:
	var pose := _bones.get_bone_pose(bone)
	while _bones.get_bone_parent(bone) >= 0:
		bone = _bones.get_bone_parent(bone)
		pose = _bones.get_bone_pose(bone) * pose
	return pose


func _bone(part: String) -> int:
	return _bones.find_bone("Bip01 " + part)


## A ring buoy in the hands of someone afloat, or beside someone who holds on to something else.
func hold_buoy(on: bool) -> void:
	if on and not _buoy:
		_buoy = (load(FOLDER + "buoy.gltf") as PackedScene).instantiate()
		Solid.adopt(_buoy, {}, 0.2)
		add_child(_buoy)
	if _buoy:
		_buoy.visible = on
		_buoy.position = Vector3(0.50, 0.0, 0.0) if clip == "float_buoy" else Vector3(-0.15, 0.0, 0.62)
