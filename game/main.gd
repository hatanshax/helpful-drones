extends Node
## Composition root: makes the parts and connects them. Nothing else creates or looks up a session.

var settings := Settings.new()
var session := Session.new()
var deck := Deck.new()
var world := World.new()
var rig := Rig.new(deck, session, world)
var director := Director.new(session, deck, world)
var pilot := Pilot.new(session, deck, settings)
var roster := Roster.new(session)
var adviser := Adviser.new(session, deck)
var radio := Radio.new(session)
var sound := Sound.new(session, deck, radio, settings, world)


func _ready() -> void:
	Bindings.install()
	session.sites = _sites()
	settings.changed.connect(func(_name: String) -> void: _apply())
	_apply()
	# The world is there before the displays hear of it.
	session.opened.connect(_open)
	session.boarded.connect(func(board: Dictionary) -> void: deck.board = board)
	session.drawn.connect(_draw)
	session.pictured.connect(world.picture)
	session.failed.connect(func(why: String) -> void: push_error(why))
	pilot.asked_step.connect(adviser.take)
	pilot.orbited.connect(rig.orbit)
	pilot.recentred.connect(rig.recentre)
	var desk := _desk()
	var hud := Hud.new(desk)
	var stage := Stage.new(desk, hud, director)
	stage.turned.connect(sound.turn)
	for part: Node in [world, rig, director, session, pilot, adviser, radio, sound, hud, stage]:
		add_child(part)
	if OS.is_debug_build() and Shoot.wanted():
		add_child(Shoot.new(desk, hud, stage))
	else:
		stage.title()


## What the displays get to see and use.
func _desk() -> Desk:
	var d := Desk.new()
	d.session = session
	d.deck = deck
	d.roster = roster
	d.adviser = adviser
	d.radio = radio
	d.settings = settings
	d.pilot = pilot
	d.rig = rig
	d.world = world
	d.choices = Choices.new(session, deck, roster)
	return d


func _apply() -> void:
	Words.japanese = settings.is_japanese()
	session.assisted = settings.read("commander")
	var window := get_window()
	window.content_scale_factor = settings.read("scale")
	Quality.set_views(settings.read("graphics"), window, rig.picture)
	if world.sky:
		rig.adopt(world.sky.environment, settings.read("graphics"))
	if not (OS.is_debug_build() and Shoot.wanted()):
		window.mode = Window.MODE_FULLSCREEN if settings.read("fullscreen") else Window.MODE_MAXIMIZED


func _open(scenery: Dictionary) -> void:
	world.build(scenery)
	deck.reset(scenery.units)
	rig.adopt(world.sky.environment, settings.read("graphics"))
	sound.open(scenery)


func _draw(frame: Dictionary, span: float) -> void:
	deck.frame = frame
	var delta := get_process_delta_time()
	rig.draw(delta)
	director.draw(delta)
	world.draw(frame, span, rig.cameras())


## Beside the program, or in the source tree when run from there.
func _sites() -> String:
	var beside := OS.get_executable_path().get_base_dir().path_join("sites")
	return beside if DirAccess.dir_exists_absolute(beside) else ProjectSettings.globalize_path("res://").path_join("../sites").simplify_path()
