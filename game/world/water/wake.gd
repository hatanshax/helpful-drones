class_name Wake extends Node
## The waves and the foam that hulls and rotors leave on the water. The graphics card works them out in a square window that
## stays with whatever stirs the water nearest to the camera, and drifts with the current in between.

const SIDE := 384
const CELL := 0.2
const STEP := 1.0 / 60.0
const MOST := 16
## Time after which a wave has lost two thirds of its height, and foam of its white, s.
const CALM := 7.0
const FADE := 5.0
## Height above the water at which the wash of rotors is no longer felt, m.
const WASH := 11.0
## Half the width of a hull, m, and how many times longer it is.
const HULL := 0.6
const SLIM := 2.1

## What the shader of the water adds to its own waves: height in metres in the last channel, foam in the one before.
var picture := Texture2DRD.new()
## Rotors over water: place along x and z, how hard they blow on it, and how wide.
var washes: Array[Vector4] = []

var _water: Water
var _hulls: Array[bool] = []
var _last: Array[Vector3] = []
## Far from anywhere, so that all water is new to it at first.
var _corner := Vector2i.ONE * -1000000
## How far the water has carried the window since the start, m.
var _drift := Vector2.ZERO
var _due := 0.0
var _beat := 0
var _work: Work


## `units` as the scenery lists them.
func build(units: Array, water: Water) -> void:
	_water = water
	_hulls.assign(units.map(func(u: Dictionary) -> bool: return u.model == "boat"))
	if RenderingServer.get_rendering_device():
		_work = Work.new()


func _exit_tree() -> void:
	picture.texture_rd_rid = RID()
	if _work:
		_work.stop()


## Where the window lies: its corner in metres along x and z, and one over its width. All zero if there is none.
func window() -> Vector3:
	if not _work:
		return Vector3.ZERO
	var corner := Vector2(_corner) * CELL + _drift
	return Vector3(corner.x, corner.y, 1.0 / (SIDE * CELL))


func draw(units: Array, eye: Vector3, span: float) -> void:
	if not _water or span <= 0.0:
		return
	washes.assign([])
	var nearest := Vector3.INF
	var stirs := PackedFloat32Array()
	for i in mini(units.size(), _hulls.size()):
		var at: Vector3 = units[i].pose.origin
		var level := _water.level(at)
		if i >= _last.size():
			_last.append(at)
		var way := (at - _last[i]) / span
		_last[i] = at
		if level == -INF or units[i].broken:
			continue
		var before := stirs.size()
		if _hulls[i]:
			_plough(stirs, units[i], way)
		else:
			_blow(stirs, units[i], at.y - level)
		if (stirs.size() > before or _hulls[i]) and at.distance_to(eye) < nearest.distance_to(eye):
			nearest = at
	washes.resize(4)
	if nearest == Vector3.INF or not _work:
		return
	_due += span
	_drift += _water.current(nearest) * Vector2(1.0, -1.0) * span
	var steps := mini(int(_due / STEP), 4)
	_due = fmod(_due, STEP)
	if steps == 0:
		return
	var corner := Vector2i(((Vector2(nearest.x, nearest.z) - _drift) / CELL).floor()) - Vector2i.ONE * (SIDE / 2)
	for i in range(0, stirs.size(), 8):
		stirs[i] = (stirs[i] - _drift.x) / CELL - corner.x
		stirs[i + 1] = (stirs[i + 1] - _drift.y) / CELL - corner.y
		stirs[i + 2] /= CELL
	picture.texture_rd_rid = _work.go(steps, corner - _corner, stirs.slice(0, MOST * 8), _beat)
	_corner = corner
	_beat = (_beat + steps) % 4096


## A hull presses on the water with its weight, which is all that it takes to raise its waves. The bow breaks some of them,
## and the jets churn the water behind.
func _plough(stirs: PackedFloat32Array, u: Dictionary, way: Vector3) -> void:
	var at: Vector3 = u.pose.origin
	var ahead := Vector2(u.pose.basis.x.x, u.pose.basis.x.z).normalized()
	var stream := _water.current(at) * Vector2(1.0, -1.0)
	var through := absf((Vector2(way.x, way.z) - stream).dot(ahead))
	var churn: float = (absf(u.jets.x) + absf(u.jets.y)) * 0.5
	var here := Vector2(at.x, at.z)
	_stir(stirs, here, HULL, _depth(u.push, HULL), 0.0, 0.0, ahead / SLIM)
	var broken := clampf(through * 0.40 - 0.55, 0.0, 0.9)
	for side: float in [-0.72, 0.72]:
		_stir(stirs, here + ahead * 0.5 + ahead.orthogonal() * side, 0.26, 0.0, broken, 0.0, ahead / 2.5)
	_stir(stirs, here - ahead * 1.9, 0.5, 0.0, churn * 1.2, churn * 0.05, ahead / 1.8)


