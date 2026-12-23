class_name Flames extends Node3D
## Flames over burning goods, and the light they throw.

const SHADER := preload("flames.gdshader")
const FOLDER := "res://assets/effects/"
## Pictures per piece of goods: how far along the rack in radii, which side they run up at, and their share of the height.
const PLACES := [Vector3(-0.4, 1.0, 1.0), Vector3(0.4, -1.0, 1.05), Vector3(0.05, 0.0, 1.15), Vector3(0.5, 1.0, 0.75), Vector3(-0.5, -1.0, 0.8)]
const MOST := 24
## For every group two, on either side of the rack that burns: in its middle the goods would swallow the light.
const LIGHTS := 4
const BESIDE := 1.5
## Goods nearer to one another than this burn as one fire, m.
const REACH := 3.0

## The strongest fires: where, and how much light they give.
var fires: Array[Vector4] = [Vector4.ZERO, Vector4.ZERO, Vector4.ZERO, Vector4.ZERO]

var _pictures := MultiMesh.new()
var _material := ShaderMaterial.new()
var _lights: Array[OmniLight3D] = []
var _along := Vector3.RIGHT
var _aside := Vector3.BACK
var _wide := 1.0
var _high := 2.0
## Strength of every flame as shown, by piece of goods: it does not jump.
var _shown := {}


## `yaw` is how the racks stand.
func _init(yaw: float) -> void:
	_along = Vector3.RIGHT.rotated(Vector3.UP, yaw)
	_aside = Vector3.BACK.rotated(Vector3.UP, yaw)


func _ready() -> void:
	var facts: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(FOLDER + "flames.json"))
	_wide = facts.wide
	_high = facts.high
	_material.shader = SHADER
	_material.set_shader_parameter("sheet", load(FOLDER + "flames.png"))
	_material.set_shader_parameter("film", Vector4(facts.columns, facts.rows, facts.frames, facts.fps))
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE
	quad.center_offset = Vector3(0.0, 0.5, 0.0)
	quad.material = _material
	_pictures.transform_format = MultiMesh.TRANSFORM_3D
	_pictures.use_custom_data = true
	_pictures.mesh = quad
	_pictures.instance_count = MOST * PLACES.size()
	_pictures.visible_instance_count = 0
	var node := MultiMeshInstance3D.new()
	node.multimesh = _pictures
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	node.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
	node.extra_cull_margin = 4.0
	add_child(node)
	for i in LIGHTS:
		var l := OmniLight3D.new()
		l.light_color = Color(1.0, 0.58, 0.25)
		l.omni_range = 20.0
		l.omni_attenuation = 1.3
		l.omni_shadow_mode = OmniLight3D.SHADOW_CUBE
		l.shadow_enabled = i < 2
		l.shadow_bias = 0.08
		l.light_specular = 0.6
		l.visible = false
		add_child(l)
		_lights.append(l)


## Height of the flames over goods about a metre wide, m (Heskestad).
static func height(power: float) -> float:
	return maxf(0.235 * pow(maxf(power, 0.0), 0.4) - 0.75, 0.25)


func draw(flames: Array, clock: float, delta: float) -> void:
	_material.set_shader_parameter("clock", clock)
	var burning := {}
	for f: Dictionary in flames:
		burning[f.id] = f
	for id: int in burning:
		_shown[id] = lerpf(_shown.get(id, burning[id].power), burning[id].power, 1.0 - exp(-delta * 1.5))
	var count := 0
	for id: int in burning:
		if _shown[id] < 8.0 or count >= MOST * PLACES.size():
			continue
		var f: Dictionary = burning[id]
		var tall := height(_shown[id])
		for k in PLACES.size():
			var place: Vector3 = PLACES[k]
			var chance := fposmod(sin(id * 12.9898 + k * 78.233) * 43758.5453, 1.0)
			var high: float = (tall + f.radius) * place.z * (0.85 + 0.3 * chance)
			# The film shows flames up to about three quarters of its height.
			var scale_up := high / (0.72 * _high)
			var wide := maxf(scale_up, 0.75 * f.radius / 0.45) * _wide
			var at: Vector3 = f.at + _along * (place.x + 0.4 * chance - 0.2) * f.radius + _aside * place.y * (f.radius * 0.8 + 0.08) + Vector3.DOWN * f.radius * (0.7 if place.y else 0.2)
			_pictures.set_instance_transform(count, Transform3D(Basis.from_scale(Vector3(wide, scale_up * _high, 1.0)), at))
			_pictures.set_instance_custom_data(count, Color(fposmod(chance * 3.7 + k * 0.37, 1.0), float(k % 2), clampf(_shown[id] / 150.0, 0.25, 1.0)))
			count += 1
	_pictures.visible_instance_count = count
	_shine(burning, clock)


## Every group of flames lights its surroundings as one.
func _shine(burning: Dictionary, clock: float) -> void:
	var groups: Array[Dictionary] = []
	for id: int in burning:
		var f: Dictionary = burning[id]
		if f.power < 8.0:
			continue
		var home := groups.filter(func(g: Dictionary) -> bool: return (g.at / g.power).distance_to(f.at) < REACH)
		if home.is_empty():
			groups.append({ at = f.at * f.power, power = f.power })
		else:
			home[0].at += f.at * f.power
			home[0].power += f.power
	groups.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.power > b.power)
	for i in fires.size():
		fires[i] = Vector4.ZERO
	for i in LIGHTS:
		var l := _lights[i]
		l.visible = i / 2 < groups.size()
		if not l.visible:
			continue
		var g := groups[i / 2]
		var flicker := 1.0 + 0.14 * sin(clock * 11.0 + i * 2.1) + 0.10 * sin(clock * 17.3 + i) + 0.08 * sin(clock * 29.0 + i * 4.0)
		var middle: Vector3 = g.at / g.power
		var strength := 1.6 * pow(g.power / 500.0, 0.7) * flicker
		# It stays where it is while the fire flickers: shadows need not be drawn anew.
		l.position = (middle + _aside * (BESIDE if i % 2 == 0 else -BESIDE) + Vector3.UP * 0.4).snappedf(0.5)
		l.light_energy = strength
		if i % 2 == 0:
			fires[i / 2] = Vector4(middle.x, middle.y + 0.8, middle.z, strength * 0.5)
