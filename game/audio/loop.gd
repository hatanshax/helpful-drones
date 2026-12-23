class_name Loop extends AudioStreamPlayer3D
## A sound that lasts for as long as it is wanted, and never starts or stops with a click.

## Below this it is not worth playing.
const FAINT := 0.003

var _level := 0.0
var _gain := 0.0


## `level` in dB is how loud it is at `near` metres, and it never gets louder than that.
func _init(name: String, level := 0.0, near := 3.0) -> void:
	stream = Shelf.loop(name)
	bus = Mixer.WORLD
	_level = level
	unit_size = near
	max_db = level
	volume_db = -80.0
	# Air takes the high notes first, though less than the default has it.
	attenuation_filter_cutoff_hz = 4500.0
	attenuation_filter_db = -16.0


## Comes from all around instead of from one place.
func everywhere() -> Loop:
	attenuation_model = ATTENUATION_DISABLED
	attenuation_filter_db = 0.0
	panning_strength = 0.0
	return self


## Turns it up or down: 0 is silent, 1 as recorded. To be called all the time.
func drive(gain: float, delta: float, pitch := 1.0, haste := 7.0) -> void:
	_gain = lerpf(_gain, gain, 1.0 - exp(-delta * haste))
	if _gain < FAINT and gain < FAINT:
		if playing:
			stop()
		return
	volume_db = _level + linear_to_db(maxf(_gain, 0.0001))
	pitch_scale = clampf(lerpf(pitch_scale, pitch, 1.0 - exp(-delta * 12.0)), 0.2, 3.0)
	if not playing:
		# Not two equal machines in step.
		play(randf() * stream.get_length() * 0.98)
