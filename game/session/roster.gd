class_name Roster extends RefCounted
## Who and what the names in facts and orders stand for.

var _session: Session
var _numbers := {}


func _init(session: Session) -> void:
	_session = session
	session.opening.connect(func(_s: String) -> void: _numbers.clear())


## The case card of a person, with a number for as long as they have no name.
func person(id: Variant) -> Dictionary:
	for p: Dictionary in _session.board.get("people", []):
		if p.id == id:
			if not id in _numbers:
				_numbers[id] = _numbers.size() + 1
			p.number = _numbers[id]
			return p
	return {}


func people() -> Array:
	return _session.board.get("people", []).map(func(p: Dictionary) -> Dictionary: return person(p.id))


func unit(id: Variant) -> Dictionary:
	return _find("units", id)


func crew(id: Variant) -> Dictionary:
	return _find("crews", id)


func report(id: Variant) -> Dictionary:
	return _find("reports", id)


func _find(list: String, id: Variant) -> Dictionary:
	for x: Dictionary in _session.board.get(list, []):
		if x.id == id:
			return x
	return {}


func sector(index: int) -> String:
	var list: Array = _session.board.get("sectors", [])
	return Words.pick(list[index].name) if index < list.size() else ""


## A fact as a line of text; empty if it is not worth one.
func tell(fact: Dictionary) -> String:
	var key: String = "fact_" + fact.what
	match fact.what:
		"note": return Words.pick(fact.text)
		"harmed": key += "_" + fact.harm
		"returning": key += "_" + fact.why
		"marked": key += "_" + fact.mark
		"triaged": key += "_" + fact.tag
		"progress": key = "fact_silent" if unanswered(fact) else "fact_" + fact.stage
		"helicopter_due" when fact.person != null: key = "fact_helicopter_for"
		"docked": return "%s  −%d" % [Words.say("exam_" + fact.fault), fact.points]
		"judged": return "%s  %d" % [Words.say(fact.verdict), fact.marks]
		"part_done": return Words.say("part_done", { title = Words.pick(fact.title) })
	if not key in Words.TABLE:
		return ""
	return Words.say(key, {
		unit = Words.pick(unit(fact.get("unit")).get("name", "")), crew = Words.pick(crew(fact.get("crew")).get("name", "")),
		who = Words.who(person(fact.get("person"))), place = sector(int(fact.get("sector", 0))),
		item = Words.say("item_" + fact.item) if fact.get("item") else "" })


## Whether this is the news that somebody was reached who does not answer.
func unanswered(fact: Dictionary) -> bool:
	return fact.what == "progress" and fact.stage == "contacted" and person(fact.person).get("responds") == false


## What advice asks for, in words.
func advise(advice: Dictionary) -> String:
	var place: String = advice.place if advice.get("place") is String else ""
	if unit(place):
		place = Words.pick(unit(place).name)
	for s: Dictionary in _session.board.get("sectors", []):
		if place in [s.name.ja, s.name.en]:
			place = Words.pick(s.name)
	return Words.say("step_" + advice.step, { who = Words.who(person(advice.get("person"))), place = place })
