"""Television, refrigerator and chest of drawers; their fronts face +x."""

import numpy as np

import age
from fish_crates import heap
from kit import art
from kit.mesh import box, curve, fillet, merge, move, plate, tube
from kit.model import Model
from kit.noise import cloud
from kit.paint import Frame, rect
from photo import clad
from pictures import Picture
from rooms import dust

SIZE = 1024


def build():
    return [television(), fridge(), drawers()]


def paint(c):
    television_paint(c)
    fridge_paint(c)
    drawers_paint(c)
    c.weather(0.6)
    dust(c, "fridge*", "chest*", "drawer*", "clothes", amount=0.32)
    dust(c, "tv*", amount=0.12)


# Television, 43 inches --------------------------------------------------------------------------------------------------------


def television():
    m = Model("television")
    n = m.node("television")
    case = box(0.034, 0.968, 0.566, 0.004)
    front = case.n[:, :, 0].min(1) > 0.99
    n.mesh("tv screen", "black", case.only(front), move(0, 0, 0.345), weight=2.6)
    n.mesh("tv case", "black", case.only(~front), move(0, 0, 0.345), weight=0.8)
    n.mesh("tv back", "black", box(0.034, 0.560, 0.330, 0.010).open((1, 0, 0)), move(-0.030, 0, 0.270), weight=0.8)
    n.mesh("tv neck", "black", box(0.034, 0.110, 0.075, 0.006), move(-0.010, 0, 0.045))
    foot = fillet([(-0.120, -0.240), (0.120, -0.240), (0.120, 0.240), (-0.120, 0.240)], 0.05, 3)
    n.mesh("tv foot", "black", plate(foot, 0, 0.014, bevel=0.003))
    return m


def television_paint(c):
    f = Frame((0.017, 0, 0.349), (0, 1, 0), (0, 0, 1))
    c.fill(f, rect(0.950, 0.536, 0.003), (0.5, 0.3), "visor", "tv screen", near=0.004)
    c.print(art.words("MINASE", 0.011, "#a9adae", "bd", 0.1), Frame((0.017, 0, 0.071), (0, 1, 0), (0, 0, 1)), "tv screen", near=0.004)
    c.print(struck(0.950, 0.536, (0.180, -0.070), 4), f, "tv screen", near=0.004, worn=0, film=0, rough=0.3)


def struck(w, h, hit, seed):
    """A pane that something hit: hair cracks run out, fork and are joined by chords, fewer of them farther out."""
    p, rng, hit = Picture(w, h, 3000), np.random.default_rng(seed), np.array(hit)
    glint = lambda: (206, 213, 216, int(rng.uniform(70, 225)))

    def crack(at, way, long, wide, forks):
        gone, path = 0.0, [at]
        while gone < long and np.all(np.abs(at) < (w / 2, h / 2)):
            step = rng.uniform(0.010, 0.026)
            way += rng.normal(0, 0.055)
            at, gone = at + step * np.array([np.cos(way), np.sin(way)]), gone + step
            path.append(at)
            p.line(path[-2:], glint(), wide * (1 - 0.6 * gone / long))
            if forks and rng.random() < 0.10:
                crack(at, way + rng.choice([-1, 1]) * rng.uniform(0.25, 0.6), rng.uniform(0.2, 0.6) * (long - gone), wide * 0.7, forks - 1)
        return np.array(path)

    count = 17
    ways = np.linspace(0, 2 * np.pi, count, endpoint=False) + rng.uniform(-0.14, 0.14, count)
    rays = [crack(hit, a, rng.choice([0.10, 0.22, 0.45, 0.8], p=[0.25, 0.3, 0.25, 0.2]), 0.0013, 2) for a in ways]
    for r, share in ((0.014, 0.95), (0.026, 0.85), (0.043, 0.6), (0.070, 0.4), (0.115, 0.25), (0.19, 0.15)):
        for one, two in zip(rays, rays[1:] + rays[:1]):
            ends = [ray[np.abs(np.hypot(*(ray - hit).T) - r * rng.uniform(0.85, 1.15)).argmin()] for ray in (one, two)]
            if rng.random() < share and all(np.hypot(*(e - hit)) > 0.6 * r for e in ends):
                p.line([ends[0], (ends[0] + ends[1]) / 2 + rng.normal(0, 0.06 * r, 2), ends[1]], glint(), 0.0009)
    # Crushed glass round the blow.
    for _ in range(70):
        at, size = hit + rng.normal(0, 0.007, 2), rng.uniform(0.0008, 0.0034)
        p.area(at + size * rng.normal(0, 1, (3, 2)), (*[int(rng.uniform(120, 235))] * 3, int(rng.uniform(60, 200))))
    return p


