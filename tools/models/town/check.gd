extends SceneTree
## Loads every exported file once and compares it with the sizes the physics uses. It reads the glTF itself, so the game need
## not have imported anything:
##
##     godot --headless --path game --script "$PWD/tools/models/town/check.gd" [-- folder]

## Length (x), breadth (z), height (y) in metres that the physics uses; 0 is not checked. The last number is how far off is
## allowed: more where eaves, roots, wires or bent bars reach past the solid thing.
const SIZES := {
	"pole": [0.0, 0.0, 9.6, 0.01],
	"kei_car": [3.4, 1.48, 1.62, 0.05], "van": [4.2, 1.7, 1.95, 0.05], "sedan": [4.5, 1.75, 1.45, 0.05], "kei_truck": [3.4, 1.48, 1.8, 0.05],
	"relief": [0.36, 0.26, 0.24, 0.02], "medicine": [0.24, 0.18, 0.16, 0.02], "handset": [0.10, 0.07, 0.20, 0.02],
	"tent": [5.4, 3.6, 0.0, 0.36], "crate": [1.0, 1.0, 1.0, 0.005],
	"ambulance": [5.6, 1.9, 2.5, 0.14], "fire_engine": [5.7, 1.9, 2.6, 0.10],
	"vending": [1.0, 0.74, 1.84, 0.03], "fishing_boat": [7.5, 2.0, 0.0, 0.10], "fish_crates": [1.2, 0.9, 0.8, 0.04],
	"barrier": [2.0, 0.6, 0.84, 0.03], "block_wall_debris": [2.0, 1.1, 0.24, 0.40], "boulder": [1.5, 1.3, 0.85, 0.03],
	"tree_trunk": [6.4, 0.0, 0.0, 0.50], "fallen_pole": [9.6, 0.0, 0.0, 1.15], "step_field": [1.2, 1.2, 0.4, 0.005],
	"buoy": [0.56, 0.56, 0.9, 0.005], "placard": [0.0, 0.62, 1.36, 0.01], "windsock": [0.3, 0.3, 5.03, 0.01], "dummy": [1.72, 1.34, 0.30, 0.03],
	"no_entry_tape": [3.0, 0.0, 0.0, 0.21], "guard_rail": [4.0, 0.0, 0.0, 0.01],
}
const CARS := ["kei_car", "van", "sedan", "kei_truck"]  # with paint to be tinted and a double for the distance
const DRIVEN := ["kei_car", "van", "sedan", "kei_truck", "ambulance", "fire_engine"]
const LARGE := ["kei_car", "van", "sedan", "kei_truck", "helicopter", "ambulance", "fire_engine"]  # may have pictures of 2048
const HELD := ["relief", "medicine", "handset", "helicopter"]  # origin in the middle
const HUNG := ["pole_lamp", "pole_transformer"]  # origin at the foot of the pole that carries them
const NODES := {
	"helicopter": ["rotor_main", "rotor_tail", "disc_main", "disc_tail", "hoist", "nav_red", "nav_green", "beacon"],
	"ambulance": ["beacon"], "fire_engine": ["beacon"],
	"kei_car": ["near", "far"], "van": ["near", "far"], "sedan": ["near", "far"], "kei_truck": ["near", "far"],
}
const MOST := {"kei_car": 9000, "van": 9000, "sedan": 9000, "kei_truck": 9000, "helicopter": 40000, "ambulance": 18000, "fire_engine": 18000}  # others 5000
const GLOW := {"pole_lamp": "light_lamp", "flood_light": "light_lamp", "ambulance": "light_red", "fire_engine": "light_red", "vending": "light_front"}

var _wrong := 0
var _all := 0


func _initialize() -> void:
	var given := OS.get_cmdline_user_args()
	var folder: String = given[0] if given else ProjectSettings.globalize_path("res://assets/town")
	var names: Array = Array(DirAccess.get_files_at(folder)).filter(func(f: String) -> bool: return f.ends_with(".gltf"))
	print("| file | triangles | x | y | z | materials | nodes |\n|---|---|---|---|---|---|---|")
	for file: String in names:
		_check(folder.path_join(file), file.get_basename())
	for name: String in SIZES:
		_so("%s is there" % name, name + ".gltf" in names)
	print("%d files, %d triangles; " % [names.size(), _all], "all as it should be" if _wrong == 0 else "%d WRONG" % _wrong)
	quit(mini(_wrong, 1))


