class_name Visitor extends Node3D
## The crewed helicopter, and a rescuer on its winch. The simulation knows where its winch hangs and how far the rope is out;
## how it leans follows from how it moves.

const MODEL := "res://assets/town/helicopter.gltf"
## Turns of the rotors as seen, rad/s.
const SPEED := 41.0

var _body: Node3D
var _parts := {}
var _hoist := Vector3.ZERO
var _rescuer: Person
var _rope := MeshInstance3D.new()
var _last := Vector3.INF
var _speed := Vector3.ZERO
var _push := Vector3.ZERO
var _yaw := 0.0
var _time := 0.0


func _ready() -> void:
	hide()
	_body = Solid.adopt((load(MODEL) as PackedScene).instantiate(), {}, 0.24)
	add_child(_body)
	for name: String in ["rotor_main", "rotor_tail", "disc_main", "disc_tail", "nav_red", "nav_green", "beacon", "hoist"]:
		_parts[name] = _body.find_child(name, true, false)
	_hoist = _parts.hoist.position
	for disc: Node3D in [_parts.disc_main, _parts.disc_tail]:
		(disc as GeometryInstance3D).set_instance_shader_parameter("share", 1.0)
	for light: Array in [["nav_red", Color(1, 0.06, 0.04)], ["nav_green", Color(0.05, 1, 0.25)], ["beacon", Color(1, 0.1, 0.05)]]:
		_parts[light[0]].add_child(Glint.new(light[1], 0.12))
	_rescuer = Person.new("rescuer_a")
	add_child(_rescuer)
	var tube := CylinderMesh.new()
	tube.top_radius = 0.006
	tube.bottom_radius = 0.006
	tube.radial_segments = 5
	tube.height = 1.0
	var m := StandardMaterial3D.new()
	m.albedo_color = Color(0.12, 0.12, 0.12)
	tube.material = Solid.material(m)
	_rope.mesh = tube
	add_child(_rope)


## Places of the winch and of the hook below it, or null.
func draw(at: Variant, hook: Variant, wind: Vector3, span: float) -> void:
	visible = at != null
	if at == null:
		_last = Vector3.INF
		return
	_time += span
	if not _last.is_finite():
		_last = at
		_speed = Vector3.ZERO
		_yaw = INF
	if span > 0.0:
		var speed: Vector3 = (at - _last) / span
		var ease := 1.0 - exp(-span * 1.6)
		_push = _push.lerp((speed - _speed) / span, ease * 0.5)
		_speed = _speed.lerp(speed, ease)
		_last = at
	# Nose where it is going; when it hangs still, slowly into the wind.
	var way := _speed if _speed.length() > 4.0 else -wind
	var yaw := atan2(-way.z, way.x)
	_yaw = yaw if _yaw == INF else lerp_angle(_yaw, yaw, 1.0 - exp(-span * 0.7))
	var facing := Basis(Vector3.UP, _yaw)
	var ahead := (facing.inverse() * _speed).x
	var push := facing.inverse() * _push
	var lean := facing * Basis(Vector3.BACK, -clampf(ahead * 0.0025 + push.x * 0.05, -0.2, 0.2)) * Basis(Vector3.RIGHT, clampf(push.z * 0.06, -0.3, 0.3))
	_body.global_transform = Transform3D(lean, at - lean * _hoist)
	_parts.disc_main.rotation.y = fmod(_time * SPEED * 0.06, TAU)
	_parts.disc_tail.rotation.z = fmod(_time * SPEED * 0.21, TAU)
	_parts.rotor_main.visible = false
	_parts.rotor_tail.visible = false
	_parts.beacon.visible = fmod(_time, 1.2) < 0.1
	_rescuer.visible = hook != null
	_rope.visible = hook != null
	if hook != null:
		var to: Vector3 = hook
		var long := maxf(at.distance_to(to), 0.05)
		_rope.global_transform = Transform3D(Basis.from_scale(Vector3(1.0, long, 1.0)), (at + to) * 0.5)
		_rescuer.global_transform = Transform3D(Basis(Vector3.UP, _yaw + sin(_time * 0.5) * 0.5), to - Vector3.UP * 1.35)
		_rescuer.act("sit_boat")
		_rescuer.step(span)
