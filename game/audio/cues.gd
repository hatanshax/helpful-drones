class_name Cues extends Node
## The station's own signals: what the operator must notice, and that a hand's work was understood.

## Fact: sound. A stage or a mark after a colon narrows it down.
const CUES := {
	"started": "mission_start", "checked": "confirm", "marked:person": "mark_person", "marked:hazard": "mark_hazard", "marked:blocked": "mark_hazard",
	"progress:contacted": "stage_up", "progress:supported": "stage_up", "progress:extracting": "stage_up", "progress:safe": "person_safe",
	"link_lost": "alarm_link", "link_back": "link_back", "helicopter_due": "helicopter_notice", "helicopter_gone": "confirm", "quiet": "quiet_begin",
	"harmed": "warn", "propeller_lost": "warn", "gas": "warn", "gas_met": "warn", "gas_ignored": "warn", "crew_hurt": "warn", "conflict": "warn", "faded": "warn",
	"overboard": "warn", "bumped": "warn", "jet_near": "warn", "downwash": "warn", "burst": "warn", "valve_shut": "confirm", "fire_out": "confirm", "searched": "confirm", "sized_up": "confirm", "fire_found": "confirm",
	"heard": "mark_hazard",
}
## The most important ones cut off the rest.
const MANY := 4

## Whether anybody sits at the station; behind the title nobody does.
var manned := false

var _session: Session
var _deck: Deck
var _players: Array[AudioStreamPlayer] = []
var _warning := AudioStreamPlayer.new()
var _hushed := false
var _low := {}
var _dark := {}
## Whether the large map was open.
var _spread := false


func _init(session: Session, deck: Deck) -> void:
	_session = session
	_deck = deck
	for i in MANY:
		var p := AudioStreamPlayer.new()
		p.bus = Mixer.SIGNALS
		_players.append(p)
		add_child(p)
	_warning.bus = Mixer.SIGNALS
	_warning.stream = Shelf.shot("quake_warning")
	add_child(_warning)
	session.happened.connect(_hear)
	session.refused.connect(func(_order: Dictionary, _why: Dictionary) -> void:
		if manned:
			play("refuse"))
	session.boarded.connect(_watch)
	session.opening.connect(func(_s: String) -> void:
		_hushed = false
		_low.clear()
		_dark.clear())
	deck.unit_changed.connect(func(_i: int) -> void:
		if manned:
			play("tick"))
	deck.view_changed.connect(func() -> void:
		if manned:
			play("tick" if _deck.map_open == _spread else ("open" if _deck.map_open else "close"))
		_spread = _deck.map_open)


## Everything one can press says so, whoever made it.
func _ready() -> void:
	get_tree().node_added.connect(func(node: Node) -> void:
		var b := node as BaseButton
		if b and not b.pressed.is_connected(_press):
			b.pressed.connect(_press)
			b.mouse_entered.connect(_touch)
			b.focus_entered.connect(_touch))


func _press() -> void:
	play("confirm")


func _touch() -> void:
	play("tick")


func play(name: String) -> void:
	var sound := Shelf.shot(name)
	var p: AudioStreamPlayer = _players[0]
	for other in _players:
		# Not the same twice at once: a mouse over a focused button is one touch.
		if other.playing and other.stream == sound and other.get_playback_position() < 0.06:
			return
		if not other.playing or p.playing and other.get_playback_position() > p.get_playback_position():
			p = other
			if not other.playing:
				break
	p.stream = sound
	p.play()


func _hear(fact: Dictionary) -> void:
	if not manned:
		return
	if fact.what == "over":
		play("mission_done" if fact.done else "mission_failed")
		return
	var more: Variant = fact.get("stage", fact.get("mark"))
	var cue: String = CUES.get("%s:%s" % [fact.what, more], CUES.get(fact.what, ""))
	if cue:
		play(cue)


func _watch(board: Dictionary) -> void:
	if not manned:
		return
	if _hushed and board.quiet <= 0.0:
		play("quiet_end")
	_hushed = board.quiet > 0.0
	for u: Dictionary in board.units:
		var low: bool = u.flying and (u.charge < 0.15 or u.left < u.back * 1.25 + 30.0)
		if low and not _low.get(u.id, false):
			play("alarm_battery")
		_low[u.id] = low
		# Its picture is gone, though it still hears. When it does not, the facts say so.
		var dark: bool = u.control > 0.0 and not Feed.arrives(u)
		if dark and not _dark.get(u.id, false) and _deck.view == Deck.View.EYE and u.id == _deck.seer().get("id"):
			play("alarm_link")
		_dark[u.id] = dark
	# The warning sounds until the ground moves.
	var warns: bool = board.shake != null and board.shake > 0.0 and board.shake < 25.0 and _session.speed > 0.0
	if warns and not _warning.playing:
		_warning.play()
