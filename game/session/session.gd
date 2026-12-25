class_name Session extends Node
## One run of a scenario, and the only place that talks to the simulation. Views listen; controls give orders.

signal opening(scenario: String)
signal opened(scenery: Dictionary)
signal failed(why: String)
## An instant to draw, and the simulated seconds since the last one.
signal drawn(frame: Dictionary, span: float)
signal pictured(pictures: Dictionary)
signal boarded(board: Dictionary)
signal happened(fact: Dictionary)
signal refused(order: Dictionary, why: Dictionary)

## Folder of sites, handed in by the composition root.
var sites := ""
var scenery := {}
var board := {}
var facts: Array[Dictionary] = []

var speed := 1.0:
	set(v):
		speed = v
		_simulation.set_speed(v)
## Somebody demonstrates the whole mission.
var coached := false:
	set(v):
		coached = v
		_seat()
## The command post sorts people and sends crews while the player flies.
var assisted := true:
	set(v):
		assisted = v
		_seat()
var scenario := ""
## How old the pictures are by which somebody steers, seconds. Whether they come late or the hand does is all the same to that hand, so
## it is orders that wait, and everything on the screen stays together.
var late := 0.0

var _simulation := Simulation.new()
var _missions := []
var _live := false
var _time := 0.0
## When something a hand does was last refused.
var _balked := -INF
## Orders on their way, each with the time at which it leaves.
var _post: Array[Array] = []


## Lets programs outside join whatever mission is on, at `HOST:PORT` or a port for this computer alone. Tells where.
func listen(at: String) -> String:
	return _simulation.listen(at)


## The heads of all scenarios: `name`, `title`, `brief`, `units`, `weather`, `limit` and so on.
func missions() -> Array:
	if _missions.is_empty():
		_missions = _simulation.list(sites)
	return _missions


## `name` and `credit` of the places that were made from other people's work.
func credits() -> Array:
	return _simulation.credits(sites)


func open(name_: String, demonstration := false) -> void:
	close()
	scenario = name_
	speed = 1.0
	coached = demonstration
	opening.emit(name_)
	_simulation.open(sites, name_)
	_live = true


func close() -> void:
	_simulation.close()
	_post.clear()
	_live = false
	scenery = {}
	board = {}
	facts = []


func is_running() -> bool:
	return not scenery.is_empty()


func order(what: Dictionary) -> void:
	var due := _now() + late / maxf(speed, 1.0)
	# None overtakes another.
	_post.append([maxf(due, _post.back()[0] if _post else due), what])
	_deliver(_now())


## Sends off what has waited for long enough by a moment.
func _deliver(until: float) -> void:
	while _post and _post[0][0] <= until:
		_simulation.order(_post.pop_front()[1])


static func _now() -> float:
	return Time.get_ticks_msec() * 0.001


## The next step by the book for every vehicle: `step`, `person`, `place`, `at`, `orders`, `busy`; empty when it is done.
func advise() -> Array:
	return _simulation.advise(assisted or coached)


func take(unit: int) -> void:
	_deliver(INF)
	_simulation.take(unit)


func _seat() -> void:
	_simulation.staff("coach" if coached else ("post" if assisted else ""))


## Runs ahead without drawing; without `wait`, the board tells when it is there.
func skip(seconds: float, wait := true) -> void:
	_deliver(INF)
	_simulation.skip(seconds, wait)


func pace() -> float:
	return _simulation.pace()


## How much of a camera's boom is free of obstacles, 0 to 1.
func free_way(from: Vector3, to: Vector3) -> float:
	return _simulation.free_way(from, to)


## Whether there is something above a place.
func covered(at: Vector3) -> bool:
	return _simulation.covered(at)


func free_ways(from: PackedVector3Array, to: PackedVector3Array) -> PackedFloat64Array:
	return _simulation.free_ways(from, to)


## What a line of sight meets first: `at` and whether it is `water`; empty if nothing.
func pick(from: Vector3, to: Vector3) -> Dictionary:
	return _simulation.pick(from, to)


func _process(delta: float) -> void:
	if not _live:
		return
	if scenery.is_empty() and not _begin():
		return
	_deliver(_now())
	var frame := _simulation.frame(delta)
	if not frame.is_empty():
		var span := clampf(frame.time - _time, 0.0, 0.25)
		_time = frame.time
		drawn.emit(frame, span)
	var pictures := _simulation.pictures()
	if not pictures.is_empty():
		pictured.emit(pictures)
	if _simulation.renewed():
		board = _simulation.board()
		boarded.emit(board)
	for fact: Dictionary in _simulation.facts(facts.size()):
		facts.append(fact)
		happened.emit(fact)
	for no: Dictionary in _simulation.refused():
		# Moving a stick or a camera is an order sixty times a second: one word is enough.
		if no.order.do in ["hands", "look", "zoom"]:
			var lately := _now() - _balked < 1.0
			_balked = _now()
			if lately:
				continue
		refused.emit(no.order, no.refusal)


func _begin() -> bool:
	var state := _simulation.state()
	if state == "running":
		scenery = _simulation.scenery()
		_time = 0.0
		_seat()
		_simulation.set_speed(speed)
		opened.emit(scenery)
		return true
	if state != "loading":
		_live = false
		failed.emit(state)
	return false
