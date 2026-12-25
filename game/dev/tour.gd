class_name Tour extends Node
## Goes through the whole game with nobody looking: `godot --headless --path game -- --tour`. Every page in both languages, then
## every mission for its first minutes, played with no more than the keys for the next step and the next vehicle; tests are
## demonstrated. Each is played with nothing but cameras first, and then with a view from outside as well. Any error on the way,
## anything that does not come up, and any picture that nobody there could see ends it with exit code 1.
## `-- --tour minase/quake` goes through that one alone, `-- --tour pages` through the pages; `tools/tour.sh` does all of it side by side.

## Seconds of each mission, and how fast they pass.
const SPAN := 90.0
const SPEED := 6.0
## Real seconds after which what has not happened yet is not going to.
const PATIENCE := 90.0
## Views, the map, the picture by heat, the lamp, the speaker, the camera ahead, and the vehicles.
const KEYS := ["V", "V", "V", "Y", "Y", "Y", "M", "M", "T", "T", "L", "L", "C", "C", "Z", "Tab", "V", "Z", "Tab"]
## When they are pressed, with cameras alone and with everything, as shares of the span.
const ROUNDS := [[0.25, true], [0.6, false]]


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
## The ways to look that have been on the screen, each a view and a vehicle.
var _seen := {}
## Frames in a row through a camera without what transmission does to them, and in which a pilot on foot hears from elsewhere.
var _bare := 0
var _away := 0


static func wanted() -> bool:
	return "--tour" in OS.get_cmdline_user_args()


func _init(desk: Desk, stage: Stage) -> void:
	_desk = desk
	_stage = stage


func _ready() -> void:
	OS.add_logger(_ears)
	add_child(_hands)
	_desk.session.failed.connect(_ears.hear)
	_desk.session.drawn.connect(_witness)
	_run.call_deferred()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var only := args[args.find("--tour") + 1] if args.find("--tour") + 1 < args.size() else ""
	if only in ["", "pages"]:
		_try_deck()
		for language: String in ["ja", "en"]:
			await _leaf(language)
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


## The title and the pages it leads to, with the keyboard or with a pad.
func _leaf(language: String) -> void:
	_desk.settings.lend({ language = language, graphics = "low", fullscreen = false })
	_stage.title()
	await _comes("the title", _stage.menu.is_visible)
	var buttons := _stage.menu.find_children("*", "Button", true, false)
	buttons.filter(func(b: Node) -> bool: return b is Look.Switch)[0].grab_focus()
	for on: bool in [true, false]:
		await _hands.press("pad 0")
		if _desk.settings.read("realistic") != on:
			_ears.hear("the switch on the title page does not turn realistic mode %s" % ("on" if on else "off"))
	# A click on another mission shows what it is about, and no more: on one below that which is open, then on one above it.
	var before := _stage.menu.chosen()
	var missions := buttons.filter(func(b: Node) -> bool: return b is Menu.MissionButton)
	_hands.click(missions[-1 if language == "ja" else -2].get_global_rect().get_center())
	await get_tree().create_timer(0.3).timeout
	if _stage.menu.chosen() == before or not _stage.menu.visible:
		_ears.hear("a click on a mission does not just open it")
	for page: Array in [[_stage.options, _stage.menu.asked_settings], [_stage.controls, _stage.menu.asked_controls], [_stage.credits, _stage.menu.asked_credits]]:
		page[1].emit()
		await _comes("the page %s" % page[0].get_script().get_global_name(), page[0].is_visible)
		await _hands.press("Escape" if language == "ja" else "pad 1")
		await _comes("the title after %s" % page[0].get_script().get_global_name(), _stage.menu.is_visible)
	print("pages in ", language)


