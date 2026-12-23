class_name Osd extends Part
## What is laid over a transmitted picture: sights, and brackets round what may be a person.

const FEED := preload("../../camera/feed_screen.gdshader")

var _feed := ColorRect.new()
var _material := ShaderMaterial.new()


func _init(desk_: Desk) -> void:
	super(desk_)
	_material.shader = FEED
	_feed.material = _material
	_feed.set_anchors_preset(PRESET_FULL_RECT)
	_feed.mouse_filter = MOUSE_FILTER_IGNORE
	_feed.show_behind_parent = true
	add_child(_feed)
	hide()


func _process(delta: float) -> void:
	super(delta)
	var u := desk.deck.mine()
	visible = desk.rig.is_through() and not u.is_empty()
	if visible:
		tune(_material, u)


## Makes a feed look like that of a vehicle's camera at this moment.
static func tune(material: ShaderMaterial, u: Dictionary) -> void:
	material.set_shader_parameter("thermal", u.camera.thermal)
	material.set_shader_parameter("quality", 0.0 if u.harm else u.video)
	material.set_shader_parameter("zoom", u.camera.zoom)


func _draw() -> void:
	var u := desk.deck.mine()
	if u.is_empty():
		return
	var mid := size * 0.5
	for s: Vector2 in [Vector2.LEFT, Vector2.RIGHT, Vector2.UP, Vector2.DOWN]:
		draw_line(mid + s * 9.0, mid + s * 24.0, Color(Ui.INK, 0.5), 4.0, true)
		draw_line(mid + s * 9.0, mid + s * 24.0, Ui.TEXT, 2.0, true)
	sightings(self, Rect2(Vector2.ZERO, size), u, board())
	_draw_tilt(Vector2(size.x * 0.5 + minf(size.x * 0.24, 420.0), mid.y), u)


## How far the camera looks down, and how much it magnifies.
func _draw_tilt(at: Vector2, u: Dictionary) -> void:
	const HALF := 110.0
	var tilt := rad_to_deg(u.camera.pitch)
	draw_line(at + Vector2(0, -HALF), at + Vector2(0, HALF), Color(Ui.INK, 0.4), 4.0)
	draw_line(at + Vector2(0, -HALF), at + Vector2(0, HALF), Color(Ui.TEXT, 0.7), 1.5)
	for d in range(30, -91, -30):
		var y := remap(d, 30, -90, -HALF, HALF)
		draw_line(at + Vector2(0, y), at + Vector2(7 if d else 12, y), Color(Ui.TEXT, 0.7), 1.5)
	var y := remap(clampf(tilt, -90, 30), 30, -90, -HALF, HALF)
	draw_colored_polygon(PackedVector2Array([at + Vector2(-3, y), at + Vector2(-13, y - 6), at + Vector2(-13, y + 6)]), Ui.TEXT)
	Ui.cast(self, at + Vector2(-20, y + 6), "%d°" % roundi(tilt), 17, Ui.TEXT, 1.0, Ui.bold)
	Ui.cast(self, at + Vector2(0, HALF + 30), "%.1f×" % u.camera.zoom, 20, Ui.TEXT if u.camera.zoom < 1.05 else Ui.ACCENT, 0.5, Ui.bold)


## Brackets in a picture that fills a rectangle.
static func sightings(on: CanvasItem, rect: Rect2, u: Dictionary, b: Dictionary) -> void:
	for s: Dictionary in u.sightings:
		var known: bool = b.reports.any(func(r: Dictionary) -> bool: return r.mark == "person" and Enu.distance(r.at, s.at) < 4.0)
		var box := bracket(rect, s)
		var colour := Color(Ui.GOOD if known else Ui.AMBER, 0.45 + 0.55 * s.confidence)
		var long := minf(minf(box.size.x, box.size.y) * 0.4, 16.0)
		for c: Array in [[box.position, 1, 1], [Vector2(box.end.x, box.position.y), -1, 1], [box.end, -1, -1], [Vector2(box.position.x, box.end.y), 1, -1]]:
			var corner := PackedVector2Array([c[0] + Vector2(long * c[1], 0), c[0], c[0] + Vector2(0, long * c[2])])
			on.draw_polyline(corner, Color(Ui.INK, 0.5 * colour.a), 5.0, true)
			on.draw_polyline(corner, colour, 2.5, true)
		if not known and rect.size.y > 500.0:
			Ui.cast(on, Vector2(box.get_center().x, box.position.y - 9), "%d%%" % roundi(s.confidence * 100.0), 17, colour, 0.5, Ui.bold)


static func bracket(rect: Rect2, s: Dictionary) -> Rect2:
	var half := rect.size.y * 0.5
	var mid := rect.get_center()
	var box := Rect2(mid + Vector2(s.frame[0], -s.frame[3]) * half, Vector2(s.frame[2] - s.frame[0], s.frame[3] - s.frame[1]) * half)
	return box.grow(maxf(5.0, (22.0 - minf(box.size.x, box.size.y)) * 0.5)).intersection(rect)


## The sighting at a point of the picture, in its own coordinates; infinite without one.
static func hit(rect: Rect2, u: Dictionary, p: Vector2) -> Vector2:
	for s: Dictionary in u.sightings:
		if bracket(rect, s).grow(6.0).has_point(p):
			return Vector2((s.frame[0] + s.frame[2]) * 0.5, (s.frame[1] + s.frame[3]) * 0.5)
	return Vector2.INF
