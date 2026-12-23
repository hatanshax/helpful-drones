class_name Sock extends MeshInstance3D
## A wind sock on its swivel. The shader turns and fills it with the wind.

const SHADER := preload("sock.gdshader")
const ALONG := 30
const SIDES := 18

static var _cloth: ArrayMesh


func _init() -> void:
	if not _cloth:
		_cloth = _tube()
	mesh = _cloth
	gi_mode = GI_MODE_DISABLED
	custom_aabb = AABB(Vector3(-2.6, -2.6, -2.6), Vector3(5.2, 3.2, 5.2))


static func _tube() -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in ALONG + 1:
		for k in SIDES + 1:
			tool.set_uv(Vector2(float(i) / ALONG, float(k) / SIDES))
			tool.set_normal(Vector3.UP)
			tool.add_vertex(Vector3.ZERO)
	for i in ALONG:
		for k in SIDES:
			var a := i * (SIDES + 1) + k
			for j: int in [a, a + 1, a + SIDES + 2, a, a + SIDES + 2, a + SIDES + 1]:
				tool.add_index(j)
	var material := ShaderMaterial.new()
	material.shader = SHADER
	tool.set_material(material)
	return tool.commit()
