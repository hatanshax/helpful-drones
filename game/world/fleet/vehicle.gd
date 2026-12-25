class_name Vehicle extends Node3D
## One vehicle: its body where the physics says, and every moving part of it.

const FOLDER := "res://assets/vehicles/"
const HEAT := { motor = 0.42, battery = 0.34, belt = 0.24, rubber = 0.23, light = 0.40, metal = 0.16 }
## Rotor speed at which blades blur into a disc, rad/s.
const BLUR := 90.0
## Brightness of a lamp.
const BEAM := 5.0
const SPILL := 0.045
## How far the mast lifts the camera, m.
const RISE := 0.75

## What a unit's own camera looks past, by cull-mask bit for the first three units: the housing it sits in, and of an
## aircraft everything, because it hangs below. There are no bits for more.
const OWN := 16
const OWNERS := 3
## With the camera below the body, which would only stand in its way.
const SLUNG := ["hexa", "quad"]

var _index := 0
var _unit := {}
var _model := ""
var _rotors: Array[Node3D] = []
var _discs: Array[Node3D] = []
var _turns := PackedFloat32Array()
var _flippers: Array[Node3D] = []
var _belts: Array[ShaderMaterial] = []
var _belt_way := Vector2.ZERO
var _yaw: Node3D
var _pitch: Node3D
## The mast slides out in stages, the head last. Heights when it is down.
var _mast: Array[Node3D] = []
var _mast_rests := PackedFloat32Array()
## What hangs below an aircraft that has something to let down.
var _load: Array[Node3D] = []
var _lights: Array[Light3D] = []
var _nozzle_yaw: Node3D
var _nozzle_pitch: Node3D
var _hose: Hose
var _flashes := {}
var _cable: MeshInstance3D
var _hook: Node3D
var _time := 0.0


## The layer of what the camera of a unit does not see of its own vehicle, if there is one left for it.
static func own(index: int) -> int:
	return 1 << (OWN + index) if index < OWNERS else 0


func _init(unit: Dictionary, index: int) -> void:
	_unit = unit
	_model = unit.model
	_index = index


func _ready() -> void:
	var path := FOLDER + _model + ".gltf"
	if not ResourceLoader.exists(path):
		push_warning("no model for " + _model)
		return
	var body: Node3D = (load(path) as PackedScene).instantiate()
	Solid.adopt(body, HEAT)
	add_child(body)
	for i in 8:
		var r := body.find_child("rotor_%d" % i, true, false) as Node3D
		if r:
			_rotors.append(r)
			_turns.append(randf() * TAU)
			_discs.append(body.find_child("disc_%d" % i, true, false) as Node3D)
	for i in 4:
		var f := body.find_child("flipper_%d" % i, true, false) as Node3D
		if f:
			_flippers.append(f)
	_yaw = body.find_child("gimbal_yaw", true, false)
	_pitch = body.find_child("gimbal_pitch", true, false)
	var own: Node = body if _model in SLUNG else _yaw
	for part: Node in own.find_children("*", "VisualInstance3D", true, false) + [own]:
		if part is VisualInstance3D:
			part.layers = maxi(own(_index), 1)
	var nozzle := body.find_child("nozzle", true, false) as Node3D
	if nozzle:
		nozzle.visible = _unit.nozzle
		_nozzle_yaw = body.find_child("nozzle_yaw", true, false)
		_nozzle_pitch = body.find_child("nozzle_pitch", true, false)
	if _unit.nozzle:
		_hose = Hose.new()
		add_child(_hose)
	for name: String in ["mast_1", "mast_2", "mast_3", "mast_4", "mast"]:
		var stage := body.find_child(name, true, false) as Node3D
		if stage:
			_mast.append(stage)
			_mast_rests.append(stage.position.y)
	for name: String in ["cargo", "claw"]:
		var part := body.find_child(name, true, false) as Node3D
		if part:
			_load.append(part)
	_hook = body.find_child("hook", true, false)
	_find_belts(body)
	_add_lights(body)


func _find_belts(body: Node) -> void:
	# Left and right run at their own speeds, so each needs its own copy.
	var own := {}
	for node: Node in body.find_children("*", "MeshInstance3D", true, false):
		var part := node as MeshInstance3D
		for i in part.mesh.get_surface_count():
			var m := part.get_active_material(i) as ShaderMaterial
			if m and m.resource_name.begins_with("belt"):
				var side := 0 if part.global_position.z + part.get_aabb().get_center().z < 0.0 else 1
				if not side in own:
					own[side] = m.duplicate()
				part.set_surface_override_material(i, own[side])
	if own.size() == 2:
		_belts = [own[0], own[1]]


