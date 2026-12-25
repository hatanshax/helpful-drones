class_name Controls extends Screen
## Every key and button, drawn as they look on the device.

const GROUPS := [
	[["key_move", ["forward", "left", "back", "right"]], ["key_turn", ["turn_left", "turn_right"]], ["key_rise", ["rise", "sink"]], ["key_halt", ["halt"]], ["key_home", ["home"]], ["key_next_unit", ["next_unit"]]],
	[["key_step", ["step"]], ["key_view", ["view"]], ["key_camera", ["camera"]], ["key_map", ["map"]], ["key_ahead", ["ahead"]], ["key_thermal", ["thermal"]], ["key_lamp", ["lamp"]], ["key_mast", ["mast"]]],
	[["key_speaker", ["speaker"]], ["key_drop", ["drop"]], ["key_hose", ["hose"]], ["key_quiet", ["quiet"]], ["key_withdraw", ["withdraw"]], ["key_faster", ["faster"]], ["key_slower", ["slower"]], ["key_menu", ["menu"]]],
]
const MOUSE := [["key_point", "mouse_left"], ["key_look", "mouse_right"], ["key_zoom", "mouse_wheel"]]
const STICKS := { 1: [["key_move", "L ↕  R ↔"], ["key_rise", "R ↕"], ["key_turn", "L ↔"]], 2: [["key_move", "R ✥"], ["key_rise", "L ↕"], ["key_turn", "L ↔"]] }
const EYES := [["key_look", "LB + R ✥"], ["key_zoom", "LT  RT"], ["key_point", "R3"]]

var _settings: Settings


func _init(settings: Settings) -> void:
	super()
	_settings = settings
	shade = Vector2(0.92, 0.72)
	body.position = Vector2(96, 110)


func fill() -> void:
	body.add_child(Look.label(Words.say("controls"), 34, Ui.TEXT, Ui.bold))
	body.add_child(Look.space(20))
	var sheet := Sheet.new()
	sheet.sticks = _settings.read("sticks")
	body.add_child(sheet)
	body.add_child(Look.space(20))
	var done := Look.button(Words.say("close"), "back")
	done.size_flags_horizontal = SIZE_SHRINK_BEGIN
	done.pressed.connect(close)
	body.add_child(done)


class Sheet extends Control:
	const LINE := 50.0
	const COLUMN := 560.0
	var sticks := 2

	func _init() -> void:
		custom_minimum_size = Vector2(COLUMN * 3, LINE * 13.5)

	func _draw() -> void:
		var x := 0.0
		for group: Array in GROUPS:
			var y := LINE * 0.5
			for line: Array in group:
				_line(Vector2(x, y), line)
				y += LINE
			x += COLUMN
		x = 0.0
		for m: Array in MOUSE:
			Glyph.draw(self, m[1], Vector2(x + 22, LINE * 9.2), 38)
			Ui.write(self, Vector2(x + 190, LINE * 9.2 + 7), Words.say(m[0]), 20)
			x += COLUMN
		x = 0.0
		Glyph.draw(self, "pad", Vector2(22, LINE * 10.6), 38)
		var at := 190.0
		for s: Array in STICKS[sticks] + EYES:
			at += Ui.write(self, Vector2(at, LINE * 10.6 + 7), s[1], 20, Ui.TEXT, 0.0, Ui.bold) + 14.0
			at += Ui.write(self, Vector2(at, LINE * 10.6 + 7), Words.say(s[0]), 20, Ui.DIM) + 44.0

	func _line(at: Vector2, line: Array) -> void:
		var x := at.x
		for action: String in line[1]:
			x += Ui.key(self, Vector2(x, at.y), Bindings.label(action, false), 17) + 6.0
		if line[1].size() == 1 and line[1][0] in Bindings.PADS:
			Ui.key(self, Vector2(at.x + 96, at.y), Bindings.PADS[line[1][0]], 17, Ui.OWN)
		Ui.write(self, Vector2(at.x + 190, at.y + 7), Words.say(line[0]), 20)
