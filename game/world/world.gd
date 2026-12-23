class_name World extends Node3D
## Everything to be seen outside the control station, built from the scenery and moved by the frames.

var sky: Sky3D
var ground: Ground
var far: Far
var open_water: OpenWater
var water: Water
var masonry: Masonry
var wires: Wires
var woods: Woods
var props: Props
var fleet: Fleet
var visitor: Visitor
var crowd: Crowd
var cargo: Cargo
var blaze: Blaze


func build(scenery: Dictionary) -> void:
	for view in get_children():
		remove_child(view)
		view.queue_free()
	sky = Sky3D.new()
	ground = Ground.new()
	far = Far.new()
	water = Water.new()
	masonry = Masonry.new()
	wires = Wires.new()
	woods = Woods.new()
	props = Props.new()
	fleet = Fleet.new()
	visitor = Visitor.new()
	crowd = Crowd.new()
	cargo = Cargo.new()
	blaze = Blaze.new()
	for view: Node3D in [sky, far, ground, water, masonry, wires, woods, props, fleet, visitor, crowd, cargo, blaze]:
		add_child(view)
	var weather: Dictionary = scenery.scenario.weather
	RenderingServer.global_shader_parameter_set("wetness", clampf(weather.rain * 0.12 + (0.25 if weather.sky == "misty" else 0.0), 0.0, 1.0))
	sky.build(weather)
	ground.build(scenery)
	open_water = OpenWater.new(scenery, sky)
	water.build(scenery, ground.heights, open_water)
	far.build(scenery.site, open_water)
	var waters: Variant = scenery.site.waters
	if waters != null:
		var flood: Variant = scenery.scenario.flood
		var sea: float = waters.tide if flood == null else flood.tide
		far.set_levels(sea, sea if waters.river == null else 2.4 if flood == null else 5.4)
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
	fleet.build(scenery.units)
	crowd.build(scenery, ground)
	blaze.build(scenery, sky)


func draw(frame: Dictionary, span: float, cameras: Array[Camera3D]) -> void:
	RenderingServer.global_shader_parameter_set("wind", frame.wind)
	open_water.draw(frame.time)
	fleet.draw(frame.units, span)
	visitor.draw(frame.visitor, frame.hook, frame.wind, span)
	woods.focus(cameras)
	props.focus(cameras)
	crowd.focus(deg_to_rad(cameras.map(func(c: Camera3D) -> float: return c.fov).min()))
	crowd.draw(frame, span)
	cargo.draw(frame.parcels)
	masonry.burn(frame.flames)
	blaze.draw(frame, fleet.beams(), span)


func picture(pictures: Dictionary) -> void:
	if "water" in pictures:
		water.update(pictures.water)
	if "smoke" in pictures:
		blaze.update(pictures.smoke)
	if "debris" in pictures:
		masonry.pile(pictures.debris)
		props.pile(pictures.debris)
