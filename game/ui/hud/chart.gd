class_name Chart extends Part
## The shared map: small in the corner, round the vehicle whose picture it is and turned the way that looks, or large on request,
## north up.

## Somebody clicked on a place (Godot's axes), at this point of the screen.
signal pointed(place: Vector3, screen: Vector2)
signal picked_person(id: String, screen: Vector2)
signal picked_unit(index: int)

const SHADER := preload("map.gdshader")

## Whether it can be moved, shows names, and stays where it was put.
var large := false
## Middle of the picture, metres east and north, and metres from there to the upper edge.
var centre := Vector2.ZERO
var reach := 95.0
## The bearing that is up, radians.
var up := 0.0

var _land := ColorRect.new()
## The houses, in metres east and north: drawn once, and moved with the rest.
var _town := Node2D.new()
var _over := Control.new()
var _material := ShaderMaterial.new()
var _twin: ImageTexture
var _press := Vector2.INF
var _moved := false
var _scenery := {}
var _ruins := []
## What marks and names cover already.
var _taken: Array[Rect2] = []


func _init(desk_: Desk, large_ := false) -> void:
	super(desk_)
	large = large_
	mouse_filter = MOUSE_FILTER_STOP
	clip_contents = true
	_material.shader = SHADER
	_land.material = _material
	_land.set_anchors_preset(PRESET_FULL_RECT)
	_land.mouse_filter = MOUSE_FILTER_IGNORE
	_over.set_anchors_preset(PRESET_FULL_RECT)
	_over.mouse_filter = MOUSE_FILTER_IGNORE
	_town.draw.connect(_draw_town)
	_over.draw.connect(_draw_over)
	add_child(_land)
	add_child(_town)
	add_child(_over)
	pause = 0.05


func open(scenery: Dictionary) -> void:
	_scenery = scenery
	_twin = null
	_ruins = []
	_town.queue_redraw()
	var g: Dictionary = scenery.ground
	var world := desk.world
	# The land as it was surveyed: what has changed since shows where somebody has looked.
	var surveyed := ImageTexture.create_from_image(Image.create_from_data(g.nx, g.ny, false, Image.FORMAT_RF, g.before.to_byte_array()))
	var grown := ImageTexture.create_from_image(Image.create_from_data(g.nx, g.ny, false, Image.FORMAT_R8, scenery.grown))
	for picture: Array in [["heights", surveyed], ["kinds", world.ground.kinds], ["paint", world.ground.paint], ["woods", grown], ["water", null], ["twin", null]]:
		_material.set_shader_parameter(picture[0], picture[1])
	_material.set_shader_parameter("land", Vector4(g.origin.x - g.cell * 0.5, g.origin.y - g.cell * 0.5, g.nx * g.cell, g.ny * g.cell))
	var t: Dictionary = scenery.twin
	_material.set_shader_parameter("survey", Vector4(t.origin.x, t.origin.y, t.nx * t.cell, t.ny * t.cell))
	if "water" in scenery:
		var w: Dictionary = scenery.water
		_material.set_shader_parameter("pool", Vector4(w.origin.x, w.origin.y, w.nx * w.cell, w.ny * w.cell))
	_frame()


## Begins with everything the mission is about in the picture, or, when small, as close as that allows.
func _frame() -> void:
	var s: Dictionary = _scenery.scenario
	var places: Array = [s.base] + s.landings + s.units.map(func(u: Dictionary) -> Array: return u.at)
	for sector: Dictionary in s.sectors:
		places.append_array(sector.outline)
	var points := PackedVector2Array(places.map(Enu.flat))
	for part: Array in _scenery.course:
		for leg: PackedVector3Array in part:
			for p in leg:
				points.append(Enu.flat(Enu.back(p)))
	var box := _bounds(points)
	reach = clampf(maxf(box.size.y, box.size.x * size.y / maxf(size.x, 1.0)) * 0.6, 60.0, 300.0)
	centre = box.get_center()
	if not large:
		reach = clampf(reach * 0.6, 40.0, 95.0)


func picture(pictures: Dictionary) -> void:
	if "twin" in pictures:
		var t: Dictionary = _scenery.twin
		var image := Image.create_from_data(t.nx, t.ny, false, Image.FORMAT_RGBA8, pictures.twin)
		if _twin:
			_twin.update(image)
		else:
			_twin = ImageTexture.create_from_image(image)
			_material.set_shader_parameter("twin", _twin)
	if "water" in pictures:
		_material.set_shader_parameter("water", desk.world.water.picture)


