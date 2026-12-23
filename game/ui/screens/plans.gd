class_name Plans extends Control
## What was asked for in a test and what was flown or driven, seen from above, and for aircraft from the side as well.

const WIDE := 1010.0
const GAP := 22.0
const SIDE := 96.0
const COURSE := Color(1, 1, 1, 0.55)

var _review: Review


func _init(review: Review) -> void:
	_review = review
	custom_minimum_size = Vector2(WIDE, 610)


func _draw() -> void:
	var many := maxi(_review.track.size(), _review.course.size())
	var w := minf((WIDE - (many - 1) * GAP) / many, 560.0)
	var high := minf(w, 420.0)
	for i in many:
		var at := Vector2(i * (w + GAP), 0)
		Ui.write(self, at + Vector2(0, 16), Ui.fit(Words.pick(_review.trial.parts[i]), 18, w), 18, Ui.DIM, 0.0, Ui.bold)
		_draw_plan(Rect2(at + Vector2(0, 32), Vector2(w, high)), i)
		if _review.flown and i < _review.track.size():
			_draw_side(Rect2(at + Vector2(0, 32 + high + 12), Vector2(w, SIDE)), _review.track[i])


func _draw_plan(rect: Rect2, i: int) -> void:
	Ui.panel(self, rect, Color(1, 1, 1, 0.05))
	var track := _review.track[i] if i < _review.track.size() else { points = PackedVector3Array(), grades = PackedByteArray(), faults = [] }
	var legs: Array = _review.course[i]
	var box := Rect2()
	for leg: PackedVector3Array in legs:
		for p in leg:
			box = _around(box, Enu.flat(Enu.back(p)))
	for p: Vector3 in track.points:
		box = _around(box, Vector2(p.x, p.y))
	box = box.grow(maxf(box.size.x, box.size.y) * 0.08 + 0.5)
	var per := minf(rect.size.x / box.size.x, rect.size.y / box.size.y)
	var middle := rect.get_center()
	var there := func(q: Vector2) -> Vector2: return middle + (q - box.get_center()) * Vector2(per, -per)
	for leg: PackedVector3Array in legs:
		var line := PackedVector2Array()
		for p in leg:
			line.append(there.call(Enu.flat(Enu.back(p))))
		if line.size() > 1 and line[0].distance_to(line[-1]) + line[0].distance_to(line[line.size() / 2]) > 1.0:
			draw_polyline(line, COURSE, 5.0, true)
	for k in range(1, track.points.size()):
		var a: Vector3 = track.points[k - 1]
		var b: Vector3 = track.points[k]
		draw_line(there.call(Vector2(a.x, a.y)), there.call(Vector2(b.x, b.y)), Ui.AMBER if track.grades[k] == 1 else Ui.OWN, 2.5, true)
	for f: Dictionary in track.faults:
		Glyph.pin(self, "hazard", there.call(Vector2(f.at.x, f.at.y)), 22, Ui.DANGER)
	_draw_scale(rect, per)


## A length in round numbers, for the eye to measure with.
func _draw_scale(rect: Rect2, per: float) -> void:
	var long := 1.0
	for m: float in [1.0, 2.0, 5.0, 10.0, 20.0, 50.0]:
		if m * per < rect.size.x * 0.25:
			long = m
	var at := rect.end - Vector2(14.0, 12.0)
	draw_line(at - Vector2(long * per, 0), at, Ui.DIM, 2.0)
	Ui.write(self, at - Vector2(long * per * 0.5, 8), "%d m" % roundi(long), 14, Ui.DIM, 0.5)


## Off the right height over time, a metre either way being allowed.
func _draw_side(rect: Rect2, track: Dictionary) -> void:
	Ui.panel(self, rect, Color(1, 1, 1, 0.05))
	var end: float = maxf(track.times[-1] if track.times else 1.0, 1.0)
	var mid := rect.get_center().y
	var per := rect.size.y * 0.5 / 2.0
	for y: float in [-1.0, 1.0]:
		draw_dashed_line(Vector2(rect.position.x, mid + y * per), Vector2(rect.end.x, mid + y * per), Color(Ui.AMBER, 0.55), 1.5, 6.0)
	draw_line(Vector2(rect.position.x, mid), Vector2(rect.end.x, mid), COURSE, 2.0)
	var line := PackedVector2Array()
	for k: int in track.times.size():
		line.append(Vector2(rect.position.x + rect.size.x * track.times[k] / end, mid - clampf(track.rises[k], -1.9, 1.9) * per))
	if line.size() > 1:
		draw_polyline(line, Ui.OWN, 2.5, true)
	Glyph.draw(self, "height", rect.position + Vector2(15, 16), 18, Ui.DIM)
	Ui.write(self, Vector2(rect.end.x - 8, rect.end.y - 8), Ui.clock(end), 14, Ui.DIM, 1.0)


static func _around(box: Rect2, p: Vector2) -> Rect2:
	return Rect2(p, Vector2.ZERO) if box == Rect2() else box.expand(p)
