class_name Ambience extends Node3D
## The place itself: wind, rain, water, fire, the town far off, and a crewed helicopter.

## Metres from the ear at which the water around it is sampled.
const RINGS := [4.0, 11.0, 26.0, 55.0]
const WAYS := 8

var _session: Session
var _world: World
var _scenario := {}

var _breeze := Loop.new("wind_light", -14.0).everywhere()
var _gale := Loop.new("wind_strong", -9.0).everywhere()
var _rain := Loop.new("rain_open", -10.0).everywhere()
var _rain_water := Loop.new("rain_water", -10.0).everywhere()
var _rain_roof := Loop.new("rain_roof", -8.0).everywhere()
var _town := Loop.new("town_morning", -12.0).everywhere()
var _siren := Loop.new("siren_far", -20.0).everywhere()
var _alarm := Loop.new("smoke_alarm_far", -14.0, 30.0)
var _flood := Loop.new("flood", -7.0).everywhere()
var _river := Loop.new("river", -10.0).everywhere()
var _sea := Loop.new("sea", -10.0).everywhere()
var _breach := Loop.new("breach", -3.0, 26.0)
var _generator := Loop.new("generator", -13.0, 4.0)
var _far := Loop.new("helicopter_far", -5.0, 180.0)
var _near := Loop.new("helicopter_near", 1.0, 40.0)
var _crackle := Loop.new("fire_crackle", -5.0, 5.0)
var _roar := Loop.new("fire_roar", -5.0, 9.0)

var _ear := Vector3.INF
var _swift := 0.0
## Shares of rushing and of still water around, whether it is over water, and whether there is a roof above.
var _rush := 0.0
var _still := 0.0
var _afloat := 0.0
var _under := 0.0
var _way := Vector3.ZERO
var _look := 0.0
var _call := 40.0


func _init(session: Session, world: World) -> void:
	_session = session
	_world = world
	for part: Loop in [_breeze, _gale, _rain, _rain_water, _rain_roof, _town, _siren, _alarm, _flood, _river, _sea, _breach, _generator, _far, _near, _crackle, _roar]:
		add_child(part)


func open(scenery: Dictionary) -> void:
	_scenario = scenery.scenario
	_ear = Vector3.INF
	_call = randf_range(20.0, 60.0)
	_generator.position = _on_ground(_scenario.base) + Vector3.UP
	if _scenario.flood != null and _scenario.flood.get("breach") != null:
		var b: Dictionary = _scenario.flood.breach
		_breach.position = _on_ground([(b.from[0] + b.to[0]) * 0.5, (b.from[1] + b.to[1]) * 0.5])


func _on_ground(at: Array) -> Vector3:
	var p := Vector3(at[0], 0.0, -at[1])
	p.y = _world.ground.height(p)
	return p


func draw(frame: Dictionary, board: Dictionary, delta: float) -> void:
	var camera := get_viewport().get_camera_3d()
	if camera == null or _scenario.is_empty():
		return
	var ear := camera.global_position
	# Views jump; wind in the ears does not.
	var moved := ear.distance_to(_ear) / maxf(delta, 0.001) if _ear.is_finite() else 0.0
	_ear = ear
	if moved < 40.0:
		_swift = lerpf(_swift, moved, 1.0 - exp(-delta * 1.5))
	_look -= delta
	if _look < 0.0:
		_look = 0.25
		_survey(ear)
	var up := clampf(ear.y - _world.ground.height(ear), 0.0, 120.0)
	_blow(frame.wind.length(), up, delta)
	_pour(delta)
	_flow(up, delta)
	_bustle(board, up, delta)
	_burn(frame.flames, delta)
	_fly_by(frame.visitor, ear, delta)


## What is around the ear: how much of the water rushes, and where most of it is.
func _survey(ear: Vector3) -> void:
	var rush := 0.0
	var still := 0.0
	var way := Vector3.ZERO
	for ring: float in RINGS:
		for k in WAYS:
			var d := Vector3(cos(k * TAU / WAYS), 0.0, sin(k * TAU / WAYS)) * ring
			var level := _world.water.level(ear + d)
			if level == -INF:
				continue
			var v := _world.water.current(ear + d).length()
			var h := ear.y - level
			# Every ring stands for as much more water as it is farther away.
			var near := ring * ring / (ring * ring + h * h) / (1.0 + ring * 0.012)
			rush += v * v * near
			way += d / ring * v * v * near
			if v < 0.35:
				still += near
	var n := RINGS.size() * WAYS
	_rush = sqrt(rush / n)
	_still = still / n
	_way = way / maxf(rush, 0.001)
	_afloat = 1.0 if _world.water.level(ear) > -INF else 0.0
	_under = 1.0 if _session.free_way(ear, ear + Vector3.UP * 25.0) < 0.98 else 0.0


