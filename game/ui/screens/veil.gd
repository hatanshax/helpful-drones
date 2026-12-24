class_name Veil extends Control
## Covers the picture while something is being prepared.

const FADE := 3.2

var _shown := 1.0
var _down := true
var _text := ""
## Something is on its way.
var _busy := false
var _then := Callable()


func _init() -> void:
	set_anchors_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE


## Closes, says what is coming, and then calls back.
func fall(text: String, then := Callable()) -> void:
	_down = true
	_busy = true
	_text = text
	_then = then
	show()


## Stays closed, with nothing to wait for.
func rest() -> void:
	fall("")
	_busy = false


func lift() -> void:
	_down = false


func _process(delta: float) -> void:
	_shown = move_toward(_shown, 1.0 if _down else 0.0, delta * FADE)
	if _shown == 1.0 and _then.is_valid():
		var then := _then
		_then = Callable()
		then.call()
	visible = _shown > 0.0
	queue_redraw()


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(Ui.INK, _shown))
	var ink := Color(Ui.TEXT, _shown)
	Ui.write(self, size * 0.5 + Vector2(0, 0), _text, 34, ink, 0.5, Ui.bold)
	if _busy and _down:
		var turn := Time.get_ticks_msec() * 0.005
		draw_arc(size * 0.5 + Vector2(0, 52), 13.0, turn, turn + 1.8, 20, Color(Ui.ACCENT, _shown), 3.5, true)
