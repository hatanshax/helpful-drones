class_name Skins
## How each layer of the skins array is laid out: metres across and up the picture, relief, and thirst for water.
## The order is that of `Skin` in the simulation, then `paint` and `shutter`.

const LAYOUT: Array[Vector4] = [
	Vector4(2.2, 2.2, 1.0, 0.8), Vector4(3.0, 3.0, 1.0, 0.8), Vector4(2.6, 2.6, 1.0, 0.8), Vector4(2.4, 2.4, 1.0, 0.8), # plaster
	Vector4(1.82, 1.82, 1.2, 0.5), Vector4(1.96, 1.96, 1.3, 0.3), Vector4(0.7, 0.7, 1.0, 0.8), Vector4(1.4, 1.4, 1.0, 0.8), # cedar_wall cladding timber planks
	Vector4(0.9, 0.9, 1.0, 0.8), Vector4(3.2, 3.2, 1.0, 0.8), Vector4(1.8, 1.8, 1.0, 0.8), Vector4(1.7, 1.7, 1.0, 0.4), # plywood board tatami floor_wood
	Vector4(2.12, 1.88, 1.0, 0.35), Vector4(2.12, 1.88, 1.0, 0.25), Vector4(2.12, 1.88, 1.0, 0.25), # tiles
	Vector4(2.0, 2.0, 1.2, 0.0), Vector4(2.0, 2.0, 1.2, 0.5), Vector4(2.71, 2.71, 1.0, 0.8), Vector4(1.2, 1.2, 1.2, 0.9), # sheet rusty concrete block
	Vector4(1.6, 1.6, 1.0, 0.3), Vector4(12.0, 12.0, 1.0, 0.5), Vector4(1.0, 1.0, 1.0, 0.0), Vector4(1.5, 1.5, 1.0, 0.1), # facade bitumen aluminium steel
	Vector4(0.6, 0.6, 1.0, 0.9), Vector4(0.8, 0.8, 1.0, 0.8), Vector4(1.0, 1.0, 1.0, 0.0), Vector4(1.0, 1.0, 1.0, 0.0), Vector4(1.2, 1.2, 1.3, 0.0), # fabric goods glass paint shutter
]


static func material(shader: Shader) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = shader
	for map: Array in [["colours", "colour.webp"], ["normals", "normal.jpg"], ["arms", "arm.webp"]]:
		m.set_shader_parameter(map[0], load("res://assets/surfaces/skins_" + map[1]))
	m.set_shader_parameter("skins", LAYOUT)
	return m
