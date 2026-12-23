class_name Subtitle extends Part
## What is said on the air, as in a film.

const WIDE := 1040.0

var _line := {}
var _text := PackedStringArray()


func _init(desk_: Desk) -> void:
	super(desk_)
	desk.radio.began.connect(func(line: Dictionary) -> void:
		# The examiner's words stand beneath anyway.
		if "text" in line and line.by != "examiner":
			_line = line
			_text = Ui.wrap(Bindings.fill(Words.pick(line.text), desk.deck.pad), 25, WIDE))
	desk.radio.ended.connect(func() -> void: _line = {})


func _draw() -> void:
	if _line.is_empty():
		return
	var person := desk.roster.person(_line.get("person"))
	var name := Words.who(person) if person else Words.say("tutor" if _line.by == "tutor" else "post")
	var colour: Color = Ui.TAGS.get(person.tag, Ui.AMBER) if person else (Ui.ACCENT if _line.by == "tutor" else Ui.OWN)
	var w := 0.0
	for t in _text:
		w = maxf(w, Ui.wide(t, 25))
	var lead := Ui.wide(name, 19, Ui.bold)
	var high := _text.size() * 35.0 + 14.0
	var all := w + lead + 58.0
	var from := Vector2((size.x - all) * 0.5, size.y - high)
	Ui.panel(self, Rect2(from, Vector2(all, high)), Color(Ui.INK, 0.72))
	Ui.panel(self, Rect2(from, Vector2(4, high)), colour, 2)
	Ui.write(self, from + Vector2(20, 32), name, 19, colour, 0.0, Ui.bold)
	for i in _text.size():
		Ui.write(self, from + Vector2(lead + 38, 33 + i * 35), _text[i], 25)
