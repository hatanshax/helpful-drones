"""What bars the way: a water barrier and a fallen piece of block wall."""

import numpy as np

import age
from coach import large
from kit.field import Field, box, evaluate, prism
from kit.mesh import curve, finish, lathe, move, tube
from kit.model import Model, turn
from kit.noise import cloud, speck
from kit.paint import Frame
from photo import clad

SIZE = 1024


def build():
    return [barrier(), wall()]


# Water barrier, 2.00 x 0.60 x 0.84 -------------------------------------------------------------------------------------

SLOPE = np.degrees(np.arctan2(0.050, 0.44))  # of the upper sides


def barrier():
    m = Model("barrier")
    n = m.node("barrier")
    side = [(0.300, 0), (0.296, 0.170), (0.165, 0.400), (0.115, 0.840)]
    body = prism(side + [(-y, z) for y, z in side[::-1]], -0.965, 0.965, "x", corner=0.012, r=0.018)
    panel = box(0.790, 0.030, 0.150, 0.016).turn("x", SLOPE).at(0, 0.140 + 0.018, 0.620)
    body = body.carve(panel.both("y"), 0.006).carve(box(0.140, 0.6, 0.062, 0.02).at(0.440, 0, 0.015).both("x"), 0.012)
    body = body.carve(box(0.045, 0.055, 0.60, 0.012).at(0.965, 0, 0.42), 0.006).join(box(0.045, 0.040, 0.33, 0.010).at(-0.955, 0, 0.43), 0.008)
    n.solid("body", "orange", body, 640, step=0.007, reach=1.3)
    cap = lathe([(0.052, -0.004), (0.052, 0.012), (0.046, 0.018), (0, 0.018)], 12, sharp=40)
    n.mesh("cap", "black", cap, move(0.560, 0, 0.836), move(-0.560, 0, 0.836))
    n.mesh("tap", "black", lathe([(0.026, -0.004), (0.026, 0.020), (0, 0.022)], 8, "x", sharp=40), move(0.955, 0.170, 0.090))
    return m


def barrier_paint(c):
    i = c.on("body")
    c.rgb[i] *= 0.92 + 0.14 * cloud(c.at[i], 0.25, 3)[:, None]
    for s in (1, -1):
        up = np.array([0, -s * np.sin(np.radians(SLOPE)), np.cos(np.radians(SLOPE))])
        f = Frame((0, s * 0.150, 0.620), (-s, 0, 0), tuple(up))
        bars = lambda x, y: np.abs(((x + y) / 0.24) % 1 - 0.5) * 0.24 * 0.7071 - 0.0424
        c.fill(f, lambda x, y: np.maximum(np.abs(x) - 0.740, np.abs(y) - 0.100), (0.8, 0.2), "white", "body", near=0.03)
        c.tint(f, lambda x, y: np.maximum(np.maximum(np.abs(x) - 0.740, np.abs(y) - 0.100), bars(x, y)), (0.8, 0.2), "#b9270f", "body", near=0.03)
        foot = Frame((0, s * 0.298, 0.105), (-s, 0, 0), (0, 0, 1))
        c.print(large("水無瀬町", 0.070, "#f2efe8", "tx", 0.10), foot, "body", near=0.03, worn=0.35)


# Block wall ------------------------------------------------------------------------------------------------------------

PITCH, THICK = np.array([0.400, 0.200]), 0.120


def _cell(p, offset=(0.0, 0.0)):
    """Position within a block, laid with the joints in line."""
    x, y = p[0] - offset[0], p[1] - offset[1]
    return x - np.round(x / PITCH[0]) * PITCH[0], y - np.round(y / PITCH[1]) * PITCH[1]


