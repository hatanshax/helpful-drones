class_name Ground extends Node3D
## The terrain in square pieces with three levels of detail, plus road markings.

const PIECE := 40
const LEVELS := [[1, 0.0, 110.0], [2, 110.0, 260.0], [5, 260.0, 0.0]]
const TERRAIN := preload("terrain.gdshader")
const MARKS := preload("marks.gdshader")
const LOOKS := "res://assets/surfaces/ground_"

var heights: ImageTexture
var kinds: ImageTexture
## Distance to the nearest road edge and what runs there; share of the sky that trees take.
var paint: ImageTexture
var woods: ImageTexture
var grid: Dictionary

var _season := 0.5


func build(scenery: Dictionary) -> void:
	grid = scenery.ground
	heights = _texture(grid.nx, grid.ny, Image.FORMAT_RF, grid.heights.to_byte_array())
	kinds = _texture(grid.nx, grid.ny, Image.FORMAT_R8, grid.surface)
	paint = _texture(scenery.paint.nx, scenery.paint.ny, Image.FORMAT_RGBAH, scenery.paint.data)
	woods = _texture(grid.nx, grid.ny, Image.FORMAT_R8, scenery.woods)
	var scenario: Dictionary = scenery.scenario
	var m := ShaderMaterial.new()
	m.shader = TERRAIN
	_season = clampf(remap(scenario.weather.celsius, 18.0, 4.0, 0.3, 0.62), 0.25, 0.65)
	tell(m)
	m.set_shader_parameter("normals", load(LOOKS + "normal.jpg"))
	m.set_shader_parameter("arms", load(LOOKS + "arm.webp"))
	m.set_shader_parameter("cracked", 0.42 if scenario.ground != null else 0.12)
	_pieces(m)
	_marks(scenery.marks)


## Gives a material what `ground.gdshaderinc` asks for.
func tell(m: ShaderMaterial) -> void:
	m.set_shader_parameter("heights", heights)
	m.set_shader_parameter("kinds", kinds)
	m.set_shader_parameter("paint", paint)
	m.set_shader_parameter("woods", woods)
	m.set_shader_parameter("colours", load(LOOKS + "colour.webp"))
	m.set_shader_parameter("origin", grid.origin)
	m.set_shader_parameter("cell", grid.cell)
	m.set_shader_parameter("count", Vector2(grid.nx, grid.ny))
	m.set_shader_parameter("season", _season)


func _texture(nx: int, ny: int, format: Image.Format, data: PackedByteArray) -> ImageTexture:
	return ImageTexture.create_from_image(Image.create_from_data(nx, ny, false, format, data))


func _pieces(material: ShaderMaterial) -> void:
	var size: float = PIECE * grid.cell
	var meshes := LEVELS.map(func(l: Array) -> Mesh: return square(size, PIECE / l[0], 2.0))
	for j in (grid.ny - 1) / PIECE:
		for i in (grid.nx - 1) / PIECE:
			var middle := Vector3(grid.origin.x + (i + 0.5) * size, 0.0, -(grid.origin.y + (j + 0.5) * size))
			var bounds := around(middle, size, 3.0, 3.0)
			for k in LEVELS.size():
				var node := MeshInstance3D.new()
				node.mesh = meshes[k]
				node.material_override = material
				node.position = middle
				node.custom_aabb = bounds
				node.visibility_range_begin = LEVELS[k][1]
				node.visibility_range_end = LEVELS[k][2]
				node.gi_mode = GeometryInstance3D.GI_MODE_STATIC if k == 0 else GeometryInstance3D.GI_MODE_DISABLED
				add_child(node)


## What a square piece of land takes up as seen from its middle, with some room below and above.
func around(middle: Vector3, size: float, below: float, above: float) -> AABB:
	var values: PackedFloat32Array = grid.heights
	var low := INF
	var high := -INF
	var from := Vector2i(((Vector2(middle.x, -middle.z) - Vector2.ONE * size * 0.5 - Vector2(grid.origin)) / grid.cell).round())
	var n := roundi(size / grid.cell)
	for y in range(maxi(from.y, 0), mini(from.y + n + 1, grid.ny), 4):
		for x in range(maxi(from.x, 0), mini(from.x + n + 1, grid.nx), 4):
			var h := values[y * grid.nx + x]
			low = minf(low, h)
			high = maxf(high, h)
	return AABB(Vector3(-size * 0.5, low - below, -size * 0.5), Vector3(size, high - low + below + above, size))


## A square of `n` by `n` cells; the outermost ring hangs down by `skirt` to hide seams between levels.
static func square(size: float, n: int, skirt: float) -> ArrayMesh:
	var at := PackedVector3Array()
	var drop := PackedVector2Array()
	var index := PackedInt32Array()
	var side := n + 3
	for j in side:
		for i in side:
			var x := clampi(i - 1, 0, n)
			var y := clampi(j - 1, 0, n)
			at.append(Vector3((float(x) / n - 0.5) * size, 0.0, (float(y) / n - 0.5) * size))
			drop.append(Vector2(skirt if i == 0 or j == 0 or i == side - 1 or j == side - 1 else 0.0, 0.0))
	for j in side - 1:
		for i in side - 1:
			var a := j * side + i
			index.append_array([a, a + 1, a + side + 1, a, a + side + 1, a + side])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = at
	arrays[Mesh.ARRAY_TEX_UV] = drop
	arrays[Mesh.ARRAY_INDEX] = index
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _marks(strip: Dictionary) -> void:
	if strip.at.is_empty():
		return
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = strip.at
	arrays[Mesh.ARRAY_NORMAL] = strip.normal
	arrays[Mesh.ARRAY_TEX_UV] = strip.uv
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var node := MeshInstance3D.new()
	node.mesh = mesh
	var m := ShaderMaterial.new()
	m.shader = MARKS
	node.material_override = m
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	node.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
	add_child(node)


## Height of the ground below a point.
func height(p: Vector3) -> float:
	var x := clampf((p.x - grid.origin.x) / grid.cell, 0.0, grid.nx - 1.001)
	var y := clampf((-p.z - grid.origin.y) / grid.cell, 0.0, grid.ny - 1.001)
	var i := int(y) * int(grid.nx) + int(x)
	var h: PackedFloat32Array = grid.heights
	var u := x - floorf(x)
	var v := y - floorf(y)
	return lerpf(lerpf(h[i], h[i + 1], u), lerpf(h[i + grid.nx], h[i + grid.nx + 1], u), v)
