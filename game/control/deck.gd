class_name Deck extends RefCounted
## What the operator is looking at and through which vehicle: shared by controls, cameras and displays.

signal unit_changed(index: int)
signal view_changed

## From behind the vehicle, through its camera, or from where the pilot stands.
enum View { CHASE, EYE, STAND }

var units: Array = []
var unit := 0:
	set(v):
		v = clampi(v, 0, maxi(units.size() - 1, 0))
		if v != unit:
			unit = v
			unit_changed.emit(v)
## Whether one can watch from the pilot's place, too.
var stands := false
var view := View.CHASE:
	set(v):
		if v != view:
			view = v
			view_changed.emit()
var map_open := false:
	set(v):
		if v != map_open:
			map_open = v
			view_changed.emit()
## Last used device, for the right labels.
var pad := false
## The board as last seen, and the frame being drawn.
var board := {}
var frame := {}


## `on_foot` when the vehicle stays in sight of a pilot who stands on the ground.
func reset(new_units: Array, on_foot := false) -> void:
	units = new_units
	unit = 0
	stands = on_foot
	view = View.STAND if on_foot else View.CHASE
	map_open = false
	board = {}
	unit_changed.emit(0)


func turn_view() -> void:
	view = (view + 1) % (3 if stands else 2) as View


func id() -> String:
	return units[unit].id if unit < units.size() else ""


## What the station knows about the vehicle in hand.
func mine() -> Dictionary:
	return board.units[unit] if board and unit < board.units.size() else {}


## Where it really is this instant.
func machine() -> Dictionary:
	return frame.units[unit] if frame and unit < frame.units.size() else {}
