class_name Rig extends Node3D
## The cameras: one behind the vehicle, on a gimbal or in the pilot's eyes for the whole picture, the others on gimbals for the
## small ones.

## Cull mask bits: everything, and the marker by which surfaces know a camera that sees heat.
const EVERYTHING := 0x7FFFF
const HEAT := 1 << 19
## Behind, above and how far ahead to look, in metres.
## Eyes above the ground, m, and how much a pilot who stands there takes in, degrees.
const EYES := 1.62
const GAZE := 47.0
const BOOMS := { hexa = [6.4, 2.1, 2.0], quad = [5.2, 1.7, 2.0], crawler = [2.3, 0.95, 0.9], boat = [6.0, 2.3, 3.0] }

## Three vehicles are the most there are, and one of them has the whole picture.
const SMALL := 2
## How old a picture is by the time it shows, s: of an aircraft or a boat, and of a robot.
const LATE := 0.2
const LATER := 0.3

var main := Camera3D.new()
## The small pictures.
var pictures: Array[SubViewport] = []
## Taken over by the title screen and by tools.
var free := false
## Where the pilot stands.
var stand := Vector3.ZERO

var _deck: Deck
var _session: Session
var _world: World
var _heat := Environment.new()
## A thermal camera shows its own scale of temperatures, however bright the day.
var _steady := CameraAttributesPractical.new()
var _plain := Environment.new()
var _exposure: CameraAttributesPractical
var _orbit := Vector2.ZERO
var _at := Vector3.ZERO
var _yaw := 0.0
var _reach := 1.0
var _length := 1.0
## Seconds since the player last turned the camera.
var _left_alone := 0.0
var _snap := true
var _seen := Deck.View.CHASE
## What the picture was taken with when it was last drawn: the view, the vehicle, and whether by heat.
var _taken := []
var _lenses: Array[Camera3D] = []
var _turn := 0


func _init(deck: Deck, session: Session, world: World) -> void:
	_deck = deck
	_session = session
	_world = world
	for i in SMALL:
		pictures.append(SubViewport.new())


func _ready() -> void:
	main.near = 0.04
	main.far = 6000.0
	main.cull_mask = EVERYTHING
	add_child(main)
	main.make_current()
	for picture in pictures:
		picture.size = Vector2i(640, 360)
		picture.render_target_update_mode = SubViewport.UPDATE_DISABLED
		picture.msaa_3d = Viewport.MSAA_2X
		add_child(picture)
		var lens := Camera3D.new()
		lens.near = 0.04
		lens.far = 6000.0
		picture.add_child(lens)
		_lenses.append(lens)
	_heat.background_mode = Environment.BG_COLOR
	_heat.background_color = Color(0.27, 0.27, 0.27) # a cold sky
	_heat.ambient_light_source = Environment.AMBIENT_SOURCE_DISABLED
	_heat.tonemap_mode = Environment.TONE_MAPPER_LINEAR
	_deck.unit_changed.connect(func(_i: int) -> void: _snap = true)


## Takes over the light of a new place. The small pictures do without the costly part of it.
func adopt(environment: Environment, exposure: CameraAttributesPractical, level: String) -> void:
	Quality.set_light(level, environment)
	_exposure = exposure
	_plain = environment.duplicate()
	_plain.sdfgi_enabled = false
	_plain.ssao_enabled = false
	_plain.ssil_enabled = false
	_plain.glow_enabled = false
	_snap = true


## Those in use at the moment.
func cameras() -> Array[Camera3D]:
	var out: Array[Camera3D] = [get_viewport().get_camera_3d()]
	out.append_array(_lenses.slice(0, small().size()))
	return out


## Turns the camera behind the vehicle by radians, and moves it nearer or farther by a factor.
func orbit(by: Vector2, factor := 1.0) -> void:
	_orbit = Vector2(wrapf(_orbit.x + by.x, -PI, PI), clampf(_orbit.y + by.y, -0.5, 1.2))
	_length = clampf(_length * factor, 0.55, 6.0)
	_left_alone = 0.0


## Back behind the vehicle.
func recentre() -> void:
	_orbit = Vector2.ZERO
	_length = 1.0


## Whether the whole picture is that of a vehicle's camera.
func is_through() -> bool:
	return _deck.view == Deck.View.EYE and not free


## The vehicles whose cameras fill the small pictures: one's own or, when looking through one, all the others', one's own first.
func small() -> Array[int]:
	var out: Array[int] = []
	if free:
		return out
	if _deck.view != Deck.View.EYE:
		return [_deck.unit]
	for i in _deck.units.size():
		var k := (_deck.unit + i) % _deck.units.size()
		if k != _deck.source and out.size() < SMALL:
			out.append(k)
	return out


## How old the picture is, where there is nothing but such pictures. With a view from outside that would only be a nuisance.
func age() -> float:
	if _deck.outside or not is_through() or _deck.seer().is_empty():
		return 0.0
	return LATER if _deck.seer().model == "crawler" else LATE


## Where the picture is taken from, as far as the station knows: east, north, height.
func place() -> Array:
	return Enu.back(stand) if _deck.view == Deck.View.STAND else _deck.seer().at


## From where a camera's picture is really taken to where its vehicle takes that to be.
func off() -> Vector3:
	return _deck.frame.units[_deck.source].error if is_through() and _deck.frame else Vector3.ZERO


