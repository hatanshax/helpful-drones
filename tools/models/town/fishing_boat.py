"""A small open fishing boat with its outboard tilted up, 7.50 x 2.00, standing upright on the ground."""

import numpy as np

import age
from coach import large
from fish_crates import INK, crate, livery, twine
from kit import art
from kit.field import box as block
from kit.field import rod
from kit.mesh import box, curve, fillet, lathe, loft, look, merge, move, plate, sheet, tube
from kit.model import Model, turn
from kit.noise import cloud, speck
from kit.paint import Frame, face, rect
from sheetmetal import Line

SIZE = 1024
STERN, STEM, FLOOR, DECK, BOW = -3.20, 3.75, 0.36, 2.05, 1.90

# The boat, drawn over its length: half breadth and height of sheer and chine, height of the keel.
SHEER = Line((-3.20, 0.88), (-2.4, 0.955), (-1.0, 0.985), (0.5, 0.965), (1.8, 0.860), (2.7, 0.640), (3.3, 0.370), (3.65, 0.120), (3.75, 0.008))
EDGE = Line((-3.20, 0.76), (-2.4, 0.745), (-1.0, 0.750), (0.5, 0.795), (1.8, 0.895), (2.7, 1.015), (3.3, 1.135), (3.75, 1.260))
CHINE = Line((-3.20, 0.74), (-2.4, 0.785), (-1.0, 0.795), (0.5, 0.735), (1.8, 0.545), (2.7, 0.310), (3.3, 0.120), (3.65, 0.030), (3.75, 0.005))
TURN = Line((-3.20, 0.140), (-2.4, 0.128), (-1.0, 0.130), (0.5, 0.170), (1.8, 0.285), (2.7, 0.450), (3.3, 0.660), (3.75, 1.020))
KEEL = Line((-3.20, 0.030), (-2.4, 0.004), (-1.0, 0.000), (0.5, 0.012), (1.8, 0.075), (2.7, 0.205), (3.3, 0.445), (3.75, 0.940))


def build():
    m = Model("fishing_boat")
    n = m.node("fishing_boat")
    hull(n)
    aboard(n)
    outboard(n)
    return [m]


# The boat ------------------------------------------------------------------------------------------------------------


def side_of(x):
    """One side of a section, chine to sheer: points (y, z)."""
    b, c = np.array([CHINE.at(x), TURN.at(x)]), np.array([SHEER.at(x), EDGE.at(x)])
    # The topsides are hollow towards the bow, which throws the spray out.
    hollow = 0.10 * np.clip((x - 0.8) / 2.2, 0, 1)
    mid = b + (c - b) * [0.60 - hollow, 0.50]
    return b, mid, np.array([c[0], c[1] - 0.050]), c


def inner(x, z):
    """Half breadth inside at a height."""
    p = np.array(side_of(x))
    return max(float(np.interp(z, p[:, 1], p[:, 0])) - 0.045, 0.004)


