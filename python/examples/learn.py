"""A search task in the shape learning libraries expect: `reset` and `step`, as in Gymnasium.

One aircraft looks for people in a landscape of its own choice. It sees a small map around itself, 1 where it has looked
already, and chooses in which of eight directions to fly on. New ground earns a little, a person found a lot.

    python python/examples/learn.py
"""

import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1]))

from helpful_drones import Simulator  # noqa: E402


class Search:
    ACTIONS = 8
    #: The map it sees: cells to either side, and their size in metres.
    REACH, CELL = 5, 12.0
    HOP, HEIGHT, STEPS = 18.0, 28.0, 60

    def __init__(self, sim: Simulator, mission: str = "minase/quake", unit: str = "tobi"):
        self._sim, self._name, self._who = sim, mission, unit
        self._mission = None

    def reset(self, seed: int | None = None) -> tuple[list[float], dict]:
        self.close()
        self._mission = self._sim.open(self._name, seed=seed)
        self._unit = self._mission[self._who]
        self._unit.check()
        self._unit.take_off(self.HEIGHT)
        self._mission.wait(lambda: self._unit.state.height > self.HEIGHT - 2)
        self._unit.look(yaw=0.0, pitch=-1.3, fov=1.1)
        self._steps, self._found = 0, set()
        self._look()
        return self._around(), {}

    def step(self, action: int) -> tuple[list[float], float, bool, bool, dict]:
        """What it sees now, the reward, whether the battery is spent, whether time is up, and how much it has found."""
        turn = math.tau * action / self.ACTIONS
        site = self._mission.brief.site
        x, y, _ = self._unit.state.at
        x = min(max(x + self.HOP * math.sin(turn), site["from"][0] + 20), site.to[0] - 20)
        y = min(max(y + self.HOP * math.cos(turn), site["from"][1] + 20), site.to[1] - 20)
        self._unit.reach(x, y, self.HEIGHT, speed=9.0)
        known = self._known
        self._mission.wait(lambda: not self._unit.state.route or self._sight(), seconds=6)
        self._look()
        people = len(self._found)
        self._sight()
        self._steps += 1
        reward = (self._known - known) / 100 + 10 * (len(self._found) - people)
        spent = bool(self._unit.state.duty or self._unit.state.harm or self._mission.over)
        return self._around(), reward, spent, self._steps >= self.STEPS, {"people": len(self._found), "cells": self._known}

    def close(self) -> None:
        if self._mission:
            self._mission.close()
            self._mission = None

    def _sight(self) -> bool:
        """Counts everybody in the picture once; whoever is within six metres of another is taken for the same."""
        new = {(round(s.at[0] / 6), round(s.at[1] / 6)) for s in self._unit.state.sightings if s.confidence > 0.6} - self._found
        self._found |= new
        return False

    def _look(self) -> None:
        self._chart = self._mission.chart("seen")
        self._known = sum(v is not None for v in self._chart["values"])

    def _around(self) -> list[float]:
        c, (x, y, _) = self._chart, self._unit.state.at
        cells = range(-self.REACH, self.REACH + 1)
        return [self._seen(c, x + i * self.CELL, y + j * self.CELL) for j in cells for i in cells]

    @staticmethod
    def _seen(c, x: float, y: float) -> float:
        i, j = int((x - c.origin[0]) // c.cell), int((y - c.origin[1]) // c.cell)
        if not (0 <= i < c.nx and 0 <= j < c.ny):
            return 1.0
        return float(c["values"][j * c.nx + i] is not None)


def anywhere(_: list[float]) -> int:
    return random.randrange(Search.ACTIONS)


def outward(seen: list[float]) -> int:
    """Where most is still to be seen. What learning should beat."""
    n = 2 * Search.REACH + 1

    def new(action: int) -> float:
        dx, dy = math.sin(math.tau * action / Search.ACTIONS), math.cos(math.tau * action / Search.ACTIONS)
        ahead = [(i, j) for j in range(n) for i in range(n) if (i - Search.REACH) * dx + (j - Search.REACH) * dy > 0.7 * math.hypot(i - Search.REACH, j - Search.REACH) > 0]
        return sum(1 - seen[j * n + i] for i, j in ahead) + 0.01 * random.random()

    return max(range(Search.ACTIONS), key=new)


def main() -> None:
    random.seed(1)
    with Simulator() as sim:
        task = Search(sim)
        for policy in (anywhere, outward):
            seen, _ = task.reset(seed=1)
            total, done = 0.0, False
            while not done:
                seen, reward, spent, late, known = task.step(policy(seen))
                total, done = total + reward, spent or late
            print(f"{policy.__name__:8} reward {total:5.1f}, {known['people']} people, {known['cells']} cells")
        task.close()


if __name__ == "__main__":
    main()
