class_name Mixer
## The ways to the ear: the world outside, voices from close by or over the radio, the signals of the station itself, and music.

const WORLD := &"World"
const VOICES := &"Voices"
const RADIO := &"Radio"
const SIGNALS := &"Signals"
const MUSIC := &"Music"


static func install() -> void:
	if AudioServer.get_bus_index(WORLD) >= 0:
		return
	# Later buses are mixed first; the world can listen to the voices only if it comes before them.
	for name: StringName in [WORLD, VOICES, RADIO, SIGNALS, MUSIC]:
		AudioServer.add_bus()
		AudioServer.set_bus_name(AudioServer.bus_count - 1, name)
		AudioServer.set_bus_send(AudioServer.bus_count - 1, VOICES if name == RADIO else &"Master")
	# The world steps back while somebody speaks.
	var duck := AudioEffectCompressor.new()
	duck.sidechain = VOICES
	duck.threshold = -34.0
	duck.ratio = 2.2
	duck.attack_us = 40000.0
	duck.release_ms = 500.0
	AudioServer.add_bus_effect(AudioServer.get_bus_index(WORLD), duck)
	# One channel, and no more of it than a vehicle's microphone sends.
	var single := AudioEffectStereoEnhance.new()
	single.pan_pullout = 0.0
	var floor_ := AudioEffectHighPassFilter.new()
	floor_.cutoff_hz = 200.0
	var ceiling := AudioEffectLowPassFilter.new()
	ceiling.cutoff_hz = 5000.0
	for effect: AudioEffect in [single, floor_, ceiling]:
		AudioServer.add_bus_effect(AudioServer.get_bus_index(WORLD), effect)
	set_wired(false)
	# What the small speaker of a handset leaves of a voice.
	var low := AudioEffectHighPassFilter.new()
	low.cutoff_hz = 320.0
	low.db = AudioEffectFilter.FILTER_12DB
	var high := AudioEffectLowPassFilter.new()
	high.cutoff_hz = 3900.0
	high.db = AudioEffectFilter.FILTER_18DB
	var firm := AudioEffectCompressor.new()
	firm.threshold = -22.0
	firm.ratio = 3.0
	firm.attack_us = 2000.0
	firm.release_ms = 120.0
	firm.gain = 7.5
	for effect: AudioEffect in [low, firm, high]:
		AudioServer.add_bus_effect(AudioServer.get_bus_index(RADIO), effect)
	var limit := AudioEffectHardLimiter.new()
	limit.ceiling_db = -1.0
	AudioServer.add_bus_effect(0, limit)


## Each 0 to 1, as on a slider: half way sounds about half as loud.
static func set_levels(volume: float, voices: float, music: float) -> void:
	for l: Array in [[&"Master", volume], [VOICES, voices], [MUSIC, music]]:
		AudioServer.set_bus_volume_db(AudioServer.get_bus_index(l[0]), linear_to_db(maxf(l[1] ** 1.7, 0.00001)))


## Whether the world comes through a microphone.
static func set_wired(on: bool) -> void:
	var world := AudioServer.get_bus_index(WORLD)
	for i in range(1, 4):
		AudioServer.set_bus_effect_enabled(world, i, on)


## How near the world outside is: 1 when out there, 0 gone.
static func set_presence(share: float) -> void:
	AudioServer.set_bus_volume_db(AudioServer.get_bus_index(WORLD), linear_to_db(maxf(share, 0.00001)))
