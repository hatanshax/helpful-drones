# Programs, autopilots and real vehicles

There is one way in: a TCP port that takes one JSON object per line and answers each with one.

| Who opens it | How | Clock |
|---|---|---|
| Python, for itself | `Simulator()` | stands still between calls, then runs as fast as it can |
| Command line | `drones serve [[HOST:]PORT]`, 4810 if left out | the same; every caller gets missions of its own |
| Container | `docker compose -f deploy/compose.yaml up --build -d` | the same |
| The game | `godot --path game -- --listen 4810` | the player's; callers join the mission that is on |

Programs give the same orders as the player and see the same board, so a link that fades, a battery that sags and a position that drifts
hit them all alike. Only of a vehicle that is not heard (`silent`, in seconds) a program's board goes on telling what it measures, while the game
shows what it last heard. A program that leaves, or is cut off, gives its vehicles back: they hold their place.

## Python

Python 3.10 or newer, nothing else.

```python
from helpful_drones import Simulator

with Simulator() as sim, sim.open("minase/quake", seed=7) as mission:
    tobi = mission["tobi"]
    tobi.check()
    tobi.take_off(height=30)
    mission.wait(lambda: tobi.state.height > 29)
    tobi.reach(40, 60, 30)
    while tobi.state.route:
        for fact in mission.run(0.5):
            print(fact.time, fact.what)
        print(tobi.state.at, tobi.state.sightings)
```

    cargo build --release -p hd-cli
    PYTHONPATH=python python3 my_program.py

`Simulator()` calls at `HD_SERVER` if that is set and starts a simulation of its own if not. `mission.board` is what the command post
knows, `mission.facts` what has happened, `mission.truth()` where everything really is, for training and judging only. Other calls worth knowing:
`mission.chart(layer)` for the shared map, `unit.depth()` for a depth camera, `mission.advice()` for the next step by the book,
`mission.coach()` to have the built-in operator play, `sim.read(name)` for a mission as a dictionary to change and open again.

- [search.py](../python/examples/search.py) searches a town by itself and reports whom it sees.
- [learn.py](../python/examples/learn.py) wraps the same task in `reset` and `step`, as learning libraries expect it.

## ArduPilot

The firmware that flies real vehicles runs unchanged: it gets simulated sensors and its motor outputs drive the simulated motors.

    python -m helpful_drones.ardupilot tobi mogura --mission minase/quake --firmware FOLDER

FOLDER holds `arducopter` and `ardurover` from [firmware.ardupilot.org](https://firmware.ardupilot.org) (see `--help`). Ground stations such as
QGroundControl find the first vehicle at `tcp:127.0.0.1:5760`, the next at `5770`. With `--join` in place of `--mission`, the vehicles are those of the
mission on the screen. [params](../python/helpful_drones/params) holds the parameters each airframe needs.

## A real vehicle in the simulation

    pip install pymavlink
    python -m helpful_drones.telemetry tobi udpin:0.0.0.0:14550 --mission minase/quake --here

The simulated vehicle goes wherever the real one reports to be over MAVLink, and looks at the simulated place with simulated
cameras. With `--here`, a drone over an empty field searches a ruined town. Without it the two places have to be the same: that needs a
[site of the real place](sites.md#a-real-place). Nothing is sent to the real vehicle except the wish for its reports.

## Somewhere else

The simulation needs no display and keeps nothing. Any computer with Docker runs it: at home, a rented server, one's own.

    BIND=10.0.0.5 docker compose -f deploy/compose.yaml up --build -d     # there
    HD_SERVER=10.0.0.5:4810 python3 my_program.py                         # here

Whoever reaches the port can run missions on that computer, and nothing on the way is encrypted. Leave `BIND` out and use `ssh -L 4810:localhost:4810`,
or give it an address in a private network.

## The protocol

Any language with sockets will do.

    > {"do":"open","scenario":"minase/quake","seed":7}
    < {"ok":{"title":{…},"brief":[…],"site":{…},"board":{…}}}
    > {"do":"step","seconds":0.5,"orders":[{"do":"check","unit":"tobi"},{"do":"take_off","unit":"tobi","height":30}]}
    < {"ok":{"answers":[null,null],"facts":[…],"board":{…}}}
    > {"do":"jump"}
    < {"error":"…"}

Metres with x east, y north, z up; radians, but compass bearings in degrees; seconds of the simulation. Places off the map are refused, and no order
takes an aircraft higher than 150 m above where it took off.

| `do` | With | Answers |
|---|---|---|
| `list` | | all missions |
| `scenario` | `name` | a mission as it is written |
| `open` | `scenario`: its name or a whole one, `seed` | as `brief` |
| `brief` | | title, brief, place on the globe, board |
| `step` | `seconds`, `orders` | per order `null` or why it was refused; facts since the last step; board |
| `advice` | | per vehicle the next step by the book, with its orders |
| `chart` | `layer`: `ground` `seen` `change` `passage` `water` | the shared map, `null` where nobody has looked |
| `depth` | `unit`, `width`, `height`, `fov`, `reach` | distances along the rays of the camera's picture |
| `truth` | | where everything really is, and the score |
| `coach` | `on` | nothing; the built-in operator plays |
| `ardupilot` | `unit`, `port` | nothing; the firmware is expected at this UDP port |
| `mirror` | `unit`, `real` | nothing; the vehicle stands where the real one is |

In the game, the mission and who plays it are the player's choice: `list`, `scenario`, `open` and `coach` are refused there.

The types are the reference: requests in [wire.rs](../crates/link/src/wire.rs), orders and refusals in [order.rs](../crates/sim/src/order.rs), the
board in [view.rs](../crates/sim/src/view.rs), facts in [log.rs](../crates/sim/src/log.rs). Names in JSON are theirs in `snake_case`.
