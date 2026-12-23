"""An aircraft that searches by itself and reports whom it sees: a starting point for your own autonomy.

    python python/examples/search.py [minase/quake] [tobi]
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1]))

from helpful_drones import Mission, Refused, Simulator  # noqa: E402

HEIGHT = 32.0
LANE = 26.0
SURE = 0.6


def lanes(outline: list[list[float]]) -> list[tuple[float, float]]:
    """Up and down over an area, from west to east."""
    west, east = min(p[0] for p in outline), max(p[0] for p in outline)
    south, north = min(p[1] for p in outline), max(p[1] for p in outline)
    count = max(math.ceil((east - west) / LANE), 1)
    route = []
    for i in range(count):
        x = west + (i + 0.5) * (east - west) / count
        route += [(x, south), (x, north)] if i % 2 == 0 else [(x, north), (x, south)]
    return route


def report(mission: Mission, unit) -> None:
    """Whoever is in the picture and not on the map yet is reported."""
    known = [p.at for p in mission.board.people]
    for seen in unit.state.sightings:
        if seen.confidence > SURE and all(math.dist(seen.at, at) > 6 for at in known):
            mission.pin("person", seen.at)
            known.append(seen.at)
            print(f"{mission.time:6.0f} s  somebody at {seen.at[0]:.0f}, {seen.at[1]:.0f}")


def main(name: str = "minase/quake", who: str = "tobi") -> None:
    with Simulator() as sim, sim.open(name) as mission:
        unit = mission[who]
        unit.check()
        unit.take_off(HEIGHT)
        mission.wait(lambda: unit.state.height > HEIGHT - 2)
        unit.look(yaw=0.0, pitch=-1.2, fov=1.1)
        for area in [s for s in mission.board.sectors if not s.inside]:
            try:
                unit.go([(x, y, HEIGHT) for x, y in lanes(area.outline)], speed=9.0)
            except Refused as no:
                print(area.name.en, no)
                break
            # Its own battery watch takes it home in time; then it has a route no more either.
            while unit.state.route and not mission.over and not unit.state.duty:
                mission.run(0.5)
                report(mission, unit)
        unit.home()
        mission.wait(lambda: not unit.state.flying, seconds=240)
        truth = mission.truth()
        print(f"{len(mission.board.people)} of {len(truth.people)} people found in {mission.time:.0f} s, battery at {unit.state.charge:.0%}")


if __name__ == "__main__":
    main(*sys.argv[1:])
