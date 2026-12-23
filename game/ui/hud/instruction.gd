class_name Instruction extends Part
## What the examiner asks for, and how much of it is done.

const WIDE := 820.0
const TYPE := 23
const LINE := 34.0


func _draw() -> void:
	var now := desk.lesson.now
	if not desk.lesson.is_on() or now.say == null:
		return
	var text := Ui.wrap(Bindings.fill(Words.pick(now.say), desk.deck.pad), TYPE, WIDE)
	var w := 0.0
	for t in text:
		w = maxf(w, Ui.wide(t, TYPE, Ui.bold))
	var high := text.size() * LINE + 22.0
	var from := Vector2((size.x - w - 92.0) * 0.5, size.y - high)
	Ui.panel(self, Rect2(from, Vector2(w + 92.0, high)), Color(Ui.INK, 0.80), 10)
	var middle := from + Vector2(38, high * 0.5)
	draw_arc(middle, 15.0, 0.0, TAU, 48, Color(1, 1, 1, 0.18), 5.0, true)
	if now.progress > 0.01:
		draw_arc(middle, 15.0, -PI * 0.5, TAU * minf(now.progress, 1.0) - PI * 0.5, 48, Ui.ACCENT, 5.0, true)
	for i in text.size():
		Ui.write(self, from + Vector2(70, 36 + i * LINE), text[i], TYPE, Ui.TEXT, 0.0, Ui.bold)
