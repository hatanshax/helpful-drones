"""Things others modelled and gave away (Poly Haven, CC0), thinned out: generator, boulder, tyre, chair."""

import numpy as np

from coach import large

from kit.mesh import move
from kit.model import Model, turn
from kit.paint import Frame
from scans import Scan

SIZE = 1024
SCANS = {}


def build():
    stone = move(0.025, 0.12, -0.076) @ np.diag([0.82, 1.02, 1.0, 1.0]) @ turn("z", 90)
    return [
        one("generator", Scan("portable_generator", pose=turn("z", 90)), 2300, least=0.05),
        one("boulder", Scan("boulder_01", pose=stone), 1300, limit=75),
        one("tyre", Scan("old_tyre", pose=move(0, 0, 0.083) @ turn("x", 90)), 480, weight=1.7),
        one("chair", Scan("dining_chair_02", pose=turn("z", 90)), 900, skin=4e-3),
    ]


def one(name, scan, faces, weight=1.0, **how):
    SCANS[name] = scan
    m = Model(name)
    n = m.node(name)
    n.mesh(name, "plastic", scan.coarse(faces, **how), weight=weight)
    n.parts[-1].field = scan
    return m


def paint(c):
    for name, scan in SCANS.items():
        scan.paint(c, name)
    # Its own name instead of the author's.
    f = Frame((0.205, -0.003, 0.519), (0, 1, 0), (-0.70, 0, 0.71))
    i, *_ = c._near(f, ("generator",), (0.175, 0.032), 0.03, 0.5)
    yellow = np.percentile(c.rgb[i], 70, 0)
    c.rgb[i] = yellow * (0.94 + 0.10 * c.mid[i, None])
    c.map.slope[i] = 0
    c.print(large("MINASE 2.5", 0.040, "#1c1c1a", "bd", 0.06), f, "generator", near=0.03, worn=0.10)
    # The rock of this coast is greyer than the one that was photographed.
    i = c.on("boulder")
    grey = c.rgb[i].mean(1, keepdims=True)
    c.rgb[i] = (0.42 * c.rgb[i] + 0.58 * grey * np.float32([1.02, 1.0, 0.94])) * 1.15
