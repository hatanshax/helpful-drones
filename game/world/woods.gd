class_name Woods extends Node3D
## Every tree and shrub of the site, in the levels of detail that Plants has for its species.

var _nodes: Array[Node] = []
var _species: Dictionary = (load(Plants.FOLDER + "plants.json") as JSON).data


func knows(species: String) -> bool:
	return species in _species


func add(batch: Dictionary) -> void:
	for level: Dictionary in Plants.levels(batch.name, batch.bounds.size.length() * 0.5):
		var node := Batch.node(level.mesh, batch)
		node.visibility_range_begin = level.begin
		node.visibility_range_end = level.end
		node.cast_shadow = level.casts
		node.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
		add_child(node)
		_nodes.append(node)


## Long lenses need the richer levels further out.
func focus(cameras: Array[Camera3D]) -> void:
	Plants.focus(cameras, _nodes)
