class_name Bindings
## Every key and button, in one place.

const KEYS := {
	forward = KEY_W, back = KEY_S, left = KEY_A, right = KEY_D, turn_left = KEY_Q, turn_right = KEY_E, rise = KEY_SPACE, sink = KEY_SHIFT,
	step = KEY_F, halt = KEY_G, home = KEY_H, view = KEY_V, camera = KEY_Y, map = KEY_M, thermal = KEY_T, lamp = KEY_L, speaker = KEY_C, drop = KEY_X,
	quiet = KEY_N, withdraw = KEY_BACKSPACE, mast = KEY_R, hose = KEY_B, ahead = KEY_Z, next_unit = KEY_TAB, unit_1 = KEY_1, unit_2 = KEY_2, unit_3 = KEY_3,
	faster = KEY_PERIOD, slower = KEY_COMMA, menu = KEY_ESCAPE, help = KEY_F1,
	look_left = KEY_LEFT, look_right = KEY_RIGHT, look_up = KEY_UP, look_down = KEY_DOWN,
}
const BUTTONS := {
	step = JOY_BUTTON_A, halt = JOY_BUTTON_B, thermal = JOY_BUTTON_X, view = JOY_BUTTON_Y, aim = JOY_BUTTON_LEFT_SHOULDER, next_unit = JOY_BUTTON_RIGHT_SHOULDER,
	lamp = JOY_BUTTON_DPAD_UP, speaker = JOY_BUTTON_DPAD_DOWN, drop = JOY_BUTTON_DPAD_LEFT, home = JOY_BUTTON_DPAD_RIGHT, map = JOY_BUTTON_BACK, menu = JOY_BUTTON_START,
	mast = JOY_BUTTON_LEFT_STICK, point = JOY_BUTTON_RIGHT_STICK,
}
## On pages and in menus, for which Godot itself has the keyboard only.
const PAGES := { ui_accept = [JOY_BUTTON_A], ui_cancel = [JOY_BUTTON_B, JOY_BUTTON_START] }
## What buttons are for while the one that aims the camera is held.
const AIMING := { next_unit = "camera", view = "ahead" }
const NAMES := {
	KEY_SPACE: "Space", KEY_BACKSPACE: "⌫", KEY_ESCAPE: "Esc", KEY_TAB: "Tab", KEY_SHIFT: "Shift", KEY_LEFT: "←", KEY_RIGHT: "→", KEY_UP: "↑", KEY_DOWN: "↓",
	KEY_COMMA: ",", KEY_PERIOD: ".", KEY_KP_PERIOD: ".", KEY_SEMICOLON: ";", KEY_COLON: ":", KEY_SLASH: "/", KEY_MINUS: "-", KEY_EXCLAM: "!",
}
const PADS := {
	step = "A", halt = "B", thermal = "X", view = "Y", aim = "LB", next_unit = "RB", camera = "LB+RB", ahead = "LB+Y", lamp = "↑", speaker = "↓", drop = "←", home = "→", map = "⧉", menu = "≡", mast = "L3", point = "R3",
}


static func install() -> void:
	for action: String in KEYS:
		_action(action)
		var e := InputEventKey.new()
		e.physical_keycode = KEYS[action]
		InputMap.action_add_event(action, e)
	for action: String in BUTTONS:
		_action(action)
		_push(action, BUTTONS[action])
	for action: String in PAGES:
		for button: JoyButton in PAGES[action]:
			_push(action, button)


static func _action(action: String) -> void:
	if not InputMap.has_action(action):
		InputMap.add_action(action, 0.2)


static func _push(action: String, button: JoyButton) -> void:
	var e := InputEventJoypadButton.new()
	e.button_index = button
	e.device = -1
	InputMap.action_add_event(action, e)


## A text with the keys it names, as in `{step}`.
static func fill(text: String, pad: bool) -> String:
	if "{" in text:
		for action: String in KEYS:
			text = text.replace("{%s}" % action, label(action, pad))
	return text


## What to press, for the device in use.
static func label(action: String, pad: bool) -> String:
	if pad and action in PADS:
		return PADS[action]
	var key: Key = KEYS.get(action, KEY_NONE)
	if key in NAMES:
		return NAMES[key]
	# Letters move about between keyboards.
	var printed := key if DisplayServer.get_name() == "headless" else DisplayServer.keyboard_get_keycode_from_physical(key)
	return NAMES.get(printed, OS.get_keycode_string(printed))