## From metres east and north to this picture.
func _fit() -> Transform2D:
	var scale_ := size.y * 0.5 / reach
	return Transform2D(-up, Vector2(scale_, -scale_), 0.0, size * 0.5) * Transform2D(0.0, -centre)


func on_screen(p: Vector2) -> Vector2:
	return _fit() * p


func in_world(v: Vector2) -> Vector2:
	return _fit().affine_inverse() * v


func _process(delta: float) -> void:
	if not large and is_visible_in_tree():
		var turn := angle_difference(up, _way())
		if absf(turn) > 0.003:
			# Everything on it may wait a little, but it turns as smoothly as the picture.
			up += turn * (1.0 - exp(-delta * 14.0))
			_wait = 0.0
	super(delta)


## The way the picture looks. While a camera goes round and round, that is where its vehicle has its nose.
func _way() -> float:
	var u := desk.deck.seer()
	var circling: bool = desk.rig.is_through() and u and u.camera.pan != 0.0
	return deg_to_rad(u.heading if circling else desk.rig.heading())


func _draw() -> void:
	var u := desk.deck.seer()
	if u and not large:
		centre = centre.lerp(Enu.flat(u.at), 0.35)
	_material.set_shader_parameter("size", size)
	_material.set_shader_parameter("up", Vector2.from_angle(up))
	_material.set_shader_parameter("centre", centre)
	_material.set_shader_parameter("span", Vector2(size.x / size.y, 1.0) * reach * 2.0)
	_town.transform = _fit()
	var ruins: Array = board().get("ruins", []).map(func(r: Dictionary) -> String: return r.id)
	if ruins != _ruins:
		_ruins = ruins
		_town.queue_redraw()
	_over.queue_redraw()


func _draw_town() -> void:
	for h: Dictionary in _scenery.get("buildings", []):
		_town.draw_colored_polygon(PackedVector2Array(h.outline.map(Enu.flat)), Color(Ui.ACCENT, 0.75) if h.id in _ruins else Color(0.62, 0.67, 0.69, 0.9))


func _draw_over() -> void:
	var b := board()
	if b.is_empty() or _scenery.is_empty():
		return
	_taken.clear()
	_draw_sectors(b)
	if b.blaze:
		_draw_blaze(b.blaze)
	for c: Dictionary in b.crews:
		_draw_way(c.path, c.at, Ui.GOOD, 2.0)
	for i in b.units.size():
		_draw_way(b.units[i].route, b.units[i].at, Color(Ui.OWN, 1.0 if i == desk.deck.unit else 0.45), 2.0)
	_draw_view()
	for u: Dictionary in b.units:
		if u.earshot > 1.0:
			_over.draw_circle(on_screen(Enu.flat(u.at)), u.earshot * size.y * 0.5 / reach, Color(Ui.AMBER, 0.75), false, 1.5, true)
	for r: Dictionary in b.ruins:
		if not r.listened:
			_pin("ear", r.at, 18, Ui.AMBER)
	_pin("home", b.base, 20, Ui.TEXT)
	for p: Array in b.landings:
		_pin("landing", p, 18, Ui.TEXT)
	for c: Dictionary in b.calls:
		_pin("call", c.at, 20, Ui.AMBER)
	for c: Dictionary in b.clues:
		_pin("clue", c.at, 18, Ui.AMBER)
	for r: Dictionary in b.reports:
		if r.person == null:
			_pin(icon(r), r.at, 20, Ui.DIM if r.mark == "person" else Ui.AMBER)
	var waiting := desk.roster.people().filter(func(p: Dictionary) -> bool: return p.stage != "safe")
	for p: Dictionary in waiting:
		_pin("person", p.at, 22, Ui.TAGS.get(p.tag, Ui.TEXT))
	for c: Dictionary in b.crews:
		_pin("crew", c.at, 20, Ui.GOOD if c.work.is != "hurt" else Ui.DANGER)
	if b.visitor:
		_pin("helicopter", b.visitor, 24, Ui.DANGER)
	for i in b.units.size():
		_draw_unit(b.units[i], i == desk.deck.unit)
	if not large:
		_draw_north()
		return
	# Whom it is about first; what finds no room is left out.
	for p: Dictionary in waiting:
		_name(Words.who(p), p.at, 16, Ui.TEXT, true)
	for i in b.units.size():
		_name(Words.pick(b.units[i].name), b.units[i].at, 15, Ui.OWN if i == desk.deck.unit else Ui.DIM, i == desk.deck.unit)
	for s: Dictionary in b.sectors:
		_name_sector(s)
	Ui.cast(_over, Vector2(size.x - 26, 34), "N", 20, Ui.TEXT, 0.5, Ui.bold)
	_over.draw_line(Vector2(size.x - 26, 42), Vector2(size.x - 26, 62), Ui.TEXT, 2.0, true)
	var step := 50.0 if reach < 160.0 else 100.0
	var wide := step * size.y * 0.5 / reach
	_over.draw_polyline(PackedVector2Array([Vector2(20, size.y - 28), Vector2(20, size.y - 20), Vector2(20 + wide, size.y - 20), Vector2(20 + wide, size.y - 28)]), Ui.TEXT, 2.0, true)
	Ui.cast(_over, Vector2(20 + wide * 0.5, size.y - 30), Ui.metres(step), 15, Ui.TEXT, 0.5)


