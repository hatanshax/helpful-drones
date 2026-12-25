class_name Feed extends ColorRect
## What transmission does to the whole picture while one looks through a vehicle's camera. It belongs to the picture and not to the
## displays: where they are hidden, a dead link must not show what is really there.

const SHADER := preload("feed_screen.gdshader")
## Below this quality of the link nothing arrives; `feed.gdshaderinc` blackens the picture then.
const DEAD := 0.03

var _rig: Rig
var _deck: Deck
var _look := ShaderMaterial.new()


func _init(rig: Rig, deck: Deck) -> void:
	_rig = rig
	_deck = deck
	_look.shader = SHADER
	material = _look
	mouse_filter = MOUSE_FILTER_IGNORE
	hide()


func _ready() -> void:
	set_anchors_preset(PRESET_FULL_RECT)


func _process(_delta: float) -> void:
	var u := _deck.seer()
	visible = _rig.is_through() and not u.is_empty()
	if visible:
		tune(_look, u)


## Whether a vehicle sends a picture at all.
static func arrives(u: Dictionary) -> bool:
	return not u.harm and u.video >= DEAD


## Makes a picture look like that of a vehicle's camera at this moment.
static func tune(look: ShaderMaterial, u: Dictionary) -> void:
	look.set_shader_parameter("thermal", u.camera.thermal)
	look.set_shader_parameter("quality", 0.0 if u.harm else u.video)
	look.set_shader_parameter("zoom", u.camera.zoom)
