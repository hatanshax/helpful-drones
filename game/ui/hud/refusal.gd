class_name Refusal extends Part
## Why something could not be done.

const LAST := 3.5

var _why := {}


func _init(desk_: Desk) -> void:
	super(desk_)
	desk.session.refused.connect(func(order: Dictionary, why: Dictionary) -> void: _why = { text = _whose(order) + Words.say("why_" + why.why), born = tick() })
	desk.session.opening.connect(func(_s: String) -> void: _why = {})


## Which vehicle cannot, where there are several: the one steered and the one looked through may be two.
func _whose(order: Dictionary) -> String:
	var units := desk.deck.units
	var i := units.find_custom(func(u: Dictionary) -> bool: return u.id == order.get("unit"))
	return "%s: " % Words.pick(units[i].name) if i >= 0 and units.size() > 1 else ""


func _draw() -> void:
	if _why.is_empty():
		return
	var age: float = tick() - _why.born
	if age > LAST:
		_why = {}
		return
	var shake := sin(age * 45.0) * 6.0 * maxf(1.0 - age * 4.0, 0.0)
	var show := clampf((LAST - age) * 2.0, 0.0, 1.0)
	var at := Vector2((size.x - Ui.wide(_why.text, 19, Ui.bold)) * 0.5 + 14 + shake, size.y - 8)
	Glyph.cast(self, "hazard", at + Vector2(-20, -7), 24, Color(Ui.AMBER, show))
	Ui.cast(self, at, _why.text, 19, Color(Ui.AMBER, show), 0.0, Ui.bold)
