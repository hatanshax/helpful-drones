class_name Part extends Control
## A piece of the display. It draws what the desk shows and never touches the simulation other than by orders.

var desk: Desk
## Seconds between redraws; zero redraws every frame.
var pause := 0.0

var _wait := 0.0


func _init(desk_: Desk) -> void:
	desk = desk_
	mouse_filter = MOUSE_FILTER_IGNORE


func _process(delta: float) -> void:
	_wait -= delta
	if _wait <= 0.0 and is_visible_in_tree():
		_wait = pause
		queue_redraw()


func board() -> Dictionary:
	return desk.session.board


func tick() -> float:
	return Time.get_ticks_msec() / 1000.0


## The icon of what somebody put on the map.
static func icon(report: Dictionary) -> String:
	if report.gas:
		return "gas"
	return { blocked = "blocked", clear = "check", person = "person" }.get(report.mark, "hazard")


## Rises and falls once a second, for what must not be missed.
func pulse() -> float:
	return 0.5 + 0.5 * sin(tick() * TAU)
