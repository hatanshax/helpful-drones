class_name Hands extends Node
## Presses keys, buttons and the mouse as a player would, for the development tools.


## `key` as Godot calls it, or a gamepad's button by its number, as `pad 0`.
func press(key: String) -> void:
	for down: bool in [true, false]:
		if key.begins_with("pad "):
			var b := InputEventJoypadButton.new()
			b.button_index = int(key) as JoyButton
			b.pressed = down
			Input.parse_input_event(b)
		else:
			var e := InputEventKey.new()
			e.keycode = OS.find_keycode_from_string(key)
			e.physical_keycode = e.keycode
			e.pressed = down
			Input.parse_input_event(e)
		await get_tree().create_timer(0.08).timeout


## Holds a gamepad's stick at so much of one of its axes.
func tilt(axis: int, by: float) -> void:
	var e := InputEventJoypadMotion.new()
	e.axis = axis as JoyAxis
	e.axis_value = by
	Input.parse_input_event(e)


func click(at: Vector2) -> void:
	for down: bool in [true, false]:
		var e := InputEventMouseButton.new()
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down
		e.position = get_viewport().get_screen_transform() * at
		e.global_position = e.position
		Input.parse_input_event(e)


## The key for somebody who knows only two: the next step where one waits, otherwise the next vehicle. Empty if nothing does.
static func next(adviser: Adviser) -> String:
	if adviser.now and adviser.now.orders and not adviser.busy:
		return "F"
	return "Tab" if true in adviser.waiting else ""
