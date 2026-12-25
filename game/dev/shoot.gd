class_name Shoot extends Node
## Takes pictures for development: `godot --path game -- --shoot shots.json`.
##
## The file names a `scenario`, whether to `coach` it, the `language`, the `graphics` level, whether it is `realistic`, the `size` of the
## window in pixels, and `shots`. Each has `out` and one of
## `eye` and `look`: a free camera, in metres east, north and above ground;
## `unit`, counted from 0, and `view` (`chase`, `eye` or `stand`): what the player sees, with `source` through another vehicle's camera, or
## a free camera `beside` it, in metres ahead, left and up;
## `page`: `title`, `pause`, `options`, `controls`, `credits` or `debrief`, after `wait` seconds;
## `press`: a list of keys to press one after the other, as `Enter`, `Escape` or `pad 0`, then a `wait`;
## `follow`: plays like a novice who knows no more than the keys for the next step and the next vehicle, for so many seconds
## of the mission or `until` somebody waits to be sorted (`ask`) or it is `over`. The debriefing says how that went, and with `tell`
## every step and every fact is printed on the way.
## Optional: `mine` to take over from the coach, `tilt` for a gamepad's axes as `{"1": -0.5}`, `orders` to give first, `time` to run
## ahead to, `speed` to get there with everything drawn on the way, `frames` to wait,
## `fov`, `thermal`, `map` for the large one, `click` at a point, `hud` off, `hide` for classes of the scene to leave out;
## `hear`: instead of a picture, `out` becomes a sound file of so many seconds, of one `bus` or of all;
## `census`: also print what is near enough to be drawn, by its triangles.

const HEAT := 0x80000

var _desk: Desk
var _hud: Control
var _stage: Stage
var _plan: Dictionary
var _camera := Camera3D.new()
var _hands := Hands.new()


static func wanted() -> bool:
	return "--shoot" in OS.get_cmdline_user_args()


func _init(desk: Desk, hud: Control, stage: Stage) -> void:
	_desk = desk
	_hud = hud
	_stage = stage


func _ready() -> void:
	var args := OS.get_cmdline_user_args()
	_plan = JSON.parse_string(FileAccess.get_file_as_string(args[args.find("--shoot") + 1]))
	_desk.settings.lend({ language = _plan.get("language", "ja"), graphics = _plan.get("graphics", "high"), scale = _plan.get("scale", 1.0), realistic = _plan.get("realistic", false), fullscreen = false })
	for view: Viewport in _views():
		RenderingServer.viewport_set_measure_render_time(view.get_viewport_rid(), true)
	get_window().mode = Window.MODE_WINDOWED
	if "size" in _plan:
		get_window().size = Vector2i(_plan.size[0], _plan.size[1])
	_camera.near = 0.05
	_camera.far = 4000.0
	add_child(_camera)
	add_child(_hands)
	if _plan.shots[0].get("page", "") == "title":
		_stage.title()
		_run.call_deferred()
	else:
		_desk.session.failed.connect(func(_why: String) -> void: get_tree().quit(1))
		_desk.session.opened.connect(func(_s: Dictionary) -> void: _run.call_deferred(), CONNECT_ONE_SHOT)
		_stage.play(_plan.scenario, _plan.get("coach", false))


