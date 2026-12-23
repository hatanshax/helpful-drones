class_name Glint extends MeshInstance3D
## A small light seen from afar: always at least a couple of pixels wide.

static var _shader: Shader


func _init(colour: Color, size := 0.05) -> void:
	if not _shader:
		_shader = preload("glint.gdshader")
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE
	mesh = quad
	var m := ShaderMaterial.new()
	m.shader = _shader
	m.set_shader_parameter("colour", colour)
	m.set_shader_parameter("size", size)
	material_override = m
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	custom_aabb = AABB(Vector3.ONE * -2.0, Vector3.ONE * 4.0)
