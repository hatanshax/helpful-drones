class_name Choices extends RefCounted
## What can be done with a place or a person, by the vehicle in hand and by the command post.
##
## Each choice has an `icon`, a `text` and `orders`, or `why` it is not possible at the moment.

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
	return _choice("go", Words.say(words), [order], Words.say("why_not_flying") if "mode" in u and not u.flying else "")


func _keep_looking(p: Array) -> Dictionary:
	return _choice("eye", Words.say("do_look"), [{ do = "track", unit = _deck.id(), at = p }])


static func _choice(icon: String, text: String, orders: Array, why := "", colour := Ui.TEXT) -> Dictionary:
	return { icon = icon, text = text, orders = orders, why = why, colour = colour }


static func _once(list: Array) -> Array:
	var out := []
	for x: Variant in list:
		if not x in out:
			out.append(x)
	return out
