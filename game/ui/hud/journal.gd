class_name Journal extends Part
## What has just happened, fading away.

const KEEP := 13.0
const LINES := 6
const STEP := 30.0
## Facts by weight; the rest is plain.
const BAD := ["harmed", "propeller_lost", "crew_hurt", "conflict", "gas_ignored", "faded", "overboard", "bumped", "jet_near", "downwash", "burst", "shake_warning"]
const CARE := ["gas", "gas_met", "link_lost", "returning", "helicopter_due", "nothing_there", "search_again", "docked"]
const GOOD := ["freed", "handed_over", "searched", "sized_up", "fire_found", "fire_out", "valve_shut", "part_done"]
const ICONS := {
	checked = "check", took_off = "height", landed = "check", harmed = "wrench", propeller_lost = "wrench", link_lost = "link", link_back = "link", returning = "back",
	contacted = "talk", supplied = "relief", extracting = "crew", safe = "check", heard = "ear", triaged = "person", sent = "crew", nothing_there = "crew", freed = "crew",
	handed_over = "check", faded = "weak", shake_warning = "shake", shaken = "shake", crew_hurt = "crew", helicopter_due = "helicopter", helicopter_gone = "helicopter",
	conflict = "helicopter", downwash = "downwash", jet_near = "hazard", bumped = "hazard", burst = "relief", overboard = "life_buoy", gas = "gas", gas_ignored = "gas", gas_met = "gas", valve_shut = "gas", searched = "search", search_again = "search",
	quiet = "quiet", sized_up = "eye", fire_found = "fire", fire_out = "fire", person = "person", hazard = "hazard", blocked = "blocked", clear = "check", docked = "hazard", judged = "cap", part_done = "check",
}

var _lines: Array[Dictionary] = []
## Darkens the corner, so that clock and news can be read against any sky.
var _shade := GradientTexture2D.new()
var _depth := 0.0


func _init(desk_: Desk) -> void:
	super(desk_)
	var fade := Gradient.new()
	fade.offsets = [0.0, 0.45, 1.0]
	fade.colors = [Color(Ui.INK, 0.62), Color(Ui.INK, 0.36), Color(Ui.INK, 0.0)]
	_shade.gradient = fade
	_shade.fill = GradientTexture2D.FILL_RADIAL
	_shade.fill_to = Vector2(1.0, 0.0)
	desk.session.happened.connect(_hear)
	desk.session.opening.connect(func(_s: String) -> void: _lines.clear())


func _hear(fact: Dictionary) -> void:
	# Safe comes together with who handed them over, supported with what arrived; speech is in the subtitles.
	if fact.what in ["started", "over", "note", "spoke"] or (fact.what == "progress" and fact.stage in ["safe", "supported", "located", "suspected"]):
		return
	var text := desk.roster.tell(fact)
	if text.is_empty():
		return
	# The same news again takes the place of the old.
	_lines = _lines.filter(func(l: Dictionary) -> bool: return l.text != text)
	var what: String = fact.what
	var silent := desk.roster.unanswered(fact)
	var icon: String = "silent" if silent else ICONS.get(fact.get("stage", fact.get("mark", what)), ICONS.get(what, "check"))
	_lines.append({ text = text, icon = icon, born = tick(), colour = Ui.DANGER if what in BAD else (Ui.AMBER if silent or what in CARE else (Ui.GOOD if what in GOOD else Ui.TEXT)) })
	if _lines.size() > LINES:
		_lines.pop_front()


func _draw() -> void:
	var now := tick()
	while _lines and now - _lines[0].born > KEEP:
		_lines.pop_front()
	_depth = lerpf(_depth, _lines.size() * STEP, 1.0 - exp(-get_process_delta_time() * 4.0))
	draw_texture_rect(_shade, Rect2(-position, Vector2(560, 210 + _depth * 1.5)), false)
	var y := 0.0
	for i in range(_lines.size() - 1, -1, -1):
		var l := _lines[i]
		var age: float = now - l.born
		var show := clampf(age * 5.0, 0.0, 1.0) * clampf((KEEP - age) * 0.7, 0.0, 1.0) * lerpf(1.0, 0.55, float(_lines.size() - 1 - i) / LINES)
		var x := -18.0 * (1.0 - clampf(age * 5.0, 0.0, 1.0))
		Glyph.cast(self, l.icon, Vector2(x + 11, y + 12), 22, Color(l.colour, show))
		Ui.cast(self, Vector2(x + 32, y + 19), l.text, 19, Color(l.colour if l.colour != Ui.GOOD else Ui.TEXT, show))
		y += STEP
