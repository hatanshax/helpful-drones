class_name Person extends Node3D
## One human being: the body, what it is doing, and what it holds on to. Looks along +x.

const FOLDER := "res://assets/people/"
## Warmth of skin, clothes and equipment to a thermal camera.
const HEAT := { head = 0.72, body = 0.53, hair = 0.47, helmet = 0.30, visor = 0.36, gear = 0.28, far = 0.60 }
## Distance beyond which the simple mesh does, seen with a wide lens.
const NEAR := 32.0

static var _notes := {}

var size := 1.0
var clip := ""

var _build := ""
var _player := AnimationPlayer.new()
var _near: Array[GeometryInstance3D] = []
var _far: Array[GeometryInstance3D] = []
var _rate := 1.0
var _phase := 0.0
var _buoy: Node3D


func _init(look: String, phase := randf()) -> void:
	if not _notes:
		_notes = (load(FOLDER + "people.json") as JSON).data
	if not look in _notes.people:
		push_warning("nobody looks like " + look)
		look = "man_a"
	name = look
	_phase = phase
	size = _notes.people[look].size
	_build = _notes.people[look].build
	var body: Node3D = (load(FOLDER + look + ".gltf") as PackedScene).instantiate()
	Solid.adopt(body, HEAT, 0.5)
	add_child(body)
	for part: GeometryInstance3D in body.find_children("*", "GeometryInstance3D", true, false):
		part.gi_mode = GeometryInstance3D.GI_MODE_DYNAMIC
		(_far if part.name.ends_with("_far") else _near).append(part)
		part.visible = true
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


func step(span: float) -> void:
	_player.advance(span * _rate)


## A ring buoy in the hands of someone afloat, or beside someone who holds on to something else.
func hold_buoy(on: bool) -> void:
	if on and not _buoy:
		_buoy = (load(FOLDER + "buoy.gltf") as PackedScene).instantiate()
		Solid.adopt(_buoy, {}, 0.2)
		add_child(_buoy)
	if _buoy:
		_buoy.visible = on
		_buoy.position = Vector3(0.50, 0.0, 0.0) if clip == "float_buoy" else Vector3(-0.15, 0.0, 0.62)
