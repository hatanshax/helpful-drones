class_name Glyph
## The icons, as strokes on a 24 by 24 grid. Drawn once each, then coloured as needed.

const SHAPES := {
	# Vehicles, seen from above.
	hexa = '<circle cx="12" cy="4.6" r="2.6"/><circle cx="18.4" cy="8.3" r="2.6"/><circle cx="18.4" cy="15.7" r="2.6"/><circle cx="12" cy="19.4" r="2.6"/><circle cx="5.6" cy="15.7" r="2.6"/><circle cx="5.6" cy="8.3" r="2.6"/><circle cx="12" cy="12" r="1.8" fill="#fff"/>',
	quad = '<circle cx="6" cy="6" r="3.2"/><circle cx="18" cy="6" r="3.2"/><circle cx="6" cy="18" r="3.2"/><circle cx="18" cy="18" r="3.2"/><path d="M8.4 8.4 15.6 15.6M15.6 8.4 8.4 15.6"/>',
	crawler = '<rect x="5" y="4" width="4" height="16" rx="2"/><rect x="15" y="4" width="4" height="16" rx="2"/><path d="M9 8h6M9 16h6M12 11.2v-3"/><circle cx="12" cy="12" r="1.2" fill="#fff"/>',
	boat = '<path d="M12 2.5c3.6 3.6 4.6 7 4.6 11.2V20a1.4 1.4 0 0 1-1.4 1.4H8.8A1.4 1.4 0 0 1 7.4 20v-6.3C7.4 9.500 8.400 6.100 12 2.500Z"/><path d="M10 13h4M10 17h4"/>',
	# People and places.
	person = '<circle cx="12" cy="6.500" r="3.200" fill="#fff"/><path d="M5.800 20.500c0-5 2.600-7.700 6.200-7.700s6.200 2.700 6.200 7.700Z" fill="#fff"/>',
	crew = '<path d="M6.600 10.500a5.400 5.400 0 0 1 10.800 0"/><path d="M4.600 10.600h14.800"/><path d="M12 5.100V3.300"/><path d="M8 13.200a4 4 0 0 0 8 0"/><path d="M5.500 21c.6-2.500 3-3.800 6.500-3.800s5.900 1.300 6.500 3.800"/>',
	home = '<path d="M4 20V4"/><path d="M4 5h13l-2.600 4L17 13H4" fill="#fff"/>',
	house = '<path d="M3.500 11 12 4l8.500 7"/><path d="M6 9.500V20h12V9.500"/>',
	ruin = '<path d="M3 20h18"/><path d="M4.500 20 8 12.500l3.500 2L15 8l4.500 12"/><path d="M9.500 17.500 13 20"/>',
	call = '<path d="M4 5h16v11h-8l-4.500 4V16H4Z"/><path d="M10.200 8.900c.2-1.200 1-1.700 1.900-1.700 1.100 0 1.900.7 1.900 1.700 0 1.400-1.900 1.500-1.900 2.700"/><circle cx="12.100" cy="13.600" r=".5" fill="#fff"/>',
	clue = '<path d="M8 9.200a4 4 0 1 1 5.900 3.500c-1.300.7-1.900 1.500-1.900 3"/><circle cx="12" cy="19.300" r=".9" fill="#fff"/>',
	landing = '<path d="M3 18c1.500 0 1.500 1.200 3 1.200S7.500 18 9 18s1.500 1.200 3 1.200S13.500 18 15 18s1.500 1.200 3 1.200S19.500 18 21 18"/><path d="M12 14V4"/><path d="m8.500 10.500 3.500 3.500 3.500-3.500"/>',
	# Dangers.
	hazard = '<path d="M12 3.500 21.500 20h-19Z"/><path d="M12 9.500v5"/><circle cx="12" cy="17.200" r=".7" fill="#fff"/>',
	gas = '<path d="M9 20a5 5 0 1 1 .6-9.960A5.500 5.500 0 0 1 20 12a4 4 0 0 1-2 7.500"/><path d="M12.500 20.500c1.500-1 1.500-2.500.4-3.700s-1-2.600.4-3.700"/>',
	blocked = '<circle cx="12" cy="12" r="8.500"/><path d="M7 12h10" stroke-width="3"/>',
	fire = '<path d="M12 21c-4 0-6.500-2.600-6.500-6.200 0-3.600 2.600-5.300 3.700-8.300.4 1.700 1.300 2.700 2.300 3.200.3-2.600-.2-4.500-1.200-6.700 4.200 1.600 8.200 6 8.200 11.300 0 4-2.600 6.700-6.500 6.700Z"/>',
	shake = '<path d="M2 12h3l2-6 3.500 13L14 7l2.200 8 1.500-3H22"/>',
	flood = '<path d="M3 13c1.500 0 1.500 1.200 3 1.200S7.500 13 9 13s1.500 1.200 3 1.200S13.500 13 15 13s1.500 1.200 3 1.200S19.500 13 21 13"/><path d="M3 18c1.500 0 1.500 1.200 3 1.200S7.500 18 9 18s1.500 1.200 3 1.200S13.500 18 15 18s1.500 1.200 3 1.200S19.500 18 21 18"/><path d="M7 9.500V6.500L12 3l5 3.500v3"/>',
	helicopter = '<path d="M3 5h15M10.500 5v3"/><path d="M5 12.500C5 10 7 8 10.500 8H13c2 2.500 4 3 8 3.200v2h-5.500c-1 2-2.500 3-5 3C7 16.200 5 15 5 12.500Z"/><path d="M6 19.500h10M8.500 16v3.500M13 16v3.500"/>',
	downwash = '<path d="M3 5h18"/><path d="M7 9v7c0 2-1 3-3 3M12 9v11M17 9v7c0 2 1 3 3 3"/>',
	# Things.
	relief = '<rect x="4" y="7" width="16" height="13" rx="1.500"/><path d="M9 7V4.500h6V7M12 10.500v6M9 13.500h6"/>',
	medicine = '<rect x="3.500" y="8.500" width="17" height="7.500" rx="3.700" transform="rotate(-38 12 12.200)"/><path d="m9.700 9.400 4.600 5.900"/>',
	life_buoy = '<circle cx="12" cy="12" r="8.500"/><circle cx="12" cy="12" r="3.700"/><path d="M5.900 5.900 9.300 9.300M18.100 5.900l-3.400 3.400M5.900 18.100l3.400-3.400M18.100 18.100l-3.400-3.400"/>',
	handset = '<rect x="7" y="8" width="10" height="13" rx="2"/><path d="M9.500 8V2.500M10 12h4M10 15h4"/>',
	battery = '<rect x="2.500" y="8" width="16" height="8.500" rx="1.800"/><path d="M21.300 10.800v3"/>',
	# What a person can do.
	talk = '<path d="M4 5h16v11h-8.500L7 20v-4H4Z"/><path d="M8 9h8M8 12h5"/>',
	silent = '<path d="M4 5h16v11h-8.500L7 20v-4H4Z"/><path d="m9.500 8.200 5 4.800M14.500 8.200l-5 4.800"/>',
	walk = '<circle cx="13" cy="4.400" r="1.900" fill="#fff"/><path d="m8 21 2.800-6.200M16.500 21l-2-5-3-2.500 1-5-3.500 1.500-1.500 3.300M12.500 8.500l2 3 3 1"/>',
	weak = '<path d="M12 20S3.500 15 3.500 9.200A4.500 4.500 0 0 1 12 7a4.500 4.500 0 0 1 8.500 2.200C20.500 15 12 20 12 20Z"/><path d="M7 12h2.500l1.500-2.500 2 4.500 1.300-2H17"/>',
	trapped = '<path d="M3 9.500 20 5l1 3.700L4 13.200Z"/><circle cx="6" cy="17.500" r="2" fill="#fff"/><path d="M9 19.500h11"/>',
	# Work and devices.
	check = '<path d="m4.500 12.500 5 5 10-11"/>',
	cross = '<path d="m6 6 12 12M18 6 6 18"/>',
	camera = '<rect x="2.500" y="7" width="12.500" height="10" rx="2"/><path d="m15 10.800 6.500-3.300v9L15 13.200"/>',
	# A vehicle as the map has it, in a picture of somebody else's.
	outside = '<path d="M3 8V5a2 2 0 0 1 2-2h3M16 3h3a2 2 0 0 1 2 2v3M21 16v3a2 2 0 0 1-2 2h-3M8 21H5a2 2 0 0 1-2-2v-3"/><path d="m12 7 4.500 10-4.500-2.500L7.500 17Z" fill="#fff"/>',
	eye = '<path d="M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12Z"/><circle cx="12" cy="12" r="2.800"/>',
	search = '<circle cx="10.500" cy="10.500" r="6.500"/><path d="m15.500 15.500 5 5"/>',
	go = '<path d="M12 21s-6.500-6-6.500-11a6.500 6.500 0 0 1 13 0c0 5-6.500 11-6.500 11Z"/><circle cx="12" cy="10" r="2.300"/>',
	ear = '<path d="M7 10a5 5 0 0 1 10 0c0 4-4 4.500-4 8a2.600 2.600 0 0 1-4.800 1.300"/><path d="M10 10.500a2 2 0 0 1 4 0c0 1.600-1.500 1.800-2 3"/>',
	quiet = '<path d="M4 9.500v5h3.500L12 18.500v-13L7.500 9.500Z"/><path d="m16 9.500 5 5M21 9.500l-5 5"/>',
	speaker = '<path d="M4 9.500v5h3.500L12 18.500v-13L7.500 9.500Z"/><path d="M15.500 9a4.300 4.300 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11"/>',
	thermal = '<path d="M10 13.800V5a2 2 0 0 1 4 0v8.800a4 4 0 1 1-4 0Z"/><path d="M12 9v7"/><circle cx="12" cy="17" r="1.500" fill="#fff"/><path d="M17.500 5h2.500M17.500 8.500H20"/>',
	lamp = '<path d="M9 4h6v4l2 3v2H7v-2l2-3Z"/><path d="M12 13v3M6.500 16.500 5 20M17.500 16.500 19 20M12 18.500V21"/>',
	mast = '<path d="M12 21V9M8 21h8"/><circle cx="12" cy="6" r="3"/>',
	hose = '<path d="M3 12h7l3-2.500v5L10 12"/><path d="M15.500 9.500c2-.8 3.500-1.800 5-3.500M16 12h5.500M15.500 14.500c2 .8 3.500 1.800 5 3.500"/>',
	wind = '<path d="M3 9h11a2.500 2.500 0 1 0-2.500-2.500M3 13h15a2.500 2.500 0 1 1-2.500 2.500M3 17h7.500a2 2 0 1 1-2 2"/>',
	place = '<circle cx="12" cy="12" r="6"/><path d="M12 2.5V7M12 17v4.500M2.500 12H7M17 12h4.500"/><circle cx="12" cy="12" r="1.300" fill="#fff"/>',
	link = '<path d="M5 19v-3M10 19v-6M15 19V9M20 19V5"/>',
	height = '<path d="M5 20h14"/><path d="M12 17V4M8.500 7.500 12 4l3.500 3.500"/>',
	tilt = '<path d="M3 20h18"/><path d="M4 16.500 19.500 9"/><path d="m8.500 14.300-1.700-3.500 8.200-4 1.700 3.500"/>',
	wrench = '<path d="M20 7.500a5 5 0 0 1-6.700 4.700l-6.800 6.800a2 2 0 0 1-2.800-2.800l6.800-6.800A5 5 0 0 1 16.800 3L14 5.800l.5 3.200 3.200.5Z"/>',
	rain = '<path d="M7 14a4.500 4.500 0 0 1 .5-8.970A5.500 5.500 0 0 1 18 7a3.600 3.600 0 0 1-1 7Z"/><path d="M8.500 17.500 7.500 20.500M12.500 17.500l-1 3M16.500 17.500l-1 3"/>',
	mouse_left = '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 3v7M6 10h12"/><path d="M11 4.200A5 5 0 0 0 7 9h4Z" fill="#fff"/>',
	mouse_right = '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 3v7M6 10h12"/><path d="M13 4.200A5 5 0 0 1 17 9h-4Z" fill="#fff"/>',
	mouse_wheel = '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 6.500v4" stroke-width="3"/>',
	map = '<path d="M3 6.500 9 4l6 2.500L21 4v13.500L15 20l-6-2.500L3 20Z"/><path d="M9 4v13.500M15 6.500V20"/>',
	send = '<path d="M4 12h14"/><path d="m12.500 5.500 6.500 6.500-6.500 6.500"/>',
	back = '<path d="M20 12H6"/><path d="M11.500 5.500 5 12l6.500 6.500"/>',
	play = '<path d="M7 4.500 19 12 7 19.500Z" fill="#fff"/>',
	pause = '<path d="M8 5v14M16 5v14" stroke-width="4"/>',
	again = '<path d="M20 12a8 8 0 1 1-2.500-5.800"/><path d="M20 3.500V8h-4.500"/>',
	gear = '<circle cx="12" cy="12" r="3"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.600 5.600l2.200 2.200M16.200 16.200l2.200 2.200M18.400 5.600l-2.200 2.200M7.800 16.200l-2.200 2.200"/>',
	exit = '<path d="M10 4H5v16h5M9.500 12H20M15.500 7.500 20 12l-4.500 4.500"/>',
	pad = '<path d="M7 7h10a5 5 0 0 1 5 5.500c-.3 3-1 4.800-2.500 4.800-1.700 0-2.300-2.800-4-2.800h-7c-1.700 0-2.300 2.800-4 2.800-1.500 0-2.200-1.800-2.500-4.800A5 5 0 0 1 7 7Z"/><path d="M8 9.500v3M6.500 11h3"/><circle cx="16" cy="11" r=".8" fill="#fff"/>',
	star = '<path d="m12 3.500 2.600 5.500 6 .8-4.400 4.200 1.100 6L12 17.100 6.700 20l1.100-6-4.400-4.200 6-.8Z" fill="#fff"/>',
	cap = '<path d="M2 9.500 12 5l10 4.500L12 14Z"/><path d="M6.500 12v4.500c1.500 1.300 3.300 2 5.500 2s4-.7 5.500-2V12M22 9.500V15"/>',
	clock = '<circle cx="12" cy="12" r="8.500"/><path d="M12 7v5l3.500 2"/>',
	lock = '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
}
## Nobody can be sure of these yet: their pins are only a rim.
const UNSURE := ["clue"]
const SCALE := 5.0

