class_name Step extends Part
## The next step by the book, one key away; and why something could not be done.

const HIGH := 50.0
const SORRY := 3.5

var _area := Rect2()
var _why := {}


func _init(desk_: Desk) -> void:
	super(desk_)
	mouse_filter = MOUSE_FILTER_STOP
	mouse_default_cursor_shape = CURSOR_POINTING_HAND
	desk.session.refused.connect(func(_order: Dictionary, why: Dictionary) -> void: _why = { text = Words.say("why_" + why.why), born = tick() })


func _draw() -> void:
	_area = Rect2()
	_draw_why()
	var next := desk.adviser.now
	if next.is_empty() or not desk.settings.read("hints") or desk.session.coached or not desk.pilot.active:
		return
	var busy := desk.adviser.busy
	var text := desk.roster.advise(next)
	var w := Ui.wide(text, 21, Ui.bold) + 84.0
	_area = Rect2((size.x - w) * 0.5, size.y - HIGH, w, HIGH)
	var hot := not busy and _area.has_point(get_local_mouse_position())
	Ui.panel(self, _area, Ui.SOLID if hot else Color(Ui.INK, 0.78), 10, Color(1, 1, 1, 0.08) if busy else Color(Ui.ACCENT, 0.9), 2)
	var middle := _area.position + Vector2(33, HIGH * 0.5)
	if busy:
		var turn := tick() * 5.0
		draw_arc(middle, 10.0, 0.0, TAU, 32, Color(1, 1, 1, 0.16), 3.0, true)
		draw_arc(middle, 10.0, turn, turn + 1.7, 16, Ui.ACCENT, 3.0, true)
	else:
		Ui.panel(self, Rect2(middle - Vector2(17, 16), Vector2(34, 32)), Ui.ACCENT, 6)
		Ui.write(self, middle + Vector2(0, 8), Bindings.label("step", desk.deck.pad), 21, Ui.INK, 0.5, Ui.bold)
	Ui.write(self, middle + Vector2(32, 8), text, 21, Ui.DIM if busy else Ui.TEXT, 0.0, Ui.bold)


func _draw_why() -> void:
	if _why.is_empty():
		return
	var age: float = tick() - _why.born
	if age > SORRY:
		_why = {}
		return
	var shake := sin(age * 45.0) * 6.0 * maxf(1.0 - age * 4.0, 0.0)
	var show := clampf((SORRY - age) * 2.0, 0.0, 1.0)
	var w := Ui.wide(_why.text, 19, Ui.bold)
	var at := Vector2((size.x - w) * 0.5 + 14 + shake, size.y - HIGH - 18)
	Glyph.cast(self, "hazard", at + Vector2(-20, -7), 24, Color(Ui.AMBER, show))
	Ui.cast(self, at, _why.text, 19, Color(Ui.AMBER, show), 0.0, Ui.bold)


func _has_point(p: Vector2) -> bool:
	return _area.has_point(p)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		desk.adviser.take()
		accept_event()
