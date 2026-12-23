class_name Dust extends Node3D
## Dust that ruins give off when the ground shakes them.

const LOOK := { dense = 0.62, grain = 2.4, tint = Color(0.60, 0.57, 0.52) }
## How hard the ground has to shake, m/s2, and how long the ruins go on giving off dust after it, s.
const SHAKEN := Vector2(0.25, 1.6)
const CALM := 5.0

var _clouds: Array[Puffs] = []
var _stirred := 0.0


func build(buildings: Array) -> void:
	for b: Dictionary in buildings:
		if not b.ruined:
			continue
		var cloud := Puffs.new(44, 10.0, Vector2(2.2, 10.0), 1.8, 70.0, -0.06, LOOK)
		cloud.fill(Vector3(b.size[0] * 0.55, 0.8, b.size[1] * 0.55))
		cloud.position = Vector3(b.at[0], b.at[2] + 0.8, -b.at[1])
		cloud.rotation.y = deg_to_rad(b.yaw)
		add_child(cloud)
		_clouds.append(cloud)


func draw(shake: Vector3, wind: Vector3, span: float) -> void:
	_stirred = maxf(smoothstep(SHAKEN.x, SHAKEN.y, shake.length()), _stirred - span / CALM)
	for cloud in _clouds:
		cloud.drift(wind * 0.35)
		cloud.give(_stirred, span)
