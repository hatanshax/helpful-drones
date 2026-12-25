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
| `tools` | scripts that made `game/assets` and `sites`, checks, and work on other computers | |

Dependencies run one way: physics, sim, coach, link, then cli and godot.

## What keeps it working

- **The simulation decides.** Whether somebody is found, a road is passable or an order is refused is worked out in `crates/sim`, never in GDScript.
- **The same mission, seed and orders give the same result**, to the last digit and in every build. No clock, no global random numbers, no order
  that depends on a hash map or on which thread is first, no `powi` (`clippy.toml` knows why).
- **What is known is not what is true.** `Board` holds what a command post could know; coach, screens and programs see nothing else. It goes on
  measuring a vehicle that nobody hears; `Board::held`, which the game shows, does not. Orders and maps use the measured `nav.pos`, sensors and
  examiners the true `frame()`.
- **What there is to look at** is up to `Deck.views()` and nothing else. Displays take `deck.source` for the picture and `deck.unit` for the hands, and
  never ask which mode is on. The tour asks the drawing camera, in every frame.
- **Facts are data, words are the game's.** A new `Fact`, `Refusal`, `Step` or reason for lost points needs its line in `game/ui/style/words.gd`, in
  Japanese and English; `tools/words.py` tells which are missing.
- **Axes:** x east, y north, z up; bodies x forward, y left, z up; radians in code, degrees in files. Godot gets (x, z, −y), through `axes.rs` and `Enu` only.
- **Numbers from the real world** have a source or a test. What is checked is listed in `docs/realism.md`; keep it in step.
- **Assets and sites are built, not edited.** Change the script and run it again. Missions (`sites/*/*.json` but `site.json`) are written by hand, apart from `rtf`.
- Assets need a licence that allows this: `tools/licences.py` and the Credits page know about each.

## After a change

| To | Run |
|---|---|
| the engine | `make lint tests`, then `make sweep` |
| a place or a mission | `drones prepare`, `demo`, then `make sweep MISSION=…` |
| the game | `make missions`, and look at a picture |
| the protocol or the package | `make python` |
| anything, before merging | `make check` |

In a sweep, the coach, a novice and a novice alone play each mission many times over, and every run has to end with everybody safe. One failed run in
a hundred is a fault: `drones demo SITE/SCENARIO SEED --alone` replays it exactly, `trace` follows one vehicle through it. `--careless` has them do
something thoughtless every minute, `--varied` gives a mission other people, vehicles, crews and weather: both find what our own missions hide.

`make check` leaves out what has passed before with exactly the same files, `AGAIN=1` repeats it. With
[cargo-nextest](https://nexte.st) at hand all tests share the processor. After an edit a `release` build takes seconds; `dist` runs a tenth
faster and is for what is handed out.

There is no other CI. All of this is too much for a laptop with other things to do: with `ON=HOST`, a computer that has Docker does it instead, and
what has been built comes back (`tools/away.sh`). A line `ON = HOST` in the main checkout's `local.mk` makes that the rule, for all its worktrees too.
A new worktree costs seconds there: it begins with what the last one has built, and what one that is gone has left is cleared away.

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
