class_name Markers extends Part
## Places in the world, shown where they are.

## From the middle of a vehicle to clear of its nose, m.
const LENGTHS := { hexa = 1.1, quad = 0.8, crawler = 0.7, boat = 2.1 }

## What the mouse can hit, nearest first: `at` on screen, `kind` and `id`.
var _spots: Array[Dictionary] = []
var _camera: Camera3D
var _off := Vector3.ZERO
## Parts of the screen that are for reading.
var covered: Array[Rect2] = []


func _draw() -> void:
	_spots.clear()
	_camera = get_viewport().get_camera_3d()
	var b := board()
	var u := desk.deck.mine()
	if b.is_empty() or u.is_empty() or _camera == null:
		return
	# Every place on the map is shown where the vehicle that takes the picture has to think it is.
	_off = desk.rig.off()
	if desk.deck.by_eye() or desk.rig.is_through() and not Feed.arrives(desk.deck.seer()):
		if desk.deck.by_eye():
			_draw_aim(u)
		return
	if Enu.distance(u.at, u.home) > 12.0:
		_mark(Enu.point(u.home) + Vector3.UP, "home", Ui.TEXT, u, "", "")
	for p: Array in b.landings:
		_mark(_ground(p), "landing", Ui.TEXT, u, "", "")
	for c: Dictionary in b.calls:
		_mark(_ground(c.at) + Vector3.UP * 3.0, "call", Ui.AMBER, u, "", "")
	for c: Dictionary in b.clues:
		# In the picture it has its brackets.
		if b.time - c.time > 1.0:
			_mark(Enu.point(c.at) + Vector3.UP, "clue", Ui.AMBER, u, "", "")
	for r: Dictionary in b.reports:
		if r.mark != "person":
			_mark(Enu.point(r.at) + Vector3.UP * 0.8, icon(r), Ui.AMBER, u, "report", r.id)
		elif r.person == null:
			_mark(Enu.point(r.at) + Vector3.UP * 1.4, icon(r), Ui.DIM, u, "report", r.id)
	for h: Dictionary in b.blaze.hot if b.blaze else []:
		_mark(Enu.point(h.at), "fire", Ui.DANGER, u, "", "")
	for i in b.units.size():
		if i != desk.deck.source:
			var mine: bool = i == desk.deck.unit
			_mark(_unit(i) + Vector3.UP * 0.9, b.units[i].model, Ui.OWN if mine else Ui.MATE, u, "unit", i, mine)
	if desk.deck.source != desk.deck.unit:
		_draw_nose(u)
	for p: Dictionary in desk.roster.people():
		if p.stage != "safe":
			_mark(Enu.point(p.at) + Vector3.UP * 1.9, "person", Ui.TAGS.get(p.tag, Ui.TEXT), u, "person", p.id, desk.focus == p.id)
	if b.visitor:
		_mark(Enu.point(b.visitor) + Vector3.UP * 4.0, "helicopter", Ui.DANGER, u, "", "")
	_draw_aim(u)


## Where the next step leads.
func _draw_aim(u: Dictionary) -> void:
	if desk.adviser.aim == null or not desk.settings.read("hints") or desk.session.coached:
		return
	var at: Vector3 = desk.adviser.aim
	if _camera.is_position_behind(at - _off) or Enu.distance(u.at, Enu.back(at)) < 3.0:
		return
	var v := _camera.unproject_position(at - _off)
	var r := 13.0 + 3.0 * pulse()
	var diamond := PackedVector2Array([v + Vector2(0, -r), v + Vector2(r, 0), v + Vector2(0, r), v + Vector2(-r, 0), v + Vector2(0, -r)])
	draw_polyline(diamond, Color(Ui.INK, 0.5), 6.0, true)
	draw_polyline(diamond, Ui.ACCENT, 3.0, true)


## Which way the vehicle in hand goes when it is told to go ahead, on the ground beside it as another one sees it.
func _draw_nose(u: Dictionary) -> void:
	var h := deg_to_rad(u.heading)
	var way := Vector3(sin(h), 0.0, -cos(h))
	var aside := Vector3(-way.z, 0.0, way.x)
	var at: Vector3 = _unit(desk.deck.unit) + way * LENGTHS[u.model]
	var shape := PackedVector2Array()
	for p: Vector2 in [Vector2(0.0, -0.09), Vector2(1.0, -0.09), Vector2(1.0, -0.32), Vector2(1.7, 0.0), Vector2(1.0, 0.32), Vector2(1.0, 0.09), Vector2(0.0, 0.09)]:
		var corner: Vector3 = at + way * p.x + aside * p.y
		if _camera.is_position_behind(corner - _off):
			return
		shape.append(_camera.unproject_position(corner - _off))
	var area := 0.0
	for i in shape.size():
		area += shape[i - 1].cross(shape[i])
	# From far away or from the side there is next to nothing left of it.
	if absf(area) < 12.0:
		return
	draw_colored_polygon(shape, Color(Ui.OWN, 0.85))
	shape.append(shape[0])
	draw_polyline(shape, Color(Ui.INK, 0.7), 1.5, true)


## Where a vehicle is: in a picture that was sent, no better than it can tell itself.
func _unit(i: int) -> Vector3:
	var units: Array = desk.deck.frame.get("units", [])
	if i >= units.size() or desk.rig.is_through() and board().units[i].control <= 0.0:
		return Enu.point(board().units[i].at)
	return units[i].pose.origin + (units[i].error if desk.rig.is_through() else Vector3.ZERO)


func _ground(p: Array) -> Vector3:
	var at := Enu.point(p)
	at.y = maxf(desk.world.ground.height(at), desk.world.water.level(at)) + 1.2
	return at


func _mark(at: Vector3, sign_: String, colour: Color, u: Dictionary, kind: String, id: Variant, strong := false) -> void:
	if _camera.is_position_behind(at - _off):
		return
	var v := _camera.unproject_position(at - _off)
	if not Rect2(Vector2.ZERO, size).grow(20.0).has_point(v) or covered.any(func(r: Rect2) -> bool: return r.has_point(v)):
		return
	var far := Enu.distance(u.at, Enu.back(at))
	# Faint in front of one's nose, so as not to cover what it stands for.
	var show := clampf((_camera.global_position.distance_to(at) - 3.0) / 6.0, 0.25, 0.95)
	var s := (30.0 if strong else 23.0) * (1.0 if kind else 0.88)
	var top := v - Vector2(0, s * 0.5 + 8.0)
	draw_line(top + Vector2(0, s * 0.5), v, Color(colour, show * 0.8), 2.0, true)
	Glyph.pin(self, sign_, top, s, Color(colour, show))
	if far > 25.0 or strong and far > 1.0:
		Ui.cast(self, top + Vector2(0, -s * 0.5 - 6.0), Ui.metres(far), 14, Color(Ui.TEXT, show * 0.9), 0.5)
	if kind:
		_spots.append({ at = top, kind = kind, id = id })


## What lies under a point of the screen: `kind` and `id`, or nothing.
func under(p: Vector2) -> Dictionary:
	for i in range(_spots.size() - 1, -1, -1):
		if _spots[i].at.distance_to(p) < 20.0:
			return _spots[i]
	return {}
