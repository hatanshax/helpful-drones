class_name Markers extends Part
## Places in the world, shown where they are.

## What the mouse can hit, nearest first: `at` on screen, `kind` and `id`.
var _spots: Array[Dictionary] = []
var _camera: Camera3D
## Parts of the screen that are for reading.
var covered: Array[Rect2] = []


func _draw() -> void:
	_spots.clear()
	_camera = get_viewport().get_camera_3d()
	var b := board()
	var u := desk.deck.mine()
	if b.is_empty() or u.is_empty() or _camera == null:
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
		if i != desk.deck.unit:
			_mark(_unit(i), b.units[i].model, Ui.OWN, u, "unit", i)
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
	if _camera.is_position_behind(at) or Enu.distance(u.at, Enu.back(at)) < 3.0:
		return
	var v := _camera.unproject_position(at)
	var r := 13.0 + 3.0 * pulse()
	var diamond := PackedVector2Array([v + Vector2(0, -r), v + Vector2(r, 0), v + Vector2(0, r), v + Vector2(-r, 0), v + Vector2(0, -r)])
	draw_polyline(diamond, Color(Ui.INK, 0.5), 6.0, true)
	draw_polyline(diamond, Ui.ACCENT, 3.0, true)


func _unit(i: int) -> Vector3:
	var units: Array = desk.deck.frame.get("units", [])
	return (units[i].pose.origin if i < units.size() else Enu.point(board().units[i].at)) + Vector3.UP * 0.9


func _ground(p: Array) -> Vector3:
	var at := Enu.point(p)
	at.y = maxf(desk.world.ground.height(at), desk.world.water.level(at)) + 1.2
	return at


func _mark(at: Vector3, sign_: String, colour: Color, u: Dictionary, kind: String, id: Variant, strong := false) -> void:
	if _camera.is_position_behind(at):
		return
	var v := _camera.unproject_position(at)
	if not Rect2(Vector2.ZERO, size).grow(20.0).has_point(v) or covered.any(func(r: Rect2) -> bool: return r.has_point(v)):
		return
	var far := Enu.distance(u.at, Enu.back(at))
	# Faint in front of one's nose, so as not to cover what it stands for.
	var show := clampf((_camera.global_position.distance_to(at) - 3.0) / 6.0, 0.25, 0.95)
	var s := (30.0 if strong else 23.0) * (1.0 if kind else 0.88)
	var top := v - Vector2(0, s * 0.5 + 8.0)
	draw_line(top + Vector2(0, s * 0.5), v, Color(colour, show * 0.8), 2.0, true)
	Glyph.pin(self, sign_, top, s, Color(colour, show))
	if far > 25.0 or strong:
		Ui.cast(self, top + Vector2(0, -s * 0.5 - 6.0), Ui.metres(far), 14, Color(Ui.TEXT, show * 0.9), 0.5)
	if kind:
		_spots.append({ at = top, kind = kind, id = id })


## What lies under a point of the screen: `kind` and `id`, or nothing.
func under(p: Vector2) -> Dictionary:
	for i in range(_spots.size() - 1, -1, -1):
		if _spots[i].at.distance_to(p) < 20.0:
			return _spots[i]
	return {}