## Where north is while something else is up: at the edge, over there.
func _draw_north() -> void:
	var way := Vector2.UP.rotated(-up)
	var room := size * 0.5 - Vector2(14, 14)
	var at := size * 0.5 + way * minf(room.x / maxf(absf(way.x), 0.001), room.y / maxf(absf(way.y), 0.001))
	Ui.cast(_over, at + Vector2(0, 6), "N", 17, Ui.TEXT, 0.5, Ui.bold)


func _draw_sectors(b: Dictionary) -> void:
	for s: Dictionary in b.sectors:
		var points := _outline(s)
		var done := _done(s)
		if done and not large:
			Glyph.draw(_over, "check", _bounds(points).get_center(), 18, Ui.GOOD)
		points.append(points[0])
		_over.draw_polyline(points, Color(Ui.GOOD, 0.55) if done else Color(1, 1, 1, 0.42), 1.5, true)


func _outline(s: Dictionary) -> PackedVector2Array:
	return PackedVector2Array(s.outline.map(func(p: Array) -> Vector2: return on_screen(Enu.flat(p))))


func _bounds(points: PackedVector2Array) -> Rect2:
	var box := Rect2(points[0], Vector2.ZERO)
	for p in points:
		box = box.expand(p)
	return box


func _done(s: Dictionary) -> bool:
	return s.seen > 0.995


## The name of an area and how much of it has been searched, in it or at its edge.
func _name_sector(s: Dictionary) -> void:
	var name := Words.pick(s.name)
	var share := "%d%%" % floori(s.seen * 100.0) if s.seen > 0.005 and not _done(s) else ""
	var wide := Ui.wide(name, 17, Ui.bold)
	var all := wide + (24.0 if _done(s) else Ui.wide(share, 15) + 8.0 if share else 0.0)
	var box := _bounds(_outline(s))
	var middle := box.get_center()
	for y: float in [middle.y + 6.0, box.position.y + 20.0, box.end.y - 8.0, middle.y - 26.0, middle.y + 38.0, box.position.y - 8.0, box.end.y + 20.0]:
		var at := Vector2(middle.x - all * 0.5, y)
		if _claim(Rect2(at - Vector2(0, 17), Vector2(all, 21))):
			Ui.cast(_over, at, name, 17, Ui.TEXT, 0.0, Ui.bold)
			if share:
				Ui.cast(_over, at + Vector2(wide + 8.0, 0), share, 15, Ui.DIM)
			elif _done(s):
				Glyph.cast(_over, "check", at + Vector2(wide + 14.0, -6), 18, Ui.GOOD)
			return


func _pin(glyph: String, place: Array, wide: float, colour: Color) -> void:
	var at := on_screen(Enu.flat(place))
	Glyph.pin(_over, glyph, at, wide, colour)
	_taken.append(Rect2(at, Vector2.ZERO).grow(wide * 0.5))


## A name beside its mark, on whichever side there is room.
func _name(text: String, place: Array, high: int, colour: Color, always := false) -> void:
	var at := on_screen(Enu.flat(place))
	var wide := Ui.wide(text, high)
	var sides := [Vector2(16, 6), Vector2(-16 - wide, 6), Vector2(-wide * 0.5, 30), Vector2(-wide * 0.5, -18)]
	for i in sides.size() + int(always):
		var to: Vector2 = at + sides[i % sides.size()]
		if i == sides.size() or _claim(Rect2(to - Vector2(0, high), Vector2(wide, high * 1.25))):
			Ui.cast(_over, to, text, high, colour)
			return


## Whether nothing is there yet; from now on something is.
func _claim(box: Rect2) -> bool:
	if not Rect2(Vector2.ZERO, size).encloses(box) or _taken.any(func(t: Rect2) -> bool: return t.intersects(box)):
		return false
	_taken.append(box)
	return true


