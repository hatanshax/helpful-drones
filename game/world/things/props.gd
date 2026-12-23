class_name Props extends Node3D
## Things people made and left standing about, each drawn as often as it occurs: poles, cars, gas bottles, fish crates.

const FOLDER := "res://assets/town/"
## Drawn up to so many times its own length away; what comes in a simple version changes to that long before, m.
const REACH := 95.0
const SIMPLE := 42.0
## Beyond this zoom things stay as they are.
const CLOSEST := 8.0
const HEAT := { light = 0.45, ambulance = 0.27, fire_engine = 0.27 }
## What moves on a thing is drawn by itself, at the places its model marks for it.
const MOVING := { beacon = preload("beacon.gd"), sock = preload("sock.gd") }

static var _kinds := {}

## Node, begin and end without zoom.
var _nodes: Array[Dictionary] = []
var _heap: Node3D
var _zoom := 1.0


func knows(kind: String) -> bool:
	return ResourceLoader.exists(FOLDER + kind + ".gltf")


func add(batch: Dictionary) -> void:
	_put(batch, self)


## What has come down since the start replaces what was shown of it before.
func pile(batches: Array) -> void:
	if _heap:
		_nodes = _nodes.filter(func(n: Dictionary) -> bool: return not _heap.is_ancestor_of(n.node))
		_heap.queue_free()
	_heap = Node3D.new()
	add_child(_heap)
	for batch: Dictionary in batches:
		if knows(batch.name):
			_put(batch, _heap)


func _put(batch: Dictionary, into: Node3D) -> void:
	for level: Dictionary in _levels(batch.name):
		var node := Batch.node(level.mesh, batch)
		node.gi_mode = GeometryInstance3D.GI_MODE_STATIC if level.size > 2.0 else GeometryInstance3D.GI_MODE_DISABLED
		if level.begin > 0.0:
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		into.add_child(node)
		_nodes.append({ node = node, begin = level.begin, end = level.end })
		_range(_nodes[-1])
	for mark: Array in _kinds[batch.name][1]:
		for i in batch.count:
			var extra: Node3D = mark[0].new()
			extra.position = _pose(batch.data, i) * (mark[1] as Vector3)
			into.add_child(extra)


## Long lenses need everything further out.
func focus(cameras: Array[Camera3D]) -> void:
	var zoom := Lens.zoom(cameras, CLOSEST)
	if not is_equal_approx(zoom, _zoom):
		_zoom = zoom
		for n in _nodes:
			_range(n)


func _range(n: Dictionary) -> void:
	n.node.visibility_range_begin = n.begin * _zoom
	n.node.visibility_range_end = n.end * _zoom


## The meshes of a kind with their materials, and from where to where each is drawn. Looks up the marked places, too.
static func _levels(kind: String) -> Array:
	if not kind in _kinds:
		var scene: Node = (load(FOLDER + kind + ".gltf") as PackedScene).instantiate()
		var near := scene.find_child("near", true, false) as MeshInstance3D
		var far := scene.find_child("far", true, false) as MeshInstance3D
		var whole: MeshInstance3D = near if near else scene.find_children("*", "MeshInstance3D", true, false)[0]
		var size := whole.mesh.get_aabb().size.length()
		var end := size * REACH
		var out := [{ mesh = _dressed(whole.mesh), begin = 0.0, end = SIMPLE if far else end, size = size }]
		if far:
			out.append({ mesh = _dressed(far.mesh), begin = SIMPLE, end = end, size = size })
		var marks := []
		for name: String in MOVING:
			for n: Node3D in scene.find_children(name + "*", "Node3D", true, false):
				marks.append([MOVING[name], n.position])
		_kinds[kind] = [out, marks]
		scene.free()
	return _kinds[kind][0]


static func _dressed(mesh: Mesh) -> Mesh:
	var out := Solid.mesh(mesh, HEAT)
	for i in out.get_surface_count():
		var m := out.surface_get_material(i) as ShaderMaterial
		if m.resource_name == "paint":
			m.set_shader_parameter("painted", 1.0)
	return out


static func _pose(data: PackedFloat32Array, i: int) -> Transform3D:
	var k := i * 20
	return Transform3D(Vector3(data[k], data[k + 4], data[k + 8]), Vector3(data[k + 1], data[k + 5], data[k + 9]), Vector3(data[k + 2], data[k + 6], data[k + 10]), Vector3(data[k + 3], data[k + 7], data[k + 11]))
