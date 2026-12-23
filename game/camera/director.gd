class_name Director extends Node3D
## A camera that shows the work from outside, one slow shot after the other: behind the title and the debriefing.

const LONG := 16.0
## Distance, height angle, turn against the vehicle's nose, and drift, in metres and radians.
const SHOTS := [[13.0, 0.30, 2.5, 0.05], [24.0, 0.52, 0.8, -0.04], [8.5, 0.16, -2.2, 0.06], [38.0, 0.75, 3.0, 0.03], [15.0, 0.22, 0.4, -0.05]]

var active := false:
	set(v):
		active = v
		_age = INF
		if v:
			_camera.make_current()

var _camera := Camera3D.new()
var _session: Session
var _deck: Deck
var _world: World
var _shot := -1
var _unit := 0
var _age := INF
var _focus := Vector3.ZERO
var _turn := 0.0
var _reach := 1.0


func _init(session: Session, deck: Deck, world: World) -> void:
	_session = session
	_deck = deck
	_world = world
	_camera.near = 0.1
	_camera.far = 6000.0
	_camera.fov = 46.0
	_camera.cull_mask = Rig.EVERYTHING & ~Course.LAYER


func _ready() -> void:
	add_child(_camera)


## Cuts to a new shot, as when something else has been loaded.
func cut() -> void:
	_age = INF


func draw(delta: float) -> void:
	if not active or _deck.frame.is_empty():
		return
	_age += delta
	if _age > LONG:
		_next()
	var shot: Array = SHOTS[_shot]
	var at := _place()
	_focus = _focus.lerp(at, 1.0 - exp(-delta * 5.0))
	var turn: float = _turn + shot[3] * _age
	var far: float = shot[0] * _scale()
	var way := Vector3(cos(turn) * cos(shot[1]), sin(shot[1]), -sin(turn) * cos(shot[1]))
	var free := _session.free_way(_focus + way * 1.6, _focus + way * (far + 0.5))
	_reach = minf(lerpf(_reach, 1.0, 1.0 - exp(-delta)), maxf(free, 0.25))
	var eye := _focus + way * far * _reach
	eye.y = maxf(eye.y, maxf(_world.ground.height(eye), _world.water.level(eye)) + 1.0)
	_camera.look_at_from_position(eye, _focus)
	# The subject stands right of the middle; the left belongs to the words.
	_camera.h_offset = -far * _reach * 0.26


func _next() -> void:
	_shot = (_shot + 1) % SHOTS.size()
	_age = 0.0
	# Whoever is under way is worth watching.
	var units: Array = _deck.board.get("units", [])
	for i in units.size():
		var k := (_unit + 1 + i) % units.size()
		if units[k].speed > 0.4:
			_unit = k
			break
	var nose: Vector3 = _deck.frame.units[_clamped()].pose.basis.x
	_turn = atan2(-nose.z, nose.x) + SHOTS[_shot][2]
	_focus = _place()
	_reach = 1.0


func _clamped() -> int:
	return clampi(_unit, 0, _deck.frame.units.size() - 1)


func _place() -> Vector3:
	return _deck.frame.units[_clamped()].pose.origin + Vector3.UP * 0.2


## Small vehicles from closer by.
func _scale() -> float:
	return 0.42 if _deck.units and _deck.units[_clamped()].model == "crawler" else 1.0