## The house on fire: which sides have been looked at, and where it burns.
func _draw_blaze(f: Dictionary) -> void:
	for i in 4:
		_over.draw_line(on_screen(Enu.flat(f.outline[i])), on_screen(Enu.flat(f.outline[(i + 1) % 4])), Ui.GOOD if f.sides[i] else Ui.DANGER, 3.5, true)
	for h: Dictionary in f.hot:
		Glyph.pin(_over, "fire", on_screen(Enu.flat(h.at)), 20, Ui.DANGER)


func _draw_way(points: Array, from: Array, colour: Color, width: float) -> void:
	var at := on_screen(Enu.flat(from))
	for p: Array in points:
		var to := on_screen(Enu.flat(p))
		_over.draw_dashed_line(at, to, colour, width, 6.0, true, true)
		at = to
	if points:
		_over.draw_circle(at, 3.5, colour, true, -1.0, true)


## What the camera covers that one looks through, or has in hand.
func _draw_view() -> void:
	var u := desk.deck.seer()
	if u.is_empty() or u.camera.pitch < -1.5:
		return
	var at := on_screen(Enu.flat(u.at))
	var turn: float = deg_to_rad(u.heading) - u.camera.yaw - PI * 0.5 - up
	var half: float = atan(tan(u.camera.fov * 0.5) * 1.78)
	var far := minf(size.y * 0.42, 60.0 * size.y * 0.5 / reach)
	var fan := PackedVector2Array([at])
	var tint := Ui.OWN if desk.deck.source == desk.deck.unit else Ui.MATE
	var tints := PackedColorArray([Color(tint, 0.40)])
	for i in 9:
		fan.append(at + Vector2.from_angle(turn + lerpf(-half, half, i / 8.0)) * far)
		tints.append(Color(tint, 0.0))
	_over.draw_polygon(fan, tints)


func _draw_unit(u: Dictionary, mine: bool) -> void:
	var at := on_screen(Enu.flat(u.at))
	var turn := deg_to_rad(u.heading) - PI / 2 - up
	var long := 13.0 if mine else 10.0
	var shape := PackedVector2Array()
	for p: Vector2 in [Vector2(1.0, 0.0), Vector2(-0.75, 0.72), Vector2(-0.35, 0.0), Vector2(-0.75, -0.72)]:
		shape.append(at + (p * long).rotated(turn))
	var rim := shape.duplicate()
	rim.append(shape[0])
	var colour := Ui.DANGER if u.harm else (Ui.OWN if mine else Ui.MATE)
	if u.control > 0.0:
		_over.draw_colored_polygon(shape, colour)
		_over.draw_polyline(rim, Color(Ui.INK, 0.8), 2.0, true)
	else:
		# There it was when it was last heard.
		_over.draw_polyline(rim, Color(Ui.INK, 0.8), 5.0, true)
		_over.draw_polyline(rim, colour, 2.0, true)
	_taken.append(Rect2(at, Vector2.ZERO).grow(long * 0.8))


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		if event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE]:
			if event.pressed:
				_press = event.position
				_moved = false
			else:
				if not _moved and _press != Vector2.INF:
					_choose(event.position)
				_press = Vector2.INF
			accept_event()
		elif event.pressed and event.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
			var before := in_world(event.position)
			reach = clampf(reach * (0.85 if event.button_index == MOUSE_BUTTON_WHEEL_UP else 1.0 / 0.85), 25.0, 420.0)
			if large:
				centre += before - in_world(event.position)
			accept_event()
	elif event is InputEventMouseMotion and _press != Vector2.INF and large:
		if _moved or event.position.distance_to(_press) > 5.0:
			_moved = true
			centre -= event.relative * Vector2(1, -1) * (reach / (size.y * 0.5))


func _choose(v: Vector2) -> void:
	var b := board()
	if b.is_empty():
		return
	for i in b.units.size():
		if on_screen(Enu.flat(b.units[i].at)).distance_to(v) < 15.0 and i != desk.deck.unit:
			picked_unit.emit(i)
			return
	for p: Dictionary in b.people:
		if p.stage != "safe" and on_screen(Enu.flat(p.at)).distance_to(v) < 15.0:
			picked_person.emit(p.id, get_global_transform() * v)
			return
	var p := in_world(v)
	var place := Vector3(p.x, 0.0, -p.y)
	place.y = maxf(desk.world.ground.height(place), desk.world.water.level(place))
	pointed.emit(place, get_global_transform() * v)
