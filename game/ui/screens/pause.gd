class_name Pause extends Screen
## The mission stands still.

signal resumed
signal restarted
signal asked_settings
signal asked_controls
signal finished
signal left

## The name of the mission, shown at the top.
var title := {}


func _init() -> void:
	super()
	body.position = Vector2(96, 200)
	body.custom_minimum_size.x = 420


func fill() -> void:
	body.add_child(Look.label(Words.pick(title), 34, Ui.TEXT, Ui.bold))
	body.add_child(Look.space(22))
	for item: Array in [["resume", "play", resumed], ["again", "again", restarted], ["settings", "gear", asked_settings], ["controls", "pad", asked_controls], ["finish", "check", finished], ["leave", "back", left]]:
		var b := Look.button(Words.say(item[0]), item[1])
		b.pressed.connect(func() -> void: (item[2] as Signal).emit())
		body.add_child(b)


func back() -> void:
	resumed.emit()
