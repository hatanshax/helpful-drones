class_name Hands extends Node
## Presses keys and the mouse button as a player would, for the development tools.


func press(key: String) -> void:
	for down: bool in [true, false]:
		var e := InputEventKey.new()
		e.keycode = OS.find_keycode_from_string(key)
		e.physical_keycode = e.keycode
		e.pressed = down
		Input.parse_input_event(e)
		await get_tree().create_timer(0.08).timeout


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
