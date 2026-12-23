extends SceneTree
## Renders contact sheets of the people as the game imports them. Run by look.py, which writes the plan and holds the project.
##
## The plan is JSON: {sky, sheets: [{file, cell: [w, h], columns, cells: [cell]}]}. A cell holds one person, or several under
## `people`: {who, library, clip, at, place, turn, far}. It may add `props` [{who, place, turn}], `boxes` [{size, place, color}],
## `water`, the height of the ground `bottom`, and says how to look: `look`, `from`, `above`, `distance`, `lens`.
## Places are in Blender's axes: x forward, y left, z up.

const FILE := "res://assets/people/%s.gltf"

var stage: SubViewport
var camera: Camera3D
var ground: MeshInstance3D
var water: MeshInstance3D
var shown: Array[Node3D] = []


func _initialize() -> void:
	var plan: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(OS.get_cmdline_user_args()[0]))
	_build_stage(plan["sky"])
	for _frame in 8:
		await process_frame
	for sheet: Dictionary in plan["sheets"]:
		await _shoot(sheet)
	quit()


func _build_stage(sky_file: String) -> void:
	stage = SubViewport.new()
	stage.msaa_3d = Viewport.MSAA_4X
	stage.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(stage)
	var panorama := PanoramaSkyMaterial.new()
	panorama.panorama = ImageTexture.create_from_image(Image.load_from_file(sky_file))
	var surroundings := Environment.new()
	surroundings.sky = Sky.new()
	surroundings.sky.sky_material = panorama
	surroundings.background_mode = Environment.BG_SKY
	surroundings.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	surroundings.tonemap_mode = Environment.TONE_MAPPER_AGX
	surroundings.ssao_enabled = true
	var world := WorldEnvironment.new()
	world.environment = surroundings
	stage.add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-42, 60, 0)
	sun.light_energy = 1.4
	sun.light_color = Color(1.0, 0.96, 0.9)
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 30.0
	stage.add_child(sun)
	camera = Camera3D.new()
	camera.near = 0.02
	stage.add_child(camera)
	ground = _plane(Color(0.42, 0.41, 0.39), 0.95)
	water = _plane(Color(0.10, 0.16, 0.15, 0.62), 0.12)


func _plane(color: Color, rough: float) -> MeshInstance3D:
	var shape := PlaneMesh.new()
	shape.size = Vector2(60, 60)
	var plane := _solid(shape, color, rough)
	stage.add_child(plane)
	return plane


func _solid(shape: Mesh, color: Color, rough: float) -> MeshInstance3D:
	var surface := StandardMaterial3D.new()
	surface.albedo_color = color
	surface.roughness = rough
	if color.a < 1.0:
		surface.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	var thing := MeshInstance3D.new()
	thing.mesh = shape
	thing.material_override = surface
	return thing


func _shoot(sheet: Dictionary) -> void:
	var size := Vector2i(int(sheet["cell"][0]), int(sheet["cell"][1]))
	var columns := int(sheet["columns"])
	var cells: Array = sheet["cells"]
	stage.size = size
	var paper := Image.create(size.x * columns, size.y * ceili(cells.size() / float(columns)), false, Image.FORMAT_RGB8)
	for i in cells.size():
		_arrange(cells[i])
		for _frame in 3:
			await process_frame
		var picture := stage.get_texture().get_image()
		picture.convert(Image.FORMAT_RGB8)
		paper.blit_rect(picture, Rect2i(Vector2i.ZERO, size), Vector2i(i % columns, i / columns) * size)
	paper.save_png(sheet["file"])


func _arrange(cell: Dictionary) -> void:
	for node in shown:
		node.free()
	shown.clear()
	for person: Dictionary in cell.get("people", [cell]):
		_show(_person(person), person)
	for prop: Dictionary in cell.get("props", []):
		_show((load(FILE % prop["who"]) as PackedScene).instantiate(), prop)
	for box: Dictionary in cell.get("boxes", []):
		var shape := BoxMesh.new()
		shape.size = _point(box["size"]).abs()
		_show(_solid(shape, Color(box.get("color", "#8a6f52")), 0.8), box)
	water.visible = cell.get("water", false)
	ground.visible = not water.visible or cell.has("bottom")
	ground.position.y = cell.get("bottom", 0.0)
	# the camera stands `distance` away from the point it looks at, `from` degrees to the left of the nose, `above` degrees up
	var look := _point(cell["look"])
	var side := deg_to_rad(cell["from"])
	var up := deg_to_rad(cell.get("above", 8.0))
	camera.fov = cell.get("lens", 30.0)
	camera.position = look + Vector3(cos(side) * cos(up), sin(up), -sin(side) * cos(up)) * float(cell["distance"])
	camera.look_at(look)


func _show(thing: Node3D, where: Dictionary) -> void:
	thing.position = _point(where.get("place", [0, 0, 0]))
	thing.rotation_degrees.y = where.get("turn", 0.0)
	stage.add_child(thing)
	shown.append(thing)


func _person(cell: Dictionary) -> Node3D:
	var body: Node3D = (load(FILE % cell["who"]) as PackedScene).instantiate()
	var player := AnimationPlayer.new()
	body.add_child(player)
	player.add_animation_library("", load(FILE % cell["library"]))
	player.play(cell["clip"])
	player.seek(cell.get("at", 0.0) * player.current_animation_length, true)
	player.pause()
	for mesh: MeshInstance3D in body.find_children("*", "MeshInstance3D", true, false):
		mesh.visible = mesh.name.ends_with("_far") == cell.get("far", false)
	return body


func _point(p: Array) -> Vector3:
	return Vector3(p[0], p[2], -p[1])
