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


func build(scenery: Dictionary, bed: Texture2D, sky: Sky3D) -> void:
	if not "water" in scenery:
		return
	_grid = scenery.water
	var m := _material
	m.shader = SHADER
	# It shows what lies beneath as it was before any smoke was drawn, so the smoke has to come later.
	m.render_priority = -3
	m.set_shader_parameter("bed", bed)
	m.set_shader_parameter("ripples", load("res://assets/surfaces/ripples.png"))
	m.set_shader_parameter("foam", load("res://assets/surfaces/foam.png"))
	m.set_shader_parameter("origin", _grid.origin)
	m.set_shader_parameter("cell", _grid.cell)
	m.set_shader_parameter("count", Vector2(_grid.nx, _grid.ny))
	var g: Dictionary = scenery.ground
	m.set_shader_parameter("ground_grid", Vector4(g.origin.x - g.cell * 0.5, g.origin.y - g.cell * 0.5, g.nx * g.cell, g.ny * g.cell))
	var waves: Array[Vector4] = []
	var phases := PackedFloat32Array()
	for i in _grid.waves.size() / 5:
		waves.append(Vector4(_grid.waves[i * 5], _grid.waves[i * 5 + 1], _grid.waves[i * 5 + 2], _grid.waves[i * 5 + 3]))
		phases.append(_grid.waves[i * 5 + 4])
	m.set_shader_parameter("waves", waves)
	m.set_shader_parameter("phases", phases)
	m.set_shader_parameter("muddy", muddiness(scenery))
	m.set_shader_parameter("rain", clampf(scenery.scenario.weather.rain / 14.0, 0.0, 1.0))
	sky.light_water(m)
	_pieces()


static func muddiness(scenery: Dictionary) -> float:
	return 1.0 if scenery.scenario.flood != null else 0.12


func _pieces() -> void:
	var meshes := LEVELS.map(func(l: Array) -> Mesh: return Ground.square(PIECE, l[0], 0.0))
	var wide: float = _grid.nx * _grid.cell
	for j in ceili(wide / PIECE):
		for i in ceili(wide / PIECE):
			for k in LEVELS.size():
				var node := MeshInstance3D.new()
				node.mesh = meshes[k]
				node.material_override = _material
				node.position = Vector3(_grid.origin.x + (i + 0.5) * PIECE, 0.0, -(_grid.origin.y + (j + 0.5) * PIECE))
				node.custom_aabb = AABB(Vector3(-PIECE * 0.5, -8.0, -PIECE * 0.5), Vector3(PIECE, 24.0, PIECE))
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


func draw(time: float) -> void:
	_material.set_shader_parameter("clock", time)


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


## How fast it runs there, m/s.
func flow(p: Vector3) -> float:
	var x := int((p.x - _grid.get("origin", Vector2.ZERO).x) / _grid.get("cell", 1.0))
	var y := int((-p.z - _grid.get("origin", Vector2.ZERO).y) / _grid.get("cell", 1.0))
	if _data.is_empty() or x < 0 or y < 0 or x >= _grid.nx or y >= _grid.ny:
		return 0.0
	var i := (y * int(_grid.nx) + x) * 8
	return Vector2(_data.decode_half(i + 4), _data.decode_half(i + 6)).length()
