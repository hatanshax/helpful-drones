class_name Sticks extends Part
## Where the two sticks are, whoever holds them, and which keys stand for them.

const BOX := 112.0
const GAP := 14.0
## Which part of `hands` moves a stick across and up, and the keys for left, right, down and up.
const AXES := {
	x = ["back", "forward"], y = ["left", "right"], z = ["sink", "rise"], r = ["turn_left", "turn_right"],
}


func _draw() -> void:
	var units: Array = board().get("units", [])
	if not (desk.lesson.is_on() or desk.tutor.is_on()) or desk.deck.unit >= units.size():
		return
	var u: Dictionary = units[desk.deck.unit]
	var at := Vector2(size.x - BOX * 2.0 - GAP, size.y - BOX)
	if not "mode" in u:
		_stick(at + Vector2(BOX + GAP, 0), u.hands, "r", "x", ["left", "right"])
		return
	# Mode 1 has ahead and back on the left hand, mode 2 up and down.
	var swapped: bool = desk.settings.read("sticks") == 1
	_stick(at, u.hands, "r", "x" if swapped else "z", AXES.r)
	_stick(at + Vector2(BOX + GAP, 0), u.hands, "y", "z" if swapped else "x", AXES.y)


## `sideways` are the keys for left and right.
func _stick(at: Vector2, hands: Dictionary, across: String, up: String, sideways: Array) -> void:
	Ui.panel(self, Rect2(at, Vector2(BOX, BOX)), Ui.PANEL)
	var mid := at + Vector2(BOX, BOX) * 0.5
	var reach := BOX * 0.5 - 30.0
	draw_line(mid - Vector2(reach, 0), mid + Vector2(reach, 0), Color(1, 1, 1, 0.22), 1.5)
	draw_line(mid - Vector2(0, reach), mid + Vector2(0, reach), Color(1, 1, 1, 0.22), 1.5)
	var knob := mid + Vector2(hands[across], -hands[up]) * reach
	draw_line(mid, knob, Color(Ui.ACCENT, 0.7), 4.0, true)
	draw_circle(knob, 9.0, Ui.ACCENT if knob.distance_to(mid) > 1.5 else Ui.DIM, true, -1.0, true)
	if desk.deck.pad:
		return
	for k in 2:
		var side := k * 2.0 - 1.0
		_key(mid + Vector2(side * (reach + 16.0), 0), sideways[k])
		_key(mid + Vector2(0, -side * (reach + 16.0)), AXES[up][k])


func _key(at: Vector2, action: String) -> void:
	var held := Input.is_action_pressed(action) and desk.pilot.active and not desk.session.coached
	Ui.write(self, at + Vector2(0, 5), Bindings.label(action, false), 14, Ui.ACCENT if held else Ui.DIM, 0.5, Ui.bold)