# Refrigerator, 0.65 x 0.60 x 1.72 -----------------------------------------------------------------------------------------------

DOORS = ((0.030, 0.395), (0.405, 0.330), (0.745, 0.115), (0.870, 0.830))  # foot and height of each


def fridge():
    m = Model("fridge")
    n = m.node("fridge")
    n.mesh("fridge body", "grey", box(0.560, 0.598, 1.690, 0.006), move(-0.035, 0, 0.870), weight=0.75)
    n.mesh("fridge plinth", "black", box(0.540, 0.570, 0.030, 0), move(-0.035, 0, 0.015), weight=0.5)
    for k, (z, h) in enumerate(DOORS):
        n.mesh(f"fridge door {k}", "enamel", box(0.062, 0.598, h, 0.009), move(0.283, 0, z + h / 2), weight=1.15)
    return m


def fridge_paint(c):
    body = c.on("fridge body", "fridge door *")
    age.stain(c, body, "#cfd0cc", np.ones(len(body), np.float32), 0.28)
    f = lambda y, z: Frame((0.314, y, z), (0, 1, 0), (0, 0, 1))
    for k, (z, h) in enumerate(DOORS):
        name = f"fridge door {k}"
        grip = (0, z + 0.020) if k == 3 else (0, z + h - 0.018)
        c.fill(f(*grip), rect(0.560, 0.018, 0.006), (0.3, 0.02), "charcoal", name, near=0.012)
        c.press(f(*grip), rect(0.560, 0.018, 0.006), (0.3, 0.02), name, near=0.012, depth=0.006)
    c.print(art.words("MINASE", 0.014, "#6d7376", "bd", 0.12), f(-0.225, 1.645), "fridge door 3", near=0.01)
    c.print(art.words("401L  冷凍冷蔵庫", 0.0085, "#6d7376", "ja"), f(-0.205, 1.622), "fridge door 3", near=0.01)
    # Notes under magnets.
    month = Picture(0.150, 0.190, 2400, "#f3f1ea")
    month.area([(-0.075, 0.060), (0.075, 0.060), (0.075, 0.095), (-0.075, 0.095)], "#2b6a8f").put(art.words("10 月", 0.018, "#ffffff", "tx", 0.1), 0, 0.078)
    for k in range(31):
        r, q = divmod(k + 3, 7)
        month.put(art.words(str(k + 1), 0.0095, "#b3221a" if q == 0 else "#1c1e20", "bd"), -0.060 + 0.020 * q, 0.042 - 0.024 * r)
    c.print(month, f(-0.120, 1.330).roll(-1.5), "fridge door 3", near=0.01, worn=0.02, rough=0.8)
    note = Picture(0.120, 0.090, 2400, "#f5e88c")
    note.put(art.words("ゴミの日", 0.016, "#22303c", "tx"), 0, 0.026).put(art.words("月・木 もえる", 0.011, "#22303c", "ja"), 0, 0.002).put(art.words("水 プラ", 0.011, "#22303c", "ja"), 0, -0.020)
    c.print(note, f(0.110, 1.380).roll(3), "fridge door 3", near=0.01, worn=0.02, rough=0.8)
    plan = Picture(0.200, 0.150, 2400, "#e9efe6")
    plan.area([(-0.10, 0.045), (0.10, 0.045), (0.10, 0.075), (-0.10, 0.075)], "#0b7a4b").put(art.words("わが家の避難計画", 0.0150, "#ffffff", "tx"), 0, 0.060)
    plan.line([(-0.08, -0.05), (-0.04, -0.01), (0.00, -0.02), (0.04, 0.02), (0.075, 0.018)], "#d9480a", 0.004).oval(0.075, 0.018, 0.008, 0.008, "#0b7a4b").put(art.words("家", 0.013, "#1c1e20", "tx"), -0.085, -0.032).put(art.words("小学校", 0.012, "#1c1e20", "tx"), 0.068, -0.004)
    c.print(plan, f(0.090, 1.180).roll(-2), "fridge door 3", near=0.01, worn=0.02, rough=0.8)
    for y, z, code in ((-0.120, 1.418, "#b3221a"), (0.110, 1.416, "#1d4f9c"), (0.020, 1.246, "#1c1e20"), (0.165, 1.240, "#d9a514")):
        c.tint(f(y, z), lambda s, t: np.hypot(s, t) - 0.010, (0.015, 0.015), code, "fridge door 3", near=0.01)


