class_name Deck extends RefCounted
## What the operator is looking at and through which vehicle: shared by controls, cameras and displays.

signal unit_changed(index: int)
signal view_changed

enum View { CHASE, EYE }

var units: Array = []
var unit := 0:
	set(v):
		v = clampi(v, 0, maxi(units.size() - 1, 0))
		if v != unit:
			unit = v
			unit_changed.emit(v)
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


func reset(new_units: Array) -> void:
	units = new_units
	unit = 0
	view = View.CHASE
	map_open = false
	board = {}
	unit_changed.emit(0)


func id() -> String:
	return units[unit].id if unit < units.size() else ""


## What the station knows about the vehicle in hand.
func mine() -> Dictionary:
	return board.units[unit] if board and unit < board.units.size() else {}


## Where it really is this instant.
func machine() -> Dictionary:
	return frame.units[unit] if frame and unit < frame.units.size() else {}
