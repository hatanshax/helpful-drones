class_name Plume extends MeshInstance3D
## Smoke over a burning building, carried off by the wind.

const SHADER := preload("plume.gdshader")
## How long the smoke takes to follow a change of the wind or of the fire, s.
const SLOW := 9.0

var _material := ShaderMaterial.new()
var _wind := Vector2.ZERO
var _soot := 0.0
var _heat := 0.0


func _init(sky: Sky3D, billows: Texture3D) -> void:
	_material.shader = SHADER
	_material.render_priority = -2
	_material.set_shader_parameter("billows", billows)
	_material.set_shader_parameter("sky", sky.day)
	_material.set_shader_parameter("haze", sky.haze)
	_material.set_shader_parameter("clarity", sky.clarity)
	var box := BoxMesh.new()
	box.size = Vector3(190.0, 60.0, 190.0)
	box.material = _material
	mesh = box
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	gi_mode = GI_MODE_DISABLED
	hide()


## How much farther apart than looks best the smoke is sampled.
func coarsen(by: float) -> void:
	_material.set_shader_parameter("coarse", by)


## `vent` tells where how much smoke gets out, or is null.
func draw(vent: Variant, wind: Vector3, clock: float, delta: float) -> void:
	var blow := Vector2(wind.x, wind.z)
	var follow := 1.0 - exp(-delta / SLOW) if _wind != Vector2.ZERO else 1.0
	_wind = _wind.lerp(blow, follow)
	_soot = lerpf(_soot, vent.soot if vent else 0.0, follow)
	_heat = lerpf(_heat, vent.heat if vent else 0.0, follow)
	visible = _soot > 0.05
	if not visible or not vent or vent.soot <= 0.0:
		return
	var speed := maxf(_wind.length(), 0.8)
	# Buoyancy flux of that much heat, m4/s3.
	var lift := 0.0092 * maxf(_heat, 1.0)
	position = vent.at
	_material.set_shader_parameter("source", vent.at)
	_material.set_shader_parameter("spread", vent.spread)
	_material.set_shader_parameter("down", _wind.normalized() if _wind.length() > 0.05 else Vector2.RIGHT)
	_material.set_shader_parameter("speed", speed)
	_material.set_shader_parameter("rise", 1.6 * pow(lift / speed, 1.0 / 3.0))
	_material.set_shader_parameter("soot", _soot)
	_material.set_shader_parameter("clock", clock)
