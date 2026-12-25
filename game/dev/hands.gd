class_name Hands extends Node
## Presses keys, buttons and the mouse as a player would, for the development tools.


## `key` as Godot calls it, or a gamepad's button by its number, as `pad 0`, or as `pad 9+10` with the first held meanwhile.
func press(key: String) -> void:
	if "+" in key:
		_push(key.get_slice("+", 0), true)
		await press("pad " + key.get_slice("+", 1))
		_push(key.get_slice("+", 0), false)
		return
	for down: bool in [true, false]:
		if key.begins_with("pad "):
			_push(key, down)
		else:
			hold(key, down)
		await get_tree().create_timer(0.08).timeout


## Presses a key of the keyboard, or lets it go.
func hold(key: String, down: bool) -> void:
	var e := InputEventKey.new()
	e.keycode = OS.find_keycode_from_string(key)
	e.physical_keycode = e.keycode
	e.pressed = down
	Input.parse_input_event(e)


func _push(button: String, down: bool) -> void:
	var b := InputEventJoypadButton.new()
	b.button_index = int(button) as JoyButton
	b.pressed = down
	Input.parse_input_event(b)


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
