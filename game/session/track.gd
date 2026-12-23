class_name Track extends RefCounted
## Where a vehicle went in a test, kept to be looked at afterwards.

const STRIDE := 0.15 # m
const PATIENCE := 0.5 # s

## For each part of the test: `points` (east, north, height), and for each of them `times` since the part began, `rises`
## (off the right height, m) and `grades`: 0 on the course, 1 where it cost marks, 2 where nobody minded. Then `faults`, each
## `at` and `fault`.
var parts: Array[Dictionary] = []

var _lesson: Lesson


func _init(session: Session, lesson: Lesson) -> void:
	_lesson = lesson
	session.opening.connect(func(_s: String) -> void: parts = [])
	session.boarded.connect(_follow)
	session.happened.connect(func(fact: Dictionary) -> void:
		if fact.what == "docked" and parts and parts[-1].points:
			parts[-1].faults.append({ at = parts[-1].points[-1], time = parts[-1].times[-1], fault = fact.fault }))


func _follow(_board: Dictionary) -> void:
	var now := _lesson.now
	if not _lesson.is_on():
		return
	while parts.size() <= now.part:
		parts.append({ points = PackedVector3Array(), times = PackedFloat32Array(), rises = PackedFloat32Array(), grades = PackedByteArray(), faults = [] })
	var p := parts[now.part]
	var u := _lesson.unit()
	var at := Vector3(u.at[0], u.at[1], u.at[2])
	var time: float = now.limit - now.left
	if p.points and p.points[-1].distance_to(at) < STRIDE and time - p.times[-1] < PATIENCE:
		return
	p.points.append(at)
	p.times.append(time)
	p.rises.append(now.off[1] if now.room != null else 0.0)
	p.grades.append(2 if now.room == null else (1 if absf(now.off[0]) > now.room[0] else 0))
