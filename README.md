<img src="assets/icon.svg" width="64" height="64" alt="">

# Helpful Drones

[日本語](README.ja.md)

After an earthquake, in a flood, in a burning warehouse: find the people and bring them out, with drones, a tracked robot and an unmanned boat.
An open-source rescue simulator: a game, a school for operators and a test bench for those who build such machines, all on one simulation.

![The boat comes alongside somebody on the roof of a sunken truck](docs/pictures/flood.jpg)

| ![Six rotors over the town after the earthquake](docs/pictures/town.jpg) | ![Realistic mode: the robot is steered by the drone's camera](docs/pictures/quake.jpg) | ![The fire in the robot's thermal camera](docs/pictures/thermal.jpg) |
|---|---|---|

## Play

    make play

This takes a current [Rust](https://rustup.rs), [Godot 4.8](https://godotengine.org/download) on the path as `godot`, and a graphics card with Vulkan.
Building takes a few gigabytes of memory: `make play ON=HOST` leaves it to another computer that has Docker, and needs no Rust here. A line
`ON = HOST` in `local.mk` does so every time.
`make dist` packs versions for Linux and Windows that need nothing installed.

**F** does the next step by the book, **Tab** turns to the next vehicle. Those two keys finish every mission; steer by hand, with keyboard,
mouse or gamepad, whenever you want to do better. The game speaks English and Japanese.

**V** goes from outside to your vehicle's camera and back, **Y** looks through another vehicle's while yours stays in hand, and **Z** then keeps that
camera on yours: a drone sees what the robot you steer does not. *Realistic mode*, on the title page, leaves nothing to see by but the cameras (or, in
a flying test, the pilot's place on the ground), and those as late as real ones, as [at a real control station](docs/realism.md#realistic-mode); there
**V** goes from vehicle to vehicle, or between the camera and the ground.

| | |
|---|---|
| **Minase** | an earthquake, a flood and a warehouse fire in one small town |
| **Training ground** | a first rescue, driving over rubble, handling a boat, and the flying tests for Japan's second- and first-class licence |
| **Fukushima Robot Test Field** | an exercise with air, land and water at once, on an unofficial model of the real place |

| | |
|---|---|
| **Tobi**, six rotors | searches wide areas, carries 6 kg |
| **Tsubame**, four rotors | small and quick, flies the tests |
| **Mogura**, tracks and flippers | goes under collapsed roofs, listens, pulls a hose into the fire |
| **Kawauso**, two water jets | takes four people off roofs and out of the current |

## Learn

Vehicles have to be checked before they start, batteries last as long as real ones, radio fades behind walls, satellites are lost indoors, and
crews only walk where somebody has looked first. An instructor explains each step when it comes up, **Watch a demonstration** shows how it is
done, and the debriefing says what cost lives, time and points.

## Develop

Programs see what a player sees and give the same orders.

```python
from helpful_drones import Simulator

with Simulator() as sim, sim.open("minase/quake", seed=7) as mission:
    tobi = mission["tobi"]
    tobi.check()
    tobi.take_off(height=30)
    mission.wait(lambda: tobi.state.height > 29)
    tobi.reach(40, 60, 30)
```

The same door is open to [reinforcement learning](python/examples/learn.py), to unmodified [ArduPilot firmware](docs/programs.md#ardupilot), to a
[real vehicle](docs/programs.md#a-real-vehicle-in-the-simulation) whose twin searches the simulated town, and to programs that join a running game. The
simulation runs without a display, on this computer or [any other with Docker](docs/programs.md#somewhere-else).

    python3 tools/sites/real.py takayama 36.1408 137.2590 --ja 高山 --en Takayama

turns [any place on the map](docs/sites.md) into one to rehearse in.

## How real it is

Flight times, speeds, water, smoke, radio and falling houses are worked out, not scripted, and tested against theory and published figures.
[What is checked, and what is left out](docs/realism.md). It is no certified training device.

## Work on it

`make check` runs all there is to check, here or, with `ON=HOST`, on another computer that has Docker. [AGENTS.md](AGENTS.md) says what is
where and which rules keep it working.

## Licence

Helpful Drones is open source under the [MIT License](LICENSE).

Third-party work keeps its own licence: Microsoft Rocketbox people (MIT), Poly Haven skies, ground and plants (CC0), the B612 and
BIZ UDPGothic fonts (SIL OFL 1.1), the voices and their models, and the Rust libraries. The game's Credits page and the notices beside
those files name each. Places made from OpenStreetMap and survey data keep their attribution and licence in `sites/*/site.json`.

Created in [T3 Code](https://t3.codes).
