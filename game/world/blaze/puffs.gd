class_name Puffs extends GPUParticles3D
## Soft clouds that are born somewhere, swell and fade: spray, steam, dust.

const SHADER := preload("puff.gdshader")


## `look` may hold tint, dense, grain and heat; `size` is from birth to death in metres, `up` the speed in m/s.
func _init(count: int, seconds: float, size: Vector2, up: float, spread: float, fall: float, look := {}) -> void:
	amount = count
	lifetime = seconds
	emitting = false
	local_coords = false
	randomness = 0.5
	cast_shadow = SHADOW_CASTING_SETTING_OFF
	visibility_aabb = AABB(Vector3.ONE * -12.0, Vector3.ONE * 24.0)
	var flow := ParticleProcessMaterial.new()
	flow.direction = Vector3.UP
	flow.spread = spread
	flow.initial_velocity_min = up * 0.5
	flow.initial_velocity_max = up
	flow.gravity = Vector3(0.0, -fall, 0.0)
	flow.damping_min = 0.6
	flow.damping_max = 1.4
	flow.angle_min = -180.0
	flow.angle_max = 180.0
	flow.scale_min = 0.8
	flow.scale_max = 1.25
	var swell := Curve.new()
	swell.max_value = maxf(size.x, size.y)
	swell.add_point(Vector2(0.0, size.x))
	swell.add_point(Vector2(1.0, size.y))
	var swelling := CurveTexture.new()
	swelling.curve = swell
	flow.scale_curve = swelling
	var fade := Gradient.new()
	fade.set_color(0, Color(1, 1, 1, 0))
	fade.set_color(1, Color(1, 1, 1, 0))
	fade.add_point(0.12, Color(1, 1, 1, 1))
	fade.add_point(0.45, Color(1, 1, 1, 0.6))
	var fading := GradientTexture1D.new()
	fading.gradient = fade
	flow.color_ramp = fading
	process_material = flow
	var quad := QuadMesh.new()
	var m := ShaderMaterial.new()
	m.shader = SHADER
	for key: String in look:
		m.set_shader_parameter(key, look[key])
	quad.material = m
	draw_pass_1 = quad


## Lets it blow with the wind, m/s, against the air around it.
func drift(wind: Vector3) -> void:
	(process_material as ParticleProcessMaterial).gravity = Vector3(wind.x * 0.5, (process_material as ParticleProcessMaterial).gravity.y, wind.z * 0.5)
