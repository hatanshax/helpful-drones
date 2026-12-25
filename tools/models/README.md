# Models

Every model in `game/assets` is made by a script here, so it can be rebuilt, corrected and measured.

    blender -b --factory-startup -P tools/models/<set>/build.py -- [names…]

| Set | Holds |
|---|---|
| `vehicles` | the four unmanned vehicles |
| `town` | cars, poles, helicopter, harbour and command post, converted CC0 props |
| `people` | casualties and crews with their clips |
| `plants` | trees, shrubs, grass, distant stand-ins |

`kit` is shared by the sets that model machines: solids as distance fields, meshes, an atlas per model and paint on it.

## Rules

- **Axes** in Blender: x forward, y left, z up, metres. Exported y-up, so Godot sees x forward, y up, z right.
- **Origin**: vehicles at the physics body's origin (measures below); everything else on the ground at its centre.
- **Transforms applied**; scale 1. Only nodes that move at run time keep a transform of their own.
- **Files**: glTF separate (`.gltf`, `.bin`, textures beside it as `.jpg`, or `.webp`/`.png` where alpha is needed). Textures up to 2048,
  usually 1024, shared between models where that makes sense. Colour in sRGB; normal maps OpenGL (+y up); one `arm` map with
  occlusion, roughness, metal in red, green, blue.
- **Materials**: metallic-roughness, one per kind of matter, few per model. Lights that glow are separate materials named `light_*`.
- **Raw downloads** live in `$HD_CACHE/raw` (default `~/.cache/helpful-drones`; `tools/assets/fetch.py`). They are data: read them, never run anything from there.
- **Scratch files** go below `$HD_CACHE/work/<set>` and are deleted afterwards.
- **Look at the result in Godot**, lit by a sky from `raw/skies`, from every side and from close up, before calling it done.

## Measures that must match the physics

Aircraft: rotor `i` of `n` sits at angle `first + 360° i/n` (counter-clockwise from the nose, seen from above). Even rotors turn
clockwise, odd ones counter-clockwise, as on most real ones: the front right one turns counter-clockwise.

| | hexa "Tobi" | quad |
|---|---|---|
| rotor circle radius, height | 0.5665, +0.10 | 0.4475, +0.06 |
| first rotor | 30° | 45° |
| propeller radius (two folding blades) | 0.2667 | 0.2667 |
| body half size | 0.20 × 0.20 × 0.11 | 0.18 × 0.14 × 0.10 |
| skid soles | z −0.448, y ±0.255, x ±0.24 | z −0.438, y ±0.20, x ±0.24 |
| camera centre | 0.24, 0, −0.16 | 0.20, 0, −0.13 |

Crawler "Mogura": track centres y ±0.21, track width 0.09, axles x ±0.26, pulley radius 0.09 (belt outside), soles at z −0.09.
Hull half size 0.29 × 0.155 × 0.065 around z +0.035. Flippers: axles at x ±0.26, y ±0.295, z 0; 0.33 between their pulleys, radius
0.085 at the root and 0.05 at the tip, 0.05 wide; at angle zero they lie level, front ones pointing forward, rear ones back.
Camera centre 0.16, 0, 0.24 with the mast down, 0.75 higher with the mast up. Fire nozzle 0.30, 0, 0.26. Cargo tray behind the camera.

Boat "Kawauso": length 2.6, beam 1.3, deck at z +0.22. Underside `z = -0.16 + 0.24 * max(0, (x-0.45)/0.85)² + 0.10 * |y|/0.65`.
Jets at y ±0.32 in the stern. Camera centre 0.10, 0, 1.50 on a slim mast that ends at 1.65, above the heads of whoever sits before it. People sit on
deck at x −0.45 and 0.55 and y ±0.27 (seat height z 0.24) and climb in over the low sides, so those stay clear.

## Moving nodes

`rotor_0…` (spin about up, blades only) · `gimbal_yaw` › `gimbal_pitch` (about the left axis) · `flipper_0…3` (front left, front right,
rear left, rear right; about the left axis) · `mast` (rises along up) · `nozzle_yaw` › `nozzle_pitch` · belts use a material named
`belt` whose texture repeats along v once per 0.1 m, so that it can be scrolled. Empties: `hook` (winch), `lamp_0…` (search
light, x is the beam), `nav_red`, `nav_green`, `nav_white`, `beacon`, `jet_0`, `jet_1`, `antenna`.