func _play(m: Dictionary) -> void:
	var before := _ears.faults.size()
	var began := Time.get_ticks_msec()
	_lend(true)
	_stage.play(m.name, Lesson.is_flown(m))
	var session := _desk.session
	var up := func() -> bool: return session.scenario == m.name and session.board and not _stage.veil.visible
	if not await _comes(m.name, up):
		return
	if m.units.size() == 1:
		await _hands.press("Escape")
		await _comes("the pause", _stage.pause.is_visible)
		await _hands.press("Down")
		await _hands.press("Enter")
		if not await _comes("%s once more" % m.name, up):
			return
	session.speed = SPEED
	var rounds := ROUNDS.duplicate()
	var keys: Array[String] = []
	while (session.board.time < SPAN or keys or rounds) and not session.board.over:
		if keys.is_empty() and rounds and session.board.time > SPAN * rounds[0][0]:
			_lend(rounds.pop_front()[1])
			_seen.clear()
			keys.assign(KEYS)
		var key := Hands.next(_desk.adviser)
		if not session.coached and key:
			await _hands.press(key)
		elif keys:
			await _press(keys.pop_front())
			if keys.is_empty():
				_count_views()
		await get_tree().create_timer(0.1).timeout
		if Time.get_ticks_msec() - began > PATIENCE * 1000.0:
			_ears.hear("%s is only at %.0f s" % [m.name, session.board.time])
			break
	if keys or rounds:
		_ears.hear("%s left no time for every key" % m.name)
	_lend(true)
	await _lean_over()
	await _hands.press("Escape")
	await _comes("the pause", _stage.pause.is_visible)
	if _desk.rig.is_through() and not _is_covered():
		_ears.hear("the pause shows more than was sent")
	await _hands.press("Escape")
	var strict: Dictionary = _desk.settings.read("best_realistic")
	session.order({ do = "finish" })
	await _comes("the debriefing", _stage.debrief.is_visible)
	if _desk.settings.read("best_realistic") != strict:
		_ears.hear("%s counts as realistic although there was a view from outside" % m.name)
	print("%-16s %3.0f s of it in %3.0f s, %d new faults" % [m.name, session.board.time, (Time.get_ticks_msec() - began) / 1000.0, _ears.faults.size() - before])


## Whether what transmission does to a picture lies over all of it.
func _is_covered() -> bool:
	var whole := get_viewport().get_visible_rect()
	return get_tree().root.find_children("*", "ColorRect", true, false).any(func(c: Node) -> bool: return c is Feed and c.is_visible_in_tree() and c.get_global_rect().encloses(whole))


func _lend(realistic: bool) -> void:
	_desk.settings.lend({ language = "en", graphics = "low", fullscreen = false, realistic = realistic })


## With cameras alone, whatever is on the screen has been seen by one of them, or by the pilot of a test. This asks the camera that
## draws, not whoever decides about it.
func _witness(frame: Dictionary, _span: float) -> void:
	# On every page, and it comes on a moment after the camera.
	var sent: bool = get_viewport().get_camera_3d() == _desk.rig.main and _desk.deck.view == Deck.View.EYE
	_bare = _bare + 1 if sent and not _is_covered() else 0
	if _bare == 5:
		_ears.hear("a camera's picture as if nothing had sent it")
	if not _desk.pilot.active:
		return
	_seen[[_desk.deck.view, _desk.deck.source]] = true
	if _desk.rig.is_through() and _desk.deck.source in _desk.rig.small():
		_ears.hear("the same picture twice")
	if (_desk.session.late > 0.0) != (_desk.settings.read("realistic") and _desk.rig.is_through()):
		_ears.hear("orders wait %.1f s in view %d" % [_desk.session.late, _desk.deck.view])
	if not _desk.settings.read("realistic"):
		return
	var eye := get_viewport().get_camera_3d().global_transform
	var stands: bool = _desk.deck.stands and eye.origin.is_equal_approx(_desk.rig.stand + Vector3.UP * Rig.EYES)
	if not stands and not frame.units.any(func(u: Dictionary) -> bool: return eye.is_equal_approx(u.eye)):
		_ears.hear("%s shows what nobody there could see" % _desk.session.scenario)
	var ear := get_viewport().get_audio_listener_3d().global_position
	_away = _away + 1 if _desk.deck.stands and ear.distance_to(_desk.rig.stand + Vector3.UP * Rig.EYES) > 1.0 else 0
	if _away == 5:
		_ears.hear("a pilot on the ground hears from elsewhere")
	for i in frame.units.size():
		if _desk.rig.is_through() and "mode" in _desk.session.board.units[i] and ear.distance_to(frame.units[i].eye.origin) < 0.3:
			_ears.hear("%s is heard from under its rotors" % _desk.deck.units[i].id)


