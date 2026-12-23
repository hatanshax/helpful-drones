class_name Speech extends Node
## Puts what is said on the air: the key goes down, somebody speaks, the key goes up. Who stands close by needs no radio.

const LEAD := 0.22
const TAIL := 0.18

## Whether anybody sits at the station to hear it.
var manned := false:
	set(v):
		manned = v
		if not v:
			_end()

var _radio: Radio
var _key := AudioStreamPlayer.new()
var _voice := AudioStreamPlayer.new()
var _hiss := AudioStreamPlayer.new()


func _init(radio: Radio) -> void:
	_radio = radio
	radio.measure = func(clip: String) -> float:
		var s := Shelf.voice(clip)
		return s.get_length() + LEAD + TAIL if s else 0.0
	for p: AudioStreamPlayer in [_key, _voice, _hiss]:
		p.bus = Mixer.RADIO
		add_child(p)
	_hiss.stream = Shelf.loop("radio_hiss")
	_hiss.volume_db = -26.0
	_key.volume_db = 2.0
	radio.began.connect(_begin)
	radio.ended.connect(_end)


func _begin(line: Dictionary) -> void:
	var s := Shelf.voice(line.clip)
	if s == null or not manned:
		return
	var near: bool = line.by in ["examiner", "tutor"]
	_voice.bus = Mixer.VOICES if near else Mixer.RADIO
	_voice.stream = s
	if not near:
		_key.stream = Shelf.shot("radio_open")
		_key.play()
		_hiss.play(randf() * 10.0)
	await get_tree().create_timer(LEAD).timeout
	if _radio.now == line:
		_voice.play()


func _end() -> void:
	_voice.stop()
	if not _hiss.playing:
		return
	_hiss.stop()
	_key.stream = Shelf.shot("radio_close")
	_key.play()


## Everybody waits while the mission stands still.
func hold(still: bool) -> void:
	for p: AudioStreamPlayer in [_key, _voice, _hiss]:
		p.stream_paused = still
