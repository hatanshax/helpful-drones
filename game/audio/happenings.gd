class_name Happenings extends Node3D
## What happens out there, as it sounds on the spot: knocking and calling, steps, parcels, crashes, and houses that come
## down.

const LOOKS := { elder_f = "elder_f", woman = "woman", man = "man" }
## Metres to a step.
const STRIDE := 0.72
## People who walk are heard this far, m.
const NEAR := 32.0
## Numbers to an instance of a batch; the 4th, 8th and 12th are its place.
const SIZE := 20

var _world: World
var _scenario := {}
var _shots := Shots.new()
var _calling: Array[bool] = []
var _climbing: Array[bool] = []
var _falls: Array[float] = []
var _parcels: Array[Vector3] = []
var _feet: Array[Vector3] = []
var _stride: Array[float] = []
var _rumble := AudioStreamPlayer.new()
var _shake := 0.0
var _creak := 0.0
var _pieces := {}


func _init(world: World) -> void:
	_world = world
	add_child(_shots)
	_rumble.stream = Shelf.shot("quake_rumble")
	_rumble.bus = Mixer.WORLD
	add_child(_rumble)


func open(scenery: Dictionary) -> void:
	_scenario = scenery.scenario
	_calling.clear()
	_climbing.clear()
	_falls.clear()
	_parcels.clear()
	_feet.clear()
	_stride.clear()
	_pieces.clear()
	_shake = 0.0
	_rumble.stop()


func draw(frame: Dictionary, span: float, delta: float) -> void:
	var camera := get_viewport().get_camera_3d()
	_rumble.stream_paused = span <= 0.0
	if camera == null or _scenario.is_empty() or span <= 0.0:
		return
	var ear := camera.global_position
	for i in frame.people.size():
		_person(i, frame.people[i])
	for i in frame.parcels.size():
		_parcel(i, frame.parcels[i], span)
	for i in frame.crews.size():
		_crew(i, frame.crews[i], ear)
	_quake(frame.shake, ear, delta)


func _person(i: int, p: Dictionary) -> void:
	if i >= _calling.size():
		_calling.append(p.calling)
		_climbing.append(p.climb > 0.0)
		return
	if p.calling and not _calling[i]:
		_call(_scenario.people[i], p)
	if (p.climb > 0.0) != _climbing[i] and p.posture in ["floating", "clinging"]:
		_shots.play("splash_small", p.at, -8.0, 3.0)
	_calling[i] = p.calling
	_climbing[i] = p.climb > 0.0


## Hands on a pipe or a voice, muffled from inside a house.
func _call(spec: Dictionary, p: Dictionary) -> void:
	var inside: bool = spec.get("spot", "") == "inside"
	if spec.call == "knock":
		_shots.play("knock_pipe", p.at, -7.0, 3.0)
		return
	var name := "call_%s_%d" % [LOOKS[spec.look.trim_suffix("_a").trim_suffix("_b")], randi_range(1, 3)]
	# Each in their own pitch, or two men would be one.
	_shots.start(Shelf.voice(name + ("_muffled" if inside else "")), p.at + Vector3.UP, -3.0, 3.0, 0.0, 0.96 + 0.02 * (spec.age % 5))


## A splash or a thud when something that fell comes to rest.
func _parcel(i: int, p: Dictionary, span: float) -> void:
	var at: Vector3 = p.pose.origin
	if i >= _parcels.size():
		_parcels.append(at)
		_falls.append(0.0)
		return
	var down := (_parcels[i].y - at.y) / span
	if _falls[i] > 1.5 and down < _falls[i] * 0.4 and not p.taken:
		if _world.water.level(at) > at.y - 0.4:
			_shots.play("parcel_water", at, -5.0, 3.0)
		else:
			_shots.play("parcel_drop", at, -6.0, 3.0)
		_falls[i] = 0.0
	else:
		_falls[i] = maxf(down, _falls[i] * 0.7)
	_parcels[i] = at


func _crew(i: int, c: Dictionary, ear: Vector3) -> void:
	if i >= _feet.size():
		_feet.append(c.at)
		_stride.append(0.0)
		return
	var moved := _feet[i].distance_to(c.at)
	_feet[i] = c.at
	if moved > 3.0 or ear.distance_to(c.at) > NEAR:
		return
	# Three pairs of boots.
	_stride[i] += moved / STRIDE * 2.2
	if _stride[i] > 1.0:
		_stride[i] = randf_range(-0.35, 0.1)
		_shots.play("footsteps_gravel", c.at + Vector3(randf_range(-0.8, 0.8), 0.0, randf_range(-0.8, 0.8)), randf_range(-19.0, -14.0), 2.0)


## Shaking is felt more than heard; what is heard is the houses.
func _quake(shake: Vector3, ear: Vector3, delta: float) -> void:
	_shake = maxf(shake.length(), _shake * exp(-delta * 0.7))
	_rumble.volume_db = linear_to_db(clampf(_shake / 2.5, 0.0001, 1.0))
	if _shake < 0.25:
		_rumble.stop()
		return
	if not _rumble.playing:
		_rumble.play()
	_creak -= delta * clampf(_shake, 0.3, 3.0)
	if _creak < 0.0:
		_creak = randf_range(0.35, 1.1)
		var at := ear + Vector3.RIGHT.rotated(Vector3.UP, randf() * TAU) * randf_range(10.0, 45.0)
		at.y = _world.ground.height(at) + randf_range(0.0, 5.0)
		_shots.play(["building_creak", "building_creak", "rubble_small", "rubble_small", "glass"].pick_random(), at, -4.0, 9.0)


## New pieces on the ground: something has come down.
func pile(batches: Array) -> void:
	for b: Dictionary in batches:
		var last := Vector3.INF
		for i in range(_pieces.get(b.name, 0), b.count):
			var at := Vector3(b.data[i * SIZE + 3], b.data[i * SIZE + 7], b.data[i * SIZE + 11])
			if last.is_finite() and at.distance_to(last) < 4.0:
				continue
			last = at
			_shots.play("wall_fall", at, 0.0, 12.0, randf_range(0.0, 0.5))
			_shots.play("rubble_large", at, -2.0, 10.0, randf_range(0.5, 1.6))
		_pieces[b.name] = b.count


func hear(fact: Dictionary, units: Array, frame: Dictionary) -> void:
	var at := _of(fact.get("unit", ""), units, frame)
	match fact.what:
		"harmed":
			if fact.harm in ["drowned", "capsized"]:
				_shots.play("splash_large", at, 0.0, 6.0)
			elif fact.harm == "crashed":
				_shots.play("crash_air" if units[_index(fact.unit, units)].model in ["hexa", "quad"] else "crash_ground", at, 1.0, 6.0)
		"propeller_lost": _shots.play("prop_strike", at, 0.0, 5.0)
		"overboard": _shots.play("splash_large", at, -3.0, 5.0)
		"bumped": _shots.play("crash_ground", at, -10.0, 3.0)
		"supplied": _shots.play("latch", at, -10.0, 3.0)
		"progress":
			if fact.stage == "extracting" and fact.person:
				for i in _scenario.people.size():
					if _scenario.people[i].id == fact.person and i < frame.get("people", []).size() and frame.people[i].aboard < 0:
						_shots.play("stretcher", frame.people[i].at, -9.0, 3.0)


static func _index(id: String, units: Array) -> int:
	for i in units.size():
		if units[i].id == id:
			return i
	return 0


static func _of(id: String, units: Array, frame: Dictionary) -> Vector3:
	return frame.units[_index(id, units)].pose.origin if frame and units else Vector3.ZERO