def hull(n):
    xs = np.r_[np.linspace(STERN, 1.4, 9), np.linspace(1.9, 3.3, 6), 3.50, 3.65, STEM]
    outer, inside = [], []
    for x in xs:
        ring = [(0.0, KEEL.at(x)), *side_of(x)]
        outer.append([(x, -y, z) for y, z in ring[:0:-1]] + [(x, y, z) for y, z in ring])
    for x in np.r_[np.linspace(STERN, 1.4, 9), DECK + 0.02]:
        y, z = side_of(x)[-1]
        half_ = [(y, z), (y - 0.085, z), (y - 0.085, z - 0.040), (y - 0.050, z - 0.045), (inner(x, FLOOR), FLOOR)]
        inside.append([(x, a, b) for a, b in half_] + [(x, 0.0, FLOOR + 0.015)] + [(x, -a, b) for a, b in half_[::-1]])
    # Sides and bottom apart: keel and chine stay hard lines right up to the stem.
    skin = merge([loft([ring[a:b] for ring in outer], closed=False, limit=60) for a, b in ((0, 4), (3, 5), (4, 6), (5, 9))])
    mid = skin.v[skin.t].mean(1)
    n.mesh("hull", "white", skin.only(mid[:, 0] < BOW))
    # The bows carry the name and are drawn finer.
    n.mesh("bow left", "white", skin.only((mid[:, 0] > BOW) & (mid[:, 1] > 0)), weight=2.0)
    n.mesh("bow right", "white", skin.only((mid[:, 0] > BOW) & (mid[:, 1] < 0)), weight=2.0)
    n.mesh("inside", "white", loft(inside, closed=False, limit=38), weight=0.8)
    # Transom, low in the middle for the engine.
    pts = side_of(STERN)
    right = [(0.0, KEEL.at(STERN)), *map(tuple, pts), (0.46, pts[-1][1]), (0.38, 0.600)]
    outline = right + [(-y, z) for y, z in right[:0:-1]]
    n.mesh("transom", "white", plate(outline, STERN - 0.002, STERN + 0.062, axis="x", bevel=0.004))
    n.mesh("engine pad", "wood", box(0.030, 0.46, 0.30, 0.004), move(STERN - 0.016, 0, 0.440))
    # Rubbing strake, stem band.
    q = np.r_[np.linspace(STERN, 3.3, 15), 3.50, 3.65, STEM + 0.015]
    strake = np.stack([q, SHEER(q)[0] + 0.010, EDGE(q)[0] - 0.050], 1)
    n.mesh("strake left", "rubber", tube(strake, 0.026, 6))
    n.mesh("strake right", "rubber", tube(strake * [1, -1, 1], 0.026, 6))
    q = np.linspace(2.2, STEM, 9)
    n.mesh("stem band", "steel", tube(np.r_[np.stack([q, 0 * q, KEEL(q)[0] - 0.002], 1), [(STEM + 0.010, 0, 1.10), (STEM + 0.012, 0, 1.275)]], 0.018, 6))
    # Fore deck with its bulkhead, mooring post, fairlead.
    x = np.linspace(DECK, STEM - 0.01, 8)
    edge, high = SHEER(x)[0], EDGE(x)[0]
    rows, across = [], []
    for s, gap, drop in ((1, 0, 0), (1, 0.070, 0), (1, 0.078, 0.030), (0.5, 0.039, 0.004), (0, 0, -0.008), (-0.5, 0.039, 0.004), (-1, 0.078, 0.030), (-1, 0.070, 0), (-1, 0, 0)):
        y = s * np.maximum(edge - gap / max(abs(s), 0.5), 0.002)
        rows.append(np.stack([x, y, high - drop], 1))
        across.append(-y)
    n.mesh("fore deck", "white", sheet(np.stack(rows[::-1]), (x - DECK)[None], np.stack(across[::-1]), limit=40), weight=0.9)
    y = np.linspace(1, -1, 5)
    low, top = inner(DECK, FLOOR), SHEER.at(DECK) - 0.040
    wall = np.stack([np.stack([np.full(5, DECK + 0.006), y * low, np.full(5, FLOOR)], 1), np.stack([np.full(5, DECK + 0.006), y * top, EDGE.at(DECK) - 0.028 + 0.036 * (1 - y * y)], 1)])
    n.mesh("bulkhead", "white", sheet(wall, (-y * top)[None], np.array([[0], [0.55]])), weight=0.7)
    n.mesh("post", "wood", box(0.090, 0.090, 0.340, 0.010), move(2.95, 0, 1.190))
    n.mesh("post bar", "steel", tube([(2.95, -0.13, 1.235), (2.95, 0.13, 1.235)], 0.013, 6))
    n.mesh("fairlead", "steel", tube([(3.60, -0.075, 1.215), (3.62, -0.075, 1.300), (3.62, 0.075, 1.300), (3.60, 0.075, 1.215)], 0.012, 6))


