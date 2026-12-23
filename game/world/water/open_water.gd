class_name OpenWater
## What water under an open sky looks like: the waves that rock the boat, the sky and the hills it mirrors, its mud. The
## same for the surface at the site and for the lake or sea beyond, so that no seam shows between them.

## How high woods stand, m.
const CROWNS := 10.0

var _look := {}
var _materials: Array[ShaderMaterial] = []


func _init(scenery: Dictionary, sky: Sky3D, ground: Ground) -> void:
	_look = sky.over_water()
	_look.bed = ground.heights
	_look.thicket = ground.woods
	var g: Dictionary = scenery.ground
	_look.ground_grid = Vector4(g.origin.x - g.cell * 0.5, g.origin.y - g.cell * 0.5, g.nx * g.cell, g.ny * g.cell)
	_look.treetops = CROWNS
	_look.ripples = load("res://assets/surfaces/ripples.png")
	_look.muddy = 1.0 if scenery.scenario.flood != null else 0.12
	if "water" in scenery:
		var list: PackedFloat32Array = scenery.water.waves
		var waves: Array[Vector4] = []
		var phases := PackedFloat32Array()
		for i in range(0, list.size(), 5):
			waves.append(Vector4(list[i], list[i + 1], list[i + 2], list[i + 3]))
			phases.append(list[i + 4])
		_look.waves = waves
		_look.phases = phases
	if scenery.site.far != null:
		_look.merge(_hills(scenery.site))


## Heights of the land around with the woods on it, one row for each square ring.
static func _hills(site: Dictionary) -> Dictionary:
	var sides: Array = site.far.rings
	var middle := Far.middle(site)
	var heights := FileAccess.get_file_as_bytes(site.folder.path_join("far.f32")).to_float32_array()
	var cover := Image.load_from_file(site.folder.path_join("far.png"))
	var around: int = site.far.side * 4
	for r in sides.size():
		for i in around:
			var p: Vector2 = Far.corner(i, site.far.side) * sides[r] / site.far.reach
			var pixel := Vector2i((Vector2(p.x, -p.y) * 0.5 + Vector2(0.5, 0.5)) * Vector2(cover.get_size()))
			heights[r * around + i] += CROWNS * smoothstep(0.30, 0.62, cover.get_pixelv(pixel.clamp(Vector2i.ZERO, cover.get_size() - Vector2i.ONE)).g)
	var image := Image.create_from_data(around, sides.size(), false, Image.FORMAT_RF, heights.to_byte_array())
	return {
		around = ImageTexture.create_from_image(image),
		hills = Vector4(middle.x, middle.y, sides[0], sides.size()),
		widen = Vector2(sides[1] - sides[0], (sides[2] - sides[1]) / (sides[1] - sides[0])),
	}


func dress(material: ShaderMaterial) -> void:
	for key: String in _look:
		material.set_shader_parameter(key, _look[key])
	_materials.append(material)


func draw(time: float) -> void:
	for m in _materials:
		m.set_shader_parameter("clock", time)
