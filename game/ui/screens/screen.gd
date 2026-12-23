class_name Screen extends Control
## A page over the picture. Its content is made anew each time it opens, so it is always in the chosen language.

signal closed

## How dark the picture gets: towards the left edge, and everywhere.
var shade := Vector2(0.92, 0.0)
var body := Look.column()

var _shade := TextureRect.new()


func _init() -> void:
	set_anchors_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_STOP
	theme = Look.theme
	_shade.set_anchors_preset(PRESET_FULL_RECT)
	_shade.mouse_filter = MOUSE_FILTER_IGNORE
	_shade.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	add_child(_shade)
	add_child(body)
	hide()


func open() -> void:
	var fade := Gradient.new()
	fade.offsets = [0.0, 0.34, 0.62, 1.0]
	fade.colors = [Color(Ui.INK, maxf(shade.x, shade.y)), Color(Ui.INK, maxf(shade.x * 0.78, shade.y)), Color(Ui.INK, shade.y), Color(Ui.INK, shade.y)]
	var picture := GradientTexture2D.new()
	picture.gradient = fade
	_shade.texture = picture
	Look.empty(body)
	fill()
	show()
	var first := find_next_valid_focus()
	if first:
		first.grab_focus()


## Puts the content into `body`.
func fill() -> void:
	pass


func close() -> void:
	hide()
	closed.emit()


func _unhandled_input(event: InputEvent) -> void:
	if visible and event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		back()


## What Esc does.
func back() -> void:
	close()