def aboard(n):
    n.mesh("thwart", "wood", box(0.260, 2 * inner(0.30, 0.62), 0.036, 0.006), move(0.30, 0, 0.628))
    n.mesh("stern bench", "white", box(0.420, 1.500, 0.270, 0.020), move(-2.72, 0, FLOOR + 0.135), weight=0.8)
    n.mesh("hold", "white", box(1.050, 1.100, 0.230, 0.020), move(1.28, 0, FLOOR + 0.115), weight=0.8)
    # Steering stand on the right, screen and wheel.
    n.mesh("stand", "white", box(0.400, 0.560, 0.700, 0.030), move(-1.30, -0.36, FLOOR + 0.350), weight=0.8)
    n.mesh("dash", "charcoal", box(0.150, 0.500, 0.016, 0.004), move(-1.440, -0.36, FLOOR + 0.720) @ turn("y", -24), weight=1.4)
    glass = plate(fillet([(-0.250, 0.0), (0.250, 0.0), (0.210, 0.270), (-0.210, 0.270)], 0.03, 2), 0, 0.005)
    n.mesh("screen", "visor", glass, look((-1.150, -0.36, FLOOR + 0.690), (0.94, 0, 0.34)))
    a = np.linspace(0, 2 * np.pi, 13)[:-1]
    wheel = move(-1.560, -0.36, FLOOR + 0.600) @ turn("y", -68)
    n.mesh("wheel", "charcoal", tube(np.stack([0.150 * np.cos(a), 0.150 * np.sin(a), 0 * a], 1), 0.012, 5, closed=True), wheel)
    n.mesh("throttle", "black", merge([box(0.090, 0.060, 0.120, 0.010), tube([(0, 0.02, 0.05), (0.02, 0.02, 0.18)], [0.009, 0.014], 6).moved(move(0, 0.02, 0))]), move(-1.250, -0.050, FLOOR + 0.600), weight=1.2)
    n.mesh("spokes", "steel", merge([tube([(0, 0, -0.06), (0.148 * np.cos(q), 0.148 * np.sin(q), 0)], 0.007, 4) for q in (0.4, 2.5, 4.6)]), wheel)
    # Mast with its lamp and a faded flag.
    n.mesh("mast", "alu", tube([(-1.72, 0.62, FLOOR), (-1.72, 0.62, 2.20)], 0.021, 7))
    n.mesh("mast lamp", "clear lamp", lathe([(0.036, 0), (0.036, 0.075), (0.020, 0.090), (0, 0.092)], 9), move(-1.72, 0.62, 2.20))
    y = np.linspace(0, 0.42, 7)
    fold = 0.62 + 0.026 * np.sin(y * 15)
    corner = lambda side, up: np.stack([-1.745 - y, fold + side, 1.78 + 0.27 * up - 0.12 * y], 1)
    n.mesh("flag", "cloth", loft(np.stack([corner(0.002, 0), corner(-0.002, 0), corner(-0.002, 1), corner(0.002, 1)], 1), limit=50), weight=1.2)
    # Net, floats, rope, boat hook, a crate of gear.
    net(n)
    ball = lathe([(0, -0.150), (0.075, -0.130), (0.130, -0.075), (0.150, 0.0), (0.130, 0.075), (0.075, 0.130), (0.034, 0.146), (0.030, 0.180), (0, 0.182)], 12)
    n.mesh("buoy", "orange", ball, move(0.60, 0.46, 0.51) @ turn("x", 50), move(1.02, -0.30, 0.735) @ turn("x", -70), move(2.62, -0.24, 1.150) @ turn("y", 75))
    coil = merge([lathe([(r + 0.017 * np.cos(q), h + 0.017 * np.sin(q)) for q in np.linspace(-2.2, 2.2, 4)], 16, sharp=80) for r, h in ((0.215, 0.017), (0.200, 0.048), (0.180, 0.080))])
    n.mesh("coil", "rope", coil, move(2.50, 0.20, 0.985) @ turn("y", -8), weight=0.9)
    n.mesh("hook pole", "wood", tube([(-2.35, 0.80, 0.700), (1.10, 0.80, 0.735)], 0.017, 6))
    n.mesh("gear crate", "blue", crate(), move(-0.62, -0.52, FLOOR) @ turn("z", 8))


def net(n):
    """A net heaped on the floor, its line of floats over it."""
    k = 11
    a, b = np.meshgrid(np.linspace(-1, 1, k), np.linspace(-1, 1, k))
    q = np.stack([a.ravel(), b.ravel(), 0 * a.ravel()]).astype(np.float32)
    lump = (0.72 * cloud(q.T * 0.6, 0.34, 7) + 0.40 * cloud(q.T * 0.6, 0.12, 8)).reshape(k, k)
    z = np.clip(1 - np.abs(a) ** 2.6, 0, 1) * np.clip(1 - np.abs(b) ** 2.6, 0, 1)
    p = np.stack([-0.52 + 0.62 * a + 0.05 * lump, 0.36 + 0.44 * b + 0.04 * lump, FLOOR - 0.01 + z ** 0.6 * (0.12 + 0.36 * lump)], 2)
    n.mesh("net", "cloth", sheet(p, a * 0.7, b * 0.5, limit=80), weight=1.1)
    line = p[[2, 3, 5, 4, 6, 8, 7, 8, 6], [1, 2, 3, 5, 6, 5, 7, 8, 9]] + [0, 0, 0.022]
    line = curve(line, 17)
    n.mesh("float line", "rope", tube(line, 0.007, 4))
    float_ = lathe([(0, -0.045), (0.030, -0.036), (0.036, 0), (0.030, 0.036), (0, 0.045)], 7, "x")
    ways = np.gradient(line, axis=0)
    n.mesh("float", "yellow", float_, *(look(p_, w) @ turn("y", 90) for p_, w in zip(line[1::2], ways[1::2])))


