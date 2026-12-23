class_name Shapes
## Unit meshes from -1 to 1 for building parts, and the sash window whose bars keep their thickness at any size.


static func box() -> Mesh:
	var m := BoxMesh.new()
	m.size = Vector3.ONE * 2.0
	return m


## A triangle standing on its base, thin along z.
static func gable() -> Mesh:
	var m := PrismMesh.new()
	m.size = Vector3.ONE * 2.0
	return m


## Two surfaces: the frame with its two sliding sashes, and the panes.
static func window() -> ArrayMesh:
	var frame := _tool()
	var w := 0.036
	var deep := 0.012
	# Outer frame.
	_bar(frame, [-1, -1, -1], [0, 0, -deep], [-1, 1, 1], [w, 0, deep])
	_bar(frame, [1, -1, -1], [-w, 0, -deep], [1, 1, 1], [0, 0, deep])
	_bar(frame, [-1, 1, -1], [w, -w, -deep], [1, 1, 1], [-w, 0, deep])
	_bar(frame, [-1, -1, -1], [w, 0, -deep * 2.5], [1, -1, 1], [-w, w, deep * 2.5])
	var glass := _tool()
	# Left sash in front, right one behind, overlapping in the middle.
	for s: Array in [[-1, w, 0, 0.02, 0.013], [0, -0.02, 1, -w, -0.013]]:
		var z: float = s[4]
		var t := 0.011
		var b := 0.034
		_bar(frame, [s[0], -1, 0], [s[1], w, z - t], [s[0], 1, 0], [s[1] + b, -w, z + t])
		_bar(frame, [s[2], -1, 0], [s[3] - b, w, z - t], [s[2], 1, 0], [s[3], -w, z + t])
		_bar(frame, [s[0], 1, 0], [s[1] + b, -w - b, z - t], [s[2], 1, 0], [s[3] - b, -w, z + t])
		_bar(frame, [s[0], -1, 0], [s[1] + b, w, z - t], [s[2], -1, 0], [s[3] - b, w + b * 1.4, z + t])
		_pane(glass, [s[0], -1], [s[1] + b, w + b * 1.4], [s[2], 1], [s[3] - b, -w - b], z)
	var mesh: ArrayMesh = frame.commit()
	glass.commit(mesh)
	return mesh


static func _tool() -> SurfaceTool:
	var t := SurfaceTool.new()
	t.begin(Mesh.PRIMITIVE_TRIANGLES)
	t.set_custom_format(0, SurfaceTool.CUSTOM_RGB_FLOAT)
	return t


## A box between two corners, each given as an anchor on the unit cube and an offset in metres.
static func _bar(t: SurfaceTool, a0: Array, o0: Array, a1: Array, o1: Array) -> void:
	for axis in 3:
		for side in 2:
			var u := (axis + 1) % 3
			var v := (axis + 2) % 3
			var ring := [[0, 0], [1, 0], [1, 1], [0, 1]]
			if side == 0:
				ring.reverse()
			for k: int in [0, 2, 1, 0, 3, 2]:
				var pick := [0, 0, 0]
				pick[axis] = side
				pick[u] = ring[k][0]
				pick[v] = ring[k][1]
				var anchor := Vector3.ZERO
				var off := Vector3.ZERO
				for i in 3:
					anchor[i] = a1[i] if pick[i] else a0[i]
					off[i] = o1[i] if pick[i] else o0[i]
				var n := Vector3.ZERO
				n[axis] = 1.0 if side else -1.0
				t.set_normal(n)
				t.set_custom(0, Color(off.x, off.y, off.z))
				t.add_vertex(anchor)


static func _pane(t: SurfaceTool, a0: Array, o0: Array, a1: Array, o1: Array, z: float) -> void:
	for c: Array in [[0, 0], [1, 1], [1, 0], [0, 0], [0, 1], [1, 1]]:
		t.set_normal(Vector3.BACK)
		t.set_custom(0, Color(o1[0] if c[0] else o0[0], o1[1] if c[1] else o0[1], z))
		t.add_vertex(Vector3(a1[0] if c[0] else a0[0], a1[1] if c[1] else a0[1], 0.0))
