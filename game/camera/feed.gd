class_name Feed extends ColorRect
## What transmission does to the whole picture while one looks through a vehicle's camera. It belongs to the picture and not to the
## displays: where they are hidden, a dead link must not show what is really there.

const SHADER := preload("feed_screen.gdshader")

var _rig: Rig
var _deck: Deck
var _look := ShaderMaterial.new()


func _init(rig: Rig, deck: Deck) -> void:
	_rig = rig
	_deck = deck
	_look.shader = SHADER
	material = _look
	mouse_filter = MOUSE_FILTER_IGNORE
	set_anchors_preset(PRESET_FULL_RECT)
	hide()


func _process(_delta: float) -> void:
	var u := _deck.seer()
	# As long as such a picture is drawn, whatever page is over it or about to be.
	visible = _rig.main.current and _deck.view == Deck.View.EYE and not u.is_empty()
	if visible:
		tune(_look, u)


## Makes a picture look like that of a vehicle's camera at this moment.
static func tune(look: ShaderMaterial, u: Dictionary) -> void:
	look.set_shader_parameter("thermal", u.camera.thermal)
	look.set_shader_parameter("quality", u.video if u.dark <= 0.0 else 0.0)
	look.set_shader_parameter("zoom", u.camera.zoom)
