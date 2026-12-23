class_name Adviser extends Node
## The next step by the book for every vehicle, and carrying it out for the one in hand.

signal changed

const EVERY := 0.25
## Until the board shows what an order has led to.
const PAUSE := 0.6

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


func _init(session: Session, deck: Deck, lesson: Lesson) -> void:
	_session = session
	_deck = deck
	_lesson = lesson
	deck.unit_changed.connect(func(_i: int) -> void: _show())
	session.opening.connect(func(_s: String) -> void:
		_next.clear()
		_show())


func _process(delta: float) -> void:
	_wait -= delta
	if _wait <= 0.0 and _session.is_running() and not _session.board.is_empty():
		_wait = EVERY
		# In a test the examiner says what to do.
		_next = [] if _lesson.is_on() else _session.advise()
		_show()


func _show() -> void:
	now = _next[_deck.unit] if _deck.unit < _next.size() else {}
	aim = _lesson.target() if _lesson.is_on() else now.get("at")
	busy = now.get("busy", false)
	waiting.assign(_next.map(func(a: Dictionary) -> bool: return not a.get("busy", true)))
	changed.emit()


## Does what the book says.
func take() -> void:
	if now.is_empty() or now.orders.is_empty():
		return
	_session.take(_deck.unit)
	now.busy = true
	_wait = PAUSE
	_show()