def outboard(n):
    """Forty horses, tilted out of the water."""
    here = move(STERN - 0.060, 0, 0.640) @ turn("y", 24)
    cowl = block(0.200, 0.142, 0.205, 0.075).at(-0.150, 0, 0.320)
    cowl = cowl.join(block(0.130, 0.090, 0.060, 0.03).at(-0.130, 0, 0.100), 0.05)
    n.solid("cowl", "black", cowl, 420, here, step=0.007, reach=0.8, weight=1.6)
    leg = block(0.075, 0.032, 0.300, 0.028).at(-0.130, 0, -0.200).join(rod(0.050, 0.150, "x", 0.045).at(-0.135, 0, -0.470), 0.03) | block(0.150, 0.085, 0.006, 0.005).at(-0.160, 0, -0.330) | block(0.060, 0.008, 0.075, 0.007).at(-0.100, 0, -0.570)
    n.solid("leg", "black", leg, 360, here, step=0.006, reach=0.8)
    n.mesh("clamp", "charcoal", box(0.110, 0.250, 0.260, 0.012), move(STERN - 0.040, 0, 0.520))
    blade = plate([(0.020, -0.020), (0.060, -0.052), (0.120, -0.040), (0.135, 0.010), (0.100, 0.050), (0.030, 0.030)], -0.003, 0.003)
    hub = here @ move(-0.300, 0, -0.470) @ turn("y", -90)
    n.mesh("propeller", "alu", blade, *(hub @ turn("z", 120 * k) @ turn("x", 28) for k in range(3)))
    n.mesh("propeller hub", "alu", lathe([(0.040, -0.05), (0.034, 0.04), (0.014, 0.062), (0, 0.064)], 9), hub)
    n.mesh("tiller", "black", tube([(0.02, 0.06, 0.16), (0.30, 0.10, 0.20), (0.46, 0.11, 0.20)], [0.022, 0.017, 0.021], 7), here)


# Paint ---------------------------------------------------------------------------------------------------------------


def paint(c):
    boat_paint(c)
    livery(c, "gear crate", INK["blue"])
    c.weather(0.8)
    hulls = c.on("hull", "transom", "bow *")
    p = c.at[hulls]
    # Weed and slime along the waterline, scuffs from the quay, rust below the fittings.
    wet = np.exp(-(((p[:, 2] - 0.300 - 0.10 * np.clip((p[:, 0] - 1.0) / 2.5, 0, 1)) / 0.045) ** 2))
    age.stain(c, hulls, "#55603c", wet * (0.25 + 0.65 * cloud(p, 0.07, 51)), 0.9)
    age.runs(c, hulls, "#8a5a32", 0.020, 0.6, 0.12, 0.45, 52)
    scuff = np.clip((cloud(p * np.array([0.05, 1, 1], np.float32), 0.014, 53) - 0.70) / 0.08, 0, 1) * (cloud(p, 0.50, 56) > 0.45)
    age.stain(c, hulls, "#6a6862", scuff * np.clip((p[:, 2] - 0.45) / 0.2, 0, 1) * 0.35, 0.8)
    c.rough[hulls] = 0.34 + 0.30 * (c.rough[hulls] - 0.34)
    inner_ = c.on("inside", "hold", "stern bench", "stand", "fore deck", "bulkhead")
    age.film(c, inner_, "#75705f", 0.45, 54, up=0.8)
    age.runs(c, inner_, "#7a4a28", 0.018, 0.5, 0.10, 0.40, 55)


