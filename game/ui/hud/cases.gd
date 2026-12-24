class_name Cases extends Part
## Everybody found so far: how urgent, what is known, and how far help has come.

signal picked(id: String, screen: Vector2)

const WIDE := 316.0
const HIGH := 78.0
const DONE := 34.0
const BUTTONS := 38.0
const GAP := 8.0
const STAGES := ["contacted", "supported", "extracting", "safe"]
const URGENCY := ["immediate", null, "delayed", "minor"]

## What the mouse can hit: person, area and, for buttons, the tag.
var _spots: Array[Dictionary] = []


func _init(desk_: Desk) -> void:
	super(desk_)
	mouse_filter = MOUSE_FILTER_STOP
	mouse_default_cursor_shape = CURSOR_POINTING_HAND


func _draw() -> void:
	_spots.clear()
	var people := desk.roster.people()
	people.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return _rank(a) < _rank(b))
	var y := 0.0
	for p: Dictionary in people:
		var x := size.x - WIDE
		if p.stage == "safe":
			_draw_done(Rect2(x, y, WIDE, DONE), p)
			y += DONE + GAP * 0.5
			continue
		var ask: bool = p.tag == null and p.responds != null and p.report != null
		var area := Rect2(x, y, WIDE, HIGH + (BUTTONS if ask else 0.0))
		_draw_case(area, p)
		if ask:
			_draw_tags(Rect2(x + 14, y + HIGH - 4, WIDE - 22, BUTTONS - 6), p)
		y += area.size.y + GAP
	desk.focus = ""
	var mouse := get_local_mouse_position()
	for s in _spots:
		if s.area.has_point(mouse):
			desk.focus = s.person


static func _rank(p: Dictionary) -> int:
	return (1000 if p.stage == "safe" else URGENCY.find(p.tag) * 100) + p.number


func _draw_done(area: Rect2, p: Dictionary) -> void:
	Ui.panel(self, area, Color(Ui.INK, 0.5))
	Glyph.draw(self, "check", area.position + Vector2(22, DONE * 0.5), 20, Ui.GOOD)
	Ui.write(self, area.position + Vector2(40, 23), Words.full_name(p), 16, Ui.DIM)


func _draw_case(area: Rect2, p: Dictionary) -> void:
	_spots.push_front({ area = area, person = p.id })
	var hot: bool = desk.focus == p.id
	Ui.panel(self, area, Color(Ui.INK, 0.88) if hot else Color(Ui.INK, 0.72))
	var tag: Color = Ui.TAGS.get(p.tag, Color(1, 1, 1, 0.35))
	Ui.panel(self, Rect2(area.position, Vector2(6, area.size.y)), tag, 3)
	var at := area.position + Vector2(20, 0)
	var x := area.end.x - 22.0
	for icon: Array in _signs(p):
		Glyph.draw(self, icon[0], Vector2(x, at.y + 24), 22, icon[1])
		x -= 27.0
	var room := x - at.x
	var name := Ui.fit(Words.full_name(p), 20, room, Ui.bold)
	var w := Ui.write(self, at + Vector2(0, 31), name, 20, Ui.TEXT, 0.0, Ui.bold)
	if p.age != null and w + 50.0 < room:
		Ui.write(self, at + Vector2(w + 9, 31), Words.say("years", { n = int(p.age) }), 16, Ui.DIM)
	_draw_way(Rect2(at.x, at.y + 51, area.size.x - 78, 10), p)
	_draw_help(area.position + Vector2(area.size.x - 26, 56), p)


## What to know at a glance, most important on the right.
func _signs(p: Dictionary) -> Array:
	var out := []
	if p.responds == false:
		out.append(["silent", Ui.DANGER])
	elif p.weak == true:
		out.append(["weak", Color(Ui.DANGER, 0.45 + 0.55 * pulse())])
	if p.talking:
		out.append(["talk", Ui.TEXT])
	if p.needs != null:
		out.append([p.needs, Ui.AMBER])
	if p.walks == true:
		out.append(["walk", Ui.DIM])
	return out


## Contact, supplies, rescue, safety: a line that fills.
func _draw_way(rect: Rect2, p: Dictionary) -> void:
	var gone := STAGES.find(p.stage)
	var w := (rect.size.x - 12.0) / 4.0
	for i in 4:
		var part := Rect2(rect.position + Vector2(i * (w + 4.0), 2), Vector2(w, 6))
		Ui.panel(self, part, Ui.TEXT if i <= gone else Color(1, 1, 1, 0.16), 3)
		if i == gone + 1 and (p.talking or p.crew != null):
			Ui.panel(self, part, Color(Ui.ACCENT, 0.25 + 0.75 * pulse()), 3)


## Who comes, or what is missing before somebody can.
func _draw_help(at: Vector2, p: Dictionary) -> void:
	if p.crew != null:
		Glyph.draw(self, "crew", at, 26, Ui.GOOD)
	elif p.air:
		Glyph.draw(self, "helicopter", at, 25, Ui.GOOD if p.stage == "extracting" else Ui.DIM)
	elif p.boat:
		Glyph.draw(self, "boat", at, 24, Ui.GOOD if p.stage == "extracting" else Ui.DIM)
	elif p.wants != null:
		Glyph.draw(self, "map", at, 24, Ui.AMBER)
	elif p.open:
		Glyph.draw(self, "crew", at, 26, Ui.DIM)


func _draw_tags(rect: Rect2, p: Dictionary) -> void:
	var w := (rect.size.x - 12.0) / 3.0
	var i := 0
	for tag: String in ["immediate", "delayed", "minor"]:
		var area := Rect2(rect.position + Vector2(i * (w + 6.0), 0), Vector2(w, rect.size.y))
		var hot := area.has_point(get_local_mouse_position())
		Ui.panel(self, area, Color(Ui.TAGS[tag], 1.0 if hot else 0.82), 6)
		Ui.write(self, area.get_center() + Vector2(0, 6), Ui.fit(Words.say("tag_" + tag), 15, w - 6, Ui.bold), 15, Ui.INK, 0.5, Ui.bold)
		_spots.push_front({ area = area, person = p.id, report = p.report, tag = tag })
		i += 1


func _has_point(p: Vector2) -> bool:
	return _spots.any(func(s: Dictionary) -> bool: return s.area.has_point(p))


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		for s in _spots:
			if s.area.has_point(event.position):
				if "tag" in s:
					desk.session.order({ do = "triage", report = s.report, tag = s.tag })
				else:
					picked.emit(s.person, get_global_transform() * event.position)
				break
		accept_event()
