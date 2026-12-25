class_name Dial extends Part
## What one would see of the vehicle in hand from outside, nose up: where the picture looks, where it slides, to which side it leans
## and what stands close beside it.

const RIM := 46.0
## The lean that sends the ball to the rim, and those that call for care and for a change of mind, degrees.
const LEANS := { crawler = [45.0, 25.0, 35.0], boat = [30.0, 12.0, 17.0] }
## What an aircraft feels beside it is shown from this near on, and red from this, m.
const NEAR := [8.0, 3.0]
const CRAFT := [Vector2(0.0, -13.0), Vector2(9.0, 10.0), Vector2(0.0, 5.0), Vector2(-9.0, 10.0)]


func _process(delta: float) -> void:
	super(delta)
	visible = desk.rig.is_through() and not desk.deck.mine().is_empty()


## How far a vehicle on tracks or on the water leans, whichever way, degrees.
static func lean(u: Dictionary) -> float:
	return rad_to_deg(Vector2(u.roll, u.pitch).length())


static func tint(u: Dictionary) -> Color:
	var limits: Array = LEANS[u.model]
	return Ui.DANGER if lean(u) > limits[2] else (Ui.AMBER if lean(u) > limits[1] else Ui.TEXT)


func _draw() -> void:
	var u := desk.deck.mine()
	if u.is_empty():
		return
	var mid := size * 0.5
	draw_circle(mid, RIM, Color(Ui.INK, 0.45), true, -1.0, true)
	_draw_fan(mid, u)
	draw_arc(mid, RIM, 0.0, TAU, 64, Color(Ui.TEXT, 0.6), 1.5, true)
	var shape := PackedVector2Array(CRAFT.map(func(p: Vector2) -> Vector2: return mid + p))
	var rim := shape + PackedVector2Array([shape[0]])
	if u.control <= 0.0:
		# Hollow, as on the map: how it moves and leans by now nobody knows.
		draw_polyline(rim, Color(Ui.INK, 0.8), 5.0, true)
		draw_polyline(rim, Ui.OWN, 2.0, true)
		return
	_draw_slide(mid, u)
	draw_colored_polygon(shape, Ui.OWN)
	draw_polyline(rim, Color(Ui.INK, 0.8), 1.5, true)
	if u.model in LEANS:
		_draw_ball(mid, u)
	_draw_walls(mid, u)


## Where the picture looks, as on the map.
func _draw_fan(mid: Vector2, u: Dictionary) -> void:
	var way := deg_to_rad(desk.rig.heading() - u.heading) - PI * 0.5
	var half: float = atan(tan(desk.deck.seer().camera.fov * 0.5) * 1.78)
	var fan := PackedVector2Array([mid])
	for i in 13:
		fan.append(mid + Vector2.from_angle(way + lerpf(-half, half, i / 12.0)) * RIM)
	draw_colored_polygon(fan, Color(Ui.OWN if desk.deck.source == desk.deck.unit else Ui.MATE, 0.38))


## Which way it moves over ground, whatever its nose does.
func _draw_slide(mid: Vector2, u: Dictionary) -> void:
	if u.speed < 0.2:
		return
	var h := deg_to_rad(u.heading)
	var v := Enu.flat(u.velocity)
	var way := Vector2(v.x * cos(h) - v.y * sin(h), -v.x * sin(h) - v.y * cos(h))
	var tip := mid + way.normalized() * RIM * sqrt(clampf(u.speed / maxf(u.rates.speed, 0.1), 0.0, 1.0))
	draw_line(mid, tip, Color(Ui.INK, 0.6), 5.0, true)
	draw_line(mid, tip, Ui.TEXT, 2.5, true)
	draw_circle(tip, 3.5, Ui.TEXT, true, -1.0, true)


## A ball in a bowl: it rolls to the low side.
func _draw_ball(mid: Vector2, u: Dictionary) -> void:
	# Lying in the middle it has nothing to tell, and hides the nose.
	if lean(u) < 5.0:
		return
	var at := mid + Vector2(u.roll, u.pitch).normalized() * minf(lean(u) / LEANS[u.model][0], 1.0) * RIM
	draw_circle(at, 7.5, Color(Ui.INK, 0.8), true, -1.0, true)
	draw_circle(at, 6.0, tint(u), true, -1.0, true)


func _draw_walls(mid: Vector2, u: Dictionary) -> void:
	var least: float = NEAR[0]
	var side := 0.0
	for wall: Array in u.around:
		if wall[1] > NEAR[0]:
			continue
		var turn := deg_to_rad(wall[0] - u.heading) - PI * 0.5
		var colour := Ui.DANGER if wall[1] < NEAR[1] else Ui.AMBER
		draw_arc(mid, RIM + 8.0, turn - 0.34, turn + 0.34, 12, Color(Ui.INK, 0.6), 8.0, true)
		draw_arc(mid, RIM + 8.0, turn - 0.34, turn + 0.34, 12, colour, 5.0, true)
		if wall[1] < least:
			least = wall[1]
			side = turn
	if least < NEAR[0]:
		Ui.cast(self, mid + Vector2.from_angle(side) * (RIM + 28.0) + Vector2(0, 6), "%.0f m" % least if least >= 1.0 else "< 1 m", 16, Ui.DANGER if least < NEAR[1] else Ui.AMBER, 0.5, Ui.bold)
