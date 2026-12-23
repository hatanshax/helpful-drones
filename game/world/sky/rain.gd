class_name Rain extends MultiMeshInstance3D
## The rain that can be seen: streaks near the cameras.

const SHADER := preload("rain.gdshader")
## Drops in a cloudburst of so many mm an hour.
const MOST := 14000
const BURST := 25.0

var _material := ShaderMaterial.new()
var _clock := 0.0
var _drift := Vector2.ZERO


func build(rain: float, sky: Sky3D) -> void:
	visible = rain > 0.0
	if not visible:
		return
	var quad := QuadMesh.new()
	quad.material = _material
	_material.shader = SHADER
	_material.set_shader_parameter("light", sky.day.linear_to_srgb())
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = quad
	multimesh.instance_count = int(MOST * sqrt(clampf(rain / BURST, 0.0, 1.0)))
	custom_aabb = AABB(Vector3.ONE * -3000.0, Vector3.ONE * 6000.0)
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	gi_mode = GI_MODE_DISABLED


func draw(wind: Vector3, span: float) -> void:
	if not visible:
		return
	_clock += span
	_drift += Vector2(wind.x, wind.z) * span
	_material.set_shader_parameter("clock", _clock)
	_material.set_shader_parameter("drift", _drift)
