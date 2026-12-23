class_name Hud extends Control
## Everything laid over the picture during a mission: puts the parts in place and decides what a click means.

var _desk: Desk
var _markers: Markers
var _popover: Popover
var _map: Chart
var _small: Chart
var _refusal: Control
var _drift: Control


func _init(desk: Desk) -> void:
	_desk = desk
	set_anchors_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_IGNORE
	_markers = Markers.new(desk)
	_popover = Popover.new(desk)
	_small = Chart.new(desk)
	_map = Chart.new(desk, true)
	_map.hide()
	var cases := Cases.new(desk)
	_fill(Osd.new(desk))
	_fill(_markers)
	_put(Compass.new(desk), Vector2(0.5, 0), Vector2(-400, 12), Vector2(800, 112))
	_put(Alarm.new(desk), Vector2(0.5, 0), Vector2(-400, 134), Vector2(800, 200))
	_put(Journal.new(desk), Vector2.ZERO, Vector2(28, 92), Vector2(520, 200))
	_put(Clock.new(desk), Vector2.ZERO, Vector2(28, 18), Vector2(300, 60))
	_put(cases, Vector2(1, 0), Vector2(-416, 18), Vector2(396, 700))
	_put(_small, Vector2(0, 1), Vector2(24, -312), Vector2(288, 288))
	_put(Inset.new(desk), Vector2.ONE, Vector2(-424, -249), Vector2(400, 225))
	_put(Strip.new(desk), Vector2(0.5, 1), Vector2(-520, -112), Vector2(1040, 88))
	_put(Step.new(desk), Vector2(0.5, 1), Vector2(-450, -218), Vector2(900, 90))
	_put(Instruction.new(desk), Vector2(0.5, 1), Vector2(-480, -268), Vector2(960, 140))
	_refusal = _put(Refusal.new(desk), Vector2(0.5, 1), Vector2(-450, -218), Vector2(900, 34))
	_put(Tally.new(desk), Vector2(1, 0), Vector2(-416, 18), Vector2(396, 260))
	_drift = _put(Drift.new(desk), Vector2(0, 1), Vector2(24, -312), Vector2(358, 288))
	_put(Sticks.new(desk), Vector2.ONE, Vector2(-424, -377), Vector2(400, 112))
	_put(Subtitle.new(desk), Vector2(0.5, 1), Vector2(-700, -360), Vector2(1400, 130))
	add_child(_map)
	_fill(_popover)
	for chart: Chart in [_small, _map]:
		chart.pointed.connect(_about_place)
		chart.picked_person.connect(_about_person)
		chart.picked_unit.connect(func(i: int) -> void: desk.deck.unit = i)
		desk.session.opened.connect(chart.open)
		desk.session.pictured.connect(chart.picture)
	cases.picked.connect(_about_person)
	desk.pilot.pointed.connect(_point)
	desk.deck.view_changed.connect(_sort)
	desk.session.opened.connect(func(_s: Dictionary) -> void: _sort())
	desk.deck.unit_changed.connect(func(_i: int) -> void: _popover.hide())
	resized.connect(_arrange)


## What is of no use now makes room for what is.
func _sort() -> void:
	if not _desk.session.is_running():
		return
	var scenario: Dictionary = _desk.session.scenery.scenario
	var flown: bool = Lesson.is_flown(scenario) and _desk.settings.read("hints")
	_popover.hide()
	_map.visible = _desk.deck.map_open
	_drift.visible = flown and not _desk.deck.map_open
	_small.visible = not flown and not _desk.deck.map_open
	_refusal.offset_top = -318.0 if scenario.exam != null else -218.0
	_refusal.offset_bottom = _refusal.offset_top + 34.0


func _fill(part: Control) -> void:
	part.set_anchors_preset(PRESET_FULL_RECT)
	add_child(part)


## Hangs a part on a corner or edge of the screen, `anchor` running from 0 to 1.
func _put(part: Control, anchor: Vector2, from: Vector2, wide: Vector2) -> Control:
	part.anchor_left = anchor.x
	part.anchor_right = anchor.x
	part.anchor_top = anchor.y
	part.anchor_bottom = anchor.y
	part.offset_left = from.x
	part.offset_top = from.y
	part.offset_right = from.x + wide.x
	part.offset_bottom = from.y + wide.y
	add_child(part)
	return part


func _arrange() -> void:
	_markers.covered = [Rect2(0, 0, 360, 280), Rect2(size.x - 430, 0, 430, 200)]
	var room := Rect2(332, 128, size.x - 332 - 440, size.y - 128 - 226)
	_map.position = room.position
	_map.size = room.size


## A click into the open picture: a marker, something the camera has found, or a place.
func _point(at: Vector2) -> void:
	var spot := _markers.under(at)
	match spot.get("kind", ""):
		"person": _about_person(spot.id, at)
		"unit": _desk.deck.unit = spot.id
		"report": _popover.open(at, "", _desk.choices.report.bind(spot.id))
		_: _point_at_world(at)


func _point_at_world(at: Vector2) -> void:
	var u := _desk.deck.mine()
	if _desk.rig.is_through():
		var hit := Osd.hit(Rect2(Vector2.ZERO, size), u, at)
		if hit != Vector2.INF:
			_desk.session.order({ do = "mark", unit = u.id, mark = "person", at = [hit.x, hit.y] })
			return
	var ray := _desk.rig.ray(at)
	var met := _desk.session.pick(ray[0], ray[1])
	if met:
		_about_place(met.at, at)


func _about_place(place: Vector3, at: Vector2) -> void:
	_popover.open(at, "", _desk.choices.place.bind(place))


func _about_person(id: String, at: Vector2) -> void:
	_popover.open(at, Words.full_name(_desk.roster.person(id)), _desk.choices.person.bind(id))
