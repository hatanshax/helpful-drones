"""What a house was made of: a broken plank, a sheet of corrugated iron, a heap of roof tiles."""

import numpy as np

import age
from kit.mesh import behind, finish, lathe, loft, merge, move, plate, sheet, tube
from kit.model import Model, turn
from kit.noise import cloud
from photo import clad

SIZE = 1024


def build():
    return [plank(), iron(), tiles()]


def paint(c):
    plank_paint(c)
    iron_paint(c)
    tiles_paint(c)
    c.weather(0.6)
    age.film(c, c.on("tile*", "earth"), "#8c8069", 0.34, up=0.7)


def slab(p, thick, limit=40.0):
    """A bent sheet with real edges, from points p[rows, columns, 3] on its upper side."""
    p = np.asarray(p, float)
    r, k, _ = p.shape
    n = np.cross(np.gradient(p, axis=1), np.gradient(p, axis=0))
    n /= np.linalg.norm(n, axis=2)[..., None]
    v = np.r_[p.reshape(-1, 3), (p - n * thick).reshape(-1, 3)]
    at = lambda i, j: i * k + j
    quads = [(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)) for i in range(r - 1) for j in range(k - 1)]
    rim = [at(0, j) for j in range(k)] + [at(i, k - 1) for i in range(1, r)] + [at(r - 1, j) for j in range(k - 2, -1, -1)] + [at(i, 0) for i in range(r - 2, 0, -1)]
    m = r * k
    all_ = [t for a, b, c, d in quads for t in ((a, b, c), (a, c, d), (a + m, c + m, b + m), (a + m, d + m, c + m))]
    for a, b in zip(rim, rim[1:] + rim[:1]):
        all_ += [(a, a + m, b + m), (a, b + m, b)]
    return finish(v, np.array(all_), limit, 60)


# Timber, iron, tiles ------------------------------------------------------------------------------------------------------------------


def plank():
    m = Model("plank")
    n = m.node("plank")
    whole = [(-0.900, -0.052), (0.600, -0.053), (0.735, -0.045), (0.660, -0.036), (0.905, -0.026), (0.700, -0.010), (0.790, 0.002), (0.640, 0.012), (0.860, 0.030), (0.690, 0.040), (0.770, 0.052), (-0.875, 0.053), (-0.868, 0.020), (-0.905, 0.008)]
    n.mesh("plank", "wood", plate(whole, 0.0, 0.027, bevel=0.002))
    nail = merge([tube([(0, 0, -0.012), (0, 0, 0.022), (0.006, 0.002, 0.040), (0.016, 0.004, 0.052)], 0.0019, 4), lathe([(0.0045, 0.0), (0.0045, 0.002), (0, 0.002)], 6).moved(move(0, 0, -0.014))])
    n.mesh("nail", "rust", nail, move(-0.820, -0.022, 0.027), move(-0.815, 0.024, 0.027) @ turn("z", 130), move(-0.050, 0.004, 0.027) @ turn("z", 60))
    return m


def plank_paint(c):
    i = c.on("plank")
    clad(c, i, "old_planks_02", 1.6, 0.0008, "box", quarters=1, tone="#7d6248", keep=1.0)
    end = np.clip((c.at[i, 0] - 0.60 + 0.10 * cloud(c.at[i] * np.float32([0.1, 1, 1]), 0.02, 3)) / 0.05, 0, 1)
    age.stain(c, i, "#c39a62", end * 0.75, 0.95)
    c.rgb[i] *= (1 + end * (0.8 * cloud(c.at[i] * np.float32([0.05, 1, 1]), 0.010, 4) - 0.4))[:, None]
    age.stain(c, i, "#3a2f26", np.clip((cloud(c.at[i] * np.float32([0.05, 1, 1]), 0.012, 7) - 0.74) / 0.08, 0, 1) * 0.6, 0.95)


WAVE = 0.0762


def iron():
    m = Model("sheet_metal")
    n = m.node("sheet_metal")
    y = np.linspace(-0.3429, 0.3429, 28)
    rows = []
    for x in (-0.90, -0.62, -0.30, 0.05, 0.34, 0.62, 0.90):
        lift = 0.014 + 0.30 * np.clip((x + 0.05 + 0.55 * y) / 0.95, 0, 1) ** 1.8 + 0.055 * np.exp(-(((x + 0.32) / 0.16) ** 2)) * np.clip(1.2 - np.abs(y) * 2, 0, 1)
        rows.append(np.stack([np.full(28, x) - 0.35 * lift * (x > 0.3), y * (1 - 0.10 * (x > 0.6)), lift + 0.0085 * np.cos(y / WAVE * 2 * np.pi)], 1))
    p = np.array(rows).transpose(1, 0, 2)
    run = np.linspace(0, 1.8, 7)
    skin = sheet(p, run[None], (np.arange(28) * 0.0262)[:, None], limit=70)
    n.mesh("iron", "rust", skin, weight=0.9)
    n.mesh("iron back", "rust", behind(skin, 0.0025), weight=0.7)
    return m


