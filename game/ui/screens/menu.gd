class_name Menu extends Screen
## The missions, with the chosen one opened up. Behind it, that mission is being demonstrated.

## A mission was looked at, so that the picture behind can follow.
signal looked_at(scenario: String)
signal started(scenario: String, demonstration: bool)
signal asked_settings
signal asked_controls
signal asked_credits

const WIDE := 620.0

## Why the chosen mission could not be opened.
var fault := ""

var _missions: Array
var _settings: Settings
var _chosen := 0
## Of a test: zero for all of it, or the number of one part.
var _part := 0
var _details: VBoxContainer
var _list: VBoxContainer
var _scroll: ScrollContainer
## The click that opens a mission does not start it as well: what it is about is to be read first.
var _unfolding := false
var _fresh := false


## `missions` are the heads of all scenarios.
func _init(missions: Array, settings: Settings) -> void:
	super()
	_settings = settings
	_missions = missions
	# Practice before missions, and in both the easy before the hard.
	var order := func(m: Dictionary) -> Array: return [0 if is_practice(m) else 1, m.level, m.name]
	_missions.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return order.call(a) < order.call(b))
	body.position = Vector2(96, 78)
	body.custom_minimum_size.x = WIDE


static func is_practice(m: Dictionary) -> bool:
	return m.level < 10


## The mission the picture behind should show.
func chosen() -> String:
	return _missions[_chosen].name if _missions else ""


func fill() -> void:
	var head := Look.row(20)
	var badge := TextureRect.new()
	badge.texture = preload("../../icon.svg")
	badge.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	badge.custom_minimum_size = Vector2(62, 62)
	head.add_child(badge)
	head.add_child(Look.label("Helpful Drones", 50, Ui.TEXT, Ui.bold))
	body.add_child(head)
	body.add_child(Look.space(8))
	body.add_child(Look.Switch.new(Words.say("set_realistic"), "camera", _settings.read("realistic"), func(on: bool) -> void:
		_settings.write("realistic", on)
		_tell_best()))
	body.add_child(Look.space(8))
	_details = Look.column(14)
	_list = Look.column(4)
	_scroll = Look.scrolled(_list, 762.0)
	body.add_child(_scroll)
	for i in _missions.size():
		var apart := i > 0 and is_practice(_missions[i - 1]) and not is_practice(_missions[i])
		var b := MissionButton.new(_missions[i], 24.0 if apart else 0.0)
		b.focus_entered.connect(_choose.bind(i))
		b.pressed.connect(func() -> void:
			if not _unfolding:
				_start(false))
		_list.add_child(b)
	_tell_best()
	_unfold(_chosen)
	var foot := Look.row(6)
	var quit := get_tree().root.propagate_notification.bind(NOTIFICATION_WM_CLOSE_REQUEST)
	for item: Array in [["settings", "gear", asked_settings.emit], ["controls", "pad", asked_controls.emit], ["credits", "star", asked_credits.emit], ["quit", "exit", quit]]:
		var b := Look.button(Words.say(item[0]), item[1])
		b.add_theme_font_size_override("font_size", 17)
		b.add_theme_constant_override("icon_max_width", 22)
		b.pressed.connect(item[2])
		foot.add_child(b)
	body.add_child(Look.space(19))
	body.add_child(foot)


## Not the choice above them: most come for a mission.
func first() -> Control:
	return _list.get_child(_chosen) if _missions else super()


## The best results with cameras only, or otherwise.
func _tell_best() -> void:
	var strict: bool = _settings.read("realistic")
	var best: Dictionary = _settings.read("best_realistic" if strict else "best")
	for b: Node in _list.get_children():
		if b is MissionButton:
			b.tell(best, "camera" if strict else "star")


func _choose(i: int) -> void:
	if i == _chosen:
		return
	_unfolding = Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT)
	_fresh = _unfolding
	_chosen = i
	_part = 0
	fault = ""
	_unfold(i)
	looked_at.emit(chosen())


func _start(demonstration: bool) -> void:
	started.emit(chosen() + ("#%d" % _part if _part > 0 else ""), demonstration)


