class_name Batch
## Turns a batch from the simulation into a multimesh.


static func node(mesh: Mesh, batch: Dictionary) -> MultiMeshInstance3D:
	var multi := MultiMesh.new()
	multi.transform_format = MultiMesh.TRANSFORM_3D
	multi.use_colors = true
	multi.use_custom_data = true
	multi.mesh = mesh
	multi.instance_count = batch.count
	multi.buffer = batch.data
	multi.custom_aabb = batch.bounds
	var node := MultiMeshInstance3D.new()
	node.multimesh = multi
	node.custom_aabb = batch.bounds
	node.gi_mode = GeometryInstance3D.GI_MODE_STATIC
	return node
