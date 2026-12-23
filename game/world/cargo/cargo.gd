class_name Cargo extends Node3D
## What the vehicles let down or drop: parcels on the winch, on the ground and afloat.

const FOLDER := "res://assets/town/"
const PLAIN := { relief = [Vector3(0.42, 0.24, 0.30), Color(0.85, 0.30, 0.05)], medicine = [Vector3(0.26, 0.16, 0.18), Color(0.86, 0.87, 0.85)], handset = [Vector3(0.16, 0.10, 0.10), Color(0.08, 0.09, 0.10)] }

var _parcels: Array[Node3D] = []


func draw(parcels: Array) -> void:
	for i in parcels.size():
		var p: Dictionary = parcels[i]
		if i >= _parcels.size():
			var node := make(p.item)
			_parcels.append(node)
			add_child(node)
		_parcels[i].visible = not p.taken
		_parcels[i].global_transform = p.pose


static func make(item: String) -> Node3D:
	if item == "life_buoy":
		var ring: Node3D = (load(Person.FOLDER + "buoy.gltf") as PackedScene).instantiate()
		return Solid.adopt(ring, {}, 0.2)
	if ResourceLoader.exists(FOLDER + item + ".gltf"):
		return Solid.adopt((load(FOLDER + item + ".gltf") as PackedScene).instantiate(), {}, 0.2)
	var box := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = PLAIN[item][0]
	var m := StandardMaterial3D.new()
	m.albedo_color = PLAIN[item][1]
	m.roughness = 0.6
	mesh.material = Solid.material(m)
	box.mesh = mesh
	return box