func _add_lights(body: Node) -> void:
	for node: Node in body.find_children("lamp_*", "", true, false):
		var spot := SpotLight3D.new()
		# The beam leaves along x; lights shine along -z.
		spot.rotation.y = -PI / 2
		spot.spot_range = 45.0
		spot.spot_angle = 26.0
		spot.spot_attenuation = 1.1
		spot.light_energy = BEAM
		spot.light_color = Color(1.0, 0.96, 0.88)
		spot.shadow_enabled = _lights.is_empty()
		spot.light_volumetric_fog_energy = 1.5
		spot.visible = false
		node.add_child(spot)
		_lights.append(spot)
		if _lights.size() == 1:
			# The ground, dust and smoke throw some of it back.
			var spill := OmniLight3D.new()
			spill.position = Vector3(0.5, 0.25, 0.0)
			spill.omni_range = 6.0
			spill.omni_attenuation = 1.2
			spill.light_energy = BEAM * SPILL
			spill.light_color = spot.light_color
			spill.light_specular = 0.2
			spill.visible = false
			node.add_child(spill)
			_lights.append(spill)
	for flash: Array in [["nav_red", Color(1, 0.06, 0.04)], ["nav_green", Color(0.05, 1, 0.25)], ["nav_white", Color(1, 1, 1)], ["beacon", Color(1, 0.1, 0.05)]]:
		var at := body.find_child(flash[0], true, false) as Node3D
		if at:
			var glow := Glint.new(flash[1])
			if _model in SLUNG:
				glow.layers = maxi(own(_index), 1)
			at.add_child(glow)
			_flashes[flash[0]] = glow


func is_lit() -> bool:
	return not _lights.is_empty() and _lights[0].visible


## Where its lamp stands, and where that points.
func beam() -> Array:
	return [_lights[0].global_position, -_lights[0].global_basis.z.normalized()]


func draw(s: Dictionary, delta: float) -> void:
	_time += delta
	transform = s.pose
	for i in mini(_rotors.size(), s.spins.size()):
		var spin: float = s.spins[i]
		_turns[i] = fmod(_turns[i] + spin * delta, TAU)
		_rotors[i].rotation.y = _turns[i]
		var blur := smoothstep(BLUR * 0.6, BLUR * 1.6, absf(spin))
		if _discs[i]:
			_discs[i].visible = blur > 0.0
			_discs[i].rotation.y = _turns[i] * 0.13
			for d: Node in [_discs[i]] + _discs[i].get_children():
				if d is GeometryInstance3D:
					d.set_instance_shader_parameter("share", blur)
			_rotors[i].visible = blur < 0.9
	if _yaw and _pitch:
		var way: Vector3 = (transform.basis.inverse() * s.eye.basis) * Vector3.FORWARD
		_yaw.rotation.y = atan2(-way.z, way.x)
		_pitch.rotation.z = asin(clampf(way.y, -1.0, 1.0))
	for i in _flippers.size():
		# Raised is positive; the rear ones point the other way.
		_flippers[i].rotation.z = s.flippers[i] * (1.0 if i < 2 else -1.0)
	if _belts:
		_belt_way += s.belts * delta / 0.1
		_belts[0].set_shader_parameter("scroll", Vector2(0.0, fmod(_belt_way.x, 1.0)))
		_belts[1].set_shader_parameter("scroll", Vector2(0.0, fmod(_belt_way.y, 1.0)))
	for i in _mast.size():
		_mast[i].position.y = _mast_rests[i] + RISE * s.mast * (i + 1) / _mast.size()
	for part in _load:
		part.visible = s.laden
	if _nozzle_yaw and _nozzle_pitch:
		_nozzle_yaw.rotation.y = s.nozzle.x
		_nozzle_pitch.rotation.z = s.nozzle.y
	if _hose:
		_hose.draw(s.hose, transform)
	for l in _lights:
		l.visible = s.lamp and not s.broken
	var beat := fmod(_time, 1.0)
	for key: String in _flashes:
		var on := true
		if key == "nav_white" or key == "beacon":
			on = beat < 0.06 or (beat > 0.18 and beat < 0.24)
		_flashes[key].visible = on and not s.broken
	_draw_cable(s.hook)


func _draw_cable(end: Variant) -> void:
	if end == null or _hook == null:
		if _cable:
			_cable.visible = false
		return
	if not _cable:
		_cable = MeshInstance3D.new()
		var tube := CylinderMesh.new()
		tube.top_radius = 0.004
		tube.bottom_radius = 0.004
		tube.height = 1.0
		tube.radial_segments = 5
		var m := StandardMaterial3D.new()
		m.albedo_color = Color(0.75, 0.35, 0.08)
		tube.material = Solid.material(m)
		_cable.mesh = tube
		_cable.top_level = true
		add_child(_cable)
	var from := _hook.global_position
	var to: Vector3 = end
	var d := from.distance_to(to)
	_cable.visible = d > 0.02
	if d > 0.02:
		var up := (from - to) / d
		var side := up.cross(Vector3.RIGHT if absf(up.x) < 0.9 else Vector3.BACK).normalized()
		_cable.global_transform = Transform3D(Basis(side, up * d, side.cross(up)), (from + to) * 0.5)
