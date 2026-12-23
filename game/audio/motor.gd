class_name Motor extends Node3D
## What one vehicle can be heard doing. Louder machines are louder here as well, by half of the real difference, or
## nothing but rotors would be left.

## Loop, dB, metres.
const PARTS := {
	hexa = [["rotor_hexa_tone", -2.0, 3.0], ["rotor_hexa_wash", -5.0, 3.0], ["motor_whine", -20.0, 2.0], ["winch", -10.0, 2.0]],
	quad = [["rotor_quad_tone", -3.0, 3.0], ["rotor_quad_wash", -7.0, 3.0], ["motor_whine", -20.0, 2.0]],
	crawler = [["crawler_motor", -13.0, 2.0], ["crawler_tracks", -11.0, 2.0], ["crawler_rubble", -9.0, 2.0], ["servo", -14.0, 1.5], ["hose", -6.0, 3.0]],
	boat = [["jet_pump", -6.0, 3.0], ["hull_slap", -8.0, 3.0]],
}
## Rotors were recorded at 45 turns a second, rad/s.
const TURNS := TAU * 45.0
## Rotor noise gains 17 dB for every doubling of speed.
const LAW := 2.82

var _model := ""
var _loops := {}
var _last := {}


func _init(unit: Dictionary) -> void:
	_model = unit.model
	for p: Array in PARTS[_model]:
		var l := Loop.new(p[0], p[1], p[2])
		_loops[p[0]] = l
		add_child(l)


func draw(s: Dictionary, hose: bool, span: float, delta: float) -> void:
	position = s.pose.origin
	if _last and span > 0.0:
		match _model:
			"hexa", "quad": _fly(s, delta, span)
			"crawler": _drive(s, hose, delta, span)
			"boat": _sail(s, delta, span)
	if span > 0.0 or _last.is_empty():
		_last = { pose = s.pose, mast = s.mast, flippers = s.flippers.duplicate(), hook = s.hook }


func _fly(s: Dictionary, delta: float, span: float) -> void:
	var sum := 0.0
	for spin in s.spins:
		sum += absf(spin)
	var turns := sum / maxf(s.spins.size(), 1.0) / TURNS
	var loud := minf(turns ** LAW, 1.5) if not s.broken else 0.0
	_loops["rotor_%s_tone" % _model].drive(loud, delta, turns, 10.0)
	# Air thrown at the ground hisses louder than air thrown at air.
	_loops["rotor_%s_wash" % _model].drive(loud * lerpf(1.6, 0.8, clampf(s.height / 6.0, 0.0, 1.0)), delta, lerpf(1.0, turns, 0.5), 10.0)
	_loops.motor_whine.drive(minf(turns, 1.0), delta, turns, 10.0)
	if "winch" in _loops:
		var runs := false
		if s.hook != null and _last.hook != null:
			var rope: float = s.hook.distance_to(s.pose.origin) - _last.hook.distance_to(_last.pose.origin)
			runs = absf(rope) / span > 0.12
		_loops.winch.drive(1.0 if runs else 0.0, delta)


func _drive(s: Dictionary, hose: bool, delta: float, span: float) -> void:
	var v := maxf(absf(s.belts.x), absf(s.belts.y)) if not s.broken else 0.0
	var turned: float = (s.pose.basis.y - _last.pose.basis.y).length() / span
	var rough := smoothstep(0.08, 0.6, turned)
	_loops.crawler_motor.drive(smoothstep(0.02, 0.25, v), delta, lerpf(0.62, 1.25, clampf(v, 0.0, 1.4) / 1.4))
	_loops.crawler_tracks.drive(smoothstep(0.03, 0.8, v), delta, clampf(v, 0.55, 1.5))
	_loops.crawler_rubble.drive(smoothstep(0.03, 0.3, v) * rough, delta, 1.0, 4.0)
	var moves := absf(s.mast - _last.mast) / span > 0.02
	for i in s.flippers.size():
		moves = moves or absf(s.flippers[i] - _last.flippers[i]) / span > 0.15
	_loops.servo.drive(1.0 if moves else 0.0, delta, 1.0, 14.0)
	_loops.hose.drive(1.0 if hose else 0.0, delta)


func _sail(s: Dictionary, delta: float, span: float) -> void:
	var push := maxf(absf(s.jets.x), absf(s.jets.y)) if not s.broken else 0.0
	_loops.jet_pump.drive(sqrt(push), delta, 0.72 + 0.5 * push, 5.0)
	var speed: float = s.pose.origin.distance_to(_last.pose.origin) / span
	_loops.hull_slap.drive(0.25 + smoothstep(0.3, 3.5, speed) * 0.9, delta, 0.9 + 0.05 * minf(speed, 4.0), 3.0)