func _run() -> void:
	print("opened after %.1f s" % (Time.get_ticks_msec() / 1000.0))
	var now := 0.0
	for shot: Dictionary in _plan.shots:
		if "follow" in shot:
			await _follow(shot)
			await get_tree().create_timer(shot.get("wait", 0.0)).timeout
		elif "page" in shot or "press" in shot:
			if "page" in shot:
				_open(shot.page)
			for key: String in shot.get("press", []):
				await _hands.press(key)
			await get_tree().create_timer(shot.get("wait", 2.0)).timeout
		else:
			_desk.session.speed = 0.0
			if shot.get("mine", false):
				_desk.session.coached = false
			for axis: String in shot.get("tilt", {}):
				_hands.tilt(int(axis), shot.tilt[axis])
			for order: Dictionary in shot.get("orders", []):
				_desk.session.order(order)
			if shot.get("time", now) > now:
				# The last second is drawn in any case: whoever moves is still between two poses before.
				if not "speed" in shot:
					_desk.session.skip(maxf(shot.time - now - 1.0, 0.0))
				await _travel(shot.time, shot.get("speed", 1.0), "speed" in shot)
				now = shot.time
			_aim(shot)
		for i in int(shot.get("frames", 12)):
			await get_tree().process_frame
		if "click" in shot:
			_hands.click(Vector2(shot.click[0], shot.click[1]))
			for i in 6:
				await get_tree().process_frame
		if "hear" in shot:
			await _record(shot)
			now += shot.hear
			continue
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(shot.out)
		print("%s  %.1f + %.1f ms gpu, %d draws, %.2f M triangles, %d MB" % [
			shot.out, _cost(get_viewport()), _desk.rig.pictures.map(_cost).max(), Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
			Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME) / 1e6, Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1048576.0])
		if shot.get("census", false):
			_count()
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)


func _follow(shot: Dictionary) -> void:
	var session := _desk.session
	session.speed = shot.get("speed", 1.0)
	var tell: bool = shot.get("tell", false)
	var say := func(what: String) -> void: print("%7.1f  %s" % [session.board.time, what])
	if tell:
		session.happened.connect(func(f: Dictionary) -> void: say.call("%s %s" % [f.what, f]))
		session.refused.connect(func(o: Dictionary, why: Dictionary) -> void: say.call("refused %s %s" % [o, why]))
	var end: float = session.board.time + shot.follow
	var asks := func(p: Dictionary) -> bool: return p.tag == null and p.responds != null and p.report != null
	while session.board.time < end and not session.board.over:
		if shot.get("until", "") == "ask" and session.board.people.any(asks):
			break
		var key := Hands.next(_desk.adviser)
		if key:
			if tell:
				say.call("%s  %s  %s" % [key, _desk.deck.units[_desk.deck.unit].id, "" if key == "Tab" else str(_desk.adviser.now)])
			await _hands.press(key)
		await get_tree().create_timer(0.3).timeout
	print("%.0f s, score %s" % [session.board.time, session.board.score])
	session.speed = 0.0 if session.board.over else 1.0


func _travel(time: float, speed: float, tell: bool) -> void:
	_desk.session.speed = speed
	var spent := { gpu = PackedFloat32Array(), draw = PackedFloat32Array(), frame = PackedFloat32Array() }
	var last := Time.get_ticks_usec()
	while _desk.session.board.get("time", 0.0) < time and not _desk.session.board.get("over", false):
		await get_tree().process_frame
		# Small pictures take turns.
		spent.gpu.append(_cost(get_viewport()) + _desk.rig.pictures.map(_cost).max())
		var views := _views().map(func(v: Viewport) -> RID: return v.get_viewport_rid())
		spent.draw.append(RenderingServer.get_frame_setup_time_cpu() + views.map(RenderingServer.viewport_get_measured_render_time_cpu).reduce(func(a: float, b: float) -> float: return a + b))
		spent.frame.append((Time.get_ticks_usec() - last) / 1000.0)
		last = Time.get_ticks_usec()
	_desk.session.speed = 0.0
	if not tell or spent.frame.is_empty():
		return
	var line := "%d frames on the way, half and all but one in twenty below" % spent.frame.size()
	for part: String in spent:
		spent[part].sort()
		line += "  %s %.1f %.1f" % [part, spent[part][spent[part].size() / 2], spent[part][spent[part].size() * 19 / 20]]
	print(line)


