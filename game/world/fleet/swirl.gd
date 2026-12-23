class_name Swirl extends Node3D
## What a vehicle throws up: dust where its rotors blow on dry ground, mist where they blow on water, spray from bow and jets.

## Heights below which rotors lift dust and tear mist off the water, m.
const DUST := 5.0
const MIST := 2.4
const EARTH := Color(0.58, 0.52, 0.43)
const DROPS := { dense = 0.75, grain = 7.0, ragged = 2.6 }

var _dust: Puffs
var _mist: Puffs
var _bow: Array[Puffs] = []
var _jet: Puffs
var _last := Vector3.INF


func _init(model: String) -> void:
	if model == "boat":
		for side: float in [-1.0, 1.0]:
			_bow.append(Puffs.new(44, 0.5, Vector2(0.07, 0.36), 1.7, 26.0, 6.0, DROPS))
			_bow[-1].position = Vector3(0.95, 0.05, 0.62 * side)
			_bow[-1].aim(Vector3(0.35, 0.75, 0.8 * side))
		_jet = Puffs.new(56, 0.5, Vector2(0.10, 0.46), 2.1, 15.0, 6.0, DROPS)
		_jet.position = Vector3(-1.5, 0.05, 0.0)
		_jet.aim(Vector3(-1.0, 0.5, 0.0))
	elif model != "crawler":
		_dust = Puffs.new(150, 1.5, Vector2(0.5, 1.9), 0.35, 60.0, -0.1, { dense = 0.24, grain = 2.6, ragged = 1.4, tint = EARTH })
		_dust.run_out(0.4, 1.8, 2.8)
		_mist = Puffs.new(44, 1.1, Vector2(0.25, 1.5), 0.6, 30.0, 0.8, { dense = 0.16, grain = 3.0 })
		_mist.run_out(0.6, 1.4, 3.2)
	for part: Node in _bow + [_dust, _mist, _jet]:
		if part:
			add_child(part)


## `level` is that of the water there, -INF on land; `dry` says how loose the ground is, 0 to 1.
func draw(s: Dictionary, level: float, stream: Vector3, dry: float, wind: Vector3, span: float) -> void:
	var at: Vector3 = s.pose.origin
	var way := (at - _last) / span if _last != Vector3.INF and span > 0.0 else Vector3.ZERO
	_last = at
	if _jet:
		transform = s.pose
		var ahead: float = (way - stream).dot(s.pose.basis.x) if level > -INF and not s.broken else 0.0
		for part: Puffs in _bow + [_jet]:
			part.stand(level)
		for part in _bow:
			part.give(smoothstep(1.6, 3.4, ahead), span)
		_jet.give(smoothstep(0.25, 0.9, absf(s.jets.x + s.jets.y) * 0.5) if level > -INF and not s.broken else 0.0, span)
	elif _dust:
		var low: float = at.y - s.height
		position = Vector3(at.x, maxf(low, level) + 0.12, at.z)
		var force: float = s.push / 130.0
		var wet := level > low - 0.3
		_dust.drift(wind * 0.4)
		_mist.drift(wind * 0.4)
		_mist.stand(level)
		_dust.give(0.0 if wet else force * dry * smoothstep(DUST, 0.8, s.height), span)
		_mist.give(force * smoothstep(MIST, 0.5, at.y - level) if wet else 0.0, span)
