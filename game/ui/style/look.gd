class_name Look
## Buttons, sliders and lists in the style of `Ui`, for screens that are worked through with mouse, keys or pad.

static var theme := _theme()


static func _theme() -> Theme:
	var t := Theme.new()
	t.default_font = Ui.plain
	t.default_font_size = 20
	t.set_color("font_color", "Label", Ui.TEXT)
	for state: Array in [["normal", Color(1, 1, 1, 0.0)], ["hover", Color(1, 1, 1, 0.09)], ["pressed", Color(1, 1, 1, 0.16)], ["hover_pressed", Color(1, 1, 1, 0.16)], ["disabled", Color(1, 1, 1, 0.0)]]:
		t.set_stylebox(state[0], "Button", box(state[1]))
	t.set_stylebox("focus", "Button", box(Color(1, 1, 1, 0.0), Color(Ui.TEXT, 0.75)))
	for state: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "font_hover_pressed_color", "icon_normal_color", "icon_hover_color", "icon_pressed_color", "icon_focus_color", "icon_hover_pressed_color"]:
		t.set_color(state, "Button", Ui.TEXT)
	t.set_color("font_disabled_color", "Button", Ui.FAINT)
	t.set_color("icon_disabled_color", "Button", Ui.FAINT)
	t.set_constant("icon_max_width", "Button", 30)
	t.set_constant("h_separation", "Button", 14)
	t.set_font("font", "Button", Ui.bold)
	t.set_font_size("font_size", "Button", 21)
	# The one thing most people came for.
	t.set_type_variation("Main", "Button")
	for state: Array in [["normal", Ui.ACCENT], ["hover", Ui.ACCENT.lightened(0.18)], ["pressed", Ui.ACCENT.darkened(0.12)]]:
		t.set_stylebox(state[0], "Main", box(state[1]))
	t.set_stylebox("focus", "Main", box(Color(1, 1, 1, 0.0), Color.WHITE))
	for state: String in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color", "icon_normal_color", "icon_hover_color", "icon_pressed_color", "icon_focus_color"]:
		t.set_color(state, "Main", Ui.INK)
	var groove := box(Color(1, 1, 1, 0.18), Color.TRANSPARENT, 3)
	groove.content_margin_top = 3
	groove.content_margin_bottom = 3
	t.set_stylebox("slider", "HSlider", groove)
	var filled := box(Ui.ACCENT, Color.TRANSPARENT, 3)
	filled.content_margin_top = 3
	filled.content_margin_bottom = 3
	t.set_stylebox("grabber_area", "HSlider", filled)
	t.set_stylebox("grabber_area_highlight", "HSlider", filled)
	for state: Array in [["scroll", 0.0], ["grabber", 0.22], ["grabber_highlight", 0.4], ["grabber_pressed", 0.5]]:
		var bar := box(Color(1, 1, 1, state[1]), Color.TRANSPARENT, 3)
		bar.set_content_margin_all(3)
		t.set_stylebox(state[0], "VScrollBar", bar)
	var knob := _knob()
	for state: String in ["grabber", "grabber_highlight", "grabber_disabled"]:
		t.set_icon(state, "HSlider", knob)
	t.set_stylebox("focus", "HSlider", box(Color(1, 1, 1, 0.0), Color(Ui.TEXT, 0.75)))
	return t


static func box(colour: Color, border := Color.TRANSPARENT, radius := Ui.RADIUS) -> StyleBoxFlat:
	var b := StyleBoxFlat.new()
	b.bg_color = colour
	b.set_corner_radius_all(radius)
	b.content_margin_left = 18
	b.content_margin_right = 18
	b.content_margin_top = 9
	b.content_margin_bottom = 9
	if border.a > 0.0:
		b.border_color = border
		b.set_border_width_all(2)
		b.draw_center = false
	return b


static func _knob() -> Texture2D:
	var image := Image.new()
	image.load_svg_from_string('<svg xmlns="http://www.w3.org/2000/svg" width="22" height="22"><circle cx="11" cy="11" r="9" fill="#f2f4f3"/></svg>')
	return ImageTexture.create_from_image(image)


static func button(text: String, icon := "", main := false) -> Button:
	var b := Button.new()
	b.text = text
	if icon:
		b.icon = Glyph.picture(icon)
	if main:
		b.theme_type_variation = "Main"
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	return b


## Buttons in a row, one of which stays down. `choose` is told which.
static func choice(names: Array, chosen: int, choose: Callable) -> HBoxContainer:
	var out := row(6)
	var group := ButtonGroup.new()
	for i in names.size():
		var b := button(names[i])
		b.toggle_mode = true
		b.button_group = group
		b.add_theme_font_size_override("font_size", 19)
		b.add_theme_stylebox_override("pressed", box(Color(Ui.ACCENT, 0.9)))
		b.add_theme_stylebox_override("hover_pressed", box(Ui.ACCENT))
		b.add_theme_color_override("font_pressed_color", Ui.INK)
		b.add_theme_color_override("font_hover_pressed_color", Ui.INK)
		b.set_pressed_no_signal(i == chosen)
		b.pressed.connect(func() -> void: choose.call(i))
		out.add_child(b)
	return out


## Something that is either on or off, and looks it. `choose` is told which.
class Switch extends Button:
	const PILL := Vector2(40, 22)

	func _init(words: String, sign_: String, on: bool, choose: Callable) -> void:
		text = words
		icon = Glyph.picture(sign_)
		toggle_mode = true
		size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		add_theme_font_size_override("font_size", 19)
		add_theme_constant_override("icon_max_width", 24)
		for state: Array in [["normal", 0.0], ["hover", 0.09], ["pressed", 0.0], ["hover_pressed", 0.09]]:
			var room := Look.box(Color(1, 1, 1, state[1]))
			room.content_margin_right = PILL.x + 32.0
			add_theme_stylebox_override(state[0], room)
		set_pressed_no_signal(on)
		toggled.connect(choose)

	func _draw() -> void:
		var r := PILL.y * 0.5
		var at := Vector2(size.x - PILL.x - 18.0, size.y * 0.5 - r)
		Ui.panel(self, Rect2(at, PILL), Ui.ACCENT if button_pressed else Color(1, 1, 1, 0.12), int(r), Color(1, 1, 1, 0.0 if button_pressed else 0.45))
		draw_circle(at + Vector2(PILL.x - r if button_pressed else r, r), r - 4.0, Ui.INK if button_pressed else Ui.TEXT, true, -1.0, true)


static func label(text: String, size := 20, colour := Ui.TEXT, font := Ui.plain) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", font)
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", colour)
	return l


static func column(gap := 6) -> VBoxContainer:
	var c := VBoxContainer.new()
	c.add_theme_constant_override("separation", gap)
	return c


static func row(gap := 10) -> HBoxContainer:
	var c := HBoxContainer.new()
	c.add_theme_constant_override("separation", gap)
	return c


## As tall as what it holds, up to a limit from which on it scrolls.
static func scrolled(inside: Control, most: float) -> ScrollContainer:
	var s := ScrollContainer.new()
	s.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	s.follow_focus = true
	s.add_child(inside)
	var fit := func() -> void: s.custom_minimum_size.y = minf(inside.get_combined_minimum_size().y, most)
	inside.minimum_size_changed.connect(fit)
	inside.ready.connect(fit)
	return s


static func space(high: float) -> Control:
	var c := Control.new()
	c.custom_minimum_size.y = high
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return c


static func empty(parent: Node) -> void:
	for c in parent.get_children():
		parent.remove_child(c)
		c.queue_free()
