class_name Team extends Node3D
## A rescue crew of three and their stretcher. The simulation knows the crew as one; here everybody finds their own feet.

const FOLDER := "res://assets/people/"
## Places within the crew: metres ahead and to the right.
const PLACES := [Vector2(0.55, 0.60), Vector2(-0.35, -0.65), Vector2(-1.25, 0.35)]
const SHOULDER := 0.38
const HURRY := 1.9

var _members: Array[Person] = []
var _feet: Array[Vector3] = []
var _stretcher: Node3D
var _ground: Ground


func _init(ground: Ground, masked: bool) -> void:
	_ground = ground
	for look: String in (["masked", "masked", "rescuer_a"] if masked else ["rescuer_a", "rescuer_b", "medic"]):
		var p := Person.new(look)
		_members.append(p)
		_feet.append(Vector3.INF)
		add_child(p)
	_stretcher = (load(FOLDER + "stretcher.gltf") as PackedScene).instantiate()
	Solid.adopt(_stretcher, {}, 0.2)
	add_child(_stretcher)


func focus(zoom: float) -> void:
	for p in _members:
		p.focus(zoom)


## Where whoever they carry lies.
func patient() -> Transform3D:
	return (_stretcher.find_child("patient", true, false) as Node3D).global_transform


func draw(s: Dictionary, span: float) -> void:
	var facing := Basis(Vector3.UP, s.yaw)
	var act: String = s.act
	_stretcher.visible = act == "carry"
	if act == "carry":
		_stretcher.global_transform = Transform3D(facing, s.at + Vector3.UP * 0.60)
	for i in _members.size():
		var p := _members[i]
		var spot := _spot(i, s, facing)
		if not _feet[i].is_finite() or _feet[i].distance_to(spot) > 12.0:
			_feet[i] = spot
		var way := spot - _feet[i]
		way.y = 0.0
		var pace := 0.0
		if span > 0.0:
			# A little lag, and never faster than people run.
			var moved := way * (1.0 - exp(-span * 3.5))
			moved = moved.limit_length(4.2 * span)
			pace = moved.length() / span
			_feet[i] += moved
		_feet[i].y = spot.y
		p.global_position = _feet[i]
		if act == "carry" and i < 2:
			p.global_transform = Transform3D(facing, spot)
			_feet[i] = spot
			p.act("carry", 0.8)
		elif act == "down":
			p.rotation.y = s.yaw + i * 1.9
			p.act("lie" if p.name != "masked" else "kneel")
		elif pace > 0.22:
			p.rotation.y = lerp_angle(p.rotation.y, atan2(-way.z, way.x), 1.0 - exp(-span * 8.0))
			p.act("run" if pace > HURRY else "walk", pace)
		else:
			_rest(p, i, s, span)
		p.stoop(s.room.x if s.room != null else INF)
		p.step(span)


func _rest(p: Person, i: int, s: Dictionary, span: float) -> void:
	var look: Vector3 = s.on if s.on != null else s.at + Basis(Vector3.UP, s.yaw + i * 2.1) * Vector3.RIGHT * 3.0
	var way := look - p.global_position
	if Vector2(way.x, way.z).length() > 0.1:
		p.rotation.y = lerp_angle(p.rotation.y, atan2(-way.z, way.x), 1.0 - exp(-span * 4.0))
	p.act("kneel" if s.act == "kneel" and i < 2 else ("talk" if i == 2 else "stand"))


func _spot(i: int, s: Dictionary, facing: Basis) -> Vector3:
	if s.act == "carry" and i < 2:
		var end := _stretcher.find_child("bearer_front" if i == 0 else "bearer_back", true, false) as Node3D
		return _down(end.global_position, s.at.y)
	if s.act == "kneel" and s.on != null and i < 2:
		# On both sides of whoever lies there, as near as the rubble lets them.
		var to: Vector3 = s.on - s.at
		to.y = 0.0
		var side := facing * Vector3(0.0, 0.0, 0.55 if i == 0 else -0.55)
		return _down(s.at + to.limit_length(maxf(to.length() - 0.6, 0.0)).limit_length(1.2) + side, s.at.y)
	var place: Vector2 = PLACES[i]
	if s.room != null:
		# In a doorway they go one behind the other.
		place.y = clampf(place.y, minf(SHOULDER - s.room.y, 0.0), maxf(s.room.z - SHOULDER, 0.0))
	return _down(s.at + facing * Vector3(place.x, 0.0, place.y), s.at.y)


func _down(p: Vector3, level: float) -> Vector3:
	var h := _ground.height(p)
	return Vector3(p.x, h if absf(h - level) < 0.5 else level, p.z)