def masonry(outline, depth=0.09, offset=(0.0, 0.0)):
    """A sheet of blocks around z = 0 within a broken outline; its cores show where it broke."""
    edge = prism(outline, -0.2, 0.2)
    rough = Field(lambda p: evaluate(edge, p) + 0.016 * (cloud(p.T.astype(np.float32), 0.10, 5) - 0.5) + 0.010 * (cloud(p.T.astype(np.float32), 0.035, 6) - 0.5))

    def f(p):
        x, y = _cell(p, offset)
        q = np.stack([np.abs(x) - 0.1935, np.abs(y) - 0.0935, np.abs(p[2]) - THICK / 2]) + 0.004
        block = np.linalg.norm(np.maximum(q, 0), axis=0) + np.minimum(q.max(0), 0) - 0.004
        d = np.maximum(np.minimum(block, np.abs(p[2]) - THICK / 2 + 0.005), evaluate(rough, p))
        u = x - np.round(np.clip(x / 0.130, -1, 1)) * 0.130
        k = np.stack([np.abs(u) - 0.044, np.abs(p[2]) - 0.034]) + 0.012
        core = np.linalg.norm(np.maximum(k, 0), axis=0) + np.minimum(k.max(0), 0) - 0.012
        # Only as deep as one can look into them.
        core = np.maximum(core, -(evaluate(edge, p) + depth))
        return np.maximum(d, -core)

    return Field(f)


LEFT_PIECE = [(-0.99, -0.50), (-0.60, -0.50), (-0.60, -0.54), (0.17, -0.52), (0.21, -0.30), (0.10, -0.12), (0.24, 0.05), (0.20, 0.30), (0.19, 0.54), (-0.20, 0.53), (-0.22, 0.32), (-0.58, 0.31), (-0.62, 0.52), (-0.97, 0.50), (-0.99, 0.10)]
RIGHT_PIECE = [(0.23, -0.52), (0.62, -0.51), (0.60, -0.30), (0.97, -0.31), (0.98, 0.28), (0.79, 0.33), (0.60, 0.30), (0.61, 0.50), (0.22, 0.50), (0.23, 0.30), (0.27, 0.05), (0.13, -0.12), (0.24, -0.30)]


def wall():
    m = Model("block_wall_debris")
    n = m.node("block_wall_debris")
    lie = move(0, 0, 0.042) @ turn("y", 0.8)
    lean = move(0.60, 0, 0.098) @ turn("y", -5.5) @ turn("x", 1.6) @ move(-0.60, 0, 0)
    n.solid("piece left", "concrete", masonry(LEFT_PIECE), 560, lie, step=0.008, reach=1.3)
    n.solid("piece right", "concrete", masonry(RIGHT_PIECE), 460, lean, step=0.008, reach=1.3)
    # Blocks that broke loose, one whole, others in halves.
    loose = masonry([(-0.195, -0.095), (0.030, -0.095), (0.060, -0.020), (0.020, 0.040), (0.045, 0.095), (-0.195, 0.095)], 0.25)
    n.solid("half block", "concrete", loose, 150, move(-0.46, 0.17, 0.150) @ turn("z", 28) @ turn("x", 6), move(0.36, -0.40, 0.155) @ turn("z", 200) @ turn("y", -8), step=0.005, reach=0.4)
    rng = np.random.default_rng(8)
    chip = lump(7)
    spots = [(-0.80, 0.42, 0.115), (-0.30, 0.44, 0.025), (0.15, 0.20, 0.120), (0.20, -0.06, 0.128), (0.12, -0.44, 0.115), (0.80, 0.42, 0.030), (0.82, -0.42, 0.035), (-0.44, 0.40, 0.030), (-0.05, -0.20, 0.112), (0.70, 0.38, 0.03), (-0.62, -0.30, 0.112)]
    n.mesh("chip", "concrete", chip, *[move(*p) @ turn("z", rng.uniform(0, 360)) @ turn("x", rng.uniform(0, 360)) @ np.diag([k, k * 0.8, k * 0.6, 1]) for p, k in zip(spots, rng.uniform(0.020, 0.058, len(spots)))], alone=True)
    # Bars that ran up through the cores, now bent.
    rods = [[(-0.80, 0.30, 0.040), (-0.80, 0.54, 0.045), (-0.77, 0.64, 0.090), (-0.66, 0.70, 0.150)], [(-0.02, 0.35, 0.040), (-0.02, 0.55, 0.042), (-0.05, 0.66, 0.030), (-0.17, 0.75, 0.008)], [(0.42, 0.30, 0.120), (0.42, 0.52, 0.125), (0.47, 0.62, 0.190), (0.60, 0.66, 0.225)], [(-0.02, 0.02, 0.042), (0.12, 0.01, 0.052), (0.28, 0.02, 0.070), (0.45, 0.02, 0.080)], [(-0.42, -0.40, 0.040), (-0.42, -0.55, 0.036), (-0.36, -0.66, 0.020), (-0.24, -0.72, 0.006)]]
    for k, way in enumerate(rods):
        n.mesh(f"rod {k}", "rust", tube(curve(way, 7), 0.0065, 5))
    return m