## Compass bearing of the picture, degrees; while nothing comes in, the last that was told.
func heading() -> float:
	var u := _deck.seer()
	if is_through() and u and u.control <= 0.0:
		return fposmod(u.heading - rad_to_deg(u.camera.yaw), 360.0)
	var way := -main.global_basis.z if absf(main.global_basis.z.y) < 0.99 else main.global_basis.y
	return fposmod(rad_to_deg(atan2(way.x, -way.z)), 360.0)


## The line of sight through a point of the screen, as two ends.
func ray(screen: Vector2) -> PackedVector3Array:
	var from := main.project_ray_origin(screen)
	return [from, from + main.project_ray_normal(screen) * 1500.0]


func draw(delta: float) -> void:
	var m := _deck.machine()
	if m.is_empty():
		return
	var through := _deck.view == Deck.View.EYE
	var taken := [_deck.view, _deck.source, through and _deck.frame.units[_deck.source].thermal]
	if taken != _taken:
		_taken = taken
		# Another camera has long got used to the light where it is. Switched on anew, Godot's does so at once.
		_exposure.auto_exposure_enabled = false
		_exposure.auto_exposure_enabled = true
	if _deck.view != _seen:
		_seen = _deck.view
		_snap = true
		recentre()
	var shown := small()
	_turn = (_turn + 1) % maxi(shown.size(), 1)
	for i in SMALL:
		# They take turns, so that two cost no more than one.
		pictures[i].render_target_update_mode = SubViewport.UPDATE_ONCE if i == _turn and i < shown.size() else SubViewport.UPDATE_DISABLED
		if i < shown.size():
			_look_through(_lenses[i], shown[i], _plain)
	if free:
		return
	if through:
		_look_through(main, _deck.source, null)
		_snap = true
	else:
		main.environment = null
		main.attributes = null
		main.cull_mask = EVERYTHING
		if _deck.view == Deck.View.STAND:
			_watch(m, delta)
		else:
			_follow(m, delta)


func _look_through(camera: Camera3D, index: int, environment: Environment) -> void:
	var m: Dictionary = _deck.frame.units[index]
	camera.global_transform = m.eye
	camera.fov = rad_to_deg(m.fov)
	camera.environment = _heat if m.thermal else environment
	camera.attributes = _steady if m.thermal else null
	camera.cull_mask = (EVERYTHING & ~Vehicle.own(index)) | (HEAT if m.thermal else 0)
	if camera != main:
		camera.cull_mask &= ~Course.LAYER


## With the eyes of a pilot on the ground. Near by they keep the ground in view, too, or there would be nothing to judge
## distances by.
func _watch(m: Dictionary, delta: float) -> void:
	var at: Vector3 = m.pose.origin
	if _snap:
		_at = at
		_snap = false
	_at = _at.lerp(at, 1.0 - exp(-delta * 7.0))
	var from := stand + Vector3.UP * EYES
	var far := from.distance_to(_at)
	var below := Vector3(_at.x, stand.y, _at.z)
	main.fov = clampf(GAZE * _length, 9.0, 80.0) if not _deck.by_eye() else GAZE
	main.look_at_from_position(from, _at.lerp(below, 0.34 * smoothstep(45.0, 12.0, far)))
	_yaw = 0.0


func _follow(m: Dictionary, delta: float) -> void:
	var boom: Array = BOOMS[_deck.units[_deck.unit].model]
	var pose: Transform3D = m.pose
	var nose := pose.basis.x
	var yaw := atan2(-nose.z, nose.x)
	# A robot that stands and puts water on something is seen from behind the jet.
	if _deck.units[_deck.unit].nozzle and _deck.frame.stream.size() > 1 and _deck.mine().get("speed", 0.0) < 0.3:
		yaw += m.nozzle.x
	if _snap:
		_at = pose.origin
		_yaw = yaw
		_reach = 1.0
		_snap = false
	# Lag a little, so that the vehicle is seen to move.
	_at = _at.lerp(pose.origin, 1.0 - exp(-delta * 9.0))
	_yaw = lerp_angle(_yaw, yaw, 1.0 - exp(-delta * 3.2))
	# Once under way, back behind the vehicle.
	_left_alone += delta
	if _left_alone > 3.0 and _deck.mine().get("speed", 0.0) > 0.8:
		_orbit *= exp(-delta * 1.2)
	var turn := _yaw + _orbit.x
	var tilt := atan2(boom[1], boom[0]) + _orbit.y
	var far := Vector2(boom[0], boom[1]).length() * _length
	var back := Vector3(-cos(turn) * cos(tilt), sin(tilt), sin(turn) * cos(tilt))
	var focus := _at + Vector3.UP * 0.15
	var from := focus + back * (far * 0.32)
	var free_part := _session.free_way(from, focus + back * (far + 0.3))
	var want := lerpf(0.32, 1.0, free_part)
	_reach = minf(want, lerpf(_reach, want, 1.0 - exp(-delta * 2.5)))
	var at := focus + back * far * _reach
	at.y = maxf(at.y, maxf(_world.ground.height(at), _world.water.level(at)) + 0.22)
	main.fov = 58.0
	var ahead: Vector3 = Vector3(cos(turn), 0.0, -sin(turn)) * boom[2] * maxf(cos(_orbit.x), 0.0)
	main.look_at_from_position(at, focus + ahead)
