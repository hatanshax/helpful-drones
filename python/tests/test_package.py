"""`python -m unittest discover -s python/tests` from the root of the repository, with `drones` built or served somewhere."""

import json
import re
import sys
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1]))

from helpful_drones import Failed, Refused, Simulator  # noqa: E402


class Missions(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.sim = Simulator()
        cls.addClassCleanup(cls.sim.close)

    def test_a_flight(self):
        self.assertIn("field/start", [m.name for m in self.sim.missions()])
        with self.sim.open("field/start", seed=3) as mission:
            tsubame, mogura = mission["tsubame"], mission["mogura"]
            with self.assertRaises(Refused) as no:
                mogura.take_off()
            self.assertEqual(no.exception.why, "not_fitted")
            tsubame.check()
            tsubame.take_off(height=20)
            self.assertTrue(mission.wait(lambda: tsubame.state.height > 19, seconds=20))
            self.assertIn("took_off", [f.what for f in mission.facts])
            tsubame.go([(-60, 40, 20), {"x": -60, "y": 50, "z": 25, "heading": 0}], speed=8)
            self.assertTrue(mission.wait(lambda: not tsubame.state.route, seconds=30))
            x, y, _ = mission.truth().units[0].at
            self.assertLess(abs(x + 60) + abs(y - 50), 2)
            self.assertFalse(mission.wait(lambda: False, seconds=0.5))

    def test_no_order_is_missing(self):
        root = Path(__file__).parents[2]
        rust = (root / "crates/sim/src/order.rs").read_text(encoding="utf-8").split("pub enum Order {\n")[1].split("\n}")[0]
        orders = {re.sub(r"\B([A-Z])", r"_\1", name).lower() for name in re.findall(r"^    (\w+)", rust, re.M)}
        package = (root / "python/helpful_drones/mission.py").read_text(encoding="utf-8")
        self.assertEqual(orders, set(re.findall(r'\.order\("(\w+)"', package)))

    def test_the_globe(self):
        with self.sim.open("minase/quake") as mission:
            here = mission["tobi"].state.at
            there = mission.local(*mission.globe(*here))
            self.assertLess(max(abs(a - b) for a, b in zip(here, there)), 1e-6)

    def test_changed_missions(self):
        plan = self.sim.read("field/start")
        plan.people = plan.people[:1]
        with self.sim.open(plan) as mission:
            self.assertEqual(len(mission.truth().people), 1)
        with self.assertRaises(Failed):
            self.sim.open("no/such")

    def test_the_mission_in_the_guide(self):
        guide = (Path(__file__).parents[2] / "docs" / "sites.md").read_text(encoding="utf-8")
        plan = json.loads(guide.split("```json\n")[1].split("```")[0])
        # Working out a quarter of an hour of flood would take a while.
        plan["flood"]["lead"] = 1
        with self.sim.open({**plan, "site": "minase"}) as mission:
            self.assertEqual([p.id for p in mission.truth().people], ["ryo"])

    def test_what_is_known(self):
        with self.sim.open("field/start") as mission:
            chart = mission.chart("ground")
            self.assertEqual(len(chart["values"]), chart.nx * chart.ny)
            depth = mission["mogura"].depth(width=8, height=6)
            self.assertEqual(len(depth.distance), 48)
            self.assertEqual([a and a.step for a in mission.advice()][0], "check")

    def test_many_at_once(self):
        ends = {}

        def play(seed):
            with self.sim.open("field/start", seed=seed) as mission:
                mission.coach()
                mission.wait(lambda: False, seconds=900, every=30)
                ends[seed] = mission.truth().score.total

        crowd = [threading.Thread(target=play, args=(seed,)) for seed in range(4)]
        for one in crowd:
            one.start()
        for one in crowd:
            one.join()
        self.assertGreater(min(ends[seed] for seed in range(4)), 90)


if __name__ == "__main__":
    unittest.main()
