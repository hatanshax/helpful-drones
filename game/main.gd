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
var lesson := Lesson.new(session)
var track := Track.new(session, lesson)
var adviser := Adviser.new(session, deck, lesson)
var tutor := Tutor.new(session, adviser, deck)
var radio := Radio.new(session, lesson, tutor)
var course := Course.new(lesson, settings)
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
	_listen()
	pilot.asked_step.connect(adviser.take)
	pilot.orbited.connect(rig.orbit)
	pilot.recentred.connect(rig.recentre)
	var desk := _desk()
	var hud := Hud.new(desk)
	var stage := Stage.new(desk, hud, director)
	stage.turned.connect(sound.turn)
	for part: Node in [world, course, rig, director, session, pilot, adviser, radio, sound, Feed.new(rig, deck), hud, stage]:
		add_child(part)
	get_tree().auto_accept_quit = false
	if Shoot.wanted():
		add_child(Shoot.new(desk, hud, stage))
	elif Tour.wanted():
		add_child(Tour.new(desk, stage))
	else:
		stage.title()


## However somebody leaves, it falls silent first: Godot takes sounds that are still playing for leaks.
func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST:
		# More than once, because the click on the way out is heard only after this.
		for i in 8:
			sound.hush()
			await get_tree().process_frame
		get_tree().quit()


## What the displays get to see and use.
func _desk() -> Desk:
	var d := Desk.new()
	d.session = session
	d.deck = deck
	d.roster = roster
	d.adviser = adviser
	d.lesson = lesson
	d.track = track
	d.tutor = tutor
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
	deck.outside = not settings.read("realistic")
	var window := get_window()
	window.content_scale_factor = settings.read("scale")
	Quality.set_views(settings.read("graphics"), window, rig.pictures)
	if world.sky:
		_dress()
	if not Shoot.wanted() and not Tour.wanted():
		window.mode = Window.MODE_FULLSCREEN if settings.read("fullscreen") else Window.MODE_MAXIMIZED


func _open(scenery: Dictionary) -> void:
	world.build(scenery)
	deck.reset(scenery.units, Lesson.is_flown(scenery.scenario))
	var stand := Enu.point(scenery.scenario.base)
	rig.stand = stand + Vector3.UP * world.ground.height(stand)
	_dress()
	sound.open(scenery, rig.stand)


## Gives the place as much detail as the settings allow.
func _dress() -> void:
	rig.adopt(world.sky.environment, world.sky.exposure, settings.read("graphics"))
	Quality.set_place(settings.read("graphics"), world)


func _draw(frame: Dictionary, span: float) -> void:
	deck.frame = frame
	var delta := get_process_delta_time()
	rig.draw(delta)
	session.late = deck.age()
	director.draw(delta)
	world.draw(frame, span, rig.cameras())
	course.draw(frame, deck.units)


## With `-- --listen [HOST:]PORT`, programs may join the mission that is on.
func _listen() -> void:
	var where := _told("--listen")
	if where:
		print("programs may call at ", session.listen(where))


## Where `-- --sites DIR` or HD_SITES says, as for the command line tool. Otherwise beside the program, or in the source tree when
## run from there.
func _sites() -> String:
	var told := _told("--sites", OS.get_environment("HD_SITES"))
	var beside := OS.get_executable_path().get_base_dir().path_join("sites")
	if told:
		return told
	return beside if DirAccess.dir_exists_absolute(beside) else ProjectSettings.globalize_path("res://").path_join("../sites").simplify_path()


static func _told(option: String, otherwise := "") -> String:
	var args := OS.get_cmdline_user_args()
	var i := args.find(option)
	return args[i + 1] if i >= 0 and i + 1 < args.size() else otherwise
