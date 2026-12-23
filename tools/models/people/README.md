# People

Casualties and crews for `game/assets/people`: ten people, 18 clips each of them can play, a stretcher and a ring buoy. Made from
Microsoft Rocketbox avatars (MIT, notice in `LICENSE.txt`) and a CC0 buoy.

    blender -b --factory-startup -P tools/models/people/build.py -- [names…]    # everything: about two minutes
    python3 tools/models/people/build.py -- clips                               # needs no Blender once the downloads were read
    python3 tools/models/people/look.py [everybody clips faces]                 # contact sheets, rendered by Godot

## In the game

```gdscript
const FOLDER := "res://assets/people/"

func person(who: String, clip: String) -> Node3D:
	var about: Dictionary = load(FOLDER + "people.json").data["people"][who]
	var body: Node3D = load(FOLDER + who + ".gltf").instantiate()
	var player := AnimationPlayer.new()
	body.add_child(player)
	player.add_animation_library("", load(FOLDER + "clips_%s.gltf" % about["build"]))
	player.play(clip)
	return body
```

- **Nothing has to be set at import.** The notes (`*.import`) beside the files make the clips an `AnimationLibrary` and give every picture
  mipmaps. All clips loop but `climb`.
- **Nodes**: `Skeleton3D/<who>` is the person, `Skeleton3D/<who>_far` the same in about 1300 triangles and one material, hidden until the
  game shows it. Suggested: `visibility_range_end` of the first and `visibility_range_begin` of the second at 25 m, further out when zoomed in.
- **Size**: the root bone `Bip01` carries it as its scale. Clips and the distances below are made for size 1, so multiply them by
  `people.json › people › <who> › size`; that includes `speed`, the pace of the ground for clips that walk on the spot.
- **Stretcher**: put a casualty playing `lie` or `lie_still` at its node `patient`. Two of the crew playing `carry` stand at `bearer_front` and
  `bearer_back`, which touch the ground when the stretcher is 0.60 m up. **Buoy**: its origin is at the water surface.

Everybody looks along +x; whoever lies has the feet towards +x and the head towards −x.
Not for `masked`: `lie` and `lie_still` (the cylinder would be 19 cm in the ground), `cling` and `float_buoy` (it holds more than fits).

| Clip | Origin | Belongs with it |
|---|---|---|
| `stand` `stand_nervous` `wave` `talk` `crouch` | on the ground between the feet | |
| `walk` `walk_hurt` `run` `carry` | on the ground below the body | ground passing at `speed` |
| `kneel` | on the ground below the hips | work about 0.5 ahead, 0.15 up |
| `sit` `sit_boat` | on the seat below the hips | `sit_boat`: hands on the deck at both sides |
| `lie` `lie_still` | on the ground below the hips, the body's middle | |
| `float` | at the water surface | |
| `float_buoy` | at the water surface | buoy 0.50 m ahead, for every size |
| `cling` | at the water surface, ground 1.02 below | post 0.31 ahead, up to 0.20 thick |
| `climb` | at the water surface where the swimmer starts | edge 0.32 ahead, deck 0.23 up; ends kneeling 0.71 ahead |

## How it is made

| File | Holds |
|---|---|
| `build.py` | what is made from what, and where it goes |
| `cast.py` | who the people are and how their bodies are put together |
| `source.py` | reading the downloads |
| `shape.py` `mesh.py` | changes to bodies; triangles with a skin and simple forms |
| `gear.py` `props.py` | breathing apparatus; stretcher and buoy |
| `skins.py` `pigment.py` | what everybody wears; painting tools |
| `clips.py` `motion.py` `rig.py` | the clips; loops, planted feet, hands; skeleton and limbs that reach |
| `figure.py` `gltf.py` `importing.py` | layout of the files; the format; notes for Godot |
| `look.py` `look.gd` | contact sheets |

The skeletons of one build are alike but for their size, so there is one clip library for women and one for men; the child is a small man.