func _blow(wind: float, up: float, delta: float) -> void:
	# Little wind close to the ground, more above the roofs, and one's own speed on top.
	var felt := wind * lerpf(0.45, 1.15, clampf(up / 40.0, 0.0, 1.0)) * lerpf(1.0, 0.35, _under) + _swift * 0.55
	_breeze.drive(smoothstep(0.3, 5.0, felt) * (1.0 - 0.6 * smoothstep(7.0, 14.0, felt)), delta, 1.0, 1.5)
	_gale.drive(smoothstep(5.0, 17.0, felt), delta, lerpf(0.9, 1.15, clampf(felt / 18.0, 0.0, 1.0)), 1.5)


func _pour(delta: float) -> void:
	var rain := clampf(_scenario.weather.rain / 12.0, 0.0, 1.6) ** 0.6
	_rain.drive(rain * (1.0 - 0.75 * _under) * (1.0 - 0.45 * _afloat), delta, 1.0, 2.0)
	_rain_water.drive(rain * _afloat * (1.0 - 0.75 * _under), delta, 1.0, 2.0)
	_rain_roof.drive(rain * _under, delta, 1.0, 2.0)


func _flow(up: float, delta: float) -> void:
	var loud := smoothstep(0.05, 1.5, _rush)
	var wild: bool = _scenario.flood != null
	for water: Loop in [_flood, _river]:
		water.position = _ear + _way * 10.0
		water.panning_strength = clampf(_way.length() * 1.4, 0.0, 1.0)
		water.drive(loud if (water == _flood) == wild else 0.0, delta, 1.0, 1.5)
	_sea.drive(0.0 if wild else smoothstep(0.02, 0.5, _still) * 0.8, delta, 1.0, 1.5)
	_breach.drive(1.0 if wild and _scenario.flood.get("breach") != null else 0.0, delta, 1.0, 1.0)


## People at work, near and far. They fall silent when asked to.
func _bustle(board: Dictionary, up: float, delta: float) -> void:
	var hush: float = 0.12 if board.get("quiet", 0.0) > 0.0 else 1.0
	var wild: bool = _scenario.flood != null
	_generator.drive(0.0 if hush < 1.0 else 1.0, delta, 1.0, 2.0)
	_town.drive((0.25 if wild else 0.8) * hush, delta, 1.0, 1.0)
	_call -= delta
	if _call < -32.0:
		_call = randf_range(60.0, 150.0)
	_siren.drive(sin(clampf(-_call / 32.0, 0.0, 1.0) * PI) * hush, delta, 1.0, 1.0)


func _burn(flames: Array, delta: float) -> void:
	var power := 0.0
	var middle := Vector3.ZERO
	var nearest := Vector3.ZERO
	var best := INF
	for f: Dictionary in flames:
		if f.power <= 0.0:
			continue
		power += f.power
		middle += f.at * f.power
		var d := _ear.distance_to(f.at) / sqrt(f.power)
		if d < best:
			best = d
			nearest = f.at
	if power > 0.0:
		_roar.position = middle / power
		_crackle.position = nearest
		_alarm.position = middle / power
	_roar.drive(clampf(sqrt(power / 3000.0), 0.0, 1.3), delta, 1.0, 2.0)
	_crackle.drive(clampf(sqrt(power / 400.0), 0.0, 1.0), delta, 1.0, 2.0)
	_alarm.drive(1.0 if power > 0.0 else 0.0, delta, 1.0, 2.0)


func _fly_by(visitor: Variant, ear: Vector3, delta: float) -> void:
	var here := visitor != null
	var close := 0.0
	if here:
		_far.position = visitor
		_near.position = visitor
		close = 1.0 - smoothstep(70.0, 260.0, ear.distance_to(visitor))
	_far.drive(1.0 - close if here else 0.0, delta, 1.0, 1.0)
	_near.drive(close, delta, 1.0, 1.0)
