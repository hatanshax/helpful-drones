class_name Far extends MeshInstance3D
## The land around the site in rings that get coarser with distance.

const SHADER := preload("far.gdshader")

var _material := ShaderMaterial.new()


func build(site: Dictionary, water: OpenWater) -> void:
	if site.far == null:
		return
	var rings: Array = site.far.rings
	var around: int = site.far.side * 4
	var centre := middle(site)
	var heights := FileAccess.get_file_as_bytes(site.folder.path_join("far.f32")).to_float32_array()
	var at := PackedVector3Array()
	var index := PackedInt32Array()
	# One more ring tucked under the site's edge.
	for r in rings.size() + 1:
		var half: float = rings[maxi(r - 1, 0)]
		for i in around:
			var p := corner(i, site.far.side) * (half - (2.0 if r == 0 else 0.0)) + centre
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
	_material.set_shader_parameter("middle", centre)
	_material.set_shader_parameter("reach", site.far.reach)
	_material.set_shader_parameter("edge", rings[0])
	_material.set_shader_parameter("flush", site.far.flush)
	_material.set_shader_parameter("colours", load("res://assets/surfaces/ground_colour.webp"))
	water.dress(_material)
	material_override = _material
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	gi_mode = GI_MODE_DISABLED


## Of the site, east and north.
static func middle(site: Dictionary) -> Vector2:
	var g: Dictionary = site.grid
	return Vector2(g.origin[0] + (g.nx - 1) * g.cell * 0.5, g.origin[1] + (g.ny - 1) * g.cell * 0.5)


## The i-th point along a square ring, as seen from its middle, one being half a side.
static func corner(i: int, side: int) -> Vector2:
	var t := float(i % side) / side * 2.0 - 1.0
	match i / side:
		0: return Vector2(t, -1)
		1: return Vector2(1, t)
		2: return Vector2(-t, 1)
	return Vector2(-1, -t)


## Of the open sea, if there is any, and of the river where it enters the site.
func set_levels(sea: float, river: float) -> void:
	_material.set_shader_parameter("levels", Vector2(maxf(sea, -1000.0), maxf(river, -1000.0)))