func _check(path: String, name: String) -> void:
	var file := GLTFDocument.new()
	var state := GLTFState.new()
	_so("%s can be read" % name, file.append_from_file(path, state) == OK)
	var body := file.generate_scene(state) as Node3D
	var triangles := 0
	var materials := {}
	var whole := AABB()
	var parts := body.find_children("*", "MeshInstance3D", true, false)
	for part: MeshInstance3D in parts:
		var count := part.mesh.get_faces().size() / 3
		triangles += count
		var box := _place(part) * part.get_aabb()
		whole = box if whole.size == Vector3.ZERO else whole.merge(box)
		_so("%s: %s is not turned or scaled" % [name, part.name], _place(part).basis.is_equal_approx(Basis.IDENTITY))
		if name in CARS:
			_so("%s: %s has %d triangles" % [name, part.name, count], count <= (900 if part.name == "far" else 9000))
		for i in part.mesh.get_surface_count():
			materials[part.mesh.surface_get_material(i).resource_name] = part.mesh.surface_get_material(i)
	_all += triangles
	var nodes: Array = body.find_children("*", "Node3D", true, false).map(func(n: Node) -> String: return String(n.name))
	print("| %s | %d | %.2f…%.2f | %.2f…%.2f | %.2f…%.2f | %s | %s |" % [name, triangles, whole.position.x, whole.end.x, whole.position.y, whole.end.y, whole.position.z, whole.end.z, ", ".join(materials.keys()), ", ".join(nodes)])
	_so("%s: %d triangles" % [name, triangles], triangles <= MOST.get(name, 5000) + (900 if name in CARS else 0))
	for want: String in NODES.get(name, []):
		_so("%s has %s" % [name, want], want in nodes)
	_so("%s has paint" % name, ("paint" in materials) == (name in CARS))
	_so("%s glows" % name, name not in GLOW or (materials.has(GLOW[name]) and materials[GLOW[name]].emission_enabled))
	for material: BaseMaterial3D in materials.values():
		for kind in [BaseMaterial3D.TEXTURE_ALBEDO, BaseMaterial3D.TEXTURE_NORMAL, BaseMaterial3D.TEXTURE_ROUGHNESS]:
			var picture := material.get_texture(kind)
			_so("%s: %s at most %d" % [name, material.resource_name, 2048 if name in LARGE else 1024], picture == null or picture.get_width() <= (2048 if name in LARGE else 1024))
	if name in SIZES:
		_measure(name, parts, whole)
	if name not in HELD and name not in HUNG:
		_so("%s stands on the ground: %.3f" % [name, whole.position.y], whole.position.y > -0.36 and whole.position.y < 0.05)
	body.free()


## Where a part is in its model; the tree is not running yet, so nodes do not know it themselves.
func _place(part: Node3D) -> Transform3D:
	var up := part.get_parent() as Node3D
	return _place(up) * part.transform if up else part.transform


func _measure(name: String, parts: Array, whole: AABB) -> void:
	var want: Array = SIZES[name]
	var got := [whole.size.x, whole.size.z, whole.size.y if name in HELD else whole.end.y]
	if name in DRIVEN:
		got = _coachwork(parts)
	for k in 3:
		_so("%s: %s %.3f, not %.2f" % [name, ["length", "breadth", "height"][k], got[k], want[k]], want[k] == 0.0 or absf(got[k] - want[k]) <= want[3])


## Length, breadth and height of a vehicle without mirrors, which sit above its waist, and without its thin aerial.
func _coachwork(parts: Array) -> Array:
	var long := Vector2(INF, -INF)
	var half := 0.0
	var tops: Array[float] = []
	for part: MeshInstance3D in parts:
		for p in _place(part) * part.mesh.get_faces():
			long = Vector2(minf(long.x, p.x), maxf(long.y, p.x))
			tops.append(p.y)
	tops.sort()
	var roof := tops[int(tops.size() * 0.997)]
	for part: MeshInstance3D in parts:
		for p in _place(part) * part.mesh.get_faces():
			if p.y < roof * 0.45:
				half = maxf(half, absf(p.z))
	return [long.y - long.x, 2.0 * half, roof]


func _so(what: String, fine: bool) -> void:
	if not fine:
		_wrong += 1
		print("  WRONG ", what)
