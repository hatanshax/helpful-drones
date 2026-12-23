class_name Fumes extends MeshInstance3D
## The smoke inside a burning building.

const SHADER := preload("fumes.gdshader")

var _count := Vector3i.ZERO
var _picture: ImageTexture3D
var _day: ImageTexture3D
var _material := ShaderMaterial.new()


func _init(grid: Dictionary, day: Color, billows: Texture3D) -> void:
	_count = Vector3i(grid.nx, grid.ny, grid.nz)
	var size := Vector3(_count) * float(grid.cell)
	RenderingServer.global_shader_parameter_set("smoke_from", grid.origin)
	RenderingServer.global_shader_parameter_set("smoke_size", size)
	_day = _solid(grid.daylight, Image.FORMAT_R8)
	RenderingServer.global_shader_parameter_set("smoke_daylight", _day)
	_material.shader = SHADER
	_material.render_priority = -1
	_material.set_shader_parameter("billows", billows)
	_material.set_shader_parameter("sky", day)
	var box := BoxMesh.new()
	box.size = Vector3(size.x, size.z, size.y)
	box.material = _material
	mesh = box
	position = grid.origin + Vector3(size.x, size.z, -size.y) * 0.5
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	gi_mode = GI_MODE_DISABLED


## Whoever draws nothing that burns has to say so: the other surfaces ask as well.
static func none() -> void:
	RenderingServer.global_shader_parameter_set("smoke_size", Vector3.ZERO)


func _layers(data: PackedByteArray, format: Image.Format) -> Array[Image]:
	var out: Array[Image] = []
	var layer := data.size() / _count.z
	for z in _count.z:
		out.append(Image.create_from_data(_count.x, _count.y, false, format, data.slice(z * layer, (z + 1) * layer)))
	return out


func _solid(data: PackedByteArray, format: Image.Format) -> ImageTexture3D:
	var out := ImageTexture3D.new()
	out.create(format, _count.x, _count.y, _count.z, false, _layers(data, format))
	return out


## How much farther apart than looks best the smoke is sampled.
func coarsen(by: float) -> void:
	_material.set_shader_parameter("coarse", by)


func update(data: PackedByteArray) -> void:
	if _picture:
		_picture.update(_layers(data, Image.FORMAT_RG8))
	else:
		_picture = _solid(data, Image.FORMAT_RG8)
		RenderingServer.global_shader_parameter_set("smoke_field", _picture)


## `fires` and `lamps` are places with a strength, `beams` where the lamps point.
func draw(clock: float, fires: Array[Vector4], lamps: Array[Vector4], beams: Array[Vector3]) -> void:
	_material.set_shader_parameter("clock", clock)
	_material.set_shader_parameter("fires", fires)
	_material.set_shader_parameter("lamps", lamps)
	_material.set_shader_parameter("beams", beams)
