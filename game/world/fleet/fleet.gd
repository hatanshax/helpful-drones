class_name Fleet extends Node3D
## The unmanned vehicles.

var vehicles: Array[Vehicle] = []


func build(units: Array) -> void:
	for i in units.size():
		var v := Vehicle.new(units[i], i)
		add_child(v)
		vehicles.append(v)


## Where the lamps that are on stand, and where they point.
func beams() -> Array:
	return vehicles.filter(func(v: Vehicle) -> bool: return v.is_lit()).map(func(v: Vehicle) -> Array: return v.beam())


func draw(states: Array, delta: float) -> void:
	for i in mini(states.size(), vehicles.size()):
		vehicles[i].draw(states[i], delta)