def boat_paint(c):
    i = c.on("hull", "transom", "bow *")
    p = c.at[i]
    age.stain(c, i, "#dfe2df", np.ones(len(i), np.float32), 0.30)
    line = 0.300 + 0.10 * np.clip((p[:, 0] - 1.0) / 2.5, 0, 1)
    age.stain(c, i, "#6b2a22", c._step(p[:, 2] - line), 0.75)
    edge = EDGE(p[:, 0])[0]
    age.stain(c, i, "#17559c", c._step(np.abs(p[:, 2] - edge + 0.135) - 0.042) * (np.abs(p[:, 1]) > 0.02), 0.32)
    k = c.on("inside", "hold", "stern bench", "stand", "bulkhead", "fore deck")
    age.stain(c, k, "#a9c6c4", np.ones(len(k), np.float32), 0.45)
    cap = c.on("inside")
    age.stain(c, cap, "#dfe2df", (c.normal[cap, 2] > 0.8) * (c.at[cap, 2] > 0.60) * 1.0, 0.35)
    # Non-slip patches, hatches and their lifting rings.
    floor = c.on("inside")
    q = c.at[floor]
    on = (c.normal[floor, 2] > 0.8) & (q[:, 2] < 0.40)
    c.high[floor[on]] += 0.0012 * speck(q[on], 0.006, 5)
    c.groove(floor, np.where(on, np.abs(np.abs(q[:, 0] + 1.0) - 0.42) + 10 * (np.abs(q[:, 1]) > 0.4), 1), 0.008, 0.006, 0.8)
    up = lambda x, y, z: Frame((x, y, z), (1, 0, 0), (0, 1, 0))
    c.outline(up(1.02, 0, FLOOR + 0.23), rect(0.42, 0.86, 0.03), (0.5, 0.6), "hold", near=0.03, width=0.009, depth=0.005)
    c.outline(up(1.54, 0, FLOOR + 0.23), rect(0.42, 0.86, 0.03), (0.5, 0.6), "hold", near=0.03, width=0.009, depth=0.005)
    c.outline(face("-x", 2.056, 0, 0.62), rect(0.44, 0.34, 0.03), (0.5, 0.5), "bulkhead", near=0.05, width=0.009, depth=0.005)
    c.outline(up(2.42, -0.10, 1.0), rect(0.36, 0.36, 0.04), (0.4, 0.4), "fore deck", near=0.2, width=0.009, depth=0.005)
    for name, s in (("bow left", 1), ("bow right", -1)):
        f = Frame((2.62, s * 0.6, 0.735), (-s, 0, 0.0), (0, 0, 1)).roll(-s * 9.3)
        c.print(large("第八 汐風丸", 0.130, "#16181a", "tx", 0.10), f, name, near=0.6, facing=0.1, worn=0.06)
        c.print(art.words("TS 3-1024", 0.045, "#16181a", "bd", 0.08), Frame((2.38, s * 0.6, 0.556), (-s, 0, 0.0), (0, 0, 1)).roll(-s * 8.4), name, near=0.6, facing=0.1, worn=0.06)
    i = c.on("dash")
    for y, r in ((-0.50, 0.035), (-0.41, 0.035), (-0.30, 0.050)):
        g = Frame((-1.440, y, FLOOR + 0.728), (0, 1, 0), (1, 0, 0))
        c.fill(g, lambda s, t, r=r: np.hypot(s, t) - r, (0.06, 0.06), "white", "dash", near=0.05)
        c.outline(g, lambda s, t, r=r: np.hypot(s, t) - r, (0.06, 0.06), "dash", near=0.05, width=0.004)
    i = c.on("coil", "float line")
    age.stain(c, i, "#a89a78", np.ones(len(i), np.float32), 0.9)
    c.outline(Frame((-1.501, -0.36, FLOOR + 0.330), (0, -1, 0), (0, 0, 1)), rect(0.40, 0.44, 0.03), (0.5, 0.5), "stand", near=0.02, width=0.009, depth=0.005)
    twine(c, "net", "#1f5d4c", 0.045)
    f = c.on("flag")
    age.stain(c, f, "#d9702c", np.ones(len(f), np.float32), 0.9)
    age.stain(c, f, "#e8d9c4", 0.55 * np.clip((-1.90 - c.at[f, 0]) / 0.25, 0, 1), 0.9)
    i = c.on("cowl")
    c.print(art.stack(art.words("MINASE", 0.030, "#e8e9e6", "bd", 0.1), art.words("40", 0.036, "#d9480a", "bd"), gap=0.010, align="m"), Frame((0, 0, 0), (-1, 0, 0), (0, 0, 1)).under(_cowl(1)), "cowl", near=0.05)
    c.print(art.stack(art.words("MINASE", 0.030, "#e8e9e6", "bd", 0.1), art.words("40", 0.036, "#d9480a", "bd"), gap=0.010, align="m"), Frame((0, 0, 0), (1, 0, 0), (0, 0, 1)).under(_cowl(-1)), "cowl", near=0.05)


def _cowl(s):
    return move(STERN - 0.060, 0, 0.640) @ turn("y", 24) @ move(-0.150, s * 0.142, 0.330)
