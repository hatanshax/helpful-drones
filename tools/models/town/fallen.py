"""What the storm laid across the road: a tree trunk, 6.4 m long, and a broken utility pole, 9.6 m long. Both lie along x."""

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components

import age
import poles
from kit.field import Field, bar, evaluate
from kit.mesh import curve, loft, move, tube
from kit.model import Model, turn
from kit.noise import cloud, speck
from photo import clad

SIZE = 1024


def build():
    return [trunk(), pole()]


# Tree trunk ------------------------------------------------------------------------------------------------------------

SPINE = [(-3.02, 0.0, 0.215, 0.235), (-2.55, 0.01, 0.210, 0.205), (-1.40, 0.035, 0.205, 0.195), (0.10, -0.030, 0.200, 0.188), (1.70, 0.030, 0.190, 0.170), (3.40, -0.010, 0.180, 0.148)]
# Where the roots end, their radius at the trunk, how far they sag on the way.
ROOTS = [
    ((0.02, 0.70, 0.22), 0.080, 0.05), ((-0.10, 0.46, 0.52), 0.060, 0.02), ((-0.02, 0.20, 0.80), 0.085, -0.04), ((-0.16, -0.12, 0.60), 0.050, 0.03), ((0.04, -0.52, 0.70), 0.078, 0.06),
    ((-0.12, -0.40, 0.36), 0.052, -0.02), ((0.06, -0.74, 0.20), 0.070, 0.04), ((-0.10, -0.42, 0.02), 0.066, -0.03), ((-0.14, 0.36, 0.03), 0.074, 0.0), ((-0.18, 0.12, 0.30), 0.090, 0.0), ((-0.16, 0.02, 0.05), 0.070, 0.0),
]
LIMBS = [(-1.75, 62, 0.30, 0.046), (-0.95, 150, 0.17, 0.040), (-0.35, 20, 0.42, 0.050), (0.55, 118, 0.24, 0.036), (1.25, -8, 0.20, 0.034), (1.80, 75, 0.46, 0.038), (2.40, 165, 0.26, 0.030)]


def trunk():
    m = Model("tree_trunk")
    n = m.node("tree_trunk")
    wood = bar(SPINE[0][:3], SPINE[1][:3], SPINE[0][3], SPINE[1][3])
    for a, b in zip(SPINE[1:], SPINE[2:]):
        wood = wood.join(bar(a[:3], b[:3], a[3], b[3]), 0.05)
    for (dx, y, z), r, sag in ROOTS:
        # Out from the heart and then back, as roots grow down from a standing tree.
        knee = (-2.90 + dx * 0.4, y * 0.50, 0.215 + (z - 0.215) * 0.55 + sag)
        wrist = (-3.02 + dx * 0.8, y * 0.80, 0.215 + (z - 0.215) * 0.86 + sag * 0.6)
        wood = wood.join(bar((-2.74, y * 0.12, 0.215 + (z - 0.215) * 0.15), knee, r * 1.35, r), 0.08).join(bar(knee, wrist, r, r * 0.62), 0.03).join(bar(wrist, (-3.06 + dx, y, z), r * 0.62, r * 0.30), 0.02)
    for x, a, long, r in LIMBS:
        a = np.radians(a)
        foot = np.array([x, 0.0, 0.20])
        wood = wood.join(bar(foot, foot + [long * 0.55 + 0.1, (long + 0.18) * np.cos(a), (long + 0.18) * np.sin(a)], r * 1.35, r * 0.85), 0.035)
    # Bark swells and shrinks; both ends are torn, fibre by fibre.
    def f(p):
        d = evaluate(wood, p)
        i = np.flatnonzero(np.abs(d) < 0.05)
        q = p[:, i].T.astype(np.float32)
        d[i] += 0.022 * (cloud(q * np.float32([0.45, 1, 1]), 0.12, 2) - 0.5) + 0.008 * (cloud(q * np.float32([0.3, 1, 1]), 0.035, 3) - 0.5)
        i = np.flatnonzero((d < 0.05) & ((p[0] > 2.80) | (p[0] < -2.75)))
        q = p[:, i].T.astype(np.float32) * np.float32([0.08, 1, 1])
        fibre = 0.35 * cloud(q, 0.035, 4) + 1.2 * cloud(q, 0.10, 5)
        d[i] = np.maximum(d[i], np.maximum(p[0, i] - 2.86 - 0.36 * fibre, -2.97 - 0.16 * fibre - p[0, i]))
        return d

    n.solid("trunk", "wood", Field(f), 1300, step=0.012, reach=3.6, bend=70)
    n.parts[-1].mesh = whole(n.parts[-1].mesh)
    # Thin roots that held on to the soil.
    rng = np.random.default_rng(5)
    for k, ((dx, y, z), r, sag) in enumerate(ROOTS[:8]):
        foot = np.array([-2.98 + dx * 0.7, y * 0.72, 0.215 + (z - 0.215) * 0.80 + sag * 0.7])
        way = foot + np.cumsum(np.r_[[[0, 0, 0]], rng.normal([-0.075, 0.03 * np.sign(y), -0.035], 0.030, (4, 3))], 0)
        n.mesh(f"root {k}", "wood", tube(way, np.linspace(0.013, 0.003, 5), 4, caps=False), weight=0.8)
    return m


