class_name Ear extends AudioListener3D
## Where one listens: wherever the picture is taken from or, where cameras are all there is to see by, on the operator's chair. The
## microphone of a robot or a boat reaches that far. Under rotors there is none worth having.

const MIKED := ["crawler", "boat"]
## How near the world is on that chair, in the tent.
const TENT := 0.5
## The ear is at the camera, or on the chair, if it is at none of the vehicles.
const CAMERA := -2
const CHAIR := -1

var _deck: Deck
var _chair := Transform3D.IDENTITY
var _where := CAMERA


func _init(deck: Deck) -> void:
	_deck = deck


func _ready() -> void:
	make_current()


func open(scenery: Dictionary) -> void:
	var seats: Array = scenery.staff.filter(func(s: Dictionary) -> bool: return s.seated)
	if seats:
		_chair = Transform3D(Basis(Vector3.UP, deg_to_rad(seats[0].yaw) - PI * 0.5), Enu.point(seats[0].at) + Vector3.UP * 0.75)
	else:
		_chair = Transform3D(Basis.IDENTITY, Enu.point(scenery.scenario.base) + Vector3.UP * Rig.EYES)


## The vehicle whose microphone one hears: the one in hand or else the one looked through.
func line() -> int:
	for i: int in [_deck.unit, _deck.source]:
		var u: Dictionary = _deck.board.units[i]
		if u.model in MIKED and Feed.arrives(u):
			return i
	return CHAIR


## Moves to where one listens now, `manned` while somebody sits at the station. Returns whether that is another place than before.
func move(manned: bool) -> bool:
	var before := _where
	_where = CAMERA if not manned or _deck.outside or _deck.view == Deck.View.STAND or _deck.board.is_empty() else line()
	match _where:
		CAMERA: global_transform = get_viewport().get_camera_3d().global_transform
		CHAIR: global_transform = _chair
		_: global_transform = _deck.frame.units[_where].eye
	return _where != before


## Whether what one hears comes through a microphone, and how near the world is.
func is_wired() -> bool:
	return _where >= 0


func nearness() -> float:
	return TENT if _where == CHAIR else 1.0
