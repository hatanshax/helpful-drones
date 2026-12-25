class_name Inset extends Part
## A small picture from a camera one is not looking through: one's own, or that of another vehicle.

const FEED := preload("../../camera/feed_inset.gdshader")

var _nth := 0
var _feed := TextureRect.new()
var _material := ShaderMaterial.new()


## `nth` of the small pictures, in the order of `Rig.small()`.
func _init(desk_: Desk, nth: int) -> void:
	super(desk_)
	_nth = nth
	mouse_filter = MOUSE_FILTER_STOP
	mouse_default_cursor_shape = CURSOR_POINTING_HAND
	_material.shader = FEED
	_feed.material = _material
	_feed.texture = desk.rig.pictures[nth].get_texture()
	_feed.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_feed.set_anchors_preset(PRESET_FULL_RECT)
	_feed.mouse_filter = MOUSE_FILTER_IGNORE
	_feed.show_behind_parent = true
	add_child(_feed)
	hide()


func _process(delta: float) -> void:
	super(delta)
	visible = _is_used()
	if visible:
		Feed.tune(_material, _unit())


func _is_used() -> bool:
	return _nth < desk.rig.small().size() and not board().is_empty()


func _index() -> int:
	return desk.rig.small()[_nth]


func _unit() -> Dictionary:
	return board().units[_index()]


func _draw() -> void:
	# Whoever leaves the mission does so between two pictures.
	if not _is_used():
		return
	var u := _unit()
	var rect := Rect2(Vector2.ZERO, size)
	if u.dark <= 0.0:
		Osd.sightings(self, rect, u)
	else:
		Glyph.draw(self, "link", rect.get_center() - Vector2(0, 14), 40, Ui.DANGER)
		if u.dark > 1.0:
			Ui.write(self, rect.get_center() + Vector2(0, 30), Ui.clock(u.dark), 20, Ui.TEXT, 0.5, Ui.bold)
	var mine := _index() == desk.deck.unit
	if mine and desk.deck.source != desk.deck.unit:
		# Whoever pushes the sticks now moves what shows here, and not what fills the screen.
		var push: float = absf(u.hands.x) + absf(u.hands.y) + absf(u.hands.z) + absf(u.hands.r)
		draw_rect(rect, Color(Ui.OWN, 0.95), false, 7.0 if push > 0.05 else 3.0)
	else:
		draw_rect(rect, Color(Ui.INK, 0.9), false, 3.0)
	if desk.rig.is_through():
		var colour := Ui.OWN if mine else Ui.TEXT
		var name := Words.pick(u.name)
		# Subtitles may reach over the upper edge.
		Ui.panel(self, Rect2(6, size.y - 34, Ui.wide(name, 17, Ui.bold) + 42.0, 28), Color(Ui.INK, 0.72), 6)
		Glyph.draw(self, u.model, Vector2(21, size.y - 20), 22, colour)
		Ui.write(self, Vector2(38, size.y - 14), name, 17, colour, 0.0, Ui.bold)
	if u.camera.zoom > 1.05:
		Ui.cast(self, Vector2(size.x - 12, size.y - 12), "%.1f×" % u.camera.zoom, 17, Ui.TEXT, 1.0, Ui.bold)
	if u.camera.thermal:
		Glyph.cast(self, "thermal", Vector2(size.x - 20, 20), 22, Ui.ACCENT)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		desk.deck.look_through(_index())
		accept_event()
