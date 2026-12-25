class_name Sound extends Node3D
## Everything to be heard, and how near it is on each page.

## Page: how near the world is, and the music.
const PAGES := { title = [0.30, "calm"], mission = [1.0, ""], pause = [0.0, ""], debrief = [0.35, "after"] }

var _session: Session
var _deck: Deck
var _settings: Settings
var _ear: Ear
var _motors: Array[Motor] = []
var _ambience: Ambience
var _happenings: Happenings
var _speech: Speech
var _cues: Cues
var _score := Score.new()
var _presence := 0.0
var _page := "title"
var _time := 0.0


func _init(session: Session, deck: Deck, radio: Radio, settings: Settings, world: World) -> void:
	Mixer.install()
	_session = session
	_deck = deck
	_settings = settings
	_ear = Ear.new(deck)
	_ambience = Ambience.new(session, world)
	_happenings = Happenings.new(world)
	_speech = Speech.new(radio)
	_cues = Cues.new(session, deck)
	for part: Node in [_ear, _ambience, _happenings, _speech, _cues, _score]:
		add_child(part)
	session.happened.connect(func(fact: Dictionary) -> void: _happenings.hear(fact, _deck.units, _deck.frame))
	session.pictured.connect(func(pictures: Dictionary) -> void:
		if "debris" in pictures:
			_happenings.pile(pictures.debris))
	settings.changed.connect(func(_name: String) -> void: _set_levels())
	_set_levels()


func _set_levels() -> void:
	Mixer.set_levels(_settings.read("volume"), _settings.read("voices"), _settings.read("music"))


func open(scenery: Dictionary, stand: Vector3) -> void:
	for m in _motors:
		m.queue_free()
	_motors.clear()
	for unit: Dictionary in scenery.units:
		var m := Motor.new(unit)
		_motors.append(m)
		add_child(m)
	_ear.open(scenery, stand)
	_ambience.open(scenery)
	_happenings.open(scenery)
	_time = 0.0
	_presence = 0.0


## Which page is up: title, mission, pause or debrief.
func turn(page: String) -> void:
	_page = page
	_cues.manned = page == "mission"
	_speech.manned = page in ["mission", "pause"]
	_speech.hold(page == "pause")
	_score.turn(PAGES[page][1])


## The end of all sound.
func hush() -> void:
	process_mode = PROCESS_MODE_DISABLED
	for kind: String in ["AudioStreamPlayer", "AudioStreamPlayer3D"]:
		for p: Node in find_children("*", kind, true, false):
			p.stop()


func _process(delta: float) -> void:
	var frame := _deck.frame
	var on: bool = frame and _session.is_running()
	if on and _ear.move(_page in ["mission", "pause"]):
		# From one place to another it fades in.
		_presence = 0.0
		Mixer.set_wired(_ear.is_wired())
	_presence = lerpf(_presence, PAGES[_page][0] * _ear.nearness(), 1.0 - exp(-delta * 3.0))
	Mixer.set_presence(_presence)
	if not on:
		return
	var span := clampf(frame.time - _time, 0.0, 0.25)
	_time = frame.time
	for i in mini(_motors.size(), frame.units.size()):
		_motors[i].draw(frame.units[i], frame.stream.size() > 1 and _deck.units[i].nozzle, span, delta)
	_ambience.draw(frame, _deck.board, delta)
	_happenings.draw(frame, span, delta)
