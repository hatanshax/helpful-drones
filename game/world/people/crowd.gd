class_name Crowd extends Node3D
## Everybody in the scene: those in need, the crews, and the staff at the command post.

const CLIPS := { standing = "stand_nervous", waving = "wave", sitting = "sit", crouching = "crouch", lying = "lie", clinging = "cling", floating = "float", walking = "walk_hurt" }

var _people: Array[Person] = []
var _staff: Array[Person] = []
var _teams: Array[Team] = []
var _boats := PackedInt32Array()
var _zoom := 0.0


func build(scenery: Dictionary, ground: Ground) -> void:
	for i in scenery.units.size():
		if scenery.units[i].model == "boat":
			_boats.append(i)
	for p: Dictionary in scenery.scenario.people:
		var person := Person.new(p.look)
		_people.append(person)
		add_child(person)
	for s: Dictionary in scenery.staff:
		var person := Person.new(s.look)
		person.transform = Transform3D(Basis(Vector3.UP, deg_to_rad(s.yaw)), Enu.point(s.at))
		person.act("sit" if s.seated else ("talk" if s.talks else "stand"))
		_staff.append(person)
		add_child(person)
	for c: Dictionary in scenery.scenario.crews:
		var team := Team.new(ground, c.get("masked", false))
		_teams.append(team)
		add_child(team)


## Detail follows the longest lens in use.
func focus(fov: float) -> void:
	var zoom := maxf(tan(deg_to_rad(29.0)) / tan(maxf(fov, 0.02) * 0.5), 1.0)
	if absf(zoom - _zoom) > 0.15 * _zoom:
		_zoom = zoom
		for p: Person in _people + _staff:
			p.focus(zoom)
		for t in _teams:
			t.focus(zoom)


func draw(frame: Dictionary, span: float) -> void:
	for k in mini(_teams.size(), frame.crews.size()):
		_teams[k].draw(frame.crews[k], span)
	for p in _staff:
		p.step(span)
	for i in mini(_people.size(), frame.people.size()):
		_place(_people[i], frame.people[i], frame, span)
		_people[i].step(span)


func _place(p: Person, s: Dictionary, frame: Dictionary, span: float) -> void:
	p.visible = not s.flown
	var clip: String = CLIPS.get(s.posture, "stand")
	if clip == "lie" and not s.awake:
		clip = "lie_still"
	if s.carried >= 0 and s.carried < _teams.size():
		p.act("lie" if s.awake else "lie_still")
		p.global_transform = _teams[s.carried].patient()
		p.hold_buoy(false)
		return
	if s.aboard >= 0:
		p.act("sit_boat")
		var deck: Basis = frame.units[s.aboard].pose.basis
		# Two rows, everybody looks forward.
		p.global_transform = Transform3D(deck, s.at)
		p.hold_buoy(false)
		return
	if s.climb > 0.0 and _climb(p, s, frame):
		p.hold_buoy(false)
		return
	var at: Vector3 = s.at
	if s.posture == "floating" and s.buoy:
		clip = "float_buoy"
	var pace := 0.0
	if s.posture == "walking" and span > 0.0:
		pace = Vector2(at.x - p.position.x, at.z - p.position.z).length() / span
		if pace < 0.05:
			clip = "stand"
	p.transform = Transform3D(Basis(Vector3.UP, s.yaw), at)
	p.act(clip, pace)
	p.hold_buoy(s.buoy and s.posture in ["floating", "clinging"])


## Over the side of the nearest boat.
func _climb(p: Person, s: Dictionary, frame: Dictionary) -> bool:
	var boat := {}
	for i in _boats:
		var u: Dictionary = frame.units[i]
		if u.pose.origin.distance_to(s.at) < (4.0 if boat.is_empty() else boat.pose.origin.distance_to(s.at)):
			boat = u
	if boat.is_empty():
		return false
	var local: Vector3 = boat.pose.affine_inverse() * s.at
	var side := signf(local.z) if absf(local.z) > 0.01 else 1.0
	var edge := Vector3(clampf(local.x, -0.9, 0.6), 0.0, side * 0.65)
	var start: Vector3 = boat.pose * (edge + Vector3(0.0, 0.0, side * 0.32))
	var in_ := boat.pose.basis * Vector3(0.0, 0.0, -side) as Vector3
	var reach := smoothstep(0.0, 0.3, s.climb)
	p.transform = Transform3D(Basis(Vector3.UP, atan2(-in_.z, in_.x)), (s.at as Vector3).lerp(start, reach))
	p.pose("climb", (s.climb - 0.3) / 0.7)
	return true
