class_name Score extends Node
## Music, only while nobody is flying: it would cover what has to be heard.

const FADE := 2.5

var _players := {}
var _now := ""


func _init() -> void:
	for name: String in ["calm", "after"]:
		var p := AudioStreamPlayer.new()
		p.bus = Mixer.MUSIC
		p.stream = Shelf.music(name)
		p.volume_db = -80.0
		_players[name] = p
		add_child(p)


## Fades over to a piece, or to nothing.
func turn(name: String) -> void:
	if name == _now:
		return
	_now = name
	for key: String in _players:
		var p: AudioStreamPlayer = _players[key]
		var t := create_tween()
		if key == name:
			p.play()
			t.tween_property(p, "volume_db", 0.0, FADE).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_EXPO)
		else:
			t.tween_property(p, "volume_db", -80.0, FADE).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_EXPO)
			t.tween_callback(p.stop)
