class_name Compass extends Part
## Which way one looks, and in which direction things lie.

## Degrees from end to end.
const SPAN := 120.0
const LETTERS := [["北", "N"], ["北東", "NE"], ["東", "E"], ["南東", "SE"], ["南", "S"], ["南西", "SW"], ["西", "W"], ["北西", "NW"]]
const PINS := 58.0

var _now := 0.0


func _draw() -> void:
	var u := desk.deck.mine()
	if u.is_empty():
		return
	_now = desk.rig.heading()
	for i in range(ceili((_now - SPAN * 0.5) / 5.0), floori((_now + SPAN * 0.5) / 5.0) + 1):
		var x := _x(i * 5.0)
		var tint := Color(Ui.TEXT, _fade(x))
		var tick := posmod(i, 72)
		if tick % 9 == 0:
			var major := tick % 18 == 0
			if absf(x - size.x * 0.5) > 46.0:
				Ui.cast(self, Vector2(x, 26), Words.pick(LETTERS[tick / 9]), 21 if major else 16, tint, 0.5, Ui.bold)
		var long := 9.0 if tick % 3 == 0 else 5.0
		draw_line(Vector2(x, 36), Vector2(x, 36 + long), Color(Ui.INK, 0.45 * tint.a), 4.0)
		draw_line(Vector2(x, 36), Vector2(x, 36 + long), tint, 2.0)
	var mid := size.x * 0.5
	Ui.panel(self, Rect2(mid - 32, 4, 64, 28), Ui.SOLID, 6)
	Ui.write(self, Vector2(mid, 25), "%03d°" % posmod(roundi(_now), 360), 19, Ui.TEXT, 0.5, Ui.bold)
	_draw_pins(board(), u)


func _draw_pins(b: Dictionary, u: Dictionary) -> void:
	for i in b.units.size():
		if i != desk.deck.unit:
			_pin(u, b.units[i].at, b.units[i].model, Ui.OWN)
	_pin(u, u.home, "home", Ui.TEXT)
	for c: Dictionary in b.calls:
		_pin(u, c.at, "call", Ui.AMBER)
	for c: Dictionary in b.clues:
		_pin(u, c.at, "clue", Ui.AMBER)
	for p: Dictionary in b.people:
		if p.stage != "safe":
			_pin(u, p.at, "person", Ui.TAGS.get(p.tag, Ui.TEXT))
	if b.visitor:
		_pin(u, b.visitor, "helicopter", Ui.DANGER)
	if desk.settings.read("hints") and desk.adviser.aim != null:
		var at := Enu.back(desk.adviser.aim)
		if Enu.distance(u.at, at) > 2.0:
			var x := clampf(_x(_now + wrapf(Enu.bearing(u.at, at) - _now, -180.0, 180.0)), 12.0, size.x - 12.0)
			var y := PINS + 21.0
			draw_colored_polygon(PackedVector2Array([Vector2(x, y - 8), Vector2(x + 8, y + 5), Vector2(x - 8, y + 5)]), Ui.ACCENT)
			Ui.cast(self, Vector2(x, y + 22), Ui.metres(Enu.distance(u.at, at)), 15, Ui.TEXT, 0.5)


func _pin(u: Dictionary, at: Variant, icon: String, colour: Color) -> void:
	var d := Enu.distance(u.at, at)
	var off := wrapf(Enu.bearing(u.at, at) - _now, -180.0, 180.0)
	if d < 4.0 or absf(off) > SPAN * 0.5:
		return
	var x := _x(_now + off)
	Glyph.pin(self, icon, Vector2(x, PINS), 22, Color(colour, _fade(x)))


func _x(bearing: float) -> float:
	return size.x * (0.5 + (bearing - _now) / SPAN)


func _fade(x: float) -> float:
	return clampf((1.0 - absf(x / size.x * 2.0 - 1.0)) * 5.0, 0.0, 1.0)
