class_name Beacon extends Node3D
## The red light on a rescue vehicle: two quick flashes, a pause.

const COLOUR := Color(1.0, 0.07, 0.03)

var _glow := Glint.new(COLOUR, 0.16)
var _light := OmniLight3D.new()
var _time := randf()


func _ready() -> void:
	_light.light_color = COLOUR
	_light.light_energy = 2.5
	_light.omni_range = 13.0
	_light.omni_attenuation = 1.4
	_light.distance_fade_enabled = true
	_light.distance_fade_begin = 90.0
	_light.distance_fade_length = 30.0
	add_child(_glow)
	add_child(_light)


func _process(delta: float) -> void:
	_time = fmod(_time + delta, 1.1)
	var on := _time < 0.09 or (_time > 0.18 and _time < 0.27)
	_glow.visible = on
	_light.visible = on