func _aim(shot: Dictionary) -> void:
	for page: Screen in [_stage.pause, _stage.options, _stage.controls]:
		page.hide()
	for node: Node in _desk.world.find_children("*", "Node3D", true, false):
		if node.get_script() and node.get_script().get_global_name() in shot.get("hide", []):
			node.hide()
	var free: bool = "eye" in shot or "beside" in shot
	_desk.rig.free = free
	_hud.visible = not free and shot.get("hud", true)
	if free:
		_camera.fov = shot.get("fov", 60.0)
		if "beside" in shot:
			var pose: Transform3D = _desk.world.fleet.vehicles[int(shot.unit)].global_transform
			var way := Vector3(shot.beside[0], shot.beside[2], -shot.beside[1]).rotated(Vector3.UP, pose.basis.get_euler().y)
			_camera.look_at_from_position(pose.origin + way, pose.origin)
		else:
			_camera.look_at_from_position(_point(shot.eye), _point(shot.look))
		_camera.cull_mask = Rig.EVERYTHING | (HEAT if shot.get("thermal", false) else 0)
		_camera.make_current()
	else:
		_desk.deck.unit = int(shot.unit)
		_desk.deck.view = { chase = Deck.View.CHASE, eye = Deck.View.EYE, stand = Deck.View.STAND }[shot.get("view", "chase")]
		_desk.deck.source = int(shot.get("source", shot.unit))
		_desk.deck.map_open = shot.get("map", false)
		_desk.rig.main.make_current()


func _open(page: String) -> void:
	match page:
		"pause": _desk.pilot.asked_menu.emit()
		"options": _stage.pause.asked_settings.emit()
		"controls": _stage.pause.asked_controls.emit()
		"credits": _stage.menu.asked_credits.emit()


func _record(shot: Dictionary) -> void:
	var tape := AudioEffectRecord.new()
	var bus := AudioServer.get_bus_index(shot.get("bus", "Master"))
	AudioServer.add_bus_effect(bus, tape)
	if not "page" in shot:
		_desk.session.speed = 1.0
	await get_tree().create_timer(0.5).timeout
	tape.set_recording_active(true)
	await get_tree().create_timer(shot.hear).timeout
	tape.set_recording_active(false)
	tape.get_recording().save_to_wav(shot.out)
	AudioServer.remove_bus_effect(bus, AudioServer.get_bus_effect_count(bus) - 1)
	print("%s  %.0f s" % [shot.out, shot.hear])


## Before anything out of the picture is left out, and with every mesh in full.
func _count() -> void:
	var eye := get_viewport().get_camera_3d().global_position
	var sums := {}
	for node: Node in _desk.world.find_children("*", "GeometryInstance3D", true, false):
		var g := node as GeometryInstance3D
		if not g.is_visible_in_tree():
			continue
		var box := g.global_transform * g.get_aabb()
		var far := (eye.clamp(box.position, box.end) - eye).length()
		if far < g.visibility_range_begin or (g.visibility_range_end > 0.0 and far > g.visibility_range_end):
			continue
		var mesh: Mesh = g.multimesh.mesh if g is MultiMeshInstance3D else g.mesh if g is MeshInstance3D else null
		if not mesh:
			continue
		var faces := 0
		for i in mesh.get_surface_count():
			faces += (mesh.surface_get_array_index_len(i) if mesh is ArrayMesh else mesh.surface_get_arrays(i)[Mesh.ARRAY_INDEX].size()) / 3
		var times: int = g.multimesh.instance_count if g is MultiMeshInstance3D else 1
		var path := str(_desk.world.get_path_to(g)).get_slice("/", 0)
		var title := "%s %s%s" % [path, mesh.resource_path.get_file() if mesh.resource_path else mesh.resource_name, "" if g.cast_shadow else " (no shadow)"]
		var sum: Array = sums.get(title, [0, 0, 0])
		sums[title] = [sum[0] + faces * times, sum[1] + 1, sum[2] + times]
	var names := sums.keys()
	names.sort_custom(func(a: String, b: String) -> bool: return sums[a][0] > sums[b][0])
	for title: String in names.slice(0, 24):
		print("  %8.0f k  %5d draws %6d pieces  %s" % [sums[title][0] / 1000.0, sums[title][1], sums[title][2], title])


func _views() -> Array[Viewport]:
	var out: Array[Viewport] = [get_viewport()]
	out.append_array(_desk.rig.pictures)
	return out


func _cost(view: Viewport) -> float:
	return RenderingServer.viewport_get_measured_render_time_gpu(view.get_viewport_rid())


func _point(p: Array) -> Vector3:
	var flat := Vector3(p[0], 0.0, -p[1])
	return flat + Vector3.UP * (_desk.world.ground.height(flat) + p[2])
