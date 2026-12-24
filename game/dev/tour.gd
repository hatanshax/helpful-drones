class_name Tour extends Node
## Goes through the whole game with nobody looking: `godot --headless --path game -- --tour`. Every page in both languages, then
## every mission for its first minutes, played with no more than the keys for the next step and the next vehicle; tests are
## demonstrated. Any error on the way, and anything that does not come up, ends it with exit code 1.
## `-- --tour minase/quake` goes through that one alone, `-- --tour pages` through the pages; `tools/tour.sh` does all of it side by side.

## Seconds of each mission, and how fast they pass.
const SPAN := 90.0
const SPEED := 6.0
## Real seconds after which what has not happened yet is not going to.
const PATIENCE := 90.0
## Views, the map, the picture by heat, the lamp, the speaker, and the vehicles.
const KEYS := ["V", "V", "V", "M", "M", "T", "T", "L", "L", "C", "C", "Tab", "V", "Tab"]


class Ears extends Logger:
	## What went wrong, and how often.
	var faults := {}
	var _lock := Mutex.new()

	func _log_error(_function: String, file: String, line: int, code: String, rationale: String, _notify: bool, type: int, _traces: Array[ScriptBacktrace]) -> void:
		if type != ERROR_TYPE_WARNING:
			hear("%s  (%s:%d)" % [rationale if rationale else code, file, line])

	func hear(what: String) -> void:
		_lock.lock()
		faults[what] = faults.get(what, 0) + 1
		_lock.unlock()


var _desk: Desk
var _stage: Stage
var _hands := Hands.new()
var _ears := Ears.new()


static func wanted() -> bool:
	return "--tour" in OS.get_cmdline_user_args()


func _init(desk: Desk, stage: Stage) -> void:
	_desk = desk
	_stage = stage


func _ready() -> void:
	OS.add_logger(_ears)
	add_child(_hands)
	_desk.session.failed.connect(_ears.hear)
	_run.call_deferred()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var only := args[args.find("--tour") + 1] if args.find("--tour") + 1 < args.size() else ""
	if only in ["", "pages"]:
		for language: String in ["ja", "en"]:
			await _leaf(language)
	_desk.settings.lend({ language = "en", graphics = "low", fullscreen = false })
	for m: Dictionary in _desk.session.missions():
		if only in ["", m.name]:
			await _play(m)
	# Parts that never came into the scene, or left it, are freed by nobody. Told by debug builds only.
	for id: int in Node.get_orphan_node_ids():
		var node := instance_from_id(id)
		var script := node.get_script() as Script
		_ears.hear("%s is left over" % (script.get_global_name() if script else node.get_class()))
	for fault: String in _ears.faults:
		print("FAULT  %d times: %s" % [_ears.faults[fault], fault])
	print("the tour ends with %d faults" % _ears.faults.size())
	get_tree().quit(1 if _ears.faults else 0)


## The title and the pages it leads to.
func _leaf(language: String) -> void:
	_desk.settings.lend({ language = language, graphics = "low", fullscreen = false })
	_stage.title()
	for page: Array in [[_stage.options, _stage.menu.asked_settings], [_stage.controls, _stage.menu.asked_controls], [_stage.credits, _stage.menu.asked_credits]]:
		page[1].emit()
		await _comes("the page %s" % page[0].get_script().get_global_name(), page[0].is_visible)
		await _hands.press("Escape")
		await _comes("the title after %s" % page[0].get_script().get_global_name(), _stage.menu.is_visible)
	print("pages in ", language)


func _play(m: Dictionary) -> void:
	var before := _ears.faults.size()
	var began := Time.get_ticks_msec()
	_stage.play(m.name, Lesson.is_flown(m))
	var session := _desk.session
	if not await _comes(m.name, func() -> bool: return session.scenario == m.name and session.board and not _stage.veil.visible):
		return
	session.speed = SPEED
	var keys := KEYS.duplicate()
	while session.board.time < SPAN and not session.board.over:
		var key := Hands.next(_desk.adviser)
		if not session.coached and key:
			await _hands.press(key)
		elif keys and session.board.time > SPAN * 0.5:
			await _hands.press(keys.pop_front())
		await get_tree().create_timer(0.1).timeout
		if Time.get_ticks_msec() - began > PATIENCE * 1000.0:
			_ears.hear("%s is only at %.0f s" % [m.name, session.board.time])
			break
	await _hands.press("Escape")
	await _comes("the pause", _stage.pause.is_visible)
	await _hands.press("Escape")
	session.order({ do = "finish" })
	await _comes("the debriefing", _stage.debrief.is_visible)
	print("%-16s %3.0f s of it in %3.0f s, %d new faults" % [m.name, session.board.time, (Time.get_ticks_msec() - began) / 1000.0, _ears.faults.size() - before])


## Waits for something to be so.
func _comes(what: String, so: Callable) -> bool:
	var until := Time.get_ticks_msec() + PATIENCE * 1000.0
	while not so.call():
		if Time.get_ticks_msec() > until:
			_ears.hear("%s does not come up" % what)
			return false
		await get_tree().process_frame
	# Whatever it shows is made by then.
	await get_tree().create_timer(0.2).timeout
	return true
