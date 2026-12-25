class_name Debrief extends Screen
## What was achieved, where the time went, and what cost points.

signal restarted
signal left

const PARTS := [["score_lives", "lives", 40], ["score_information", "information", 20], ["score_safety", "safety", 25], ["score_procedure", "procedure", 15]]
const TINTS := { located = Color("5f7480"), contacted = Color("3f8fc4"), supported = Color("5cc8ff"), extracting = Color("ffc247"), safe = Color("4fd18b") }
const ICONS := { located = "eye", contacted = "talk", supported = "relief", extracting = "crew", safe = "check" }

var review: Review


func _init() -> void:
	super()
	shade = Vector2(0.94, 0.78)
	body.position = Vector2(96, 84)


func fill() -> void:
	body.add_child(Look.label(Words.pick(review.title), 21, Ui.DIM))
	body.add_child(Look.label(_headline(), 42, Ui.TEXT, Ui.bold))
	body.add_child(Look.space(20))
	var columns := Look.row(90)
	body.add_child(columns)
	columns.add_child(Marks.new(review))
	if review.people:
		columns.add_child(Times.new(review))
	if review.trial:
		columns.add_child(Plans.new(review))
	body.add_child(Look.space(26))
	var foot := Look.row(10)
	var again := Look.button(Words.say("again"), "again", true)
	again.pressed.connect(func() -> void: restarted.emit())
	foot.add_child(again)
	var leave := Look.button(Words.say("leave"), "back")
	leave.pressed.connect(func() -> void: left.emit())
	foot.add_child(leave)
	body.add_child(foot)


func _headline() -> String:
	if review.trial:
		return Words.say(review.trial.verdict if review.trial.verdict != null else "failed")
	var n := review.rescued()
	return Words.say("all_safe") if n == review.people.size() else (Words.say("some_safe", { n = n }) if n > 0 else Words.say("none_safe"))


func back() -> void:
	left.emit()


## The total, its four parts, and what was lost.
class Marks extends Control:
	const WIDE := 460.0
	const REASONS := 7
	var _review: Review

	func _init(review_: Review) -> void:
		_review = review_
		custom_minimum_size = Vector2(WIDE, 610)

	func _draw() -> void:
		var total: float = _review.trial.marks if _review.trial else _review.score.total
		var w := Ui.write(self, Vector2(-6, 118), str(roundi(total)), 140, Ui.TEXT, 0.0, Ui.bold)
		Ui.write(self, Vector2(w + 8, 118), "/ 100", 26, Ui.DIM)
		if _review.best:
			Glyph.draw(self, "camera" if _review.strict else "star", Vector2(w + 28, 62), 40, Ui.AMBER)
		var y := 178.0
		if _review.trial:
			_draw_faults(y)
			return
		for part: Array in PARTS:
			var got: float = _review.score[part[1]]
			Ui.write(self, Vector2(0, y + 7), Words.say(part[0]), 19, Ui.DIM)
			Ui.bar(self, Rect2(118, y - 4, WIDE - 208, 9), got / part[2], Ui.level(got / part[2], 0.75, 0.5))
			Ui.write(self, Vector2(WIDE - 30, y + 7), str(roundi(got)), 21, Ui.TEXT, 1.0, Ui.bold)
			Ui.write(self, Vector2(WIDE, y + 7), str(part[2]), 14, Ui.FAINT, 1.0)
			y += 40.0
		y += 22.0
		for l: Dictionary in _review.reasons().slice(0, REASONS):
			Ui.write(self, Vector2(34, y), "−%d" % roundi(l.points), 20, Ui.DANGER, 1.0, Ui.bold)
			Ui.write(self, Vector2(48, y), Words.say("loss_" + l.what) + (" ×%d" % l.count if l.count > 1 else ""), 19)
			y += 34.0

	func _draw_faults(y: float) -> void:
		var counts := {}
		for f: String in _review.trial.faults:
			counts[f] = counts.get(f, 0) + 1
		for f: String in counts:
			Ui.write(self, Vector2(0, y), Words.say("exam_" + f), 20)
			Ui.write(self, Vector2(WIDE, y), "×%d" % counts[f], 20, Ui.AMBER, 1.0, Ui.bold)
			y += 38.0


## A line per person from the start to the end, coloured by how far help had come.
class Times extends Control:
	const WIDE := 1010.0
	const NAMES := 190.0
	const LINE := 66.0
	var _review: Review

	func _init(review_: Review) -> void:
		_review = review_
		custom_minimum_size = Vector2(WIDE, 610)

	func _x(time: float) -> float:
		return NAMES + (WIDE - NAMES - 20.0) * time / _review.end

	func _draw() -> void:
		var bottom := 40.0 + _review.people.size() * LINE
		var every := 60.0 if _review.end < 400.0 else (120.0 if _review.end < 900.0 else 300.0)
		for i in floori(_review.end / every) + 1:
			var x := _x(i * every)
			draw_line(Vector2(x, 26), Vector2(x, bottom - 8), Color(1, 1, 1, 0.10), 1.0)
			Ui.write(self, Vector2(x, 16), Ui.clock(i * every), 15, Ui.DIM, 0.5)
		var y := 40.0 + LINE * 0.5
		for p in _review.people:
			_draw_person(y, p)
			y += LINE
		_draw_key(bottom + 24.0)

	func _draw_person(y: float, p: Dictionary) -> void:
		var found: bool = not p.steps.is_empty()
		Ui.write(self, Vector2(0, y + 1), Words.pick(p.name), 19, Ui.TEXT if found else Ui.DANGER, 0.0, Ui.bold)
		Ui.write(self, Vector2(0, y + 22), Words.say("years", { n = int(p.age) }) if found else Words.say("unfound"), 15, Ui.DIM)
		var bar := func(from: float, to: float, colour: Color) -> void: draw_rect(Rect2(_x(from), y - 5, maxf(_x(to) - _x(from) - 1.5, 1.0), 10), colour)
		bar.call(0.0, p.steps[0][0] if found else _review.end, Color(1, 1, 1, 0.13))
		for i: int in p.steps.size():
			bar.call(p.steps[i][0], p.steps[i + 1][0] if i + 1 < p.steps.size() else _review.end, TINTS[p.steps[i][1]])
		var last := -100.0
		for s: Array in p.steps:
			var x := maxf(_x(s[0]), last + 25.0)
			last = x
			Glyph.pin(self, ICONS[s[1]], Vector2(x, y), 23, TINTS[s[1]])

	func _draw_key(y: float) -> void:
		var x := NAMES
		for s: String in Review.STAGES:
			Glyph.pin(self, ICONS[s], Vector2(x + 11, y), 20, TINTS[s])
			x += 30.0 + Ui.write(self, Vector2(x + 28, y + 6), Words.say("stage_" + s), 16, Ui.DIM) + 24.0
