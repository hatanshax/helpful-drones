class_name Views extends Part
## Everything there is to look at, with what is on the screen lit: whose picture, and from where. The key beside each group goes on
## to the next. Where there is no room for both, the one that leads outside and back stays.

const SIDE := 36.0
const GAP := 8.0
const TYPE := 14
## In the order of `Deck.View`.
const ICONS := ["outside", "camera", "eye"]

## What the mouse can hit: `area`, and what to `call`, or nothing for what is there already.
var _spots: Array[Dictionary] = []


func _init(desk_: Desk) -> void:
	super(desk_)
	mouse_filter = MOUSE_FILTER_STOP
	mouse_default_cursor_shape = CURSOR_POINTING_HAND


func _draw() -> void:
	_spots.clear()
	var units: Array = board().get("units", [])
	if units.is_empty():
		return
	var deck := desk.deck
	var ways := deck.views()
	# From the right: the key, and what it goes through.
	var groups: Array[Array] = []
	if ways.size() > 1:
		groups.append([Bindings.label("view", deck.pad), ways.map(func(w: Deck.View) -> Dictionary:
			return { icon = ICONS[w], inside = units[deck.unit].model if w == Deck.View.CHASE else "", colour = Ui.TEXT, lit = w == deck.view and deck.source == deck.unit, call = deck.look.bind(w) })])
	if units.size() > 1:
		groups.append([Bindings.label("camera" if ways.size() > 1 else "view", deck.pad), range(units.size()).map(func(i: int) -> Dictionary:
			return { icon = units[i].model, inside = "", colour = Ui.OWN if i == deck.unit else Ui.TEXT, lit = i == deck.source, call = deck.look_through.bind(i) })])
	var room: float = groups.reduce(func(left: float, g: Array) -> float: return left - g[1].size() * SIDE - GAP, size.x + GAP)
	var right := size.x
	for g in groups:
		var need := Ui.key_wide(g[0], TYPE) + 6.0
		right = _draw_group(right, g[0] if need <= room else "", g[1])
		room -= need


## Squares side by side and the key in front of them. Returns where the next group may end.
func _draw_group(right: float, cap: String, items: Array) -> float:
	var x := right - items.size() * SIDE
	Ui.panel(self, Rect2(x, 0, items.size() * SIDE, SIDE), Color(Ui.INK, 0.72))
	for i in items.size():
		var area := Rect2(x + i * SIDE, 0, SIDE, SIDE)
		var item: Dictionary = items[i]
		var hot := area.has_point(get_local_mouse_position())
		if item.lit or hot:
			Ui.panel(self, area.grow(-2.0), Color(1, 1, 1, 0.24 if item.lit else 0.10), 6)
		var tint := Color(item.colour, 1.0 if item.lit else 0.62)
		Glyph.draw(self, item.icon, area.get_center(), 24 if item.inside else 22, tint)
		if item.inside:
			Glyph.draw(self, item.inside, area.get_center(), 15, tint)
		_spots.append({ area = area, call = Callable() if item.lit else item.call })
	if cap:
		x -= Ui.key_wide(cap, TYPE) + 6.0
		Ui.panel(self, Rect2(x, (SIDE - TYPE * 1.6) * 0.5, Ui.key_wide(cap, TYPE), TYPE * 1.6), Color(Ui.INK, 0.6), int(TYPE * 0.35))
		Ui.key(self, Vector2(x, SIDE * 0.5), cap, TYPE)
	return x - GAP


func _has_point(p: Vector2) -> bool:
	return _spots.any(func(s: Dictionary) -> bool: return s.area.has_point(p))


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		for s in _spots:
			if s.area.has_point(event.position) and s.call.is_valid():
				s.call.call()
				break
		accept_event()
