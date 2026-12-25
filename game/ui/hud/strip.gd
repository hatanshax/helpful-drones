class_name Strip extends Part
## The vehicles: the one in hand in full, the others at a glance.

const HIGH := 88.0
const SMALL := 130.0
const LARGE := 724.0
const GAP := 8.0
## Up to where the map reaches.
const MAP := 312.0
## A position that may be further off than this is worth a warning, m.
const DOUBT := 0.35

var _areas: Array[Rect2] = []


func _init(desk_: Desk) -> void:
	super(desk_)
	mouse_filter = MOUSE_FILTER_STOP
	mouse_default_cursor_shape = CURSOR_POINTING_HAND


## Where it begins and ends with so many vehicles on a canvas so wide: in the middle, but clear of the map.
static func reach(many: int, canvas: float) -> Vector2:
	var span := LARGE + (many - 1) * (SMALL + GAP)
	var left := maxf((canvas - span) * 0.5, MAP + GAP)
	return Vector2(left, left + span)


func _draw() -> void:
	_areas.clear()
	var units: Array = board().get("units", [])
	var x := reach(units.size(), get_parent_area_size().x).x - position.x
	for i in units.size():
		var mine := i == desk.deck.unit
		var area := Rect2(x, size.y - HIGH, LARGE if mine else SMALL, HIGH)
		_areas.append(area)
		x += area.size.x + GAP
		if mine:
			_draw_mine(area, units[i])
		else:
			_draw_other(area, units[i], i)


func _draw_other(area: Rect2, u: Dictionary, i: int) -> void:
	var hot := area.has_point(get_local_mouse_position())
	Ui.panel(self, area, Ui.SOLID if hot else Ui.PANEL)
	var at := area.position
	var state := _state(u)
	Glyph.draw(self, u.model, at + Vector2(30, 32), 34, Ui.DANGER if u.harm else Ui.TEXT)
	Ui.write(self, at + Vector2(area.size.x - 12, 27), Bindings.label("next_unit", true) if desk.deck.pad else str(i + 1), 15, Ui.FAINT, 1.0, Ui.bold)
	Ui.write(self, at + Vector2(area.size.x - 12, 50), Ui.fit(Words.pick(u.name), 16, SMALL - 58), 16, Ui.TEXT, 1.0)
	Ui.bar(self, Rect2(at + Vector2(14, 66), Vector2(area.size.x - 28, 6)), u.charge, _power(u))
	if i < desk.adviser.waiting.size() and desk.adviser.waiting[i] and not desk.session.coached:
		draw_circle(at + Vector2(50, 14), 5.0, Color(Ui.ACCENT, 0.45 + 0.55 * pulse()), true, -1.0, true)
	elif state[1] != Ui.TEXT and state[1] != Ui.DIM:
		draw_circle(at + Vector2(50, 14), 5.0, state[1], true, -1.0, true)


func _draw_mine(area: Rect2, u: Dictionary) -> void:
	# What obeys the hands while something else fills the screen.
	Ui.panel(self, area, Color(Ui.INK, 0.80), 10, Color(Ui.OWN, 0.9) if desk.deck.source != desk.deck.unit else Color.TRANSPARENT, 2)
	var at := area.position
	var state := _state(u)
	Glyph.draw(self, u.model, at + Vector2(36, 34), 42, Ui.DANGER if u.harm else Ui.OWN)
	Ui.write(self, at + Vector2(68, 30), Words.pick(u.name), 21, Ui.TEXT, 0.0, Ui.bold)
	Ui.write(self, at + Vector2(68, 53), Ui.fit(state[0], 16, 158), 16, state[1])
	var x := at.x + 236.0
	var y := at.y + 30.0
	x += _value(Vector2(x, y), "%.1f" % u.speed, "m/s", 86)
	if "mode" in u:
		x += _value(Vector2(x, y), ("%.1f" if u.height < 9.95 else "%.0f") % u.height, "m", 82, "height")
		x += _wind(Vector2(x, y), u)
	else:
		var lean := rad_to_deg(maxf(absf(u.pitch), absf(u.roll)))
		if u.warmth > 45.0:
			x += _value(Vector2(x, y), str(roundi(u.warmth)), "°C", 82, "thermal", Ui.DANGER if u.warmth > 70.0 else Ui.AMBER)
		elif u.earshot > 0.0 and lean < 15.0:
			# Standing still it hears knocking, so far as everybody else is quiet.
			x += _value(Vector2(x, y), str(roundi(u.earshot)), "m", 82, "ear", Ui.AMBER if u.earshot < 8.0 else Ui.TEXT)
		else:
			x += _value(Vector2(x, y), "%d°" % roundi(lean), "", 82, "tilt", Ui.AMBER if lean > 25.0 else Ui.TEXT)
		if u.aboard > 0:
			x += _value(Vector2(x, y), str(int(u.aboard)), "", 74, "person", Ui.GOOD)
		else:
			x += 74.0
	_home(Vector2(x, y), u)
	_link(at + Vector2(area.size.x - 46, 37), u)
	if u.doubt > DOUBT:
		var w := Ui.write(self, at + Vector2(area.size.x - 62, 30), "±%.1f m" % u.doubt, 15, Ui.AMBER, 1.0)
		Glyph.draw(self, "place", at + Vector2(area.size.x - 74 - w, 25), 19, Ui.AMBER)
	_draw_power(Rect2(at + Vector2(236, 60), Vector2(258, 8)), u)
	if u.control <= 0.0:
		# All this is what was last heard.
		draw_rect(Rect2(at + Vector2(228, 8), area.size - Vector2(288, 16)), Color(Ui.INK, 0.6))
	x = at.x + area.size.x - 26.0
	for item: String in u.cargo:
		Glyph.draw(self, item, Vector2(x, at.y + 63), 23, Ui.TEXT)
		x -= 28.0
	for device: Array in [["thermal", u.camera.thermal], ["lamp", u.lamp], ["speaker", u.speaker], ["hose", u.nozzle != null and (u.nozzle.open or u.nozzle.auto)]]:
		if device[1]:
			Glyph.draw(self, device[0], Vector2(x, at.y + 63), 23, Ui.ACCENT)
			x -= 28.0