# Chest of drawers, 0.43 x 0.92 x 1.12 ----------------------------------------------------------------------------------------------

FRONTS = ((0.075, 0.245, 0.0), (0.330, 0.245, 0.0), (0.585, 0.245, 0.215), (0.840, 0.215, 0.0))  # foot, height, how far it is open


def drawers():
    m = Model("drawers")
    n = m.node("drawers")
    n.mesh("chest", "wood", box(0.410, 0.920, 1.045, 0.004), move(-0.010, 0, 0.5925))
    n.mesh("chest top", "wood", box(0.440, 0.950, 0.026, 0.005), move(0, 0, 1.107))
    n.mesh("chest foot", "wood", box(0.400, 0.900, 0.070, 0.004), move(-0.015, 0, 0.035), weight=0.7)
    pulls = []
    for k, (z, h, out) in enumerate(FRONTS):
        halves = ((-0.223, 0.438), (0.223, 0.438)) if k == 3 else ((0, 0.884),)
        for j, (y, w) in enumerate(halves):
            n.mesh(f"drawer {k}{j}", "wood", box(0.022, w, h, 0.004), move(0.203 + out, y, z + h / 2), weight=1.1)
            pulls += [move(0.214 + out, q, z + h / 2) for q in ([y] if k == 3 else [y - 0.25, y + 0.25])]
        if out:
            n.mesh("drawer inside", "wood", merge([box(out, 0.012, 0.150, 0).moved(move(0.200 + out / 2, s * 0.425, z + 0.095)) for s in (1, -1)] + [box(out, 0.840, 0.008, 0).moved(move(0.200 + out / 2, 0, z + 0.030))]), weight=0.6)
            n.mesh("clothes", "cloth", heap(0.110, 0.400, 0.0, 0.150, 9, 4), move(0.203 + out / 2 - 0.004, 0, z + 0.036))
    ring = tube(curve([(0.0, -0.050, 0.012), (0.012, -0.046, 0.000), (0.016, 0.0, -0.030), (0.012, 0.046, 0.000), (0.0, 0.050, 0.012)], 6), 0.0045, 4, caps=False)
    n.mesh("pull", "black", merge([ring, *[box(0.004, 0.030, 0.034, 0).open((-1, 0, 0)).moved(move(0.001, y, 0.012)) for y in (-0.050, 0.050)]]), *pulls, alone=True)
    return m


def drawers_paint(c):
    i = c.on("chest*", "drawer *")
    clad(c, i, "hinoki_planks", 1.1, 0.0002, "box", quarters=1, tone="#84532f", keep=0.9, rough=-0.20)
    inside = c.on("drawer inside")
    clad(c, inside, "plywood", 0.8, 0.0001, "box", tone="#b59668", keep=0.8)
    i = c.on("clothes")
    band = np.clip(np.floor((c.at[i, 1] + 0.40 + 0.02 * np.sin(c.at[i, 0] * 40)) / 0.135), 0, 5).astype(int)
    for k, code in enumerate(("#c9c3b5", "#3c5a7d", "#9a3f3a", "#d8d5cc", "#5f6f58", "#2a2c31")):
        age.stain(c, i, code, (band == k) * 1.0, 0.95)
    c.high[i] += (0.004 * cloud(c.at[i], 0.05, 5)).astype(np.float32)