## Rotors beat the water flat and drive it outwards.
func _blow(stirs: PackedFloat32Array, u: Dictionary, height: float) -> void:
	var here := Vector2(u.pose.origin.x, u.pose.origin.z)
	var radius := 0.8 + height * 0.12
	var felt := pow(clampf(1.0 - height / WASH, 0.0, 1.0), 1.5)
	if u.push * felt < 1.0:
		return
	var deep := _depth(u.push, radius) * SLIM * felt
	_stir(stirs, here, radius, deep, 0.0, deep * 3.0)
	washes.append(Vector4(here.x, here.y, minf(u.push / 130.0, 1.2) * felt, radius))


## How deep the water would have to be to bear a force spread over a hull this wide, m.
static func _depth(force: float, radius: float) -> float:
	return force / (9806.65 * 2.784 * radius * radius * SLIM)


## Metres. `rough`: how much the pressure trembles; `axis`: the long one, over how many times longer it is.
static func _stir(stirs: PackedFloat32Array, at: Vector2, radius: float, deep: float, foam := 0.0, rough := 0.0, axis := Vector2.RIGHT) -> void:
	stirs.append_array([at.x, at.y, radius, deep, foam, rough, axis.x, axis.y])


## The part that runs on the graphics card, on the thread that talks to it.
class Work:
	var _device := RenderingServer.get_rendering_device()
	var _things: Array[RID] = []
	var _pictures: Array[RID] = []
	var _sets: Array[RID] = []
	var _buffer: RID
	var _pipeline: RID
	var _now := 0

	func _init() -> void:
		# The pictures are needed at once, to hand out; everything else can wait for its turn.
		var format := RDTextureFormat.new()
		format.format = RenderingDevice.DATA_FORMAT_R16G16B16A16_SFLOAT
		format.width = SIDE
		format.height = SIDE
		format.usage_bits = RenderingDevice.TEXTURE_USAGE_STORAGE_BIT | RenderingDevice.TEXTURE_USAGE_SAMPLING_BIT | RenderingDevice.TEXTURE_USAGE_CAN_COPY_TO_BIT
		for i in 2:
			var picture := _device.texture_create(format, RDTextureView.new())
			_device.texture_clear(picture, Color(0, 0, 0, 0), 0, 1, 0, 1)
			_pictures.append(picture)
		RenderingServer.call_on_render_thread(_prepare)

	func _prepare() -> void:
		var program := _device.shader_create_from_spirv((load("res://world/water/wake.glsl") as RDShaderFile).get_spirv())
		_pipeline = _device.compute_pipeline_create(program)
		_buffer = _device.storage_buffer_create(MOST * 32)
		for i in 2:
			var parts: Array[RDUniform] = []
			for k in 3:
				var part := RDUniform.new()
				part.binding = k
				part.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER if k == 2 else RenderingDevice.UNIFORM_TYPE_IMAGE
				part.add_id(_buffer if k == 2 else _pictures[(i + k) % 2])
				parts.append(part)
			_sets.append(_device.uniform_set_create(parts, program, 0))
		# In the order they have to go.
		_things = [_sets[0], _sets[1], _pipeline, program, _buffer]

	## Steps on, the window having moved by `shift` texels. Returns the picture that will hold the outcome.
	func go(steps: int, shift: Vector2i, stirs: PackedFloat32Array, beat: int) -> RID:
		RenderingServer.call_on_render_thread(_run.bind(_now, steps, shift, stirs, beat))
		_now = (_now + steps) % 2
		return _pictures[_now]

	func _run(from: int, steps: int, shift: Vector2i, stirs: PackedFloat32Array, beat: int) -> void:
		if stirs:
			_device.buffer_update(_buffer, 0, stirs.size() * 4, stirs.to_byte_array())
		var list := _device.compute_list_begin()
		_device.compute_list_bind_compute_pipeline(list, _pipeline)
		for i in steps:
			var now := PackedInt32Array([shift.x, shift.y, stirs.size() / 8]).to_byte_array()
			now.append_array(PackedFloat32Array([9.81 * STEP * STEP / CELL, exp(-STEP / CALM), exp(-STEP / FADE), float(beat + i), 0.0]).to_byte_array())
			_device.compute_list_bind_uniform_set(list, _sets[(from + i) % 2], 0)
			_device.compute_list_set_push_constant(list, now, now.size())
			_device.compute_list_dispatch(list, SIDE / 8, SIDE / 8, 1)
			_device.compute_list_add_barrier(list)
			shift = Vector2i.ZERO
		_device.compute_list_end()

	func stop() -> void:
		RenderingServer.call_on_render_thread(func() -> void:
			for thing in _things + _pictures:
				_device.free_rid(thing))
