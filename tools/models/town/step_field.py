"""The step field that robots are tested on: 144 posts of 0.10 x 0.10 on 1.20 x 1.20, 0.10 to 0.40 high."""

import numpy as np

import age
from kit.mesh import loft, move
from kit.model import Model, turn
from kit.noise import cloud, speck
from photo import clad

SIZE = 512


def levels():
    """Heights of the posts in steps of 0.1 m: a ridge along the diagonal. First index along x, second along y, both upwards."""
    i, j = np.indices((12, 12))
    return np.maximum(1, 4 - (np.abs(i - j) + 1) // 2)


def build():
    m = Model("step_field")
    n = m.node("step_field")
    rng = np.random.default_rng(3)
    square = lambda r, z: [(-r, -r, z), (r, -r, z), (r, r, z), (-r, r, z)]
    grid = levels()
    for level in range(1, 5):
        h = 0.1 * level
        post = loft([square(0.0490, 0), square(0.0490, h - 0.003), square(0.0460, h)], start=False, limit=20)
        spots = np.argwhere(grid == level)
        kinds = rng.integers(0, 3, len(spots))
        for k in range(3):
            n.mesh(f"post {level}{k}", "wood", post, *[move((i - 5.5) * 0.1, (j - 5.5) * 0.1, 0) @ turn("z", 90 * int(rng.integers(4))) for i, j in spots[kinds == k]], alone=True)
    return [m]


def paint(c):
    rng = np.random.default_rng(6)
    for p in c.parts:
        i = c.on(p.name)
        back = np.linalg.inv(c.pose(p.name)).astype(np.float32)
        q, top = c.at[i] @ back[:3, :3].T + back[:3, 3], c.normal[i, 2] > 0.5
        warm = rng.choice(["#b08a5c", "#a8845a", "#b9976b", "#9c7a52"])
        clad(c, i[~top], "rough_wood", 0.9, 0.0008, "grain", shift=tuple(rng.random(2)), tone=warm, keep=1.0)
        # End grain: rings about a heart that is seldom in the middle, and cracks towards it.
        x, y = q[top, 0] - rng.uniform(-0.05, 0.05), q[top, 1] - rng.uniform(-0.05, 0.05)
        r = np.hypot(x, y) + 0.004 * (cloud(q[top], 0.03, 4) - 0.5)
        ring = 0.5 + 0.5 * np.sin(r * 2 * np.pi / 0.0068)
        age.stain(c, i[top], warm, np.ones(top.sum()), 0.85)
        c.rgb[i[top]] *= (0.52 + 0.46 * ring + 0.12 * speck(q[top], 0.002, 5))[:, None]
        way = np.arctan2(y, x)
        for a in rng.uniform(-np.pi, np.pi, 2):
            c.groove(i[top], np.abs(np.angle(np.exp(1j * (way - a)))) * r + 5 * (r > rng.uniform(0.03, 0.07)), 0.0016, 0.002, 0.7)
        age.stain(c, i[top], "#3b332a", 0.10 + 0.45 * cloud(q[top], 0.03, 9) ** 2, 0.8)
    c.weather(0.8)
