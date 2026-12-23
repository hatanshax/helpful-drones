class_name Inset extends Part
## The picture of a camera one is not looking through: one's own, or that of another vehicle.

const FEED := preload("../../camera/feed_inset.gdshader")

var _feed := TextureRect.new()
var _material := ShaderMaterial.new()


func _init(desk_: Desk) -> void:
	super(desk_)
	mouse_filter = MOUSE_FILTER_STOP
	mouse_default_cursor_shape = CURSOR_POINTING_HAND
	_material.shader = FEED
	_feed.material = _material
	_feed.texture = desk.rig.picture.get_texture()
	_feed.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_feed.set_anchors_preset(PRESET_FULL_RECT)
	_feed.mouse_filter = MOUSE_FILTER_IGNORE
	_feed.show_behind_parent = true
	add_child(_feed)
	hide()


func _process(delta: float) -> void:
	super(delta)
	visible = desk.rig.other() >= 0 and not board().is_empty()
	if visible:
		Osd.tune(_material, _unit())


func _unit() -> Dictionary:
	return board().units[desk.rig.other()]


func _draw() -> void:
	var u := _unit()
	var rect := Rect2(Vector2.ZERO, size)
	Osd.sightings(self, rect, u, board())
	draw_rect(rect, Color(Ui.INK, 0.9), false, 3.0)
	if desk.rig.other() != desk.deck.unit:
		Glyph.cast(self, u.model, Vector2(20, 20), 24)
		Ui.cast(self, Vector2(38, 26), Words.pick(u.name), 17, Ui.TEXT, 0.0, Ui.bold)
	if u.camera.zoom > 1.05:
		Ui.cast(self, Vector2(size.x - 12, size.y - 12), "%.1f×" % u.camera.zoom, 17, Ui.TEXT, 1.0, Ui.bold)
	if u.camera.thermal:
		Glyph.cast(self, "thermal", Vector2(size.x - 20, 20), 22, Ui.ACCENT)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		var u := _unit()
		var hit := Osd.hit(Rect2(Vector2.ZERO, size), u, event.position)
		if hit != Vector2.INF:
			desk.session.order({ do = "mark", unit = u.id, mark = "person", at = [hit.x, hit.y] })
		elif desk.rig.other() != desk.deck.unit:
			desk.deck.unit = desk.rig.other()
		else:
			desk.deck.view = Deck.View.EYE
		accept_event()
