class_name Menu extends Screen
## The missions, with the chosen one opened up. Behind it, that mission is being demonstrated.

## A mission was looked at, so that the picture behind can follow.
signal looked_at(scenario: String)
signal started(scenario: String, demonstration: bool)
signal asked_settings
signal asked_controls
signal asked_credits

const WIDE := 620.0

var _missions: Array
var _settings: Settings
var _chosen := 0
var _details := Look.column(12)
var _list: VBoxContainer


## `missions` are the heads of all scenarios.
func _init(missions: Array, settings: Settings) -> void:
	super()
	_settings = settings
	_missions = missions
	_missions.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.level < b.level or (a.level == b.level and a.name < b.name))
	body.position = Vector2(96, 78)
	body.custom_minimum_size.x = WIDE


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
	body.add_child(Look.space(34))
	_details = Look.column(14)
	_list = Look.column(4)
	body.add_child(_list)
	for i in _missions.size():
		var b := MissionButton.new(_missions[i], _settings.read("best").get(_missions[i].name, -1.0))
		b.focus_entered.connect(_choose.bind(i))
		b.pressed.connect(func() -> void: started.emit(_missions[i].name, false))
		_list.add_child(b)
	_unfold(_chosen)
	var foot := Look.row(6)
	for item: Array in [["settings", "gear", asked_settings.emit], ["controls", "pad", asked_controls.emit], ["credits", "star", asked_credits.emit], ["quit", "exit", get_tree().quit]]:
		var b := Look.button(Words.say(item[0]), item[1])
		b.add_theme_font_size_override("font_size", 17)
		b.add_theme_constant_override("icon_max_width", 22)
		b.pressed.connect(item[2])
		foot.add_child(b)
	body.add_child(Look.space(26))
	body.add_child(foot)


func _choose(i: int) -> void:
	if i == _chosen:
		return
	_chosen = i
	_unfold(i)
	looked_at.emit(chosen())


## Shows what a mission is about, right below its name.
func _unfold(i: int) -> void:
	if _details.get_parent():
		_details.get_parent().remove_child(_details)
	Look.empty(_details)
	if _missions.is_empty():
		return
	var m: Dictionary = _missions[i]
	for j in _list.get_child_count():
		(_list.get_child(j) as MissionButton).open = j == i
	_list.add_child(_details)
	_list.move_child(_details, i + 1)
	var indent := MarginContainer.new()
	indent.add_theme_constant_override("margin_left", 64)
	indent.add_theme_constant_override("margin_bottom", 22)
	_details.add_child(indent)
	var inner := Look.column(16)
	indent.add_child(inner)
	var brief := Look.label("\n".join(m.brief.map(func(t: Dictionary) -> String: return Words.pick(t))), 18, Color(Ui.TEXT, 0.88))
	brief.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	brief.custom_minimum_size.x = WIDE - 64
	brief.add_theme_constant_override("line_spacing", 7)
	inner.add_child(brief)
	inner.add_child(Conditions.new(m))
	var row := Look.row(10)
	var start := Look.button(Words.say("start"), "play", true)
	start.pressed.connect(func() -> void: started.emit(m.name, false))
	row.add_child(start)
	var watch := Look.button(Words.say("watch"), "cap")
	watch.pressed.connect(func() -> void: started.emit(m.name, true))
	row.add_child(watch)
	inner.add_child(row)


func back() -> void:
	pass


## A line of the list: what kind of disaster, its name, and the best result so far.
class MissionButton extends Button:
	var open := false:
		set(v):
			open = v
			queue_redraw()
	var _head: Dictionary
	var _best: float

	func _init(head: Dictionary, best: float) -> void:
		_head = head
		_best = best
		custom_minimum_size = Vector2(WIDE, 62)
		mouse_default_cursor_shape = CURSOR_POINTING_HAND

	func _draw() -> void:
		var colour := Ui.TEXT if open or is_hovered() else Color(Ui.TEXT, 0.72)
		if open:
			draw_rect(Rect2(0, 12, 4, 38), Ui.ACCENT)
		Glyph.draw(self, kind(_head), Vector2(37, 31), 34, Ui.ACCENT if open else colour)
		Ui.write(self, Vector2(66, 40), Words.pick(_head.title), 25, colour, 0.0, Ui.bold)
		if _best >= 0.0:
			Glyph.draw(self, "star", Vector2(size.x - 74, 31), 20, Ui.AMBER)
			Ui.write(self, Vector2(size.x - 18, 39), str(roundi(_best)), 23, Ui.TEXT, 1.0, Ui.bold)

	static func kind(m: Dictionary) -> String:
		if m.exam != null:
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
		var rest := [["clock", Words.say("minutes", { n = roundi(_head.limit / 60.0) })], ["wind", "%d m/s" % roundi(w.wind)]]
		if w.rain > 0.0:
			rest.append(["rain", "%d mm/h" % roundi(w.rain)])
		for r: Array in rest:
			Glyph.draw(self, r[0], Vector2(x, 17), 24, Ui.DIM)
			x += 18.0
			x += Ui.write(self, Vector2(x, 24), r[1], 18, Ui.DIM) + 26.0
