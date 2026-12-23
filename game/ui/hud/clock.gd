class_name Clock extends Part
## Time left, and how fast it runs.

const WIDE := 176.0


func _draw() -> void:
	var b := board()
	if b.is_empty():
		return
	# In a test every part has its own time.
	var test := desk.lesson.now
	var limit: float = test.limit if test else b.limit
	var left: float = test.left if test else maxf(limit - b.time, 0.0)
	var share := left / maxf(limit, 1.0)
	var colour := Ui.level(share, 0.25, 0.1) if share < 0.25 else Ui.TEXT
	var w := Ui.cast(self, Vector2(0, 38), Ui.clock(left), 40, colour, 0.0, Ui.bold)
	if desk.session.speed == 0.0:
		Glyph.cast(self, "pause", Vector2(w + 24, 24), 24)
	elif desk.session.speed != 1.0:
		Ui.cast(self, Vector2(w + 14, 37), "×%s" % String.num(desk.session.speed, 1), 22, Ui.ACCENT, 0.0, Ui.bold)
	Ui.panel(self, Rect2(-1, 49, WIDE + 2, 7), Color(Ui.INK, 0.45), 3)
	Ui.bar(self, Rect2(0, 50, WIDE, 5), share, colour)
