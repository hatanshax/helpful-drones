class_name Hud extends Control
## Everything laid over the picture during a mission: puts the parts in place and decides what a click means.

var _desk: Desk
var _markers: Markers
var _popover: Popover
var _map: Chart
var _small: Chart
var _refusal: Control
var _drift: Control
var _sticks: Control
var _insets: Array[Control] = []
var _views: Control

## From the edge of the screen, and between parts, on the canvas.
const EDGE := 24.0
const GAP := 8.0
## Narrower than this a small picture is of no use.
const LEAST := 240.0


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
	# Opposite the scale that tells how far the camera looks down.
	_put(Dial.new(desk), Vector2(0.5, 0.5), Vector2(-486, -70), Vector2(140, 140))
	_put(Compass.new(desk), Vector2(0.5, 0), Vector2(-400, 12), Vector2(800, 112))
	_put(Alarm.new(desk), Vector2(0.5, 0), Vector2(-400, 134), Vector2(800, 200))
	_put(Journal.new(desk), Vector2.ZERO, Vector2(28, 92), Vector2(520, 200))
	_put(Clock.new(desk), Vector2.ZERO, Vector2(28, 18), Vector2(300, 60))
	_put(cases, Vector2(1, 0), Vector2(-416, 18), Vector2(396, 700))
	_put(_small, Vector2(0, 1), Vector2(24, -312), Vector2(288, 288))
	_views = _put(Views.new(desk), Vector2.ONE, Vector2.ZERO, Vector2.ZERO)
	for i in Rig.SMALL:
		_insets.append(_put(Inset.new(desk, i), Vector2.ONE, Vector2.ZERO, Vector2.ZERO))
	_put(Strip.new(desk), Vector2(0.5, 1), Vector2(-540, -112), Vector2(1080, 88))
	_put(Step.new(desk), Vector2(0.5, 1), Vector2(-450, -218), Vector2(900, 90))
	_put(Instruction.new(desk), Vector2(0.5, 1), Vector2(-480, -268), Vector2(960, 140))
	_refusal = _put(Refusal.new(desk), Vector2(0.5, 1), Vector2(-450, -218), Vector2(900, 34))
	_put(Tally.new(desk), Vector2(1, 0), Vector2(-416, 18), Vector2(396, 260))
	_drift = _put(Drift.new(desk), Vector2(0, 1), Vector2(24, -312), Vector2(358, 288))
	_sticks = _put(Sticks.new(desk), Vector2.ONE, Vector2.ZERO, Vector2.ZERO)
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
	desk.settings.changed.connect(func(_name: String) -> void: _sort())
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
	_stack()


## The small pictures above the views, as wide as the vehicles beside them leave room for, and the sticks on top: always as high as
## in this mission it can get, so that nothing moves while one looks about.
func _stack() -> void:
	var many := _desk.deck.units.size()
	var ways := _desk.deck.views().size()
	var wide := minf(400.0, size.x - EDGE - Strip.reach(many, size.x).y - GAP)
	var up := EDGE
	if wide < LEAST:
		# Beside so many there is none: above them.
		wide = 400.0
		up += Strip.HIGH + GAP
	_hang(_views, up, Vector2(wide, Views.SIDE))
	if many > 1 or ways > 1:
		up += Views.SIDE + GAP
	var high := roundf(wide * 9.0 / 16.0)
	for i in _insets.size():
		_hang(_insets[i], up + (high + GAP) * i, Vector2(wide, high))
	_hang(_sticks, up + (high + GAP) * mini(maxi(many - 1, int(ways > 1)), Rig.SMALL), Vector2(400, 112))


## Puts a part so far above the lower right corner.
func _hang(part: Control, up: float, wide: Vector2) -> void:
	part.offset_right = -EDGE
	part.offset_left = -EDGE - wide.x
	part.offset_bottom = -up
	part.offset_top = -up - wide.y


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
	_stack()


## A click into the open picture: a marker, something the camera has found, or a place.
func _point(at: Vector2) -> void:
	var spot := _markers.under(at)
	match spot.get("kind", ""):
		"person": _about_person(spot.id, at)
		"unit": _popover.open(at, Words.pick(_desk.deck.board.units[spot.id].name), _desk.choices.unit.bind(spot.id))
		"report": _popover.open(at, "", _desk.choices.report.bind(spot.id))
		_: _point_at_world(at)


func _point_at_world(at: Vector2) -> void:
	if _desk.rig.is_through():
		if not _desk.deck.shows():
			return
		var hit := Osd.hit(Rect2(Vector2.ZERO, size), _desk.deck.seer(), at)
		if hit:
			if hit.known:
				var near: Array = _desk.roster.people()
				if near:
					near.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return Enu.distance(a.at, hit.at) < Enu.distance(b.at, hit.at))
					if Enu.distance(near[0].at, hit.at) < 10.0:
						_about_person(near[0].id, at)
						return
			else:
				_desk.session.order({ do = "pin", mark = "person", at = hit.at })
				return
	var ray := _desk.rig.ray(at)
	var met := _desk.session.pick(ray[0], ray[1])
	if met:
		_about_place(met.at + _desk.rig.off(), at)


func _about_place(place: Vector3, at: Vector2) -> void:
	_popover.open(at, "", _desk.choices.place.bind(place))


func _about_person(id: String, at: Vector2) -> void:
	_popover.open(at, Words.full_name(_desk.roster.person(id)), _desk.choices.person.bind(id))
