class_name Compass extends Part
## Which way one looks, in which direction things lie, and where the vehicle in hand has its nose.

## Degrees from end to end.
const SPAN := 120.0
const LETTERS := [["北", "N"], ["北東", "NE"], ["東", "E"], ["南東", "SE"], ["南", "S"], ["南西", "SW"], ["西", "W"], ["北西", "NW"]]
const PINS := 58.0
## Whoever pushes ahead with the picture turned further aside than this does not see where that leads, degrees.
const ASIDE := 12.0

var _now := 0.0
## Where the picture is taken from.
var _from := []


func _draw() -> void:
	var u := desk.deck.mine()
	if u.is_empty() or desk.deck.by_eye():
		return
	_now = desk.rig.heading()
	var box := _box()
	for i in range(ceili((_now - SPAN * 0.5) / 5.0), floori((_now + SPAN * 0.5) / 5.0) + 1):
		var x := _x(i * 5.0)
		var tint := Color(Ui.TEXT, _fade(x))
		var tick := posmod(i, 72)
		if tick % 9 == 0:
			var major := tick % 18 == 0
			if x < box.position.x - 14.0 or x > box.end.x + 14.0:
				Ui.cast(self, Vector2(x, 26), Words.pick(LETTERS[tick / 9]), 21 if major else 16, tint, 0.5, Ui.bold)
		var long := 9.0 if tick % 3 == 0 else 5.0
		draw_line(Vector2(x, 36), Vector2(x, 36 + long), Color(Ui.INK, 0.45 * tint.a), 4.0)
		draw_line(Vector2(x, 36), Vector2(x, 36 + long), tint, 2.0)
	Ui.panel(self, box, Ui.SOLID, 6)
	Ui.write(self, Vector2(size.x * 0.5, 25), "%03d°" % posmod(roundi(_now), 360), 19, Ui.TEXT, 0.5, Ui.bold)
	if box.size.x > 64.0:
		var seer := desk.deck.seer()
		var colour := Ui.OWN if desk.deck.source == desk.deck.unit else Ui.TEXT
		Glyph.draw(self, seer.model, box.position + Vector2(18, 14), 22, colour)
		Ui.write(self, box.position + Vector2(34, 22), _name(seer), 21, colour, 0.0, Ui.bold)
	_from = desk.rig.place()
	_draw_pins(board(), u)
	if desk.rig.is_through():
		_draw_nose(u)


## Round the bearing, which stays in the middle, and in front of it whose picture this is, if it could be another's.
func _box() -> Rect2:
	var mid := size.x * 0.5
	var lead := 0.0
	if desk.rig.is_through() and board().units.size() > 1:
		lead = Ui.wide(_name(desk.deck.seer()), 21, Ui.bold) + 44.0
	return Rect2(mid - 32.0 - lead, 4, 64.0 + lead, 28)


static func _name(u: Dictionary) -> String:
	return Ui.fit(Words.pick(u.name), 21, 150.0, Ui.bold)


## What the sticks call ahead. In a picture taken to the side, or by another vehicle, that is not where one looks.
func _draw_nose(u: Dictionary) -> void:
	var off := wrapf(u.heading - _now, -180.0, 180.0)
	var beyond := absf(off) > SPAN * 0.5
	var at := Vector2(clampf(_x(_now + off), 14.0, size.x - 14.0), 41.0)
	var big := 1.0 + 0.6 * pulse() if u.hands.x > 0.05 and absf(off) > ASIDE and desk.deck.source == desk.deck.unit else 1.0
	var shape := PackedVector2Array()
	for p: Vector2 in [Vector2(-9, -6), Vector2(9, -6), Vector2(0, 7)]:
		shape.append(at + p.rotated(-signf(off) * PI * 0.5 if beyond else 0.0) * big)
	draw_colored_polygon(shape, Ui.OWN)
	shape.append(shape[0])
	draw_polyline(shape, Color(Ui.INK, 0.8), 1.5, true)


func _draw_pins(b: Dictionary, u: Dictionary) -> void:
	for i in b.units.size():
		if i != desk.deck.source:
			_pin(b.units[i].at, b.units[i].model, Ui.OWN if i == desk.deck.unit else Ui.MATE)
	_pin(u.home, "home", Ui.TEXT)
	for c: Dictionary in b.calls:
		_pin(c.at, "call", Ui.AMBER)
	for c: Dictionary in b.clues:
		_pin(c.at, "clue", Ui.AMBER)
	for p: Dictionary in b.people:
		if p.stage != "safe":
			_pin(p.at, "person", Ui.TAGS.get(p.tag, Ui.TEXT))
	if b.visitor:
		_pin(b.visitor, "helicopter", Ui.DANGER)
	if desk.settings.read("hints") and desk.adviser.aim != null:
		var at := Enu.back(desk.adviser.aim)
		if Enu.distance(u.at, at) > 2.0:
			var x := clampf(_x(_now + wrapf(Enu.bearing(_from, at) - _now, -180.0, 180.0)), 12.0, size.x - 12.0)
			var y := PINS + 21.0
			draw_colored_polygon(PackedVector2Array([Vector2(x, y - 8), Vector2(x + 8, y + 5), Vector2(x - 8, y + 5)]), Ui.ACCENT)
			Ui.cast(self, Vector2(x, y + 22), Ui.metres(Enu.distance(u.at, at)), 15, Ui.TEXT, 0.5)


func _pin(at: Variant, icon: String, colour: Color) -> void:
	var d := Enu.distance(_from, at)
	var off := wrapf(Enu.bearing(_from, at) - _now, -180.0, 180.0)
	if d < 4.0 or absf(off) > SPAN * 0.5:
		return
	var x := _x(_now + off)
	Glyph.pin(self, icon, Vector2(x, PINS), 22, Color(colour, _fade(x)))


func _x(bearing: float) -> float:
	return size.x * (0.5 + (bearing - _now) / SPAN)


func _fade(x: float) -> float:
	return clampf((1.0 - absf(x / size.x * 2.0 - 1.0)) * 5.0, 0.0, 1.0)