def iron_paint(c):
    # The photograph has 61 ribs and is laid so that they fall on ours, whose arc is three steps of 0.0262.
    for name in ("iron", "iron back"):
        clad(c, c.on(name), "rusty_corrugated_iron", 61 * 0.0786, 0.0003, "grain", quarters=1, shift=(-0.0116, 0.0), tone="#54321f", keep=0.75)
    along = np.float32([0.20, 1, 1])
    # The underside is still zinc, except where water stood.
    i = c.on("iron back")
    v = 0.6 * cloud(c.at[i] * along, 0.07, 33) + 0.4 * cloud(c.at[i] * along, 0.018, 34) - 0.35 * np.clip(np.abs(c.at[i, 1]) / 0.34 - 0.6, 0, 1)
    age.stain(c, i, "#8d9392", np.clip((v - 0.34) / 0.10, 0, 1) * 0.9, 0.55, 0.35)
    # The upper side was once painted blue; it wears off the ribs, from the edges and downhill of the nails.
    i = c.on("iron")
    p, holes = c.at[i], [(x, k * WAVE) for x in (-0.80, 0.0, 0.80) for k in range(-4, 5, 2)]
    v = 0.45 * cloud(p * along, 0.10, 31) + 0.30 * cloud(p * along, 0.022, 32) + 0.25 * cloud(p, 0.30, 30) - 0.05 * np.cos(p[:, 1] / WAVE * 2 * np.pi)
    v -= 0.30 * np.clip((np.abs(p[:, 0]) - 0.70) / 0.2, 0, 1) + 0.12 * np.clip((np.abs(p[:, 1]) - 0.28) / 0.06, 0, 1)
    for x, y in holes:
        down = x - p[:, 0]
        v -= 0.40 * np.exp(-(((p[:, 1] - y) / 0.011) ** 2)) * np.where(down > 0, np.exp(-down / 0.16), np.exp(-((down / 0.012) ** 2)))
    age.stain(c, i, "#65452f", np.clip((v - 0.30) / 0.10, 0, 1) * 0.6, 0.85)
    age.stain(c, i, "#466675", np.clip((v - 0.37) / 0.05, 0, 1) * 0.94, 0.55)
    age.stain(c, i, "#7d9197", np.clip((cloud(p * along, 0.05, 35) - 0.45) / 0.35, 0, 1) * np.clip((v - 0.40) / 0.05, 0, 1) * 0.45, 0.7)
    for x, y in holes:
        c.pierce(i, c._step(np.hypot(p[:, 0] - x, p[:, 1] - y) - 0.0035), 0.0005)


def tiles():
    m = Model("tile_pile")
    n = m.node("tile_pile")
    rng = np.random.default_rng(9)
    u = np.array([0, 0.24, 0.46, 0.64, 0.82, 1.0])
    wave = lambda q: 0.034 * np.cos((q - 0.80) * 2 * np.pi * 0.95)
    def tile(lo, hi, u=u):
        lo, hi = np.broadcast_to(lo, len(u)), np.broadcast_to(hi, len(u))
        return slab([[(0.150 - 0.300 * b, 0.155 - 0.310 * a, wave(a)) for a, b in zip(u, k)] for k in (lo, hi)][::-1], 0.016)
    kinds = [("tile", tile(0.0, 1.0)), ("tile half", tile(0.0, np.array([0.62, 0.50, 0.58, 0.40, 0.47, 0.35]))), ("tile end", tile(np.array([0.45, 0.60, 0.52, 0.70, 0.55, 0.66]), 1.0)), ("tile shard", tile(np.array([0.2, 0.32, 0.45]), np.array([0.62, 0.80, 0.66]), u[2:5]))]
    n.mesh("earth", "concrete", _mound(rng), weight=0.7)
    place = {name: [] for name, _ in kinds}
    count = 36
    for k in range(count):
        name = kinds[rng.choice(4, p=[0.40, 0.26, 0.20, 0.14])][0]
        r, a = np.sqrt((k + 0.5) / count) * 0.60, k * 2.39996 + rng.normal(0, 0.2)
        x, y = r * np.cos(a), 0.86 * r * np.sin(a)
        z = 0.235 * (1 - (r / 0.66) ** 2) + 0.030
        slope = np.degrees(np.arctan(0.9 * r))
        tilt = turn("z", np.degrees(a)) @ turn("y", slope + rng.normal(0, 9)) @ turn("x", rng.normal(0, 9)) @ turn("z", rng.uniform(0, 360))
        if rng.random() < 0.22:
            tilt = tilt @ turn("x", 180)
        place[name].append(move(x, y, z) @ tilt)
    for name, mesh in kinds:
        n.mesh(name, "charcoal", mesh, *place[name], alone=True)
    return m


def _mound(rng):
    rings = []
    for r, z in ((0.62, -0.01), (0.50, 0.075), (0.30, 0.175), (0.10, 0.220)):
        a = np.linspace(0, 2 * np.pi, 12, endpoint=False)
        w = r * rng.uniform(0.88, 1.08, 12)
        rings.append(np.stack([w * np.cos(a), 0.86 * w * np.sin(a), z + rng.uniform(-0.012, 0.012, 12)], 1))
    return loft(rings, start=False, limit=60)


def tiles_paint(c):
    rng = np.random.default_rng(3)
    for name in ("tile", "tile half", "tile end", "tile shard"):
        i = c.on(name)
        clad(c, i, "concrete_wall_008", 0.7, 0.0003, "box", shift=tuple(rng.random(2)), tone=rng.choice(["#3e4145", "#35383c", "#484b4e"]), keep=1.1, rough=-0.30)
        c.metal[i] = 0.15
        # Baked clay shows where it broke.
        back = np.linalg.inv(c.pose(name)).astype(np.float32)
        side = np.abs(c.normal[i] @ back[:3, :3].T)[:, 0] > 0.75
        age.stain(c, i, "#8f8a82", side * 0.9, 0.95)
        age.moss(c, i, 0.25, up=0.2, strength=0.4)
    i = c.on("earth")
    clad(c, i, "concrete_debris", 1.0, 0.004, "box", tone="#8b7a62", keep=1.1)
