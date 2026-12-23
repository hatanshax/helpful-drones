class_name Hose extends Node3D
## A fire hose as it lies on the ground, from the engine to the robot that tows it.

const THICK := 0.031
const ROUND := 8
## Where it is coupled to the robot.
const COUPLING := Vector3(-0.31, 0.122, 0.148)
## The robot lifts it off the ground over so many metres.
const LIFTED := 0.5
## Points of its line that share a mesh: only the last one changes while the robot drives. Rings between two points.
const PIECE := 32
const RINGS := 3
const STEPS := 12

var _pieces: Array[MeshInstance3D] = []
var _lifted: MeshInstance3D
## Where it lies now, as shown.
var _line := PackedVector3Array()
var _jacket: Material


func _ready() -> void:
	top_level = true
	var cloth := StandardMaterial3D.new()
	cloth.resource_name = "hose"
	cloth.albedo_color = Color(0.71, 0.66, 0.55)
	cloth.roughness = 0.85
	_jacket = Solid.material(cloth, { hose = 0.19 })
	_lifted = _part()


func _part() -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = ArrayMesh.new()
	part.material_override = _jacket
	add_child(part)
	return part


## `line` is where it lies, `robot` who tows it.
func draw(line: PackedVector3Array, robot: Transform3D) -> void:
	visible = line.size() > 1
	if not visible:
		return
	var end := robot * COUPLING
	var last := line.size() - 1
	while last > 1 and Vector2(line[last].x - end.x, line[last].z - end.z).length() < LIFTED:
		last -= 1
	_lay(line.slice(0, last + 1))
	var from := _spot(last)
	var ahead := (from - _spot(last - 1)).normalized()
	var astern := (robot.basis * Vector3(-1.0, -0.25, 0.0)).normalized()
	var reach := from.distance_to(end) * 0.4
	var bow := PackedVector3Array()
	for i in STEPS + 1:
		bow.append(from.bezier_interpolate(from + ahead * reach, end + astern * reach, end, float(i) / STEPS))
	_tube(_lifted.mesh, bow)


func _lay(line: PackedVector3Array) -> void:
	if line == _line:
		return
	var same := 0
	while same < mini(line.size(), _line.size()) and line[same] == _line[same]:
		same += 1
	_line = line
	var count := ceili((line.size() - 1) / float(PIECE))
	while _pieces.size() < count:
		_pieces.append(_part())
	for i in _pieces.size():
		_pieces[i].visible = i < count
	# A new point bends what lies before it as well.
	for i in range(maxi(same - 3, 0) / PIECE, count):
		var path := PackedVector3Array()
		for p in range(i * PIECE, mini((i + 1) * PIECE, line.size() - 1)):
			for k in RINGS:
				path.append(_spot(p).cubic_interpolate(_spot(p + 1), _spot(p - 1), _spot(p + 2), float(k) / RINGS))
		path.append(_spot(mini((i + 1) * PIECE, line.size() - 1)))
		_tube(_pieces[i].mesh, path)


## Its middle at a point of the line. It never lies quite straight.
func _spot(i: int) -> Vector3:
	i = clampi(i, 0, _line.size() - 1)
	var way := _line[mini(i + 1, _line.size() - 1)] - _line[maxi(i - 1, 0)]
	return _line[i] + Vector3.UP * THICK + way.cross(Vector3.UP).normalized() * 0.05 * sin(i * 1.3 + 0.7 * sin(i * 0.4))


static func _tube(mesh: ArrayMesh, path: PackedVector3Array) -> void:
	var at := PackedVector3Array()
	var normal := PackedVector3Array()
	var index := PackedInt32Array()
	for i in path.size():
		var way := (path[mini(i + 1, path.size() - 1)] - path[maxi(i - 1, 0)]).normalized()
		var side := way.cross(Vector3.UP).normalized()
		var up := side.cross(way)
		for k in ROUND:
			var a := TAU * k / ROUND
			var out := side * cos(a) + up * sin(a)
			at.append(path[i] + out * THICK)
			normal.append(out)
			if i + 1 < path.size():
				var p := i * ROUND + k
				var q := i * ROUND + (k + 1) % ROUND
				index.append_array([p, q, p + ROUND, q, q + ROUND, p + ROUND])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = at
	arrays[Mesh.ARRAY_NORMAL] = normal
	arrays[Mesh.ARRAY_INDEX] = index
	mesh.clear_surfaces()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
