class_name Ear extends AudioListener3D
## Where one listens: wherever the picture is taken from or, where cameras are all there is to see by, at the operator's place. The
## microphone of a robot or a boat reaches that far. Under rotors there is none worth having.

const MIKED := ["crawler", "boat"]
## How near the world is to whoever sits in the tent.
const TENT := 0.7
## The ear is at the camera, or at the operator's place, if it is at none of the vehicles.
const CAMERA := -2
const PLACE := -1

var _deck: Deck
var _place := Transform3D.IDENTITY
var _sheltered := false
var _where := CAMERA


func _init(deck: Deck) -> void:
	_deck = deck


func _ready() -> void:
	make_current()


## The operator sits in the tent, if there is one, and whoever takes a test stands at `stand`, on the ground.
func open(scenery: Dictionary, stand: Vector3) -> void:
	var seats: Array = scenery.staff.filter(func(s: Dictionary) -> bool: return s.seated)
	_sheltered = seats and scenery.scenario.exam == null
	if _sheltered:
		_place = Transform3D(Basis(Vector3.UP, deg_to_rad(seats[0].yaw) - PI * 0.5), Enu.point(seats[0].at) + Vector3.UP * 0.75)
	else:
		_place = Transform3D(Basis.IDENTITY, stand + Vector3.UP * Rig.EYES)


## The vehicle whose microphone one hears: the one in hand or else the one looked through.
func line() -> int:
	for i: int in [_deck.unit, _deck.source]:
		var u: Dictionary = _deck.board.units[i]
		if u.model in MIKED and Feed.arrives(u):
			return i
	return PLACE


## Moves to where one listens now, `manned` while somebody sits at the station. Returns whether that is another place than before.
func move(manned: bool) -> bool:
	var before := _where
	_where = CAMERA if not manned or _deck.outside or _deck.view == Deck.View.STAND or _deck.board.is_empty() else line()
	match _where:
		CAMERA: global_transform = get_viewport().get_camera_3d().global_transform
		PLACE: global_transform = _place
		_: global_transform = _deck.frame.units[_where].eye
	return _where != before


## Whether what one hears comes through a microphone, and how near the world is.
func is_wired() -> bool:
	return _where >= 0


func nearness() -> float:
	return TENT if _where == PLACE and _sheltered else 1.0
