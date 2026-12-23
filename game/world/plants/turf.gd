class_name Turf extends Node3D
## The grass, weeds and ferns near the cameras. The shader scatters them; here are only the beds it draws from, one for each species.

## How wide a cell is that holds one plant at most, m. The order is that of the numbers in the shader.
const PITCH := { lawn = 0.42, meadow = 1.15, weed = 0.85, fern = 1.2 }
## Heights below which rotors move the grass, m.
const GALE := 11.0

class Bed:
	var node := MultiMeshInstance3D.new()
	var material: ShaderMaterial
	var pitch: float
	var reach: float
	var melt: float

var _beds: Array[Bed] = []
var _reach := 0.0


func build(ground: Ground) -> void:
	for species: String in PITCH:
		var level := Plants.levels(species)[0]
		var bed := Bed.new()
		bed.material = level.mesh.surface_get_material(0)
		bed.pitch = PITCH[species]
		var range_: Vector2 = bed.material.get_shader_parameter("range")
		bed.reach = range_.y
		bed.melt = bed.material.get_shader_parameter("melt").y
		ground.tell(bed.material)
		bed.material.set_shader_parameter("species", _beds.size())
		bed.material.set_shader_parameter("pitch", bed.pitch)
		var many := MultiMesh.new()
		many.transform_format = MultiMesh.TRANSFORM_3D
		many.mesh = level.mesh
		bed.node.multimesh = many
		bed.node.custom_aabb = AABB(Vector3(-2000.0, -200.0, -2000.0), Vector3(4000.0, 1000.0, 4000.0))
		bed.node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		bed.node.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
		add_child(bed.node)
		_beds.append(bed)
	spread(1.0)


## How far out it grows, as a share of what looks best; nothing at zero.
func spread(share: float) -> void:
	_reach = 0.0
	for bed in _beds:
		bed.node.visible = share > 0.0
		if share <= 0.0:
			continue
		var reach := bed.reach * share
		var side := ceili(1.6 * reach / bed.pitch)
		bed.material.set_shader_parameter("range", Vector2(0.0, reach))
		bed.material.set_shader_parameter("melt", Vector2(1.0, bed.melt * share))
		bed.material.set_shader_parameter("side", side)
		bed.node.multimesh.instance_count = side * side
		_reach = maxf(_reach, reach)


## Rotors blow it aside, and what drives over it presses it down.
func draw(units: Array, cameras: Array[Camera3D], ground: Ground) -> void:
	visible = cameras.any(func(c: Camera3D) -> bool: return c.global_position.y - ground.height(c.global_position) < _reach)
	if not visible:
		return
	var gales: Array[Vector4] = []
	var treads: Array[Vector4] = []
	for u: Dictionary in units:
		var at: Vector3 = u.pose.origin
		if u.spins.is_empty():
			treads.append(Vector4(at.x, at.z, 0.5, 0.0))
		elif u.height < GALE and u.push > 0.0:
			var felt := pow(1.0 - u.height / GALE, 1.5)
			gales.append(Vector4(at.x, at.z, 0.8 + 0.12 * u.height, 13.0 * sqrt(minf(u.push / 130.0, 1.5)) * felt))
	gales.resize(4)
	treads.resize(4)
	for bed in _beds:
		bed.material.set_shader_parameter("gales", gales)
		bed.material.set_shader_parameter("treads", treads)
