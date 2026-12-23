class_name Solid
## Turns imported materials into ones that know rain, dust and the thermal camera.

const SHADER := preload("solid.gdshader")
const CLEAR := preload("clear.gdshader")

## Each with the material it was made from: were that let go, another could take its place in memory and be taken for it.
static var _known := {}


## Converts everything below `root`. `heat` gives the warmth of materials whose names begin with its keys.
static func adopt(root: Node, heat := {}, base := 0.22) -> Node:
	for node: Node in root.find_children("*", "MeshInstance3D", true, false) + ([root] if root is MeshInstance3D else []):
		var part := node as MeshInstance3D
		for i in part.mesh.get_surface_count():
			var m := part.get_active_material(i)
			if m is BaseMaterial3D:
				part.set_surface_override_material(i, material(m, heat, base))
	return root


## The same for a mesh that is drawn many times.
static func mesh(source: Mesh, heat := {}, base := 0.22) -> Mesh:
	var copy: Mesh = source.duplicate()
	for i in copy.get_surface_count():
		var m := copy.surface_get_material(i)
		if m is BaseMaterial3D:
			copy.surface_set_material(i, material(m, heat, base))
	return copy


static func material(m: BaseMaterial3D, heat := {}, base := 0.22) -> ShaderMaterial:
	var key := [m, heat, base].hash()
	if key in _known:
		return _known[key][1]
	var out := ShaderMaterial.new()
	var clear := m.transparency in [BaseMaterial3D.TRANSPARENCY_ALPHA, BaseMaterial3D.TRANSPARENCY_ALPHA_DEPTH_PRE_PASS]
	out.shader = CLEAR if clear else SHADER
	out.resource_name = m.resource_name
	out.set_shader_parameter("colour", m.albedo_color)
	if m.albedo_texture:
		out.set_shader_parameter("colour_map", m.albedo_texture)
	out.set_shader_parameter("rough", m.roughness)
	out.set_shader_parameter("metal", m.metallic)
	var warm := base
	for prefix: String in heat:
		if m.resource_name.begins_with(prefix):
			warm = heat[prefix]
	out.set_shader_parameter("heat", warm)
	if not clear:
		for map: Array in [["normal_map", m.normal_texture], ["rough_map", m.roughness_texture], ["metal_map", m.metallic_texture], ["occlusion_map", m.ao_texture if m.ao_enabled else null], ["glow_map", m.emission_texture]]:
			if map[1]:
				out.set_shader_parameter(map[0], map[1])
		var channel := [Vector4(1, 0, 0, 0), Vector4(0, 1, 0, 0), Vector4(0, 0, 1, 0), Vector4(0, 0, 0, 1), Vector4(1, 0, 0, 0)]
		out.set_shader_parameter("rough_channel", channel[m.roughness_texture_channel])
		out.set_shader_parameter("metal_channel", channel[m.metallic_texture_channel])
		out.set_shader_parameter("occlusion", 1.0 if m.ao_enabled else 0.0)
		out.set_shader_parameter("relief", m.normal_scale if m.normal_enabled else 0.0)
		out.set_shader_parameter("scissor", m.alpha_scissor_threshold if m.transparency == BaseMaterial3D.TRANSPARENCY_ALPHA_SCISSOR else 0.0)
		if m.emission_enabled:
			out.set_shader_parameter("glow", m.emission)
			out.set_shader_parameter("glow_energy", m.emission_energy_multiplier)
	_known[key] = [m, out]
	return out
