class_name Popover extends Part
## A short menu beside the place it is about.

const ROW := 44.0
const WIDE := 250.0

## Called to find out what can be done; asked again while open, since that changes.
var _ask := Callable()
var _title := ""
var _at := Vector2.ZERO
var _rows: Array[Dictionary] = []
var _row := -1
var _box := Rect2()


func _init(desk_: Desk) -> void:
	super(desk_)
	set_anchors_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_STOP
	hide()
	desk.session.opening.connect(func(_s: String) -> void: hide())


func open(at: Vector2, title: String, ask: Callable) -> void:
	_at = at
	_title = title
	_ask = ask
	_row = 0 if desk.deck.pad else -1
	_renew()
	visible = not _rows.is_empty()


func _renew() -> void:
	_rows = _ask.call()
	var head := 34.0 if _title else 8.0
	var w := WIDE
	for r in _rows:
		w = maxf(w, maxf(Ui.wide(r.text, 18), Ui.wide(r.why, 17)) + 74.0)
	var high := head + _rows.size() * ROW + 8.0
	var from := _at + Vector2(26, -head - ROW * 0.5)
	if from.x + w > size.x - 12.0:
		from.x = _at.x - w - 26.0
	from.y = clampf(from.y, 12.0, maxf(size.y - high - 12.0, 12.0))
	_box = Rect2(from, Vector2(w, high))


func _draw() -> void:
	_renew()
	if _rows.is_empty():
		hide()
		return
	var side := _box.position.x if _box.position.x > _at.x else _box.end.x
	draw_line(_at, Vector2(side, clampf(_at.y, _box.position.y + 12.0, _box.end.y - 12.0)), Color(Ui.TEXT, 0.7), 2.0, true)
	draw_circle(_at, 5.0, Ui.TEXT, true, -1.0, true)
	Ui.panel(self, _box, Ui.SOLID, 10, Color(1, 1, 1, 0.14))
	if _title:
		Ui.write(self, _box.position + Vector2(18, 26), Ui.fit(_title, 16, _box.size.x - 36, Ui.bold), 16, Ui.DIM, 0.0, Ui.bold)
	for i in _rows.size():
		var area := _area(i)
		var r := _rows[i]
		var able: bool = r.why.is_empty()
		if i == _row:
			Ui.panel(self, area.grow_individual(-6, -2, -6, -2), Color(1, 1, 1, 0.13 if able else 0.05), 6)
		Glyph.draw(self, r.icon, area.position + Vector2(29, ROW * 0.5), 24, r.colour if able else Ui.FAINT)
		if able or i != _row:
			Ui.write(self, area.position + Vector2(54, ROW * 0.5 + 6), r.text, 18, Ui.TEXT if able else Ui.FAINT)
		else:
			Ui.write(self, area.position + Vector2(54, ROW * 0.5 + 6), r.why, 17, Ui.AMBER)


func _area(i: int) -> Rect2:
	return Rect2(_box.position + Vector2(0, _box.size.y - 8.0 - (_rows.size() - i) * ROW), Vector2(_box.size.x, ROW))


func _choose(i: int) -> void:
	if i < 0 or i >= _rows.size() or _rows[i].why:
		return
	for o: Dictionary in _rows[i].orders:
		desk.session.order(o)
	if "call" in _rows[i]:
		_rows[i].call.call()
	hide()


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		_row = -1
		for i in _rows.size():
			if _area(i).has_point(event.position):
				_row = i
	elif event is InputEventMouseButton and event.pressed:
		if _box.has_point(event.position):
			if event.button_index == MOUSE_BUTTON_LEFT:
				_choose(_row)
		else:
			hide()
		accept_event()


## With the pad: up, down, A, B.
func _input(event: InputEvent) -> void:
	if not is_visible_in_tree() or not (event is InputEventJoypadButton or event is InputEventKey) or not event.is_pressed():
		return
	if event.is_action("ui_down"):
		_row = posmod(_row + 1, _rows.size())
	elif event.is_action("ui_up"):
		_row = posmod(_row - 1, _rows.size())
	elif event.is_action("ui_accept"):
		_choose(_row)
	elif event.is_action("ui_cancel"):
		hide()
	else:
		return
	get_viewport().set_input_as_handled()
