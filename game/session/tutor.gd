class_name Tutor extends RefCounted
## An instructor at one's side in an exercise: tells what a step is for when it comes up for the first time.

## The words, and the name of their recording.
signal asked(text: Dictionary, voice: String)

## After so long with nothing to order there is something else worth pointing at, s.
const PATIENCE := 5.0
const KINDS := { hexa = "air", quad = "air", crawler = "ground", boat = "water" }

var _session: Session
var _adviser: Adviser
var _deck: Deck
var _says := {}
var _told := {}
## When there was last an order to give.
var _since := 0.0


func _init(session: Session, adviser: Adviser, deck: Deck) -> void:
	_session = session
	_adviser = adviser
	_deck = deck
	session.opening.connect(func(_s: String) -> void: _says = {})
	session.opened.connect(func(scenery: Dictionary) -> void:
		_says = scenery.scenario.says
		_told = {}
		_since = 0.0)
	session.happened.connect(func(fact: Dictionary) -> void:
		if fact.get("done", true):
			_tell(fact.what))
	adviser.changed.connect(_look)


func is_on() -> bool:
	return not _says.is_empty()


func _look() -> void:
	if not is_on() or _session.board.is_empty() or _session.board.over:
		return
	var step: String = _adviser.now.get("step", "")
	if step and not _tell("%s_%s" % [step, KINDS[_deck.mine().model]]):
		_tell(step)
	var time: float = _session.board.time
	if _session.coached or step and not _adviser.busy:
		_since = time
	if time - _since > PATIENCE:
		if true in _adviser.waiting:
			_tell("switch")
		elif step.is_empty() and _session.board.crews.any(func(c: Dictionary) -> bool: return not c.free):
			_tell("wait")


## Whether there is anything to say about it. It is said only once.
func _tell(what: String) -> bool:
	if not what in _says:
		return false
	if not what in _told:
		_told[what] = true
		asked.emit(_says[what], what)
	return true