static var _pictures := {}


static func picture(name: String) -> Texture2D:
	if not name in _pictures:
		var svg := '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">%s</svg>' % SHAPES.get(name, SHAPES.hazard)
		var image := Image.new()
		image.load_svg_from_string(svg, SCALE)
		image.fix_alpha_edges()
		image.generate_mipmaps()
		_pictures[name] = ImageTexture.create_from_image(image)
	return _pictures[name]


static func draw(on: CanvasItem, name: String, middle: Vector2, size: float, colour := Ui.TEXT) -> void:
	on.draw_texture_rect(picture(name), Rect2(middle - Vector2.ONE * size * 0.5, Vector2.ONE * size), false, colour)


## The same with a dark rim, for the open picture.
static func cast(on: CanvasItem, name: String, middle: Vector2, size: float, colour := Ui.TEXT) -> void:
	for i in 8:
		draw(on, name, middle + Vector2.from_angle(i * TAU / 8.0) * maxf(size * 0.06, 1.2), size, Color(Ui.INK, 0.35 * colour.a))
	draw(on, name, middle, size, colour)


## A pin on the map or in the world: a disc with an icon.
static func pin(on: CanvasItem, name: String, middle: Vector2, size: float, colour: Color, dark := false) -> void:
	on.draw_circle(middle, size * 0.5 + 1.5, Color(Ui.INK, 0.65 * colour.a), true, -1.0, true)
	if name in UNSURE:
		on.draw_circle(middle, size * 0.5 - 0.5, colour, false, maxf(size * 0.1, 1.5), true)
		draw(on, name, middle, size * 0.72, colour)
		return
	on.draw_circle(middle, size * 0.5, colour, true, -1.0, true)
	draw(on, name, middle, size * 0.68, Color(Ui.INK, colour.a) if not dark else Color(Ui.TEXT, colour.a))

