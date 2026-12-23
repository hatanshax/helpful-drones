class_name Adviser extends Node
## The next step by the book for every vehicle, and carrying it out for the one in hand.

signal changed

const EVERY := 0.25

## For the vehicle in hand: `step`, `person`, `place`, `at`, `orders`; empty when there is nothing to do.
var now := {}
## The step was ordered and is being carried out.
var busy := false
## Per vehicle: whether something waits for an order.
var waiting: Array[bool] = []
## Where the next step leads, or null.
var aim: Variant = null

var _session: Session
var _deck: Deck
var _lesson: Lesson
var _wait := 0.0
var _next := []
var _taken := {} # vehicle: name of the step


func _init(session: Session, deck: Deck, lesson: Lesson) -> void:
	_session = session
	_deck = deck
	_lesson = lesson
	deck.unit_changed.connect(func(_i: int) -> void: _show())
	session.opening.connect(func(_s: String) -> void:
		_taken.clear()
		_next.clear()
		_show())


func _process(delta: float) -> void:
	_wait -= delta
	if _wait <= 0.0 and _session.is_running() and not _session.board.is_empty():
		_look()


func _look() -> void:
	_wait = EVERY
	_next = range(_deck.units.size()).map(func(i: int) -> Dictionary: return _session.advice(i))
	for i in _next.size():
		if _taken.get(i, "") != _name(_next[i]):
			_taken.erase(i)
	_show()


func _show() -> void:
	now = _next[_deck.unit] if _deck.unit < _next.size() else {}
	aim = _lesson.target() if _lesson.is_on() else now.get("at")
	busy = not now.is_empty() and _is_busy(_deck.unit)
	waiting.assign(range(_next.size()).map(func(i: int) -> bool: return not _next[i].is_empty() and not _is_busy(i)))
	changed.emit()


## Without orders the step is under way, or has to be done by hand. A vehicle that stopped half way needs to be told again.
func _is_busy(i: int) -> bool:
	if _next[i].orders.is_empty():
		return true
	var u: Dictionary = _session.board.units[i]
	return i in _taken and (u.speed > 0.3 or not u.route.is_empty() or u.service != null)


static func _name(a: Dictionary) -> String:
	return "%s %s %s" % [a.step, a.person, a.place] if a else ""


## Does what the book says.
func take() -> void:
	if now.is_empty() or now.orders.is_empty():
		return
	for o: Dictionary in now.orders:
		_session.order(o)
	_taken[_deck.unit] = _name(now)
	busy = true
	_wait = 0.6
	changed.emit()
