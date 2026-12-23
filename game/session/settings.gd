class_name Settings extends RefCounted
## What the player chose, kept between runs.

signal changed(name: String)

const FILE := "user://settings.cfg"
const DEFAULTS := {
	language = "", # empty: that of the system
	sticks = 2, # mode 1: throttle on the right hand, mode 2: on the left
	commander = true, # the command post sorts and sends crews by itself
	hints = true,
	graphics = "high", # low, medium, high
	scale = 1.0, # of the display
	fullscreen = true,
	volume = 0.8,
	voices = 1.0,
	music = 0.6,
	best = {}, # scenario: best total
}

var _file := ConfigFile.new()
var _lent := {}


func _init() -> void:
	_file.load(FILE)


func read(name: String) -> Variant:
	return _lent.get(name, _file.get_value("player", name, DEFAULTS[name]))


func write(name: String, value: Variant) -> void:
	if value == read(name):
		return
	if _lent:
		_lent[name] = value
	else:
		_file.set_value("player", name, value)
		_file.save(FILE)
	changed.emit(name)


## Other choices for this run only, for tools: nothing they do is kept.
func lend(choices: Dictionary) -> void:
	_lent = choices
	for name: String in choices:
		changed.emit(name)


func is_japanese() -> bool:
	var chosen: String = read("language")
	return (chosen if chosen else OS.get_locale_language()) == "ja"


## Keeps the better result; true if this one is.
func record(scenario: String, total: float) -> bool:
	var best: Dictionary = read("best").duplicate()
	if total <= best.get(scenario, 0.0):
		return false
	best[scenario] = total
	write("best", best)
	return true
