class_name Shots extends Node3D
## Single sounds out in the world, a handful at a time. They take as long to arrive as sound does.

const MANY := 20
const SPEED := 340.0

var _players: Array[AudioStreamPlayer3D] = []
var _next := 0


func _ready() -> void:
	for i in MANY:
		var p := AudioStreamPlayer3D.new()
		p.bus = Mixer.WORLD
		p.attenuation_filter_cutoff_hz = 4500.0
		p.attenuation_filter_db = -16.0
		_players.append(p)
		add_child(p)


## `level` in dB is how loud it is at `near` metres. A name that comes in variants gives any of them.
func play(name: String, at: Vector3, level := 0.0, near := 4.0, delay := 0.0) -> void:
	start(Shelf.shot(name), at, level, near, delay, randf_range(0.94, 1.06))


func start(sound: AudioStream, at: Vector3, level := 0.0, near := 4.0, delay := 0.0, pitch := 1.0) -> void:
	var ear := get_viewport().get_audio_listener_3d()
	if sound == null or ear == null:
		return
	delay += ear.global_position.distance_to(at) / SPEED
	if delay > 0.02:
		await get_tree().create_timer(delay).timeout
	var p := _free()
	p.stream = sound
	p.global_position = at
	p.volume_db = level
	p.max_db = level
	p.unit_size = near
	p.pitch_scale = pitch
	p.play()


## One that is silent, or the one that has played longest.
func _free() -> AudioStreamPlayer3D:
	for i in MANY:
		_next = (_next + 1) % MANY
		if not _players[_next].playing:
			return _players[_next]
	_next = (_next + 1) % MANY
	return _players[_next]