## Shows what a mission is about, right below its name.
func _unfold(i: int) -> void:
	if _details.get_parent():
		_details.get_parent().remove_child(_details)
	Look.empty(_details)
	if _missions.is_empty():
		return
	var m: Dictionary = _missions[i]
	for j in _list.get_child_count():
		var b := _list.get_child(j) as MissionButton
		b.open = j == i
		b.focus_neighbor_bottom = NodePath()
	_list.add_child(_details)
	_list.move_child(_details, i + 1)
	var indent := MarginContainer.new()
	indent.add_theme_constant_override("margin_left", 64)
	indent.add_theme_constant_override("margin_bottom", 22)
	_details.add_child(indent)
	var inner := Look.column(16)
	indent.add_child(inner)
	var text := "\n".join(m.brief.map(func(t: Dictionary) -> String: return Words.pick(t)))
	var brief := Look.label("\n".join(Ui.wrap(text, 18, WIDE - 64)), 18, Color(Ui.TEXT, 0.88))
	brief.add_theme_constant_override("line_spacing", 7)
	inner.add_child(brief)
	if fault:
		inner.add_child(Look.label("\n".join(Ui.wrap(Words.say("broke", { why = fault }), 18, WIDE - 64)), 18, Ui.DANGER))
	inner.add_child(Conditions.new(m))
	var row := Look.row(10)
	var start := Look.button(Words.say("start" if m.exam == null else "begin"), "play", true)
	start.pressed.connect(_start.bind(false))
	row.add_child(start)
	var watch := Look.button(Words.say("watch"), "cap")
	watch.pressed.connect(_start.bind(true))
	row.add_child(watch)
	var below: Control = start
	if m.exam != null and m.exam.parts.size() > 1:
		var names: Array = [Words.say("whole")] + m.exam.parts.map(func(p: Dictionary) -> String: return Words.pick(p.title))
		var parts := Look.choice(names, _part, func(k: int) -> void: _part = k)
		inner.add_child(parts)
		below = parts.get_child(_part)
	inner.add_child(row)
	# Down leads to the button most wanted, not to the one that happens to lie straight below.
	var head: Control = _list.get_child(i)
	head.focus_neighbor_bottom = head.get_path_to(below)
	if below != start:
		for b: Control in below.get_parent().get_children():
			b.focus_neighbor_bottom = b.get_path_to(start)
	_reveal()


## Brings what has unfolded into view, once it has found its place.
func _reveal() -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	if visible and _details.is_inside_tree():
		_scroll.ensure_control_visible(_details)


func _input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		if visible and _fresh and event.double_click:
			get_viewport().set_input_as_handled()
		_fresh = false
	if event is InputEventMouseButton and not event.pressed:
		# Once the button below the mouse has heard of it.
		set_deferred("_unfolding", false)


func back() -> void:
	pass


## A line of the list: what kind of disaster, its name, and the best result so far.
class MissionButton extends Button:
	var open := false:
		set(v):
			open = v
			queue_redraw()
	const HIGH := 50.0
	var _head: Dictionary
	var _best := -1.0
	var _sign := ""
	## Room left above it.
	var _gap: float

	func _init(head: Dictionary, gap: float) -> void:
		_head = head
		_gap = gap
		custom_minimum_size = Vector2(WIDE, HIGH + gap)
		if gap > 0.0:
			for state: String in ["normal", "hover", "pressed", "focus", "hover_pressed"]:
				var box := Look.theme.get_stylebox(state, "Button").duplicate() as StyleBoxFlat
				box.expand_margin_top = -gap
				add_theme_stylebox_override(state, box)
		mouse_default_cursor_shape = CURSOR_POINTING_HAND

	func _draw() -> void:
		var colour := Ui.TEXT if open or is_hovered() else Color(Ui.TEXT, 0.72)
		var mid := _gap + HIGH * 0.5
		if open:
			draw_rect(Rect2(0, mid - 18, 4, 36), Ui.ACCENT)
		Glyph.draw(self, kind(_head), Vector2(37, mid), 32, Ui.ACCENT if open else colour)
		Ui.write(self, Vector2(66, mid + 9), Words.pick(_head.title), 24, colour, 0.0, Ui.bold)
		if _best >= 0.0:
			Glyph.draw(self, _sign, Vector2(size.x - 74, mid), 20, Ui.AMBER)
			Ui.write(self, Vector2(size.x - 18, mid + 8), str(roundi(_best)), 22, Ui.TEXT, 1.0, Ui.bold)

	## `best` by mission, and the icon in front of it.
	func tell(best: Dictionary, icon: String) -> void:
		_best = best.get(_head.name, -1.0)
		_sign = icon
		queue_redraw()

	static func kind(m: Dictionary) -> String:
		if m.exam != null:
			return m.units[0].model
		if Menu.is_practice(m):
			return "cap"
		if m.blaze != null:
			return "fire"
		return "flood" if m.flood != null else "ruin"


## Vehicles, time and weather at a glance.
class Conditions extends Control:
	var _head: Dictionary

	func _init(head: Dictionary) -> void:
		_head = head
		custom_minimum_size = Vector2(WIDE - 64, 34)

	func _draw() -> void:
		var x := 14.0
		for u: Dictionary in _head.units:
			Glyph.draw(self, u.model, Vector2(x, 17), 28, Ui.OWN)
			x += 20.0
			x += Ui.write(self, Vector2(x, 24), Words.pick(u.name), 18) + 34.0
		var w: Dictionary = _head.weather
		var limit: float = _head.limit if _head.exam == null else _head.exam.parts.reduce(func(sum: float, p: Dictionary) -> float: return sum + p.limit, 0.0)
		var rest := [["clock", Words.say("minutes", { n = roundi(limit / 60.0) })], ["wind", "%d m/s" % roundi(w.wind)]]
		if w.rain > 0.0:
			rest.append(["rain", "%d mm/h" % roundi(w.rain)])
		for r: Array in rest:
			Glyph.draw(self, r[0], Vector2(x, 17), 24, Ui.DIM)
			x += 18.0
			x += Ui.write(self, Vector2(x, 24), r[1], 18, Ui.DIM) + 26.0
