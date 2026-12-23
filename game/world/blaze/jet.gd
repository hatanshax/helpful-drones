class_name Jet extends Node3D
## The stream of a fire hose and what it does where it strikes.

const SHADER := preload("jet.gdshader")
const POINTS := 64

var _ribbon := MeshInstance3D.new()
var _material := ShaderMaterial.new()
var _spray := Puffs.new(36, 0.55, Vector2(0.14, 0.75), 3.4, 75.0, 5.0, { dense = 0.5, grain = 5.0 })
var _steam := Puffs.new(28, 2.4, Vector2(0.35, 1.9), 1.7, 28.0, -0.5, { dense = 0.33, grain = 2.2, heat = 0.36 })


func _ready() -> void:
	_material.shader = SHADER
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLE_STRIP)
	for i in POINTS:
		for side: float in [-1.0, 1.0]:
			tool.set_uv(Vector2(i, side * 0.5 + 0.5))
			tool.set_normal(Vector3.UP)
			tool.add_vertex(Vector3(0.0, side, 0.0))
	_ribbon.mesh = tool.commit()
	_ribbon.material_override = _material
	_ribbon.custom_aabb = AABB(Vector3.ONE * -1e4, Vector3.ONE * 2e4)
	_ribbon.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	for part: Node in [_ribbon, _spray, _steam]:
		add_child(part)


## `path` is where the water goes, `hot` whether it lands on something that burns.
func draw(path: PackedVector3Array, clock: float, hot: bool) -> void:
	var on := path.size() > 1
	_ribbon.visible = on
	_spray.emitting = on
	_steam.emitting = on and hot
	if not on:
		return
	var points := path.duplicate()
	points.resize(POINTS)
	_material.set_shader_parameter("path", points)
	_material.set_shader_parameter("points", mini(path.size(), POINTS))
	_material.set_shader_parameter("pace", path[0].distance_to(path[1]))
	_material.set_shader_parameter("clock", clock)
	var end := path[path.size() - 1]
	var back := (path[path.size() - 2] - end).normalized()
	_spray.position = end + back * 0.1
	(_spray.process_material as ParticleProcessMaterial).direction = (back + Vector3.UP * 0.5).normalized()
	_steam.position = end + back * 0.25
