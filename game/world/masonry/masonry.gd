class_name Masonry extends Node3D
## Buildings, walls, bridges and rubble: a few unit shapes, drawn thousands of times.

const PART := preload("part.gdshader")
const FRAME := preload("window_frame.gdshader")
const GLASS := preload("window_glass.gdshader")
const CLEAR := preload("window_clear.gdshader")
## Most pieces of goods that can be shown burnt.
const BURNT := 32

var _kinds := {}
var _part: ShaderMaterial
var _glass: ShaderMaterial
var _heap: Node3D
var _burnt := 0


func _init() -> void:
	_part = Skins.material(PART)
	var part := _part
	var frame := ShaderMaterial.new()
	frame.shader = FRAME
	_glass = ShaderMaterial.new()
	_glass.shader = GLASS
	var clear := ShaderMaterial.new()
	clear.shader = CLEAR
	var box := Shapes.box()
	box.surface_set_material(0, part)
	var gable := Shapes.gable()
	gable.surface_set_material(0, part)
	var window := Shapes.window()
	window.surface_set_material(0, frame)
	window.surface_set_material(1, _glass)
	var pane: ArrayMesh = window.duplicate()
	pane.surface_set_material(1, clear)
	_kinds = { box = [box, 0.0], fine = [box, 130.0], gable = [gable, 0.0], window = [window, 0.0], pane = [pane, 0.0] }


func knows(kind: String) -> bool:
	return kind in _kinds


## What has come down since the start replaces what was shown of it before.
func pile(batches: Array) -> void:
	if _heap:
		_heap.queue_free()
	_heap = Node3D.new()
	add_child(_heap)
	for batch: Dictionary in batches:
		if knows(batch.name):
			_heap.add_child(_node(batch))


func add(batch: Dictionary) -> void:
	add_child(_node(batch))


## Goods that burn or have burnt: black, and glowing while they do.
func burn(flames: Array) -> void:
	if flames.is_empty() and _burnt == 0:
		return
	var at: Array[Vector4] = []
	var glow := PackedFloat32Array()
	for f: Dictionary in flames.slice(0, BURNT):
		at.append(Vector4(f.at.x, f.at.y, f.at.z, f.charred))
		glow.append(clampf(f.power / 300.0, 0.0, 1.0))
	_burnt = at.size()
	at.resize(BURNT)
	glow.resize(BURNT)
	_part.set_shader_parameter("burnt", _burnt)
	_part.set_shader_parameter("burns", at)
	_part.set_shader_parameter("embers", glow)


func _node(batch: Dictionary) -> MultiMeshInstance3D:
	var node := Batch.node(_kinds[batch.name][0], batch)
	if _kinds[batch.name][1] > 0.0:
		node.visibility_range_end = _kinds[batch.name][1]
		node.visibility_range_end_margin = 20.0
		node.visibility_range_fade_mode = GeometryInstance3D.VISIBILITY_RANGE_FADE_SELF
	return node


## `share` of windows with the light on, and the brightness of the day outside.
func light(share: float, day: Color) -> void:
	_glass.set_shader_parameter("evening", share)
	_glass.set_shader_parameter("daylight", day)
