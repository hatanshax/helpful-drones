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
	resized.connect(_fit)
	body.minimum_size_changed.connect(_fit)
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
	var begin := first()
	if begin:
		begin.grab_focus()


## Makes the page smaller where it would not fit into the window, with the same margin on both sides.
func _fit() -> void:
	var room := size - body.position * 2.0
	var need := body.get_combined_minimum_size()
	body.scale = Vector2.ONE * clampf(minf(room.x / maxf(need.x, 1.0), room.y / maxf(need.y, 1.0)), 0.3, 1.0)


## Puts the content into `body`.
func fill() -> void:
	pass


## Where keys and pad begin.
func first() -> Control:
	return find_next_valid_focus()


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
