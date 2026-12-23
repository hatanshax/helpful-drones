class_name Shelf
## The recordings, by name. Of those that come in variants it never hands out the same one twice running.

const SOUNDS := "res://assets/sounds/"
const VOICES := "res://assets/voices/"

static var _variants := {}
static var _last := {}


static func loop(name: String) -> AudioStream:
	return load(SOUNDS + "loop/%s.ogg" % name)


static func music(name: String) -> AudioStream:
	return load(SOUNDS + "music/%s.ogg" % name)


## `rubble_small` is any of rubble_small_1, rubble_small_2 and so on.
static func shot(name: String) -> AudioStream:
	if not name in _variants:
		var paths := [SOUNDS + "shot/%s.ogg" % name]
		for i in range(1, 9):
			paths.append(SOUNDS + "shot/%s_%d.ogg" % [name, i])
		_variants[name] = paths.filter(func(p: String) -> bool: return ResourceLoader.exists(p)).map(func(p: String) -> AudioStream: return load(p))
	var many: Array = _variants[name]
	if many.is_empty():
		return null
	var i := randi() % many.size()
	if many.size() > 1 and i == _last.get(name, -1):
		i = (i + 1) % many.size()
	_last[name] = i
	return many[i]


## In the language of the display; null if nobody has spoken that line.
static func voice(clip: String) -> AudioStream:
	var path := VOICES + "%s/%s.ogg" % ["ja" if Words.japanese else "en", clip]
	return load(path) if ResourceLoader.exists(path) else null
