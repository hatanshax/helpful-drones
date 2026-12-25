class_name Deck extends RefCounted
## What the operator is looking at and through which vehicle: shared by controls, cameras and displays.

signal unit_changed(index: int)
signal view_changed

## From behind the vehicle, through a vehicle's camera, or from where the pilot stands.
enum View { CHASE, EYE, STAND }

## How late pictures come, s: those of aircraft and boats, and those of robots.
const LATE := 0.2
const LATER := 0.3

var units: Array = []
## The vehicle in hand. Its own picture comes with it, also to whoever asks for the one they have.
var unit := 0:
	set(v):
		v = clampi(v, 0, maxi(units.size() - 1, 0))
		if v == unit:
			source = v
			return
		unit = v
		_source = v
		unit_changed.emit(v)
## Whose picture it is: that of the vehicle in hand, unless one looks through the camera of another.
var source: int:
	get:
		return _source
	set(v):
		v = clampi(v, 0, maxi(units.size() - 1, 0)) if view == View.EYE else unit
		if v != _source:
			_source = v
			view_changed.emit()
## Whether a vehicle can be watched from behind, as games allow and no control station does.
var outside := true:
	set(v):
		if v == outside:
			return
		outside = v
		strict = strict and not v
		# There at once, or gone at once.
		if view != View.STAND:
			look(View.CHASE)
## Whether nobody has been able to since the mission began.
var strict := false
## Whether one can watch from the pilot's place, too.
var stands := false
var view := View.CHASE:
	set(v):
		# The only way in: whoever asks for what is not to be had gets what is, and only a camera can be another vehicle's.
		if not v in views():
			v = View.STAND if stands else View.EYE
		if v != View.EYE:
			_source = unit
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

var _source := 0


## `on_foot` when the vehicle stays in sight of a pilot who stands on the ground.
func reset(new_units: Array, on_foot := false) -> void:
	units = new_units
	unit = 0
	stands = on_foot
	strict = not outside
	view = View.STAND if on_foot else View.CHASE
	source = 0
	map_open = false
	board = {}
	unit_changed.emit(0)


## The ways to look there are.
func views() -> Array[View]:
	var out: Array[View] = [View.EYE]
	if outside:
		out.push_front(View.CHASE)
	if stands:
		out.append(View.STAND)
	return out


## At the vehicle in hand.
func look(way: View) -> void:
	view = way
	source = unit


## On to the next way to look at the vehicle in hand or, where cameras are all there is, to the next camera.
func turn_view() -> void:
	var all := views()
	if all.size() > 1:
		look(all[(all.find(view) + 1) % all.size()])
	else:
		turn_source()


## On to the next vehicle's camera. One's own vehicle stays in hand.
func turn_source() -> void:
	look_through((source + 1) % maxi(units.size(), 1))


## How old the picture is by the time it shows, s, where there is nothing but such pictures. With a view from outside that would only
## be a nuisance.
func age() -> float:
	if outside or view != View.EYE:
		return 0.0
	return LATER if seer().get("model") == "crawler" else LATE


## Whether a picture is on the screen at all: one through a camera may not get here.
func shows() -> bool:
	return view != View.EYE or seer().get("dark", 0.0) <= 0.0


## Whether it is with the naked eye that one looks. That does not zoom, and only the aids one has asked for are drawn over what it sees.
func by_eye() -> bool:
	return view == View.STAND and not outside


func look_through(index: int) -> void:
	view = View.EYE
	source = index


func id() -> String:
	return units[unit].id if unit < units.size() else ""


## What the station knows about the vehicle in hand.
func mine() -> Dictionary:
	return board.units[unit] if board and unit < board.units.size() else {}


## The same about the vehicle whose picture it is. Its camera is the one to turn and to mark things with.
func seer() -> Dictionary:
	return board.units[source] if board and source < board.units.size() else {}


## Where the vehicle in hand really is this instant.
func machine() -> Dictionary:
	return frame.units[unit] if frame and unit < frame.units.size() else {}
