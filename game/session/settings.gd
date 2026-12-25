class_name Settings extends RefCounted
## What the player chose, kept between runs.

signal changed(name: String)

const FILE := "user://settings.cfg"
const DEFAULTS := {
	language = "", # empty: that of the system
	sticks = 2, # mode 1: throttle on the right hand, mode 2: on the left
	realistic = false, # nothing to see by but the vehicles' cameras
	commander = true, # the command post sorts and sends crews by itself
	hints = true,
	graphics = "high", # low, medium, high
	scale = 1.0, # of the display
	fullscreen = true,
	volume = 0.8,
	voices = 1.0,
	music = 0.6,
	best = {}, # scenario: best total
	best_realistic = {}, # the same for those who had nothing but cameras all the way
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


## Keeps the better result, `list` being `best` or `best_realistic`; true if this one is.
func record(list: String, scenario: String, total: float) -> bool:
	var best: Dictionary = read(list).duplicate()
	if total <= best.get(scenario, 0.0):
		return false
	best[scenario] = total
	write(list, best)
	return true
