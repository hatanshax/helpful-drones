class_name Blaze extends Node3D
## A burning building: flames, the smoke inside and over it, and the water that is brought to bear.

var _fumes: Fumes
var _flames: Flames
var _plume: Plume
var _jet: Jet


func build(scenery: Dictionary, sky: Sky3D) -> void:
	if not "smoke" in scenery:
		Fumes.none()
		return
	var billows := _noise()
	var house: Dictionary = scenery.buildings.filter(func(b: Dictionary) -> bool: return b.id == scenery.scenario.blaze.building)[0]
	_flames = Flames.new(deg_to_rad(house.yaw))
	_fumes = Fumes.new(scenery.smoke, sky.day, billows)
	_plume = Plume.new(sky, billows)
	_jet = Jet.new()
	for part: Node in [_flames, _fumes, _plume, _jet]:
		add_child(part)


## Round billows of many sizes that repeat without a seam.
static func _noise() -> NoiseTexture3D:
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = 0.045
	noise.fractal_octaves = 4
	noise.fractal_gain = 0.55
	var out := NoiseTexture3D.new()
	out.width = 64
	out.height = 64
	out.depth = 64
	out.seamless = true
	out.noise = noise
	return out


## One is what looks best; more is less work.
func coarsen(by: float) -> void:
	if _fumes:
		_fumes.coarsen(by)
		_plume.coarsen(by)


func update(smoke: PackedByteArray) -> void:
	if _fumes:
		_fumes.update(smoke)


## `lamps` are [place, direction] of the lamps that are on.
func draw(frame: Dictionary, lamps: Array, delta: float) -> void:
	if not _fumes:
		return
	_flames.draw(frame.flames, frame.time, delta)
	var at: Array[Vector4] = [Vector4.ZERO, Vector4.ZERO]
	var way: Array[Vector3] = [Vector3.RIGHT, Vector3.RIGHT]
	for i in mini(lamps.size(), 2):
		var p: Vector3 = lamps[i][0]
		at[i] = Vector4(p.x, p.y, p.z, Vehicle.BEAM)
		way[i] = lamps[i][1]
	_fumes.draw(frame.time, _flames.fires, at, way)
	_plume.draw(frame.vent, frame.wind, frame.time, delta)
	var path: PackedVector3Array = frame.stream
	var hot := false
	if path.size() > 1:
		for f: Dictionary in frame.flames:
			hot = hot or path[path.size() - 1].distance_to(f.at) < f.radius + 1.0
	_jet.draw(path, frame.time, hot)