def lump(seed, count=3):
    """A splinter about 1 in radius."""
    a = np.linspace(-1, 1, count)
    x, y, z = (k.ravel() for k in np.meshgrid(a, a, a, indexing="ij"))
    from scipy.spatial import ConvexHull

    p = np.stack([x, y, z], 1)
    p = p[np.abs(p).max(1) > 0.9]
    p = p / np.linalg.norm(p, axis=1)[:, None] * (0.75 + 0.5 * np.random.default_rng(seed).random(len(p)))[:, None]
    hull = ConvexHull(p)
    t = hull.simplices.copy()
    out = np.einsum("ij,ij->i", np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]), p[t].mean(1)) < 0
    t[out] = t[out][:, ::-1]
    used, t = np.unique(t, return_inverse=True)
    return finish(p[used], t.reshape(-1, 3), 25)


def wall_paint(c):
    parts = c.on("piece *", "half block", "chip")
    clad(c, parts, "concrete_wall_008", 1.1, 0.0004, tone="#7f7d75", keep=1.5)
    c.high[parts] += 0.0011 * (speck(c.at[parts], 0.0045, 3) - 0.4)
    c.rgb[parts] *= (0.80 + 0.40 * speck(c.at[parts], 0.0045, 3))[:, None]
    for name in ("piece left", "piece right", "half block"):
        i = c.on(name)
        back = np.linalg.inv(c.pose(name))
        p, m = back[:3, :3] @ c.at[i].T + back[:3, 3:], back[:3, :3] @ c.normal[i].T
        x, y = _cell(p)
        joint = np.maximum(np.abs(x) - 0.1935, np.abs(y) - 0.0935)
        face = np.abs(m[2]) > 0.7
        row = np.round(p[:2] / PITCH[:, None])
        tone = np.sin(row[0] * 12.9898 + row[1] * 78.233) * 43758.5453
        c.rgb[i] *= (1 + 0.34 * ((tone - np.floor(tone)) - 0.5) * face)[:, None]
        age.stain(c, i, "#a09d92", c._step(-joint - 0.001) * face * 0.70, 0.95)
        c.high[i] -= (0.0040 * c._step(-joint) * face).astype(np.float32)
        # The wall used to stand along y: rain ran that way, algae sat near its foot, soot at its head.
        old = np.stack([p[0], p[2] * 0.4, p[1] * 0.10], 1).astype(np.float32)
        streak = np.clip((cloud(old, 0.05, 11) - 0.45) / 0.3, 0, 1)
        age.stain(c, i, "#3b3b36", streak * face * np.clip(0.50 + p[1] * 0.7, 0.15, 0.85), 0.95)
        age.stain(c, i, age.ALGAE, face * np.clip((-p[1] + 0.05) / 0.4, 0, 1) * np.clip(cloud(p.T.astype(np.float32), 0.07, 13) * 2 - 0.6, 0, 1) * 0.85, 0.95)
        # Fresh where it broke.
        age.stain(c, i, "#b4b1a8", ~face * (0.35 + 0.3 * speck(p.T.astype(np.float32), 0.008, 4)), 0.95)


def paint(c):
    barrier_paint(c)
    wall_paint(c)
    c.weather(0.7)
    age.spatter(c, c.on("body"), 0.34, age.MUD, 0.7)
    age.runs(c, c.on("body"), age.SOOT, 0.03, 0.4, 0.22, 0.30)
    age.film(c, c.on("body"), amount=0.30, up=0.7)
    broken = c.on("piece *", "half block", "chip")
    age.film(c, broken, "#8a7f6b", 0.45, up=0.7)
    age.spatter(c, broken, 0.06, age.MUD, 0.8)