def whole(mesh):
    """Without the splinters that hang in the air."""
    link = np.r_[mesh.t[:, [0, 1]], mesh.t[:, [1, 2]]]
    piece = connected_components(coo_matrix((np.ones(len(link)), link.T), (len(mesh.v),) * 2), directed=False)[1][mesh.t[:, 0]]
    return mesh.only(piece == np.bincount(piece).argmax())


def trunk_paint(c):
    i = c.on("trunk", "root *")
    p, m = c.at[i], c.normal[i]
    spine = np.array(SPINE)
    y, z, r = (np.interp(p[:, 0], spine[:, 0], spine[:, k]) for k in (1, 2, 3))
    out = np.hypot(p[:, 1] - y, p[:, 2] - z)
    c.grain[i] = np.stack([np.arctan2(p[:, 2] - z, p[:, 1] - y) * 0.19 + 0.02 * cloud(p, 0.2, 6), p[:, 0]], 1)
    clad(c, i, "fir_tree_01/fir_tree_01_bark", 1.19, 0.010, "grain", tone="#5a4a3b", keep=1.7)
    root = np.clip((-2.72 - p[:, 0]) / 0.25, 0, 1)
    clad(c, i, "fir_tree_01/fir_tree_01_bark", 0.8, 0.006, "box", quarters=1, tone="#4a3a2c", keep=0.9, share=root * np.clip((out - r) / 0.04, 0, 1))
    # Torn wood: pale and stringy, a little red towards the heart.
    fibre = cloud(p * np.float32([0.05, 1, 1]), 0.012, 21)
    torn = np.clip(((m[:, 0] > 0.35) & (p[:, 0] > 2.80)) * 1.0 + ((m[:, 0] < -0.35) & (p[:, 0] < -2.85) & (out < 0.16)) * 0.8, 0, 1)
    age.stain(c, i, "#b48f60", torn, 0.9)
    c.rgb[i] *= (1 + torn * (0.9 * fibre - 0.5))[:, None]
    # Stumps of limbs, sawn or broken.
    for x, a, long, w in LIMBS:
        a = np.radians(a)
        way = np.array([long * 0.55 + 0.1, (long + 0.18) * np.cos(a), (long + 0.18) * np.sin(a)])
        q = p - np.array([x, 0.0, 0.20]) - way
        way = way / np.linalg.norm(way)
        age.stain(c, i, "#a98a63", ((np.linalg.norm(q, axis=1) < w * 1.1) & (m @ way > 0.75)) * 0.85, 0.9)
    age.moss(c, i, 0.42, "#4c5a2c", up=0.75, strength=0.65)
    age.stain(c, i, "#6b5640", root * (0.25 + 0.75 * cloud(p, 0.06, 23)) * 0.8, 0.95)


# Broken pole ------------------------------------------------------------------------------------------------------------

BREAK = 5.62  # height at which it broke, measured on the standing pole
LIE = turn("y", 90) @ turn("z", 180)  # its foot at -x, the side with the number plate up
LOWER = move(-4.80, 0, 0.178) @ turn("y", 0.35) @ LIE
UPPER = move(-4.80 + BREAK + 0.10, 0.085, 0.128) @ turn("z", 3.0) @ turn("y", -1.15) @ LIE @ move(0, 0, -BREAK)


def pole():
    m = Model("fallen_pole")
    n = m.node("fallen_pole")
    low, high = n.many(LOWER), n.many(UPPER)
    low.mesh("shaft foot", "concrete", stump(0.0, BREAK, 3))
    high.mesh("shaft", "concrete", stump(BREAK, poles.TOP, 7))
    poles.guard(low)
    poles.bolts(low, 88)
    poles.crossarms(high)
    poles.racks(high)
    strands(low, 0.0, -1, 11)
    strands(low, BREAK, 1, 12)
    strands(high, BREAK, -1, 13)
    # Wires that tore off a few metres on.
    at = lambda *p: (UPPER @ [*p, 1])[:3]
    a, b, c_, d = at(0.145, 0.75, poles.HIGH), at(0.145, -0.75, poles.HIGH), at(-0.145, 0.75, poles.HIGH), at(0, 0.28, 7.35)
    ways = [
        [a, a + [0.10, -0.03, -0.12], a + [0.35, -0.10, -0.26], a + [0.70, 0.10, -0.31], a + [0.95, 0.55, -0.315], a + [0.70, 0.95, -0.30]],
        [b, b + [-0.02, 0.10, -0.12], b + [-0.35, 0.22, -0.28], b + [-1.00, 0.10, -0.31], b + [-1.70, 0.42, -0.315], b + [-2.10, 0.30, -0.29]],
        [c_, c_ + [0.06, 0.05, 0.02], c_ + [0.28, 0.20, -0.04], c_ + [0.62, 0.42, -0.045], c_ + [0.80, 0.10, -0.04]],
        [d, d + [0.05, -0.10, -0.06], d + [-0.10, -0.35, -0.13], d + [-0.60, -0.50, -0.135], d + [-1.30, -0.36, -0.14], d + [-1.60, -0.55, -0.13]],
    ]
    for k, way in enumerate(ways):
        way = np.array(way)
        way[:, 2] = np.maximum(way[:, 2], 0.010)
        n.mesh(f"torn wire {k}", "cable", tube(curve(way, 12), 0.0085, 5), weight=0.7)
    return m


