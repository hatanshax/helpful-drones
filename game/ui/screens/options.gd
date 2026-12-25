class_name Options extends Screen
## The settings, one to a line, each showing all it can be.

const CHOICES := [
	["set_language", "language", [["日本語", "ja"], ["English", "en"]]],
	["set_realistic", "realistic", [["on", true], ["off", false]]],
	["set_commander", "commander", [["set_commander_on", true], ["set_commander_off", false]]],
	["set_hints", "hints", [["on", true], ["off", false]]],
	["set_sticks", "sticks", [["set_sticks_1", 1], ["set_sticks_2", 2]]],
	["set_graphics", "graphics", [["set_graphics_low", "low"], ["set_graphics_medium", "medium"], ["set_graphics_high", "high"]]],
	["set_fullscreen", "fullscreen", [["on", true], ["off", false]]],
	["set_scale", "scale", [["85%", 0.85], ["100%", 1.0], ["120%", 1.2]]],
]
const LEVELS := [["set_volume", "volume"], ["set_voices", "voices"], ["set_music", "music"]]

var _settings: Settings


func _init(settings: Settings) -> void:
	super()
	_settings = settings
	shade = Vector2(0.92, 0.72)
	body.position = Vector2(96, 110)


func fill() -> void:
	body.add_child(Look.label(Words.say("settings"), 34, Ui.TEXT, Ui.bold))
	body.add_child(Look.space(22))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 40)
	grid.add_theme_constant_override("v_separation", 12)
	body.add_child(grid)
	for c: Array in CHOICES:
		grid.add_child(Look.label(Words.say(c[0]), 20, Ui.DIM))
		var values: Array = c[2].map(func(o: Array) -> Variant: return o[1])
		var names: Array = c[2].map(func(o: Array) -> String: return Words.say(o[0]))
		grid.add_child(Look.choice(names, values.find(_value(c[1])), func(i: int) -> void: _choose(c[1], values[i])))
	for l: Array in LEVELS:
		grid.add_child(Look.label(Words.say(l[0]), 20, Ui.DIM))
		var s := HSlider.new()
		s.max_value = 1.0
		s.step = 0.05
		s.custom_minimum_size = Vector2(340, 34)
		s.size_flags_horizontal = SIZE_SHRINK_BEGIN
		s.set_value_no_signal(_value(l[1]))
		s.value_changed.connect(func(v: float) -> void: _settings.write(l[1], v))
		grid.add_child(s)
	body.add_child(Look.space(26))
	var done := Look.button(Words.say("close"), "back")
	done.size_flags_horizontal = SIZE_SHRINK_BEGIN
	done.pressed.connect(close)
	body.add_child(done)


func _value(name: String) -> Variant:
	return ("ja" if _settings.is_japanese() else "en") if name == "language" else _settings.read(name)


func _choose(name: String, chosen: Variant) -> void:
	_settings.write(name, chosen)
	if name == "language":
		open()
