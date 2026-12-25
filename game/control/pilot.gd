class_name Pilot extends Node
## Turns sticks, keys and mouse into orders for the vehicle in hand, and for the camera one looks through. Shows nothing.

## Someone clicked into the picture, in pixels.
signal pointed(screen: Vector2)
## The camera behind the vehicle is to turn by radians and to change its distance by a factor.
signal orbited(by: Vector2, factor: float)
signal recentred
signal asked_menu
signal asked_help
signal asked_step

const EXPO := 0.45
## The mast as low as the camera still sees over the robot's raised flippers.
const LOOKOUT := 0.35
const PRESSES := ["step", "halt", "home", "view", "camera", "map", "thermal", "lamp", "speaker", "drop", "quiet", "withdraw", "mast", "hose", "ahead", "next_unit", "unit_1", "unit_2", "unit_3", "faster", "slower", "point"]

var active := false:
	set(v):
		active = v
		if not v:
			_release()

var _session: Session
var _deck: Deck
var _settings: Settings
var _sent := Vector4.INF
var _soft := Vector4.ZERO
var _aim := Vector2.ZERO # yaw, pitch
var _aimed := -INF # when it was last turned by hand
var _drag := false
## The right stick turns the camera at the moment.
var _lent := false
var _last := ""


func _init(session: Session, deck: Deck, settings: Settings) -> void:
	_session = session
	_deck = deck
	_settings = settings
	_deck.unit_changed.connect(func(_i: int) -> void:
		_release()
		_aimed = -INF)
	_deck.view_changed.connect(func() -> void: _aimed = -INF)


func _release() -> void:
	if _last and _sent != Vector4.ZERO and _sent != Vector4.INF and _session.is_running():
		_session.order({ do = "hands", unit = _last, x = 0.0, y = 0.0, z = 0.0, r = 0.0 })
	_sent = Vector4.INF
	_soft = Vector4.ZERO
	_drag = false


func _process(delta: float) -> void:
	if not active or _deck.mine().is_empty():
		return
	_fly(delta)
	_look(delta)


func _fly(delta: float) -> void:
	var want := _sticks()
	if _session.coached:
		if want.length() < 0.2:
			return
		# Touching the sticks takes over from the demonstration.
		_session.coached = false
	# Keys are on or off; hands are not.
	_soft = _soft.lerp(want, 1.0 - exp(-delta * (9.0 if want.length() > _soft.length() else 14.0)))
	if _soft.distance_to(want) < 0.01:
		_soft = want
	_last = _deck.id()
	if _sent.distance_to(_soft) > 0.005 or (_soft == Vector4.ZERO and _sent != Vector4.ZERO):
		if _sent == Vector4.INF and _soft == Vector4.ZERO:
			return
		_sent = _soft
		_session.order({ do = "hands", unit = _last, x = _soft.x, y = _soft.y, z = _soft.z, r = _soft.w })


func _drives() -> bool:
	return _deck.mine().model in ["crawler", "boat"]


## Forward, right, up, clockwise.
func _sticks() -> Vector4:
	var l := _stick(JOY_AXIS_LEFT_X, JOY_AXIS_LEFT_Y)
	var r := _stick(JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y)
	# What it does it goes on doing until it has been let go once, whatever the other hand reaches for or lets go of.
	_lent = _lent and r != Vector2.ZERO or Input.is_action_pressed("aim") and (_drives() or r == Vector2.ZERO)
	var keys := Vector4(Input.get_axis("back", "forward"), Input.get_axis("left", "right"), Input.get_axis("sink", "rise"), Input.get_axis("turn_left", "turn_right"))
	if keys != Vector4.ZERO:
		_deck.pad = false
		return Vector4(keys.x, 0.0, 0.0, clampf(keys.y + keys.w, -1.0, 1.0)) if _drives() else keys
	if l != Vector2.ZERO or r != Vector2.ZERO:
		_deck.pad = true
	if _lent:
		r = Vector2.ZERO
	if _drives():
		return Vector4(-l.y, 0.0, 0.0, l.x)
	if _settings.read("sticks") == 1:
		# Mode 1: left hand pitch and yaw, right hand throttle and roll.
		return Vector4(-l.y, r.x, -r.y, l.x)
	return Vector4(-r.y, r.x, -l.y, l.x)


static func _stick(x: JoyAxis, y: JoyAxis) -> Vector2:
	var v := Vector2(Input.get_joy_axis(0, x), Input.get_joy_axis(0, y))
	var n := v.length()
	if n < 0.09:
		return Vector2.ZERO
	var m := minf((n - 0.09) / 0.89, 1.0)
	return v / n * lerpf(m, m * m * m, EXPO)


func _look(delta: float) -> void:
	var turn := Vector2(Input.get_axis("look_right", "look_left"), Input.get_axis("look_down", "look_up")) * delta * 0.9
	if _lent:
		var r := _stick(JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y)
		turn += Vector2(-r.x, -r.y) * delta * 1.3
	var zoom := Input.get_joy_axis(0, JOY_AXIS_TRIGGER_RIGHT) - Input.get_joy_axis(0, JOY_AXIS_TRIGGER_LEFT)
	if absf(zoom) > 0.05:
		look(Vector2.ZERO, exp(-zoom * delta * 1.4))
	if turn != Vector2.ZERO:
		look(turn * (_deck.seer().camera.fov if _deck.view == Deck.View.EYE else 1.8), 1.0)


