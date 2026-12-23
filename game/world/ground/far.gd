class_name Far extends MeshInstance3D
## The land around the site in rings that get coarser with distance.

const SHADER := preload("far.gdshader")

var _material := ShaderMaterial.new()


func build(site: Dictionary, day: Color) -> void:
	if site.far == null:
		return
	var rings: Array = site.far.rings
	var around: int = site.far.side * 4
	var grid: Dictionary = site.grid
	var middle := Vector2(grid.origin[0] + (grid.nx - 1) * grid.cell * 0.5, grid.origin[1] + (grid.ny - 1) * grid.cell * 0.5)
	var heights := FileAccess.get_file_as_bytes(site.folder.path_join("far.f32")).to_float32_array()
	var at := PackedVector3Array()
	var index := PackedInt32Array()
	# One more ring tucked under the site's edge.
	for r in rings.size() + 1:
		var half: float = rings[maxi(r - 1, 0)]
		for i in around:
			var p := _corner(i, site.far.side) * (half - (2.0 if r == 0 else 0.0)) + middle
			at.append(Vector3(p.x, heights[maxi(r - 1, 0) * around + i] - (0.6 if r == 0 else 0.0), -p.y))
	for r in rings.size():
		for i in around:
			var a := r * around + i
			var b := r * around + (i + 1) % around
			index.append_array([a, b, b + around, a, b + around, a + around])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = at
	arrays[Mesh.ARRAY_INDEX] = index
	var tool := SurfaceTool.new()
	tool.create_from_arrays(arrays)
	tool.generate_normals()
	mesh = tool.commit()
	_material.shader = SHADER
	var picture := Image.load_from_file(site.folder.path_join("far.png"))
	picture.generate_mipmaps()
	_material.set_shader_parameter("cover", ImageTexture.create_from_image(picture))
	_material.set_shader_parameter("middle", middle)
	_material.set_shader_parameter("reach", site.far.reach)
	_material.set_shader_parameter("ripples", load("res://assets/surfaces/ripples.png"))
	_material.set_shader_parameter("daylight", day)
	for map: Array in [["colours", "colour.webp"]]:
		_material.set_shader_parameter(map[0], load("res://assets/surfaces/ground_" + map[1]))
	material_override = _material
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	gi_mode = GI_MODE_DISABLED


static func _corner(i: int, side: int) -> Vector2:
	var t := float(i % side) / side * 2.0 - 1.0
	match i / side:
		0: return Vector2(t, -1)
		1: return Vector2(1, t)
		2: return Vector2(-t, 1)
	return Vector2(-1, -t)


## Of the open sea and of the river where it enters the site.
func set_levels(sea: float, river: float, muddy: float) -> void:
	_material.set_shader_parameter("levels", Vector2(sea, river))
	_material.set_shader_parameter("muddy", muddy)