def stump(lo, hi, seed, sides=16):
    """A piece of the hollow shaft; where it broke the shell is jagged and one can look into it."""
    rng = np.random.default_rng(seed)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    ring = lambda r, z: np.stack([r * np.cos(a), r * np.sin(a), np.broadcast_to(z, sides)], 1)
    tear = lambda: 0.055 * np.sin(a + rng.uniform(0, 6)) + rng.uniform(-0.035, 0.035, sides)
    wall, deep = 0.046, 0.22
    rows, r = [], poles.radius
    shell = lambda z, way: [ring(r(z) - wall, z - way * deep), ring(r(z) - wall, z + tear() * 0.8 - way * 0.015), ring(r(z) - 0.004, z + (t := tear())), ring(r(z), z + t - way * 0.006)]
    rows += shell(lo, -1)
    for z in np.linspace(lo, hi, 5)[1:-1]:
        rows.append(ring(r(z), z))
    rows += shell(hi, 1)[::-1] if hi < poles.TOP - 0.01 else [ring(r(9.58), 9.58), ring(0.088, poles.TOP)]
    return loft(rows, limit=45, bend=60)


def strands(n, z, way, seed):
    """Tensioned steel wires that held the shell together, now bent."""
    rng = np.random.default_rng(seed)
    for k, a in enumerate(np.linspace(0, 360, 7, endpoint=False) + rng.uniform(-14, 14, 7)):
        r, long = float(poles.radius(z)) - 0.024, rng.uniform(0.10, 0.38)
        out = rng.uniform(-0.3, 0.9) * long
        path = [(r, 0, z - way * 0.05), (r, 0, z + way * long * 0.35), (r + out * 0.35, rng.uniform(-0.2, 0.2) * long, z + way * long * 0.75), (r + out * 0.8, rng.uniform(-0.4, 0.4) * long, z + way * long * 0.95)]
        n.mesh(f"strand {z} {way} {k}", "rust", tube(path, 0.0045, 3, caps=False), turn("z", a), weight=0.7)


def pole_paint(c):
    """Painted as it stood, by the standing pole's own painter."""
    mine = [p for node in c.atlas.model.nodes if node.name == "fallen_pole" for p in node.parts]
    names = {id(p) for p in mine}
    zone = np.array([id(p) in names for p in c.parts])
    upper = {"shaft", "arm*", "pin*", "strain*", "jumper", "rack*", "spool*", "phone*", "joint*", "drop*", "riser"}
    at, normal = c.at.copy(), c.normal.copy()
    high = np.zeros(len(at), bool)
    for name in upper:
        high[c.on(name)] = True
    on = zone[c.map.zone]
    for pose, i in ((LOWER, np.flatnonzero(on & ~high)), (UPPER, np.flatnonzero(on & high))):
        back = np.linalg.inv(pose).astype(np.float32)
        c.at[i] = at[i] @ back[:3, :3].T + back[:3, 3]
        c.normal[i] = normal[i] @ back[:3, :3].T
    poles.concrete(c)
    poles.sleeve(c)
    poles.number(c)
    c.at[:], c.normal[:] = at, normal
    # Scraped and soiled on its way down; fresh concrete and gravel where it broke.
    i = c.on("shaft", "shaft foot")
    drag = np.clip((cloud(c.at[i] * np.float32([1, 0.12, 1]), 0.03, 33) - 0.62) / 0.12, 0, 1) * np.clip(cloud(c.at[i], 0.5, 34) * 3 - 1.4, 0, 1)
    age.stain(c, i, "#c4c1b8", drag * 0.6, 0.95)
    age.stain(c, i, age.MUD, np.clip(cloud(c.at[i], 0.45, 35) * 2.6 - 1.2, 0, 1) * (0.35 + 0.5 * cloud(c.at[i], 0.05, 36)), 0.95)
    torn = np.abs(c.normal[i, 0]) > 0.5
    age.stain(c, i, "#aeaaa0", torn * 1.0, 0.95)
    c.rgb[i] *= (1 + torn * (0.8 * speck(c.at[i], 0.012, 5) - 0.45))[:, None]


def paint(c):
    trunk_paint(c)
    pole_paint(c)
    c.weather(0.8)
    fittings = c.on("arm", "step", "arm bolt", "arm stay", "pin foot", "rack", "rack arm", "phone arm", "spool clip")
    age.rust(c, fittings, 0.20, 0.04, edge=0.5)
    age.spatter(c, c.on("shaft", "shaft foot", "sleeve", "bill guard"), 0.16, age.MUD, 0.8)
    age.spatter(c, c.on("trunk", "root *"), 0.14, age.MUD, 0.7)
