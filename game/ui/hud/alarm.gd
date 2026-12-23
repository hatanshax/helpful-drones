class_name Alarm extends Part
## What everybody has to know at once: shaking, a crewed aircraft, silence, and who flies.

const HIGH := 42.0


func _draw() -> void:
	var b := board()
	if b.is_empty():
		return
	var y := 0.0
	if b.shake != null and b.shake < 25.0:
		y = _bar(y, "shake", Words.say("shaking") if b.shake <= 0.0 else Words.say("wait_shake"), Ui.DANGER, b.shake)
	if b.airspace_closed:
		y = _bar(y, "helicopter", Words.say("airspace_closed"), Ui.DANGER)
	elif b.helicopter != null and b.helicopter > 0.0:
		y = _bar(y, "helicopter", Words.say("wait_helicopter"), Ui.AMBER, b.helicopter)
	if b.quiet > 0.0:
		y = _bar(y, "quiet", Words.say("silence"), Ui.OWN, b.quiet)
	if desk.session.coached:
		_bar(y, "cap", Words.say("demonstration"), Ui.TEXT)


func _bar(y: float, icon: String, text: String, colour: Color, count := 0.0) -> float:
	var digits := Ui.clock(count) if count > 0.0 else ""
	var w := Ui.wide(text, 19, Ui.bold) + 62.0 + (Ui.wide(digits, 21, Ui.bold) + 14.0 if digits else 0.0)
	var area := Rect2((size.x - w) * 0.5, y, w, HIGH)
	var urgent := colour == Ui.DANGER
	var ink := Ui.INK if colour != Ui.TEXT else Ui.TEXT
	var ground := Color(Ui.INK, 0.72) if colour == Ui.TEXT else Color(colour, 0.80 + 0.20 * pulse() if urgent else 0.92)
	if urgent:
		ink = Color.WHITE
	Ui.panel(self, area, ground)
	Glyph.draw(self, icon, area.position + Vector2(26, HIGH * 0.5), 26, ink)
	var x := area.position.x + 46.0
	x += Ui.write(self, Vector2(x, y + 28), text, 19, ink, 0.0, Ui.bold)
	if digits:
		Ui.write(self, Vector2(x + 14, y + 29), digits, 21, ink, 0.0, Ui.bold)
	return y + HIGH + 8.0
