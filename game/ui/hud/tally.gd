class_name Tally extends Part
## The marks still left in a test, and its parts.

const LINE := 40.0


func _draw() -> void:
	var now := desk.lesson.now
	if now.is_empty():
		return
	var many: int = now.parts.size() if now.parts.size() > 1 else 0
	Ui.panel(self, Rect2(0, 0, size.x, 84 + many * LINE + (10 if many else 0)))
	var room: float = (now.marks - now.pass) / maxf(100.0 - now.pass, 1.0)
	var w := Ui.write(self, Vector2(18, 62), str(roundi(now.marks)), 58, Ui.DANGER if room < 0.0 else (Ui.AMBER if room < 0.35 else Ui.TEXT), 0.0, Ui.bold)
	Ui.write(self, Vector2(26 + w, 62), "/ 100", 19, Ui.DIM)
	Ui.write(self, Vector2(size.x - 18, 62), Words.say("pass_mark", { n = int(now.pass) }), 19, Ui.DIM, 1.0)
	for i in many:
		var y := 84.0 + i * LINE
		var done: bool = i < now.part or now.verdict == "passed"
		var here: bool = i == now.part and not done
		if here:
			draw_rect(Rect2(0, y + 5, 4, LINE - 10), Ui.ACCENT)
		if done:
			Glyph.draw(self, "check", Vector2(26, y + LINE * 0.5), 20, Ui.GOOD)
		Ui.write(self, Vector2(48, y + 26), Ui.fit(Words.pick(now.parts[i]), 18, size.x - 130), 18, Ui.TEXT if here else Ui.DIM, 0.0, Ui.bold if here else Ui.plain)
		if here:
			Ui.write(self, Vector2(size.x - 18, y + 26), "%d / %d" % [now.leg + 1, now.legs], 16, Ui.DIM, 1.0)
