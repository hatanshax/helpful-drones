class_name Sky3D extends Node3D
## Sky, sun, haze and the way the picture is exposed, all from the scenario's weather.

const SHADER := preload("sky.gdshader")
const FOLDER := "res://assets/skies/"
## Of the air at noon with this sky, and the colour the hour gives it.
const LOOKS := {
	fair = { sky = 0.85, sun = 1.25, tint = Color(1, 1, 1), soft = 1.0 },
	morning = { sky = 0.8, sun = 1.1, tint = Color(1.0, 0.99, 0.97), soft = 1.0 },
	overcast = { sky = 0.62, sun = 0.0, side = Color(0.32, 0.31, 0.29), tint = Color(0.97, 0.99, 1.03), soft = 4.0 },
	misty = { sky = 0.74, sun = 0.0, side = Color(0.80, 0.66, 0.50), tint = Color(1.03, 1.0, 0.95), soft = 4.0 },
	dusk = { sky = 0.36, sun = 0.0, side = Color(0.75, 0.42, 0.24), tint = Color(1, 1, 1), soft = 3.0 },
}

## A picture this bright on average is exposed as it is; others by up to so much less or more.
const MIDDLE := 0.3
const LEAST := 0.8
const MOST := 2.8
## Average brightness per unit of what the engine calls sensitivity.
const SENSE := 0.00125

var environment := Environment.new()
var sun := DirectionalLight3D.new()
## Light on level ground, for things that cannot ask the sky.
var day := Color.WHITE
var haze := Color.WHITE
var clarity := 0.0 ## Extinction per metre.

var _holder := WorldEnvironment.new()
var _material := ShaderMaterial.new()


func _ready() -> void:
	_holder.environment = environment
	add_child(_holder)
	add_child(sun)


func build(weather: Dictionary) -> void:
	var kind: String = weather.sky if weather.sky in LOOKS else "fair"
	var look: Dictionary = LOOKS[kind]
	var facts: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(FOLDER + "skies.json"))[kind]
	# The sun keeps the photograph's height and turns to where it stands at this hour.
	var bearing := deg_to_rad(180.0 + (weather.hour - 11.7) * 15.0)
	var m := _material
	m.shader = SHADER
	m.set_shader_parameter("picture", load(FOLDER + kind + ".webp"))
	m.set_shader_parameter("light", load(FOLDER + kind + ".hdr"))
	m.set_shader_parameter("turn", facts.sun[0] - 0.5 - bearing / TAU)
	m.set_shader_parameter("gain", facts.gain)
	m.set_shader_parameter("power", facts.power)
	var tint: Color = look.tint * look.sky
	m.set_shader_parameter("tint", Vector3(tint.r, tint.g, tint.b))
	var diffuse := Color(facts.diffuse[0], facts.diffuse[1], facts.diffuse[2]) * tint
	m.set_shader_parameter("below", (diffuse * 0.16 / PI).linear_to_srgb())
	var sky := Sky.new()
	sky.sky_material = m
	sky.radiance_size = Sky.RADIANCE_SIZE_256
	sky.process_mode = Sky.PROCESS_MODE_QUALITY

	day = diffuse / PI
	var ring := Color(facts.horizon[0], facts.horizon[1], facts.horizon[2]) * tint
	haze = ring
	clarity = 3.912 / maxf(weather.visibility, 50.0)

	var e := environment
	e.background_mode = Environment.BG_SKY
	e.sky = sky
	e.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	e.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
	e.tonemap_mode = Environment.TONE_MAPPER_AGX
	e.tonemap_exposure = 1.05
	e.tonemap_agx_contrast = 1.3 if look.sun > 0.0 else 1.45
	e.tonemap_agx_white = 10.0
	e.ssao_enabled = true
	e.ssao_radius = 1.6
	e.ssao_intensity = 2.2
	e.ssao_power = 1.4
	e.ssao_light_affect = 0.25
	e.ssil_enabled = true
	e.ssil_radius = 3.5
	e.ssil_intensity = 0.8
	e.glow_enabled = true
	e.glow_intensity = 0.35
	e.glow_strength = 0.9
	e.glow_bloom = 0.0
	e.glow_blend_mode = Environment.GLOW_BLEND_MODE_SCREEN
	e.glow_hdr_threshold = 1.6
	e.fog_enabled = true
	e.fog_mode = Environment.FOG_MODE_EXPONENTIAL
	e.fog_density = clarity
	e.fog_light_color = ring.linear_to_srgb()
	e.fog_light_energy = 1.0
	e.fog_sun_scatter = 0.15 if look.sun > 0.0 else 0.0
	e.fog_sky_affect = 0.0
	e.fog_aerial_perspective = 0.75
	# Rooms and hollows under rubble are as dark as they should be.
	e.sdfgi_enabled = true
	e.sdfgi_cascades = 4
	e.sdfgi_min_cell_size = 0.2
	e.sdfgi_use_occlusion = true
	e.sdfgi_read_sky_light = true
	e.sdfgi_bounce_feedback = 0.4
	e.sdfgi_y_scale = Environment.SDFGI_Y_SCALE_75_PERCENT

	# Cameras open up in the shade and close in the sun.
	var eye := CameraAttributesPractical.new()
	eye.auto_exposure_enabled = true
	eye.auto_exposure_scale = MIDDLE
	# At dusk they open further.
	eye.auto_exposure_min_sensitivity = MIDDLE / MOST / SENSE * minf(look.sky / 0.62, 1.0) ** 1.6
	eye.auto_exposure_max_sensitivity = MIDDLE / LEAST / SENSE
	eye.auto_exposure_speed = 1.5
	_holder.camera_attributes = eye

	var up: float = facts.sun[1]
	var way := Vector3(sin(bearing) * cos(up), sin(up), -cos(bearing) * cos(up))
	sun.look_at_from_position(way, Vector3.ZERO)
	var beam: Color = Color(facts.beam[0], facts.beam[1], facts.beam[2]) * (look.sun / PI)
	if look.sun == 0.0:
		# Even a closed sky is brighter on one side.
		beam = day * look.side
	var strength := maxf(beam.r, maxf(beam.g, beam.b))
	sun.light_color = (beam / strength).linear_to_srgb()
	sun.light_energy = strength
	sun.shadow_enabled = true
	# Shadows that soften with their distance (`light_angular_distance`) look no better here and cost ten times as much.
	sun.shadow_blur = look.soft
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun.directional_shadow_max_distance = 220.0
	sun.directional_shadow_blend_splits = true
	sun.directional_shadow_fade_start = 0.85


## Water mirrors the sky by itself, so that it can also mirror the town.
func light_water(water: ShaderMaterial) -> void:
	water.set_shader_parameter("sky", _material.get_shader_parameter("light"))
	water.set_shader_parameter("sky_turn", _material.get_shader_parameter("turn"))
	water.set_shader_parameter("sky_tint", _material.get_shader_parameter("tint"))
	water.set_shader_parameter("daylight", day.linear_to_srgb())
	water.set_shader_parameter("sun_way", sun.basis.z)
	water.set_shader_parameter("sun_light", (sun.light_color.srgb_to_linear() * sun.light_energy * (1.0 if sun.shadow_blur < 2.0 else 0.0)).linear_to_srgb())
