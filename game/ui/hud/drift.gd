class_name Drift extends Part
## How far an aircraft is off its course: seen from above, its nose up, and beside that its height.

const PLAN := preload("drift.gdshader")
## Metres from side to side of the plan, and up and down from the right height.
const ACROSS := 11.0
const RISE := 2.0
## Off the right height by so much costs marks, m.
const LEVEL := 1.0
const TAPE := 62.0

var _plan := ColorRect.new()
var _material := ShaderMaterial.new()


func _init(desk_: Desk) -> void:
	super(desk_)
	_material.shader = PLAN
	_material.set_shader_parameter("across", ACROSS)
	_plan.material = _material
	_plan.mouse_filter = MOUSE_FILTER_IGNORE
	_plan.show_behind_parent = true
	add_child(_plan)
	_plan.set_anchors_preset(PRESET_FULL_RECT)
	_plan.offset_right = -TAPE - 8.0


func _draw() -> void:
	var u := desk.lesson.unit()
	_plan.visible = not u.is_empty() and desk.lesson.is_on()
	if not _plan.visible:
		return
	var now := desk.lesson.now
	_material.set_shader_parameter("room", Enu.flat(now.room) if now.room != null else Vector2.ZERO)
	var way := desk.lesson.path()
	if way.is_empty() and now.from != null:
		way = [Enu.point(now.from)]
	var points := PackedVector2Array()
	for p in way:
		points.append(_seen(Enu.flat(Enu.back(p)) - Enu.flat(u.at), u))
	_material.set_shader_parameter("count", points.size())
	points.resize(66)
	_material.set_shader_parameter("points", points)
	_draw_craft(u, now)
	_draw_height(u, now)


## East and north, turned so that the nose points up the screen.
static func _seen(d: Vector2, u: Dictionary) -> Vector2:
	var h := deg_to_rad(u.heading)
	return Vector2(d.x * cos(h) - d.y * sin(h), -d.x * sin(h) - d.y * cos(h))


func _draw_craft(u: Dictionary, now: Dictionary) -> void:
	var mid := _plan.size * 0.5
	var per := _plan.size.x / ACROSS
	var speed := _seen(Enu.flat(u.velocity), u) * per
	if speed.length() > 3.0:
		draw_line(mid, mid + speed, Ui.OWN, 2.5, true)
		draw_circle(mid + speed, 3.0, Ui.OWN, true, -1.0, true)
	var colour := Ui.TEXT
	if now.room != null and absf(now.off[0]) > now.room[0]:
		colour = Ui.DANGER if absf(now.off[0]) > lerpf(now.room[0], now.room[1], 0.6) else Ui.AMBER
	var shape := PackedVector2Array()
	for p: Vector2 in [Vector2(0, -13), Vector2(9, 10), Vector2(0, 5), Vector2(-9, 10)]:
		shape.append(mid + p)
	draw_colored_polygon(shape, colour)
	shape.append(shape[0])
	draw_polyline(shape, Color(Ui.INK, 0.8), 1.5, true)


## A tape with the right height in its middle.
func _draw_height(u: Dictionary, now: Dictionary) -> void:
	var tape := Rect2(size.x - TAPE, 0, TAPE, size.y)
	Ui.panel(self, tape, Color(Ui.INK, 0.72))
	var mid := size.y * 0.5
	var per := (size.y * 0.5 - 34.0) / RISE
	var x := tape.position.x
	var asked: bool = now.room != null
	if asked:
		draw_rect(Rect2(x + 6, mid - LEVEL * per, 5, LEVEL * per * 2.0), Color(1, 1, 1, 0.22))
		for side: float in [-1.0, 1.0]:
			draw_line(Vector2(x + 4, mid + side * LEVEL * per), Vector2(x + 20, mid + side * LEVEL * per), Ui.AMBER, 2.0)
		draw_line(Vector2(x + 4, mid), Vector2(x + 24, mid), Ui.ACCENT, 3.0)
	var off: float = clampf(now.off[1], -RISE, RISE) if asked else 0.0
	var y := mid - off * per
	var colour := Ui.AMBER if asked and absf(now.off[1]) > LEVEL else Ui.TEXT
	draw_colored_polygon(PackedVector2Array([Vector2(x + 14, y), Vector2(x + 25, y - 8), Vector2(x + 25, y + 8)]), colour)
	Ui.write(self, Vector2(x + TAPE - 6, y + 7), ("%.1f" if u.height < 9.95 else "%.0f") % u.height, 19, colour, 1.0, Ui.bold)
	Ui.write(self, Vector2(x + TAPE - 6, size.y - 10), "m", 14, Ui.DIM, 1.0)
