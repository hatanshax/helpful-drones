class_name Course extends Node3D
## The way a test leads, drawn into the picture for whoever wants help: the leg in hand, the one after it, and what lies
## plumb below an aircraft.

## Cull mask bit of everything that is an aid and not there. Transmitted pictures do without.
const LAYER := 1 << 15
const LINE := preload("line.gdshader")
const NOW := Color(1.0, 0.36, 0.03)
const LATER := Color(0.9, 0.92, 0.95, 0.42)
const ROUND := 40
## Over water the way runs above the waves, m.
const CREST := 0.25

var _lesson: Lesson
var _settings: Settings
var _material := ShaderMaterial.new()
var _way := MeshInstance3D.new()
var _plumb := MeshInstance3D.new()
var _shown := []


func _init(lesson: Lesson, settings: Settings) -> void:
	_lesson = lesson
	_settings = settings
	_material.shader = LINE
	for part: MeshInstance3D in [_way, _plumb]:
		part.layers = LAYER
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		part.gi_mode = GeometryInstance3D.GI_MODE_DISABLED
		add_child(part)
	var pen := Pen.new()
	pen.line([Vector3.ZERO, Vector3.DOWN], Color(NOW, 0.75), 0.006)
	_plumb.mesh = pen.mesh(_material)


## `frame` is the instant being drawn.
func draw(frame: Dictionary, units: Array) -> void:
	visible = _lesson.is_on() and _settings.read("hints")
	if not visible:
		return
	var now := _lesson.now
	var key := [now.part, now.leg, now.from]
	if key != _shown:
		_shown = key
		_way.mesh = _draw_way()
	_plumb.hide()
	for i in units.size():
		if units[i].id == now.unit and units[i].model == "boat":
			_way.position.y = CREST
		elif units[i].id == now.unit and units[i].model in ["hexa", "quad"]:
			var m: Dictionary = frame.units[i]
			_plumb.visible = m.height > 0.6
			_plumb.position = m.pose.origin
			_plumb.scale = Vector3(1.0, maxf(m.height, 0.01), 1.0)


func _draw_way() -> Mesh:
	var pen := Pen.new()
	pen.line(_lesson.path(1), LATER, 0.012)
	pen.line(_lesson.path(), NOW, 0.020, 0.9)
	var task: Dictionary = _lesson.now.task
	var at: Variant = _lesson.target()
	if at != null:
		match task.go:
			"hover", "spin": pen.ring(at, 0.5, NOW, 0.016)
			"line": pen.ring(at, 0.3, NOW, 0.016)
			"land": pen.ring(at + Vector3.UP * 0.05, 1.0, NOW, 0.020)
			"gate", "stay": pen.ring(at + Vector3.UP * 0.08, task.radius, NOW, 0.020, 0.0 if task.go == "gate" else 0.5)
			"read": pen.ring(at, 0.2, NOW, 0.010)
	return pen.mesh(_material)


## Collects lines for one mesh.
class Pen:
	var _at := PackedVector3Array()
	var _ahead := PackedVector3Array()
	var _uv := PackedVector2Array()
	var _uv2 := PackedVector2Array()
	var _colour := PackedColorArray()
	var _index := PackedInt32Array()

	## `pace` is how fast its dashes run; at zero it has none.
	func line(points: PackedVector3Array, colour: Color, radius: float, pace := 0.0) -> void:
		var run := 0.0
		for i in points.size() - 1:
			var way := points[i + 1] - points[i]
			if way.is_zero_approx():
				continue
			var first := _at.size()
			for end in 2:
				var ahead := _bend(points, i + end, way.normalized())
				for side: float in [-1.0, 1.0]:
					_at.append(points[i + end])
					_ahead.append(ahead)
					_uv.append(Vector2(side, run + end * way.length()))
					_uv2.append(Vector2(radius, pace))
					_colour.append(colour)
			_index.append_array([first, first + 1, first + 3, first, first + 3, first + 2])
			run += way.length()

	## The way half between two pieces of a curve, so that their ends meet; sharp corners stay sharp.
	static func _bend(points: PackedVector3Array, i: int, way: Vector3) -> Vector3:
		var last := points.size() - 1
		var closed := points[0].is_equal_approx(points[last])
		if not closed and (i == 0 or i == last):
			return way
		var before := points[i] - points[i - 1 if i > 0 else last - 1]
		var after := points[i + 1 if i < last else 1] - points[i]
		var half := before.normalized() + after.normalized()
		return half.normalized() if before.normalized().dot(after.normalized()) > 0.5 else way

	func ring(middle: Vector3, wide: float, colour: Color, radius: float, pace := 0.0) -> void:
		var points := PackedVector3Array()
		for i in ROUND + 1:
			var a := TAU * i / ROUND
			points.append(middle + Vector3(cos(a), 0.0, -sin(a)) * wide)
		line(points, colour, radius, pace)

	func mesh(material: Material) -> Mesh:
		var out := ArrayMesh.new()
		if _at.is_empty():
			return out
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = _at
		arrays[Mesh.ARRAY_NORMAL] = _ahead
		arrays[Mesh.ARRAY_TEX_UV] = _uv
		arrays[Mesh.ARRAY_TEX_UV2] = _uv2
		arrays[Mesh.ARRAY_COLOR] = _colour
		arrays[Mesh.ARRAY_INDEX] = _index
		out.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		out.surface_set_material(0, material)
		return out
