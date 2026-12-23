extends SceneTree
## Compares the exported vehicles with the measures in tools/models/README.md, which are those of the physics, and moves
## every joint once. After the game has imported them:
##
##     godot --headless --path game --script "$PWD/tools/models/vehicles/check.gd"

const FOLDER := "res://assets/vehicles/"

var _body: Node3D
var _wrong := 0


func _initialize() -> void:
	await process_frame
	for name: String in ["hexa", "quad", "crawler", "boat"]:
		_body = (load(FOLDER + name + ".gltf") as PackedScene).instantiate()
		root.add_child(_body)
		_print_all(name)
		call("_" + name)
		_body.free()
	print("all as it should be" if _wrong == 0 else "%d WRONG" % _wrong)
	quit(mini(_wrong, 1))


func _hexa() -> void:
	_aircraft(6, 0.5665, 0.10, 30.0, -0.448, Vector3(0.24, -0.16, 0))


func _quad() -> void:
	_aircraft(4, 0.4475, 0.06, 45.0, -0.438, Vector3(0.20, -0.13, 0))


func _crawler() -> void:
	for side: Array in [["belt_left", -0.21], ["belt_right", 0.21]]:
		var belt := _span(side[0])
		_near(side[0], belt.get_center(), Vector3(0, 0, side[1]))
		_near("  its size", belt.size, Vector3(0.70, 0.18, 0.09))
	for i in 4:
		var way := 1.0 if i < 2 else -1.0
		var flipper := _node("flipper_%d" % i)
		_near(flipper.name, flipper.global_position, Vector3(0.26 * way, 0, -0.295 if i % 2 == 0 else 0.295))
		var belt := _span("flipper_belt_%d" % i)
		_near("  its belt's size", belt.size, Vector3(0.33 + 0.085 + 0.05, 0.17, 0.05))
		flipper.rotation.z = 1.2 * way
		_so("  turned by %.1f about z its tip is up" % flipper.rotation.z, _span("flipper_belt_%d" % i).end.y > 0.3)
		flipper.rotation.z = 0.0
	_near("camera", _node("gimbal_pitch").global_position, Vector3(0.16, 0.24, 0))
	_near("fire nozzle", _node("nozzle_pitch").global_position, Vector3(0.30, 0.26, 0))
	_head("gimbal", "lamp_0")
	_head("nozzle", "spout")
	_node("mast").position.y += 0.75
	_near("camera with the mast up", _node("gimbal_pitch").global_position, Vector3(0.16, 0.99, 0))


func _boat() -> void:
	var hull := _span("body")
	_near("length", hull.size.x, 2.6, 0.01)
	_near("beam between the grab lines", hull.size.z, 1.3, 0.05)
	_near("camera", _node("gimbal_pitch").global_position, Vector3(0.10, 0.95, 0))
	for i in 2:
		_near("jet_%d" % i, _node("jet_%d" % i).global_position, Vector3(-1.3, -0.035, -0.32 + 0.64 * i))
	_head("gimbal", "lamp_0")


func _aircraft(count: int, circle: float, height: float, first: float, soles: float, camera: Vector3) -> void:
	for i in count:
		var angle := deg_to_rad(first + 360.0 * i / count)
		var at := Vector3(circle * cos(angle), height, -circle * sin(angle))
		for kind: String in ["rotor_%d" % i, "disc_%d" % i]:
			_near(kind, _node(kind).global_position, at)
			var reach := 0.0
			for p in _points(kind):
				reach = maxf(reach, Vector2(p.x - at.x, p.z - at.z).length())
			_near("  its radius", reach, 0.2667)
	var rest := _span("rotor_0")
	_node("rotor_0").rotation.y = 1.0
	var spun := _span("rotor_0")
	_so("rotor_0 spins about up", is_equal_approx(rest.position.y, spun.position.y) and is_equal_approx(rest.end.y, spun.end.y))
	_near("soles", _span("body").position.y, soles)
	_near("camera", _node("gimbal_pitch").global_position, camera)
	_head("gimbal", "lamp_0")


## Turning by a positive angle has to look left and up.
func _head(joint: String, tip: String) -> void:
	var yaw := _node(joint + "_yaw")
	var pitch := _node(joint + "_pitch")
	var end := _node(tip)
	_near(tip + " points ahead", end.global_basis.x, Vector3.RIGHT)
	yaw.rotation.y = 0.5
	_near("  %s_yaw + is left" % joint, end.global_basis.x, Vector3(cos(0.5), 0, -sin(0.5)))
	yaw.rotation.y = 0.0
	pitch.rotation.z = 0.5
	_near("  %s_pitch + is up" % joint, end.global_basis.x, Vector3(cos(0.5), sin(0.5), 0))
	pitch.rotation.z = 0.0


func _node(called: String) -> Node3D:
	return _body.find_child(called, true, false)


func _points(called: String) -> PackedVector3Array:
	var part := _node(called) as MeshInstance3D
	return part.global_transform * part.mesh.get_faces()


func _span(called: String) -> AABB:
	var points := _points(called)
	var out := AABB(points[0], Vector3.ZERO)
	for p in points:
		out = out.expand(p)
	return out


func _near(what: String, got: Variant, want: Variant, most := 0.002) -> void:
	var off: float = (got - want).length() if got is Vector3 else absf(got - want)
	_so("%s: %s, not %s" % [what, got, want] if off > most else "%s: %s" % [what, got], off <= most)


func _so(what: String, fine: bool) -> void:
	_wrong += 0 if fine else 1
	print("  ", "" if fine else "WRONG ", what)


func _print_all(name: String) -> void:
	var triangles := 0
	var materials := {}
	for part: MeshInstance3D in _body.find_children("*", "MeshInstance3D", true, false):
		triangles += part.mesh.get_faces().size() / 3
		for i in part.mesh.get_surface_count():
			materials[part.mesh.surface_get_material(i).resource_name] = true
	print("\n%s: %d triangles; materials %s" % [name, triangles, ", ".join(materials.keys())])
	for part: Node3D in _body.find_children("*", "Node3D", true, false):
		print("  %s%s %.4v" % ["  ".repeat(_body.get_path_to(part).get_name_count() - 1), part.name, part.position])
	_so("at most 60000 triangles", triangles <= 60000)
