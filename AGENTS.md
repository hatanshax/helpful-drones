# Working on Helpful Drones

A rescue simulator in Rust with a game in Godot 4.8 on top. `make` lists every way in. How to use it from outside, make places and missions, and
how far to trust it is in [docs](docs): [programs](docs/programs.md), [sites](docs/sites.md), [realism](docs/realism.md).

## Who decides what

| | | Knows nothing of |
|---|---|---|
| `crates/physics` | rigid bodies, contacts, joints, terrain | rescue |
| `crates/sim` | the domain: environment, vehicles, people, missions, score | players, displays, networks |
| `crates/coach` | the next step by the book, and two players who take it: `Coach` and `Novice` | anything that is not on the board |
| `crates/link` | keeps a simulation running on its thread, shares it with programs and ArduPilot | |
| `crates/cli` | `drones`, the headless side; `main.rs` is its composition root | |
| `crates/godot` | geometry, poses and boards out, orders in | decisions |
| `game` | display, controls, sound; `main.gd` is its composition root, `ui` draws what `session` prepares | rules of the mission |
| `python` | the same door for programs | everything but the protocol |
| `tools` | scripts that made `game/assets` and `sites` | |

Dependencies run one way: physics, sim, coach, link, then cli and godot.

## What keeps it working

- **The simulation decides.** Whether somebody is found, a road is passable or an order is refused is worked out in `crates/sim`, never in GDScript.
- **The same mission, seed and orders give the same result.** No clock, no global random numbers, no order that depends on a hash map or on which
  thread is first.
- **What is known is not what is true.** `Board` holds what a command post could know; coach, screens and programs see nothing else. Orders and
  maps use the measured `nav.pos`, sensors and examiners the true `frame()`.
- **Facts are data, words are the game's.** A new `Fact`, `Refusal`, `Step` or reason for lost points needs its line in `game/ui/style/words.gd`, in
  Japanese and English; `tools/words.py` tells which are missing.
- **Axes:** x east, y north, z up; bodies x forward, y left, z up; radians in code, degrees in files. Godot gets (x, z, −y), through `axes.rs` and `Enu` only.
- **Numbers from the real world** have a source or a test. What is checked is listed in `docs/realism.md`; keep it in step.
- **Assets and sites are built, not edited.** Change the script and run it again. Missions (`sites/*/*.json` but `site.json`) are written by hand, apart from `rtf`.
- Assets need a licence that allows this: `tools/licences.py` and the Credits page know about each.

## After a change

| To | Run |
|---|---|
| the engine | `make rust`, then sweep the missions it touches |
| a place or a mission | `drones prepare`, `demo`, then sweep it |
| the game | `make missions`, and look at a picture |
| the protocol or the package | `make python` |
| anything, before merging | `make check` |

A sweep is `drones sweep minase/flood 48`, and again with `--novice`: every run has to end with everybody safe. One failed run in a hundred is a
fault, and `drones demo … SEED` replays it exactly; `trace` follows one vehicle through it.

Everything runs here; there is no other CI.

## Looking at it

A headless run compiles no shaders, so only a picture tells whether they work:

    godot --path game -- --shoot shots.json

`game/dev/shoot.gd` describes the file. It can also play like a novice through the real controls (`follow`), record sound (`hear`) and open every page
(`page`). `--tour` visits all missions and pages and counts faults.

## Godot, learned the hard way

- New scripts with `class_name`, assets and `.gdshaderinc` files need an import; `make build` does it. The very first one may give up half-way.
- Numbers from JSON arrive as floats, and a `const` dictionary cannot hold global classes: `preload` them.
- In two-sided materials Godot has turned `NORMAL` already. Shader includes need `#ifndef`, and their names clash with yours.
- Water writes no depth. What is seen through it, or through smoke, is ordered by `render_priority`: water, plume, fumes, then everything else.
- Import and Rust's linker both take a few gigabytes: not at the same time on a small computer.
