class_name Plants
## Trees, shrubs and grass: for every level of detail a mesh that has its materials.
##
##     for level in Plants.levels("cedar", batch.bounds.size.length() * 0.5):
##         var node := Batch.node(level.mesh, batch)
##         node.visibility_range_begin = level.begin
##         node.visibility_range_end = level.end
##         node.cast_shadow = level.casts
##
## Every plant chooses its level by its own distance, in the shader. `begin` and `end` only spare the GPU whole batches,
## so they are widened by `reach`, half the diagonal of a batch's bounds.

const FOLDER := "res://assets/plants/"
const FOLIAGE := preload("foliage.gdshader")
const BARK := preload("bark.gdshader")
const IMPOSTOR := preload("impostor.gdshader")
const GRASS := preload("grass.gdshader")
## The richest level casts no shadow; the next one does so up to this share of its reach, and the one for far away beyond.
const SHADE := 0.35
## Trees that may lie on the ground, each under its name after `fallen_`.
const FALLEN: Array[String] = ["cedar", "oak"]
## Beyond this zoom plants stay as they are: whole woods of the richest level would have to be drawn.
const CLOSEST := 4.0

static var _table: Dictionary
static var _levels: Dictionary[String, Array]
static var _closest := 1.0


static func knows(species: String) -> bool:
	return species in _all()


static func levels(species: String, reach := 60.0) -> Array[Dictionary]:
	if not _levels.has(species):
		_levels[species] = _build(species)
	var out: Array[Dictionary] = []
	for level: Dictionary in _levels[species]:
		var span := _span(level, reach)
		out.append({name = level.name, mesh = level.mesh, begin = span.x, end = span.y, casts = level.casts})
	return out


## Cameras that zoom in show distant plants as large as near ones, so richer levels have to reach further out. To be called every
## frame, or whenever a zoom changes, with all cameras in use and the nodes that draw plants. Without it plants look soft through
## a long lens, that is all. The shaders reckon alike (`remoteness`), but for each camera by itself.
static func focus(cameras: Array[Camera3D], nodes: Array[Node]) -> void:
	var zoom := Lens.zoom(cameras, CLOSEST)
	if is_equal_approx(zoom, _closest):
		return
	_closest = zoom
	var known := {}
	for species in _levels:
		for level: Dictionary in _levels[species]:
			known[level.mesh] = level
			for i in level.mesh.get_surface_count():
				level.mesh.surface_get_material(i).set_shader_parameter("closest", zoom)
	for node in nodes:
		if node is MultiMeshInstance3D and known.has(node.multimesh.mesh):
			node.visibility_range_end = _span(known[node.multimesh.mesh], node.get_aabb().size.length() * 0.5).y


## From where to where, in metres, a batch has to be drawn that holds plants of this level.
static func _span(level: Dictionary, reach: float) -> Vector2:
	var zoom := 1.0 if level.name == level.species else _closest
	return Vector2(
		maxf((level.first - level.melt.x) / 1.08 - reach, 0.0),
		(level.end + level.melt.y) / 0.92 * zoom + reach if level.end > 0.0 else 0.0)


static func _all() -> Dictionary:
	if _table.is_empty():
		_table = (load(FOLDER + "plants.json") as JSON).data
		for species in FALLEN:
			# The stand-in for far away only knows how to stand, and the wind no longer bends them.
			var about: Dictionary = _table[species].duplicate(true)
			about.file = species
			about.levels.erase("far")
			about.levels.mid.end = 0
			for part: String in ["leaf", "bark"]:
				about[part].supple = 0.1
				about.levels.mid[part].yields = false
			_table["fallen_" + species] = about
	return _table


static func _build(species: String) -> Array[Dictionary]:
	var about: Dictionary = _all()[species]
	var out: Array[Dictionary] = []
	var scene: Node = (load(FOLDER + about.get("file", species) + ".gltf") as PackedScene).instantiate()
	var begin := 0.0
	var melt := Vector2.ONE
	var names: Array = about.levels.keys()
	for name: String in names:
		var level: Dictionary = about.levels[name]
		melt.y = level.melt
		# From where to where it casts the shadow.
		var shade := Vector2(0.0, 1e9)
		if names.size() == 3:
			var turn: float = about.levels[names[1]].end * SHADE
			shade = [Vector2.ZERO, Vector2(0.0, turn), Vector2(turn, 1e9)][names.find(name)]
		# Its own, because two species may be made from the same file.
		var mesh: Mesh = (scene.get_node(name) as MeshInstance3D).mesh.duplicate()
		for i in mesh.get_surface_count():
			var kind := mesh.surface_get_material(i).resource_name
			mesh.surface_set_material(i, _material(kind, about, begin, melt, level))
			mesh.surface_get_material(i).set_shader_parameter("shade", shade)
		out.append({
			name = name, species = species, mesh = mesh, begin = begin, end = level.end, melt = melt, first = minf(begin, shade.x) if shade.y > 0.0 else begin,
			casts = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if shade.y > 0.0 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF,
		})
		begin = level.end
		melt.x = level.melt
	scene.free()
	return out


static func _material(kind: String, about: Dictionary, begin: float, melt: Vector2, level: Dictionary) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = {"leaf": FOLIAGE, "bark": BARK, "far": IMPOSTOR, "blade": GRASS}[kind]
	var values: Dictionary = about[kind].merged(level.get(kind, {}), true)
	for key: String in values:
		m.set_shader_parameter(key, _value(values[key]))
	m.set_shader_parameter("tall", about.tall)
	if about.has("far"):
		m.set_shader_parameter("body", _value(about.far.body))
	m.set_shader_parameter("range", Vector2(begin, level.end if level.end > 0.0 else 1e9))
	m.set_shader_parameter("melt", melt)
	m.set_shader_parameter("closest", _closest)
	return m


## Numbers and lists as JSON holds them, file names as textures.
static func _value(value: Variant) -> Variant:
	if value is String:
		return load(FOLDER + value)
	if value is Array and value[0] is Array:
		return value.map(func(v: Array) -> Vector4: return Vector4(v[0], v[1], v[2], v[3]))
	if value is Array and value.size() == 3:
		return Vector3(value[0], value[1], value[2])
	return value
