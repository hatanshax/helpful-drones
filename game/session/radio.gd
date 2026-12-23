class_name Radio extends Node
## What is said: people, the command post and the vehicles on the air, an examiner or an instructor at one's side, one after the
## other.

signal began(line: Dictionary)
signal ended

## From facts to announcements. Those with a true second value cut in before others.
const ANNOUNCE := {
	checked = ["check_done", false], took_off = ["taking_off", false], landed = ["landed", false], link_lost = ["link_lost", true], link_back = ["link_back", false],
	gas = ["gas", true], heard = ["sound_heard", false], shake_warning = ["quake_soon", true], shaken = ["all_clear", false],
	helicopter_due = ["helicopter_soon", true], helicopter_gone = ["airspace_open", false], sent = ["crew_on_way", false],
	freed = ["person_freed", false], handed_over = ["person_safe", false], over = ["mission_over", true],
}

## Seconds a recording lasts; zero without one. Set by the composition root.
var measure := func(_clip: String) -> float: return 0.0
## The line being said: `clip`, `by` (person, post, unit, examiner or tutor), `text` if it is to be read, `seconds`.
var now := {}

var _session: Session
var _queue: Array[Dictionary] = []
var _left := 0.0


func _init(session: Session, lesson: Lesson, tutor: Tutor) -> void:
	_session = session
	session.happened.connect(_hear)
	lesson.asked.connect(_listen.bind("examiner"))
	tutor.asked.connect(_listen.bind("tutor"))
	session.opening.connect(func(_s: String) -> void:
		_queue.clear()
		now = {}
		ended.emit())


## Whoever stands at one's side comes first, and what they said before no longer matters.
func _listen(text: Dictionary, voice: String, who: String) -> void:
	_queue = _queue.filter(func(l: Dictionary) -> bool: return l.by != who)
	_say({ by = who, text = text, clip = "%s_%s" % [_mission(), voice] }, true)


func _hear(fact: Dictionary) -> void:
	match fact.what:
		"spoke":
			_say({ by = "person", person = fact.person, text = fact.line, clip = "%s_%s_%d" % [_mission(), fact.person, _index(_story(fact.person), fact.line)] })
		"note":
			var notes: Array = _session.scenery.scenario.events.filter(func(e: Dictionary) -> bool: return e.kind == "note").map(func(e: Dictionary) -> Dictionary: return e.text)
			_say({ by = "post", text = fact.text, clip = "%s_note_%d" % [_mission(), _index(notes, fact.text)] })
		"returning":
			_say({ by = "unit", unit = fact.unit, clip = "battery_low" if fact.why == "low_battery" else "returning_home" })
		"marked":
			if fact.mark == "person" and fact.hit:
				_say({ by = "post", clip = "person_found" })
		_:
			if fact.what in ANNOUNCE:
				_say({ by = "unit" if fact.get("unit") else "post", unit = fact.get("unit"), clip = ANNOUNCE[fact.what][0] }, ANNOUNCE[fact.what][1])


func _mission() -> String:
	return _session.scenario.get_file().get_slice("#", 0)


func _story(person: String) -> Array:
	for p: Dictionary in _session.scenery.scenario.people:
		if p.id == person:
			return p.story
	return []


static func _index(lines: Array, line: Dictionary) -> int:
	for i in lines.size():
		if lines[i].ja == line.ja:
			return i
	return 0


func _say(line: Dictionary, first := false) -> void:
	line.time = _session.board.get("time", 0.0)
	if first:
		_queue.push_front(line)
	else:
		_queue.push_back(line)


func _process(delta: float) -> void:
	if _session.speed == 0.0:
		return
	_left -= delta
	if now and _left < 0.0:
		now = {}
		ended.emit()
	if now.is_empty() and _left < -0.25 and _queue:
		# Announcements nobody needs any more are not worth waiting for.
		while _queue.size() > 3 and not "text" in _queue[0]:
			_queue.pop_front()
		now = _queue.pop_front()
		var length: float = measure.call(now.clip)
		if length <= 0.0 and "text" in now:
			length = 1.4 + Words.pick(now.text).length() * (0.13 if Words.japanese else 0.06)
		now.seconds = maxf(length, 0.1)
		_left = now.seconds
		began.emit(now)
