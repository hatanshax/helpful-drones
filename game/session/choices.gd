class_name Choices extends RefCounted
## What can be done with a place, a person or another vehicle, by the vehicle in hand and by the command post.
##
## Each choice has an `icon`, a `text` and `orders`, or `why` it is not possible at the moment. Those that change nothing out there
## have something to `call` instead.

## How near an aircraft comes to a vehicle that is steered by its picture, m.
const BESIDE := 12.0

var _session: Session
var _deck: Deck
var _roster: Roster


func _init(session: Session, deck: Deck, roster: Roster) -> void:
	_session = session
	_deck = deck
	_roster = roster


func place(at: Vector3) -> Array[Dictionary]:
	var p := Enu.back(at)
	var out: Array[Dictionary] = [_go(p, "do_go"), _keep_looking(p)]
	for mark: Array in [["person", "person"], ["hazard", "hazard"], ["blocked", "blocked"]]:
		out.append(_choice(mark[1], Words.say("do_" + mark[0]), [{ do = "pin", mark = mark[0], at = p }]))
	return out


func person(id: String) -> Array[Dictionary]:
	var p := _roster.person(id)
	if p.is_empty():
		return []
	var u := _deck.mine()
	var out: Array[Dictionary] = [_go(p.at, "do_visit", 6.0 if "mode" in u else 2.0), _keep_looking(p.at)]
	for item: String in _once(u.cargo):
		var near := Enu.distance(u.at, p.at) < 6.0
		out.append(_choice(item, Words.say("do_drop", { item = Words.say("item_" + item) }), [{ do = "release", unit = u.id, item = item }], "" if near else Words.say("why_far")))
	if p.report == null or p.stage in ["extracting", "safe"]:
		return out
	if p.responds != null:
		for tag: String in Ui.TAGS:
			if tag != p.tag:
				out.append(_choice("person", Words.say("tag_" + tag), [{ do = "triage", report = p.report, tag = tag }], "", Ui.TAGS[tag]))
	if p.crew == null and not p.boat:
		out.append(_send(p))
	out.append(_choice("cross", Words.say("do_unmark"), [{ do = "unmark", report = p.report }]))
	return out


func report(id: int) -> Array[Dictionary]:
	var r := _roster.report(id)
	return [_go(r.at, "do_go"), _keep_looking(r.at), _choice("cross", Words.say("do_unmark"), [{ do = "unmark", report = id }])] as Array[Dictionary] if r else [] as Array[Dictionary]


## With a vehicle that shows in the picture.
func unit(index: int) -> Array[Dictionary]:
	var u := _deck.mine()
	var other: Dictionary = _deck.board.units[index]
	var out: Array[Dictionary] = []
	if index != _deck.unit:
		var take := _choice("pad", Words.say("do_take"), [])
		take.call = func() -> void: _deck.unit = index
		out.append(take)
		if "mode" in u and not "mode" in other:
			# From above and a little aside, as somebody who guides it would stand.
			var guard: Array = [{ do = "reach", unit = u.id, x = other.at[0], y = other.at[1], near = BESIDE }, { do = "watch", unit = u.id, whom = other.id }]
			out.append(_choice("eye", Words.say("do_guard"), guard, "" if u.flying else Words.say("why_not_flying")))
	if _deck.seer().id != other.id:
		out.append(_choice("eye", Words.say("do_watch"), [{ do = "watch", unit = _deck.seer().id, whom = other.id }]))
	return out


func crew(id: String) -> Array[Dictionary]:
	var c := _roster.crew(id)
	return [_choice("back", Words.say("do_withdraw"), [{ do = "withdraw", crew = id }], "" if not c.free else Words.say("work_standby"))] as Array[Dictionary]


func _send(p: Dictionary) -> Dictionary:
	var free: Array = _session.board.crews.filter(func(c: Dictionary) -> bool: return c.free)
	free.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return Enu.distance(a.at, p.at) < Enu.distance(b.at, p.at))
	var why := Words.say("why_crew_busy") if free.is_empty() else ("" if p.open else Words.say("why_no_route"))
	return _choice("crew", Words.say("do_send"), [{ do = "send", crew = free[0].id, report = p.report }] if free else [], why)


func _go(p: Array, words: String, near := 0.0) -> Dictionary:
	var u := _deck.mine()
	var order := { do = "reach", unit = u.id, x = p[0], y = p[1] }
	if near > 0.0:
		order.near = near
	# Looking through another vehicle, it is not plain which of them would go.
	var apart := _deck.source != _deck.unit
	return _choice(u.model if apart else "go", Words.say(words), [order], Words.say("why_not_flying") if "mode" in u and not u.flying else "", Ui.OWN if apart else Ui.TEXT)


func _keep_looking(p: Array) -> Dictionary:
	return _choice("eye", Words.say("do_look"), [{ do = "track", unit = _deck.seer().id, at = p }])


static func _choice(icon: String, text: String, orders: Array, why := "", colour := Ui.TEXT) -> Dictionary:
	return { icon = icon, text = text, orders = orders, why = why, colour = colour }


static func _once(list: Array) -> Array:
	var out := []
	for x: Variant in list:
		if not x in out:
			out.append(x)
	return out
