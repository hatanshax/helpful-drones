class_name Lesson extends RefCounted
## The practical test under way, if there is one: its course, the leg in hand, and what the examiner asks for.

## The examiner wants something else now: the words, and the name of their recording.
signal asked(text: Dictionary, voice: String)

## As on the board; empty without a test.
var now := {}

var _session: Session
var _course := []
var _part := -1
var _voice := ""


func _init(session: Session) -> void:
	_session = session
	session.opening.connect(func(_s: String) -> void:
		now = {}
		_part = -1
		_voice = "")
	session.opened.connect(func(scenery: Dictionary) -> void: _course = scenery.course)
	session.boarded.connect(_look)


func _look(board: Dictionary) -> void:
	now = board.trial if board.trial != null else {}
	if now.is_empty() or now.verdict != null or (now.part == _part and now.voice == _voice):
		return
	_part = now.part
	_voice = now.voice
	if now.say != null:
		asked.emit(now.say, now.voice)


func is_on() -> bool:
	return not now.is_empty() and now.verdict == null


## The vehicle that is tested, as the station sees it.
func unit() -> Dictionary:
	for u: Dictionary in _session.board.get("units", []):
		if u.id == now.get("unit"):
			return u
	return {}


## Whether a test is taken with an aircraft, and so from the pilot's place.
static func is_flown(scenario: Dictionary) -> bool:
	return scenario.exam != null and scenario.units.any(func(u: Dictionary) -> bool: return u.id == scenario.exam.unit and u.model in ["hexa", "quad"])


## Points along the leg in hand, or along one of those after it; none where a leg stays in its place.
func path(ahead := 0) -> PackedVector3Array:
	var i: int = now.get("leg", 0) + ahead
	if not is_on() or now.part >= _course.size() or i >= _course[now.part].size():
		return []
	var points: PackedVector3Array = _course[now.part][i]
	# A leg leads on from where the last one really ended.
	if ahead == 0 and points.size() == 2 and now.from != null:
		points[0] = _place(now.from)
	return points


## Where the leg in hand leads, or null.
func target() -> Variant:
	var points := path()
	if points:
		return points[-1]
	return _place(now.task.at) if is_on() and "at" in now.task else null


## Heights in a test count from its own level.
func _place(p: Array) -> Vector3:
	return Enu.point(p) + Vector3.UP * now.datum