## Where the camera one looks through is meant to point: yaw, pitch. Others move it, too, so what was asked for counts only
## while the hand is on it.
func aim() -> Vector2:
	var now := Time.get_ticks_msec() / 1000.0
	if now - _aimed > 0.4 + _session.late:
		var c: Dictionary = _deck.seer().camera
		_aim = Vector2(c.yaw, c.pitch)
	_aimed = now
	return _aim


## Turns the camera one looks through by radians, and zooms by a factor.
func look(by: Vector2, zoom: float) -> void:
	if _deck.view != Deck.View.EYE:
		orbited.emit(Vector2(by.x, -by.y), zoom)
		return
	if zoom != 1.0:
		_session.order({ do = "zoom", unit = _deck.seer().id, by = zoom })
	if by != Vector2.ZERO:
		var a := aim()
		set_aim(Vector2(wrapf(a.x + by.x, -PI, PI), clampf(a.y + by.y, -PI / 2, 0.6)))


func set_aim(a: Vector2) -> void:
	_aim = a
	_session.order({ do = "look", unit = _deck.seer().id, yaw = a.x, pitch = a.y })


## Brings the camera back to what matters: one's own to where its vehicle goes, another's to the vehicle in hand.
func _straighten() -> void:
	recentred.emit()
	if _deck.view != Deck.View.EYE:
		return
	var u := _deck.seer()
	if u.id != _deck.id():
		_session.order({ do = "watch", unit = u.id, whom = _deck.id() })
		return
	# With the lens wide open. Once it looks there, on to what one needs next: straight down for landing, astern for backing out. While
	# water runs it goes where the camera looks.
	var flies: bool = "mode" in u
	var ahead := Vector2(0.0, -0.35 if flies else -0.2)
	var c: Dictionary = u.camera
	var there: bool = c.on == null and c.pan == 0.0 and c.zoom < 1.05 and absf(c.yaw) < 0.1 and absf(c.pitch - ahead.y) < 0.1 and not (u.nozzle and u.nozzle.open)
	_aim = (Vector2(0.0, -PI * 0.5) if flies else Vector2(PI, ahead.y)) if there else ahead
	_session.order({ do = "look", unit = u.id, yaw = _aim.x, pitch = _aim.y, fov = PI })


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey or event is InputEventMouseButton:
		_deck.pad = false
	elif event is InputEventJoypadButton:
		_deck.pad = true
	if not active:
		return
	if event.is_action_pressed("menu"):
		asked_menu.emit()
	elif event.is_action_pressed("help"):
		asked_help.emit()
	if _deck.mine().is_empty():
		return
	if event is InputEventMouseButton:
		_mouse(event)
	elif event is InputEventMouseMotion and _drag:
		var wide := maxf(_deck.seer().camera.fov, 0.05) if _deck.view == Deck.View.EYE else 3.0
		look(-event.relative / get_viewport().get_visible_rect().size.y * wide, 1.0)
	elif event.is_pressed() and not event.is_echo():
		for action: String in PRESSES:
			if event.is_action_pressed(action):
				_do(Bindings.AIMING.get(action, action) if Input.is_action_pressed("aim") else action, _deck.mine())
				return


func _mouse(event: InputEventMouseButton) -> void:
	match event.button_index:
		MOUSE_BUTTON_RIGHT:
			_drag = event.pressed
		MOUSE_BUTTON_WHEEL_UP:
			if event.pressed:
				look(Vector2.ZERO, 0.86)
		MOUSE_BUTTON_WHEEL_DOWN:
			if event.pressed:
				look(Vector2.ZERO, 1.0 / 0.86)
		MOUSE_BUTTON_LEFT:
			if event.pressed:
				pointed.emit(event.position)


func _do(action: String, u: Dictionary) -> void:
	match action:
		"step": asked_step.emit()
		"halt": _session.order({ do = "hold", unit = u.id })
		"home":
			if "mode" in u:
				_session.order({ do = "mode", unit = u.id, mode = "home" if u.mode != "home" else "hold" })
			else:
				_session.order({ do = "reach", unit = u.id, x = u.home[0], y = u.home[1] })
		"view": _deck.turn_view()
		"camera": _deck.turn_source()
		"map": _deck.map_open = not _deck.map_open
		"thermal": _session.order({ do = "thermal", unit = _deck.seer().id, on = not _deck.seer().camera.thermal })
		"lamp": _session.order({ do = "lamp", unit = u.id, on = not u.lamp })
		"speaker": _session.order({ do = "speaker", unit = u.id, on = not u.speaker })
		"drop":
			if u.cargo:
				_session.order({ do = "release", unit = u.id, item = u.cargo[0] })
		"quiet": _session.order({ do = "quiet", seconds = 20.0 })
		"withdraw": _session.order({ do = "withdraw" })
		"mast":
			# That of the robot whose picture it is, or else of the one in hand.
			var r := _deck.seer() if _deck.seer().model == "crawler" else u
			if r.model == "crawler":
				_session.order({ do = "mast", unit = r.id, up = LOOKOUT if r.mast > 0.6 else 1.0 })
		"hose":
			if u.nozzle:
				_session.order({ do = "hose", unit = u.id, on = not (u.nozzle.open or u.nozzle.auto) })
		"ahead": _straighten()
		# Whoever looks through another vehicle means that one.
		"next_unit": _deck.unit = _deck.source if _deck.source != _deck.unit else (_deck.unit + 1) % _deck.units.size()
		"faster": _session.speed = minf(_session.speed * 2.0, 4.0) if _session.speed > 0.0 else 1.0
		"slower": _session.speed = maxf(_session.speed * 0.5, 0.5)
		"point": pointed.emit(get_viewport().get_visible_rect().size * 0.5)
		"unit_1", "unit_2", "unit_3": _deck.unit = int(action.right(1)) - 1
