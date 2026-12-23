class_name World extends Node3D
## Everything to be seen outside the control station, built from the scenery and moved by the frames.

var sky: Sky3D
var rain: Rain
var ground: Ground
var far: Far
var open_water: OpenWater
var water: Water
var wake: Wake
var masonry: Masonry
var dust: Dust
var wires: Wires
var woods: Woods
var turf: Turf
var props: Props
var fleet: Fleet
var swirls: Array[Swirl] = []
var visitor: Visitor
var crowd: Crowd
var cargo: Cargo
var blaze: Blaze

## How much the ground gives off when something blows on it.
var _dry := 0.0
## Level of the open sea, and where a river comes in.
var _sea := -INF
var _inflow := Vector3.INF


func build(scenery: Dictionary) -> void:
	for view in get_children():
		remove_child(view)
		view.queue_free()
	sky = Sky3D.new()
	rain = Rain.new()
	ground = Ground.new()
	far = Far.new()
	water = Water.new()
	wake = Wake.new()
	masonry = Masonry.new()
	dust = Dust.new()
	wires = Wires.new()
	woods = Woods.new()
	turf = Turf.new()
	props = Props.new()
	fleet = Fleet.new()
	visitor = Visitor.new()
	crowd = Crowd.new()
	cargo = Cargo.new()
	blaze = Blaze.new()
	for view: Node in [sky, rain, far, ground, water, wake, masonry, dust, wires, woods, turf, props, fleet, visitor, crowd, cargo, blaze]:
		add_child(view)
	var weather: Dictionary = scenery.scenario.weather
	var wet := clampf(weather.rain * 0.12 + (0.25 if weather.sky == "misty" else 0.0), 0.0, 1.0)
	_dry = clampf(1.0 - wet * 2.0, 0.0, 1.0)
	RenderingServer.global_shader_parameter_set("wetness", wet)
	sky.build(weather)
	rain.build(weather.rain, sky)
	ground.build(scenery)
	turf.build(ground)
	open_water = OpenWater.new(scenery, sky, ground)
	water.build(scenery, open_water, ground)
	far.build(scenery.site, open_water)
	_sea = -INF
	_inflow = Vector3.INF
	var waters: Variant = scenery.site.waters
	if waters != null:
		if waters.shore != null or waters.coast:
			_sea = waters.tide + (0.0 if scenery.scenario.flood == null else scenery.scenario.flood.tide)
		if waters.river != null:
			_inflow = (Enu.point(waters.river.inflow[0]) + Enu.point(waters.river.inflow[1])) * 0.5
	far.set_levels(_sea, _sea)
	wires.build(scenery.wires)
	var dark := 1.0 - clampf(sky.day.get_luminance() * 1.6, 0.0, 1.0)
	masonry.light(0.0 if scenery.scenario.ground != null else 0.03 + 0.35 * dark, sky.day)
	for batch: Dictionary in scenery.batches:
		if masonry.knows(batch.name):
			masonry.add(batch)
		elif woods.knows(batch.name):
			woods.add(batch)
		elif props.knows(batch.name):
			props.add(batch)
	dust.build(scenery.buildings)
	fleet.build(scenery.units)
	swirls.assign(scenery.units.map(func(u: Dictionary) -> Swirl: return Swirl.new(u.model)))
	for swirl in swirls:
		add_child(swirl)
	if "water" in scenery:
		wake.build(scenery.units, water)
	crowd.build(scenery, ground)
	blaze.build(scenery, sky)


func draw(frame: Dictionary, span: float, cameras: Array[Camera3D]) -> void:
	RenderingServer.global_shader_parameter_set("wind", frame.wind)
	rain.draw(frame.wind, span)
	open_water.draw(frame.time)
	wake.draw(frame.units, cameras[0].global_position, span)
	water.draw(wake)
	fleet.draw(frame.units, span)
	for i in mini(swirls.size(), frame.units.size()):
		var at: Vector3 = frame.units[i].pose.origin
		var stream := water.current(at)
		swirls[i].draw(frame.units[i], water.level(at), Vector3(stream.x, 0.0, -stream.y), _dry, frame.wind, span)
	visitor.draw(frame.visitor, frame.hook, frame.wind, span)
	woods.focus(cameras)
	turf.draw(frame.units, cameras, ground)
	props.focus(cameras)
	crowd.focus(deg_to_rad(cameras.map(func(c: Camera3D) -> float: return c.fov).min()))
	crowd.draw(frame, span)
	cargo.draw(frame.parcels)
	masonry.burn(frame.flames)
	dust.draw(frame.shake, frame.wind, span)
	blaze.draw(frame, fleet.beams(), span)


func picture(pictures: Dictionary) -> void:
	if "water" in pictures:
		water.update(pictures.water)
		if _inflow.is_finite():
			far.set_levels(_sea, water.level(_inflow))
	if "smoke" in pictures:
		blaze.update(pictures.smoke)
	if "debris" in pictures:
		masonry.pile(pictures.debris)
		props.pile(pictures.debris)