func _value(at: Vector2, text: String, unit: String, wide: float, icon := "", colour := Ui.TEXT) -> float:
	var x := at.x
	if icon:
		Glyph.draw(self, icon, at + Vector2(8, -7), 20, Ui.DIM)
		x += 22.0
	x += Ui.write(self, Vector2(x, at.y), text, 21, colour, 0.0, Ui.bold)
	if unit:
		Ui.write(self, Vector2(x + 4, at.y), unit, 14, Ui.DIM)
	return wide


## The bearing that is straight up for this vehicle's arrows. Whoever steers by a camera steers by the nose, wherever the camera looks.
func _ahead(u: Dictionary) -> float:
	return u.heading if desk.rig.is_through() else desk.rig.heading()


## An arrow the way the wind blows, and how hard.
func _wind(at: Vector2, u: Dictionary) -> float:
	var turn := deg_to_rad(u.from + 180.0 - _ahead(u)) - PI * 0.5
	_arrow(at + Vector2(9, -7), turn, 9.0, Ui.AMBER if u.wind > 9.0 else Ui.DIM)
	Ui.write(self, at + Vector2(24, 0), "%d" % roundi(u.wind), 21, Ui.AMBER if u.wind > 9.0 else Ui.TEXT, 0.0, Ui.bold)
	return 74.0


func _home(at: Vector2, u: Dictionary) -> void:
	var d := Enu.distance(u.at, u.home)
	Glyph.draw(self, "home", at + Vector2(9, -7), 20, Ui.DIM)
	var w := Ui.write(self, at + Vector2(24, 0), str(roundi(d)), 21, Ui.TEXT, 0.0, Ui.bold)
	w += Ui.write(self, at + Vector2(28 + w, 0), "m", 14, Ui.DIM)
	if d > 5.0:
		_arrow(at + Vector2(46 + w, -7), deg_to_rad(Enu.bearing(u.at, u.home) - _ahead(u)) - PI * 0.5, 9.0, Ui.DIM)


func _arrow(middle: Vector2, turn: float, long: float, colour: Color) -> void:
	var points := PackedVector2Array()
	for p: Vector2 in [Vector2(1.0, 0.0), Vector2(-0.8, 0.7), Vector2(-0.4, 0.0), Vector2(-0.8, -0.7)]:
		points.append(middle + (p * long).rotated(turn))
	draw_colored_polygon(points, colour)


func _link(at: Vector2, u: Dictionary) -> void:
	var bars := ceili(clampf(u.video, 0.0, 1.0) * 4.0 - 0.1)
	var colour := Ui.DANGER if bars < 2 else (Ui.AMBER if bars < 3 else Ui.TEXT)
	for i in 4:
		var h := 6.0 + i * 5.0
		draw_rect(Rect2(at + Vector2(i * 8.0, -h), Vector2(5, h)), colour if i < bars else Color(1, 1, 1, 0.18))


## How full, at what mark it has to set out for home, and for how long it lasts.
func _draw_power(rect: Rect2, u: Dictionary) -> void:
	var colour := _power(u)
	Ui.write(self, rect.position + Vector2(-12, 10), "%d%%" % roundi(u.charge * 100.0), 17, colour, 1.0, Ui.bold)
	Ui.bar(self, rect, u.charge, colour)
	if u.left < 5400.0:
		if u.back > 1.0:
			var tick := rect.position.x + rect.size.x * clampf(u.bingo, 0.0, 1.0)
			draw_rect(Rect2(tick - 1.5, rect.position.y - 5, 3, rect.size.y + 10), Ui.TEXT)
		Ui.write(self, rect.position + Vector2(rect.size.x + 12, 10), Words.say("minutes", { n = floori(u.left / 60.0) }), 16, Ui.TEXT)


static func _power(u: Dictionary) -> Color:
	if u.charge < 0.15 or u.left < u.back * 1.25 + 30.0:
		return Ui.DANGER
	return Ui.AMBER if u.charge < 0.3 or u.left < u.back * 1.8 + 60.0 else Ui.GOOD


func _state(u: Dictionary) -> Array:
	if u.harm != null:
		return [Words.say("mode_harmed"), Ui.DANGER]
	if u.control <= 0.0:
		return ["%s %s" % [Words.say("mode_lost"), Ui.clock(u.silent)], Ui.DANGER]
	if u.service != null:
		return ["%s %s" % [Words.say("mode_service"), Ui.clock(u.service)], Ui.AMBER]
	if u.remote:
		return [Words.say("mode_remote"), Ui.OWN]
	var doing: String = u.mode if "mode" in u else u.course
	if doing == "hold" and desk.lesson.is_on():
		doing = "manual"
	if doing == "manual" and u.speed < 0.05 or ("mode" in u and not u.flying and doing in ["off", "hold", "land"]):
		return [Words.say("mode_ready"), Ui.DIM]
	return [Words.say("mode_" + doing), Ui.AMBER if u.duty != null or doing == "attitude" else Ui.DIM]


func _has_point(p: Vector2) -> bool:
	return _areas.any(func(a: Rect2) -> bool: return a.has_point(p))


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		for i in _areas.size():
			if _areas[i].has_point(event.position):
				desk.deck.unit = i
		accept_event()
