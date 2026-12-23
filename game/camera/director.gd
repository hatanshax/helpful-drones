class_name Director extends Node3D
## A camera that shows the work from outside, one slow shot after the other: behind the title and the debriefing.

const LONG := 16.0
## How many sides are looked at to find an open view.
const SIDES := 8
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
	var at := _place()
	_focus = _focus.lerp(at, 1.0 - exp(-delta * 5.0))
	var boom := _boom(_turn, _age)
	var free := _session.free_way(_focus + boom.normalized() * 1.6, _focus + boom + boom.normalized() * 0.5)
	_reach = minf(lerpf(_reach, 1.0, 1.0 - exp(-delta)), maxf(free, 0.25))
	_camera.look_at_from_position(_eye(boom * _reach), _focus)
	# The subject stands right of the middle; the left belongs to the words.
	_camera.h_offset = -boom.length() * _reach * 0.26


## From the subject to the camera at some time of the shot, if nothing were in the way.
func _boom(turn: float, age: float) -> Vector3:
	var shot: Array = SHOTS[_shot]
	turn += shot[3] * age
	return Vector3(cos(turn) * cos(shot[1]), sin(shot[1]), -sin(turn) * cos(shot[1])) * shot[0] * _scale()


func _eye(boom: Vector3) -> Vector3:
	var eye := _focus + boom
	eye.y = maxf(eye.y, maxf(_world.ground.height(eye), _world.water.level(eye)) + 1.0)
	return eye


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
	_focus = _place()
	_turn = _clearest(atan2(-nose.z, nose.x) + SHOTS[_shot][2])
	_reach = 1.0


## The side to look from that is nearest to the one wanted among those with an open view, from the beginning to the end of
## the shot.
func _clearest(wanted: float) -> float:
	var turns := range(SIDES).map(func(k: int) -> float: return wanted + TAU / SIDES * ceilf(k / 2.0) * (1 if k % 2 else -1))
	var from := PackedVector3Array()
	var to := PackedVector3Array()
	for turn: float in turns:
		for age: float in [0.0, LONG]:
			var eye := _eye(_boom(turn, age))
			from.append_array([_focus + (eye - _focus).normalized(), eye, eye, eye])
			to.append(eye)
			for aside: float in [-0.7, -0.35, 0.35]:
				to.append(eye + (_focus - eye).rotated(Vector3.UP, aside))
	var free := _session.free_ways(from, to)
	var best := wanted
	var most := 0.0
	for k in free.size() / 8:
		var f := free.slice(k * 8, k * 8 + 8)
		var open := minf(f[0], f[4]) * (0.5 + (f[1] + f[2] + f[3] + f[5] + f[6] + f[7]) / 6.0)
		if open > most + 0.05:
			best = turns[k]
			most = open
	return best


func _clamped() -> int:
	return clampi(_unit, 0, _deck.frame.units.size() - 1)


func _place() -> Vector3:
	return _deck.frame.units[_clamped()].pose.origin + Vector3.UP * 0.2


## Small vehicles from closer by.
func _scale() -> float:
	return 0.42 if _deck.units and _deck.units[_clamped()].model == "crawler" else 1.0
