class_name Options extends Screen
## The settings, one to a line, each showing all it can be.

const CHOICES := [
	["set_language", "language", [["日本語", "ja"], ["English", "en"]]],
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
		var row := Look.row(6)
		var group := ButtonGroup.new()
		for option: Array in c[2]:
			var b := Look.button(Words.say(option[0]))
			b.toggle_mode = true
			b.button_group = group
			b.add_theme_font_size_override("font_size", 19)
			b.add_theme_stylebox_override("pressed", Look.box(Color(Ui.ACCENT, 0.9)))
			b.add_theme_stylebox_override("hover_pressed", Look.box(Ui.ACCENT))
			b.add_theme_color_override("font_pressed_color", Ui.INK)
			b.add_theme_color_override("font_hover_pressed_color", Ui.INK)
			b.set_pressed_no_signal(_value(c[1]) == option[1])
			b.pressed.connect(_choose.bind(c[1], option[1]))
			row.add_child(b)
		grid.add_child(row)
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