## Presses a key. Another view must never put another vehicle in hand.
func _press(key: String) -> void:
	var deck := _desk.deck
	var before := [deck.unit, deck.view, deck.source]
	await _hands.press(key)
	var after := [deck.unit, deck.view, deck.source]
	var choice := deck.units.size() + (deck.views().size() - 1 if key == "V" else 0)
	if key in ["V", "Y"] and (after[0] != before[0] or choice > 1 and after == before):
		_ears.hear("%s turns %s into %s" % [key, before, after])


## Whether the keys have led to everything there is to see.
func _count_views() -> void:
	var deck := _desk.deck
	for view in deck.views():
		if not _seen.keys().any(func(k: Array) -> bool: return k[0] == view):
			_ears.hear("view %d never came up in %s" % [view, _desk.session.scenario])
	if deck.views().size() == 1:
		for i in deck.units.size():
			if not [Deck.View.EYE, i] in _seen:
				_ears.hear("the camera of %s never came up in %s" % [deck.units[i].id, _desk.session.scenario])


## Steers one vehicle by the camera of another: heat and direction are that camera's then, the sticks are not.
func _lean_over() -> void:
	var deck := _desk.deck
	if deck.units.size() < 2 or _desk.session.board.over:
		return
	deck.look_through((deck.unit + 1) % deck.units.size())
	var heat := [deck.mine().camera.thermal, deck.seer().camera.thermal]
	await _hands.press("T")
	await _comes("heat through the other camera", func() -> bool: return deck.seer().camera.thermal != heat[1])
	if deck.mine().camera.thermal != heat[0]:
		_ears.hear("both cameras see heat")
	await _hands.press("Z")
	await _comes("the vehicle in hand in the other's picture", func() -> bool: return deck.seer().camera.ward != null and deck.seer().camera.ward.unit == deck.id())
	var menu: Popover = get_tree().root.find_children("*", "Control", true, false).filter(func(c: Node) -> bool: return c is Popover)[0]
	menu.open(Vector2(600, 400), "", _desk.choices.unit.bind((deck.unit + 1) % deck.units.size()))
	await _hands.press("pad 1")
	if menu.visible:
		_ears.hear("a pad does not close the menu beside a vehicle")
	await _hands.press("Left")
	await _comes("the other camera free again", func() -> bool: return deck.seer().camera.ward == null)
	_hands.hold("W", true)
	await _comes("a push of the sticks", func() -> bool: return deck.mine().hands.x > 0.3)
	if deck.seer().hands.x != 0.0:
		_ears.hear("the sticks move the vehicle one looks through")
	_hands.hold("W", false)
	await _comes("the sticks let go", func() -> bool: return deck.mine().hands.x == 0.0)
	await _hands.press(str(deck.unit + 1))
	if deck.source != deck.unit:
		_ears.hear("its own number does not bring a vehicle's own picture back")


## Asks a bare deck for everything there is to ask for, in every order of two.
func _try_deck() -> void:
	var asks := {}
	for i in 3:
		asks["look through %d" % i] = func(d: Deck) -> void: d.look_through(i)
		asks["take %d" % i] = func(d: Deck) -> void: d.unit = i
		asks["source %d" % i] = func(d: Deck) -> void: d.source = i
	for v: Deck.View in Deck.View.values():
		asks["view %d" % v] = func(d: Deck) -> void: d.view = v
	for on: bool in [true, false]:
		asks["outside %s" % on] = func(d: Deck) -> void: d.outside = on
	asks["turn"] = func(d: Deck) -> void: d.turn_view()
	for many in [1, 2, 3]:
		for kind in 4:
			for first: String in asks:
				for second: String in asks:
					var d := Deck.new()
					d.outside = kind & 1
					d.reset(range(many).map(func(i: int) -> Dictionary: return { id = str(i) }), kind & 2)
					for ask: String in [first, second]:
						asks[ask].call(d)
						var right: bool = d.view in d.views() and (d.outside or d.view != Deck.View.CHASE) and (d.stands or d.view != Deck.View.STAND)
						right = right and (d.view == Deck.View.EYE or d.source == d.unit) and not (d.strict and d.outside) and d.unit < many and d.source < many
						if not right or ask.begins_with("take") and d.source != d.unit:
							_ears.hear("a deck of %d after %s, %s: view %d, vehicle %d, picture of %d" % [many, first, second, d.view, d.unit, d.source])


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
