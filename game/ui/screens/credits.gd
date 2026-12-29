class_name Credits extends Screen
## Whose work is in here, and on what terms.

## What it is, whose, the licence, and where that can be read: with the engine, in the engine itself.
const WORKS := [
	["made_self", "Helpful Drones", "MIT", ["res://assets/licences/helpful-drones.txt"]],
	["made_engine", "Godot Engine", "MIT", []],
	["made_people", "Microsoft Rocketbox", "MIT", ["res://assets/people/LICENSE.txt"]],
	["made_places", "Poly Haven", "CC0", ["res://assets/licences/places.txt"]],
	["made_voices", "Irodori-TTS, Qwen3-TTS", "MIT, Apache", ["res://assets/voices/CREDITS.txt"]],
	["made_type", "B612, BIZ UDPGothic", "OFL", ["res://ui/fonts/OFL-B612.txt", "res://ui/fonts/OFL-BIZUDPGothic.txt"]],
	["made_libraries", "godot-rust, glam, rayon, serde", "MPL, MIT", ["res://assets/licences/libraries.txt"]],
]
const WIDE := 640.0

var _text: RichTextLabel
var _sites: Callable


## `sites` tells the name and credit of every place made from other people's work.
func _init(sites: Callable) -> void:
	super()
	_sites = sites
	shade = Vector2(0.94, 0.84)
	body.position = Vector2(96, 110)


func fill() -> void:
	body.add_child(Look.label(Words.say("credits"), 34, Ui.TEXT, Ui.bold))
	body.add_child(Look.space(20))
	var columns := Look.row(60)
	body.add_child(columns)
	var side := Look.column(20)
	columns.add_child(side)
	var works := WORKS.map(func(w: Array) -> Array: return [Words.say(w[0]), w[1], w[2], _collect.bind(w[3])])
	works += _sites.call().map(func(s: Dictionary) -> Array: return [Words.say("made_site"), Words.pick(s.name), "", func() -> String: return s.credit])
	var list := Look.column(4)
	side.add_child(Look.scrolled(list, 700.0))
	_text = RichTextLabel.new()
	_text.custom_minimum_size = Vector2(1000, 700)
	_text.focus_mode = FOCUS_ALL
	_text.add_theme_font_size_override("normal_font_size", 15)
	_text.add_theme_color_override("default_color", Ui.DIM)
	columns.add_child(_text)
	var group := ButtonGroup.new()
	for work: Array in works:
		var line := WorkButton.new(work)
		line.button_group = group
		line.focus_entered.connect(line.set_pressed.bind(true))
		line.toggled.connect(func(on: bool) -> void:
			if on:
				_text.text = work[3].call()
				_text.scroll_to_line(0))
		list.add_child(line)
	var done := Look.button(Words.say("close"), "back")
	done.size_flags_horizontal = SIZE_SHRINK_BEGIN
	done.pressed.connect(close)
	side.add_child(done)


static func _collect(files: Array) -> String:
	return "\n\n\n".join(files.map(FileAccess.get_file_as_string)) if files else _engine()


## The engine knows its own licence and those of everything built into it.
static func _engine() -> String:
	var out := PackedStringArray([Engine.get_license_text(), ""])
	for part: Dictionary in Engine.get_copyright_info():
		for piece: Dictionary in part.parts:
			out.append("%s: %s\n%s\n" % [part.name, piece.license, "\n".join(Array(piece.copyright).map(func(c: String) -> String: return "© " + c))])
	var terms := Engine.get_license_info()
	for name: String in terms:
		out.append("%s\n\n%s\n" % [name, terms[name]])
	return "\n".join(out)


class WorkButton extends Button:
	var _work: Array

	func _init(work: Array) -> void:
		_work = work
		toggle_mode = true
		custom_minimum_size = Vector2(WIDE, 66)
		mouse_default_cursor_shape = CURSOR_POINTING_HAND

	func _draw() -> void:
		if button_pressed:
			draw_rect(Rect2(0, 12, 4, size.y - 24), Ui.ACCENT)
		Ui.write(self, Vector2(22, 27), _work[0], 15, Ui.DIM)
		Ui.write(self, Vector2(22, 52), _work[1], 21, Ui.TEXT, 0.0, Ui.bold)
		Ui.write(self, Vector2(size.x - 18, 52), _work[2], 17, Ui.DIM, 1.0)
