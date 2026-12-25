class_name Stage extends Node
## Which screen is up and what runs behind it: title, mission, pause, debriefing.

## One of those four is up now.
signal turned(page: String)

## How far into its demonstration a mission is shown behind the title, s.
const PREVIEW := 48.0
## From the last event to the debriefing, s.
const AFTERMATH := 4.0

var menu: Menu
var pause := Pause.new()
var options: Options
var controls: Controls
var credits: Credits
var debrief := Debrief.new()
var veil := Veil.new()

var _desk: Desk
var _hud: Control
var _director: Director
## What to go back to from settings, controls and credits.
var _under: Screen
var _speed := 1.0
var _until := 0.0
var _choice := 0.0
var _demonstration := false
var _playing := false
## A preview is on its way.
var _ahead := false


func _init(desk: Desk, hud: Control, director: Director) -> void:
	_desk = desk
	_hud = hud
	_director = director
	menu = Menu.new(desk.session.missions(), desk.settings)
	options = Options.new(desk.settings)
	controls = Controls.new(desk.settings)
	credits = Credits.new(desk.session.credits)


func _ready() -> void:
	for part: Control in [veil, menu, pause, debrief, options, controls, credits]:
		add_child(part)
	menu.looked_at.connect(func(_s: String) -> void: _choice = 0.5)
	menu.started.connect(play)
	for page: Screen in [menu, pause]:
		page.asked_settings.connect(_turn_to.bind(options, page))
		page.asked_controls.connect(_turn_to.bind(controls, page))
	menu.asked_credits.connect(_turn_to.bind(credits, menu))
	for page: Screen in [options, controls, credits]:
		page.closed.connect(func() -> void: _under.open() if _under else _resume())
	pause.resumed.connect(_resume)
	pause.restarted.connect(_again)
	pause.left.connect(title)
	pause.finished.connect(func() -> void:
		_resume()
		_desk.session.order({ do = "finish" }))
	debrief.restarted.connect(_again)
	debrief.left.connect(title)
	_desk.pilot.asked_menu.connect(_stop)
	_desk.pilot.asked_help.connect(func() -> void:
		if _stop():
			_turn_to(controls, null))
	_desk.session.opened.connect(_opened, CONNECT_DEFERRED)
	_desk.session.failed.connect(_failed)


func title() -> void:
	_leave()
	menu.fault = ""
	_director.active = true
	menu.open()
	turned.emit("title")
	_preview()


## Back to the title, which tells why, with nothing behind it.
func _failed(why: String) -> void:
	_leave()
	_director.active = true
	veil.rest()
	menu.fault = why
	menu.open()
	turned.emit("title")


func _preview() -> void:
	veil.fall("", func() -> void: _desk.session.open(menu.chosen(), true))


## Starts a mission, flown by the player or as a demonstration.
func play(scenario: String, demonstration: bool) -> void:
	_leave()
	_playing = true
	_demonstration = demonstration
	var heads := _desk.session.missions().filter(func(m: Dictionary) -> bool: return m.name == scenario.get_slice("#", 0))
	pause.title = heads[0].title
	veil.fall(Words.pick(heads[0].title), func() -> void: _desk.session.open(scenario, demonstration))


func _again() -> void:
	play(_desk.session.scenario, _demonstration)


func _leave() -> void:
	_playing = false
	_ahead = false
	_until = 0.0
	_choice = 0.0
	_hud.hide()
	_desk.pilot.active = false
	_desk.rig.free = true
	for page: Screen in [menu, pause, debrief, options, controls, credits]:
		page.hide()


func _opened(_scenery: Dictionary) -> void:
	if _playing:
		_director.active = false
		_desk.rig.free = false
		_desk.rig.main.make_current()
		_hud.show()
		_desk.pilot.active = true
		turned.emit("mission")
		veil.lift()
	else:
		# To where something is going on.
		_ahead = true
		_desk.session.skip(PREVIEW, false)


func _process(delta: float) -> void:
	var board := _desk.session.board
	if _choice > 0.0:
		_choice -= delta
		if _choice <= 0.0:
			_preview()
	if _ahead and menu.visible and board and board.time > PREVIEW - 1.0 and _desk.session.scenario == menu.chosen() and _choice <= 0.0:
		_ahead = false
		_director.cut()
		veil.lift()
	if _playing and board and board.over:
		_until += delta
		if _until > AFTERMATH and not debrief.visible:
			_debrief()


func _debrief() -> void:
	_leave()
	var review := Review.new(_desk.session, _desk.track)
	if not _demonstration and review.result() >= 0.0:
		review.strict = _desk.deck.strict
		for list: String in ["best", "best_realistic"] if review.strict else ["best"]:
			review.best = _desk.settings.record(list, review.scenario, review.result())
	debrief.review = review
	_director.active = true
	debrief.open()
	turned.emit("debrief")


## Whether it does: not while the picture is still coming up.
func _stop() -> bool:
	if not _playing or veil.visible:
		return false
	_speed = _desk.session.speed if _desk.session.speed > 0.0 else _speed
	_desk.session.speed = 0.0
	_desk.pilot.active = false
	_hud.hide()
	pause.open()
	turned.emit("pause")
	return true


func _resume() -> void:
	pause.hide()
	_hud.show()
	_desk.session.speed = _speed
	_desk.pilot.active = true
	turned.emit("mission")


func _turn_to(page: Screen, from: Screen) -> void:
	_under = from
	pause.hide()
	menu.hide()
	page.open()
