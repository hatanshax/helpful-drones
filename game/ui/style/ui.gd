class_name Ui
## The look of every display: colours, type, and the few shapes they are made of.

const INK := Color("0b0f12")
const PANEL := Color(0.043, 0.059, 0.071, 0.66)
const SOLID := Color(0.043, 0.059, 0.071, 0.94)
const LINE := Color(1, 1, 1, 0.10)
const TEXT := Color("f2f4f3")
const DIM := Color("a9b4b8")
const FAINT := Color("66727a")
const ACCENT := Color("ff7a1a")
const AMBER := Color("ffc247")
const DANGER := Color("ff4b3e")
const GOOD := Color("4fd18b")
## The vehicle in hand, and our others.
const OWN := Color("5cc8ff")
const MATE := Color(0.75, 0.86, 0.93)
## START colours. Black is missing on purpose: declaring death is left to physicians.
const TAGS := { minor = Color("3fbf6b"), delayed = Color("ffd23f"), immediate = Color("ff4438") }
const RADIUS := 8

static var plain := _font("B612-Regular", "BIZUDPGothic-Regular")
static var bold := _font("B612-Bold", "BIZUDPGothic-Bold")
static var _boxes := {}
## Up to where a line may be broken without harm to the reader.
static var _phrase := RegEx.create_from_string("[^ 、。！？…」）]+[ 、。！？…」）]*|[ 、。！？…」）]+")


static func _font(latin: String, japanese: String) -> Font:
	var f := load("res://ui/fonts/%s.ttf" % latin) as FontFile
	var fallback: Array[Font] = [load("res://ui/fonts/%s.ttf" % japanese)]
	f.fallbacks = fallback
	return f


static func wide(text: String, size: int, font := plain) -> float:
	return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x


## Writes a line whose baseline starts, ends or centres at a point (`align` 0, 1, 0.5). Returns its width.
static func write(on: CanvasItem, at: Vector2, text: String, size: int, colour := TEXT, align := 0.0, font := plain) -> float:
	var w := wide(text, size, font)
	on.draw_string(font, at - Vector2(w * align, 0.0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, colour)
	return w


## The same over the open picture, where nothing darkens the ground.
static func cast(on: CanvasItem, at: Vector2, text: String, size: int, colour := TEXT, align := 0.0, font := plain) -> float:
	var w := wide(text, size, font)
	var from := at - Vector2(w * align, 0.0)
	on.draw_string_outline(font, from, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, maxi(size / 4, 4), Color(INK, 0.62 * colour.a))
	on.draw_string(font, from, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, colour)
	return w


## Cuts a line that would run too long.
static func fit(text: String, size: int, width: float, font := plain) -> String:
	if wide(text, size, font) <= width:
		return text
	while text.length() > 1 and wide(text + "…", size, font) > width:
		text = text.left(-1)
	return text + "…"


## Breaks text into lines: between words, in Japanese behind punctuation, and anywhere in a phrase longer than a line.
static func wrap(text: String, size: int, width: float, font := plain) -> PackedStringArray:
	var out := PackedStringArray()
	for paragraph in text.split("\n"):
		var line := ""
		for found in _phrase.search_all(paragraph):
			var phrase := found.get_string()
			if line and wide(line + phrase.strip_edges(), size, font) > width:
				out.append(line.strip_edges())
				line = ""
			line += phrase
			if wide(line.strip_edges(), size, font) > width:
				var p := TextParagraph.new()
				p.width = width
				p.add_string(line, font, size)
				var last := p.get_line_count() - 1
				for i in last:
					var r := p.get_line_range(i)
					out.append(line.substr(r.x, r.y - r.x).strip_edges())
				line = line.substr(p.get_line_range(last).x)
		out.append(line.strip_edges())
	return out


static func panel(on: CanvasItem, rect: Rect2, colour := PANEL, radius := RADIUS, border := Color.TRANSPARENT, width := 1) -> void:
	var style := [colour, radius, border, width]
	if not style in _boxes:
		var b := StyleBoxFlat.new()
		b.bg_color = colour
		b.set_corner_radius_all(radius)
		b.corner_detail = 6
		b.anti_aliasing_size = 0.7
		if border.a > 0.0:
			b.set_border_width_all(width)
			b.border_color = border
			b.border_blend = false
		if _boxes.size() > 400:
			_boxes.clear()
		_boxes[style] = b
	on.draw_style_box(_boxes[style], rect)


## A bar that fills from the left.
static func bar(on: CanvasItem, rect: Rect2, share: float, colour: Color) -> void:
	var r := int(rect.size.y * 0.5)
	panel(on, rect, Color(1, 1, 1, 0.14), r)
	share = clampf(share, 0.0, 1.0)
	if share > 0.0:
		panel(on, Rect2(rect.position, Vector2(maxf(rect.size.x * share, rect.size.y), rect.size.y)), colour, r)


static func key_wide(text: String, size := 15) -> float:
	return maxf(wide(text, size, bold) + size * 0.9, size * 1.6)


## A key as printed on the keyboard, or a button of the pad. Returns its width.
static func key(on: CanvasItem, at: Vector2, text: String, size := 15, colour := TEXT) -> float:
	var h := size * 1.6
	var w := key_wide(text, size)
	panel(on, Rect2(at - Vector2(0.0, h * 0.5), Vector2(w, h)), Color(1, 1, 1, 0.13), int(size * 0.35), Color(1, 1, 1, 0.30))
	write(on, at + Vector2(w * 0.5, size * 0.36), text, size, colour, 0.5, bold)
	return w


static func clock(seconds: float) -> String:
	var s := int(ceilf(absf(seconds)))
	return "%d:%02d" % [s / 60, s % 60]


static func metres(d: float) -> String:
	return "%d m" % roundi(d) if d < 995.0 else "%.1f km" % (d / 1000.0)


## Colour of what is running out.
static func level(share: float, low := 0.3, empty := 0.15) -> Color:
	return DANGER if share < empty else (AMBER if share < low else GOOD)
