class_name Water extends Node3D
## The water surface, drawn from the simulated level and flow.

const SHADER := preload("water.gdshader")
const PIECE := 40.0
const LEVELS := [[80, 0.0, 60.0], [20, 60.0, 180.0], [8, 180.0, 0.0]]

## Depth, level and flow per cell.
var picture: ImageTexture

var _grid := {}
var _data := PackedByteArray()
var _material := ShaderMaterial.new()


func build(scenery: Dictionary, open: OpenWater, ground: Ground) -> void:
	if not "water" in scenery:
		return
	_grid = scenery.water
	var m := _material
	m.shader = SHADER
	# It shows what lies beneath as it was before any smoke was drawn, so the smoke has to come later.
	m.render_priority = -3
	m.set_shader_parameter("foam", load("res://assets/surfaces/foam.png"))
	m.set_shader_parameter("origin", _grid.origin)
	m.set_shader_parameter("cell", _grid.cell)
	m.set_shader_parameter("count", Vector2(_grid.nx, _grid.ny))
	m.set_shader_parameter("rain", clampf(scenery.scenario.weather.rain / 14.0, 0.0, 1.0))
	open.dress(m)
	_pieces(ground)


func _pieces(ground: Ground) -> void:
	var meshes := LEVELS.map(func(l: Array) -> Mesh: return Ground.square(PIECE, l[0], 0.0))
	var wide: float = _grid.nx * _grid.cell
	for j in ceili(wide / PIECE):
		for i in ceili(wide / PIECE):
			var middle := Vector3(_grid.origin.x + (i + 0.5) * PIECE, 0.0, -(_grid.origin.y + (j + 0.5) * PIECE))
			var bounds := ground.around(middle, PIECE, 1.0, 12.0)
			for k in LEVELS.size():
				var node := MeshInstance3D.new()
				node.mesh = meshes[k]
				node.material_override = _material
				node.position = middle
				node.custom_aabb = bounds
				node.visibility_range_begin = LEVELS[k][1]
				node.visibility_range_end = LEVELS[k][2]
				node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				node.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
				add_child(node)


func update(data: PackedByteArray) -> void:
	_data = data
	var image := Image.create_from_data(_grid.nx, _grid.ny, false, Image.FORMAT_RGBAH, data)
	if picture:
		picture.update(image)
	else:
		picture = ImageTexture.create_from_image(image)
		_material.set_shader_parameter("state", picture)
		_material.set_shader_parameter("stream", picture)


## Water surface at a place, or -INF where it is dry.
func level(p: Vector3) -> float:
	if _data.is_empty():
		return -INF
	var x := int((p.x - _grid.origin.x) / _grid.cell)
	var y := int((-p.z - _grid.origin.y) / _grid.cell)
	if x < 0 or y < 0 or x >= _grid.nx or y >= _grid.ny:
		return -INF
	var i := (y * int(_grid.nx) + x) * 8
	return _data.decode_half(i + 2) if _data.decode_half(i) > 0.02 else -INF


## How it runs there, east and north, m/s.
func current(p: Vector3) -> Vector2:
	if _data.is_empty():
		return Vector2.ZERO
	var x := int((p.x - _grid.origin.x) / _grid.cell)
	var y := int((-p.z - _grid.origin.y) / _grid.cell)
	if x < 0 or y < 0 or x >= _grid.nx or y >= _grid.ny:
		return Vector2.ZERO
	var i := (y * int(_grid.nx) + x) * 8
	return Vector2(_data.decode_half(i + 4), _data.decode_half(i + 6))


## Takes on the waves and the foam of whatever moves in it.
func draw(wake: Wake) -> void:
	if _grid.is_empty():
		return
	_material.set_shader_parameter("wake", wake.picture)
	_material.set_shader_parameter("wake_window", wake.window())
	_material.set_shader_parameter("washes", wake.washes)
