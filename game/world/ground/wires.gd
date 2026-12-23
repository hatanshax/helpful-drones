class_name Wires extends MeshInstance3D
## Power and telephone lines between the poles.


func build(strip: Dictionary) -> void:
	if strip.at.is_empty():
		return
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = strip.at
	arrays[Mesh.ARRAY_NORMAL] = strip.normal
	arrays[Mesh.ARRAY_TEX_UV] = strip.uv
	var lines := ArrayMesh.new()
	lines.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh = lines
	var m := ShaderMaterial.new()
	m.shader = preload("wires.gdshader")
	material_override = m
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	gi_mode = GI_MODE_DISABLED
