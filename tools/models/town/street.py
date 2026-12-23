"""What the town puts up along its roads: the sign of the evacuation site, a letter box, a convex mirror, a length of guard rail."""

import numpy as np

import age
from coach import large
from kit import art
from kit.mesh import behind, box, fillet, lathe, loft, merge, move, plate, sheet, tube
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame, rect
from pictures import Picture

SIZE = 1024
GREEN, WHITE, INK = "#0b7a4b", "#f4f5f1", "#17191a"


def build():
    return [sign(), letters(), mirror(), rail()]


def paint(c):
    sign_paint(c)
    letters_paint(c)
    mirror_paint(c)
    rail_paint(c)
    c.weather(0.7)
    shine = c.on("mirror")
    c.high[shine], c.rough[shine], c.metal[shine] = 0, 0.045, 1
    c.rgb[shine] = 0.80
    age.film(c, shine, "#8d897c", 0.10, seed=4)
    steel = c.on("sign pole", "sign back", "sign clamp", "mirror pole", "rail*", "hood")
    age.rust(c, steel, 0.12, 0.03, edge=0.5)
    age.runs(c, c.on("rail post", "letter box", "mirror back", "sign back"), age.SOOT, 0.03, 0.5, 0.28, 0.30)
    age.runs(c, c.on("rail"), age.SOOT, 0.011, 0.35, 0.18, 0.20)
    age.spatter(c, c.on("rail*", "letter box", "letter foot", "mirror pole", "sign pole"), 0.55, age.MUD, 0.50)


# Sign of the evacuation site, 0.80 x 1.20 on a pole 2.60 high, facing +x -----------------------------------------------------

SIGN = (0.060, 0, 1.950)


def sign():
    m = Model("sign_shelter")
    n = m.node("sign_shelter")
    n.mesh("sign pole", "galvanised", lathe([(0.0380, -0.25), (0.0380, 2.62), (0.034, 2.640), (0, 2.645)], 12, sharp=40), weight=0.8)
    outline = fillet([(-0.40, -0.60), (0.40, -0.60), (0.40, 0.60), (-0.40, 0.60)], 0.035, 2)
    # Outline axes of a plate along x are y and z.
    board = plate(outline, 0, 0.004, axis="x")
    n.mesh("sign", "white", board.only(board.n[:, 0, 0] > 0.5), move(*SIGN), weight=2.0)
    n.mesh("sign back", "alu", board.only(board.n[:, 0, 0] <= 0.5), move(*SIGN), weight=0.8)
    n.mesh("sign rail", "alu", box(0.022, 0.700, 0.040, 0.003), *[move(SIGN[0] - 0.011, 0, SIGN[2] + z) for z in (0.38, -0.38)])
    clamp = lathe([(0.0385, -0.022), (0.0425, -0.022), (0.0425, 0.022), (0.0385, 0.022)], 10, sharp=40)
    n.mesh("sign clamp", "galvanised", clamp, *[move(0, 0, SIGN[2] + z) for z in (0.38, -0.38)])
    return m


def runner(p, x, y, h, fill):
    """Someone running to the right: head, body, limbs."""
    k = h / 100
    at = lambda *q: [(x + a * k, y + b * k) for a, b in q]
    p.oval(x + 12 * k, y + 84 * k, 9.5 * k, 9.5 * k, fill)
    for way, wide in (([(6, 70), (-4, 42)], 21), ([(-3, 42), (15, 24), (3, 4)], 12.5), ([(-4, 40), (-14, 20), (-34, 13)], 12.5), ([(8, 68), (24, 54), (38, 62)], 9.5), ([(4, 68), (-14, 60), (-20, 42)], 9.5)):
        p.line(at(*way), fill, wide * k)
        for a, b in at(*way):
            p.oval(a, b, wide * k / 2, wide * k / 2, fill)


def sign_paint(c):
    p = Picture(0.80, 1.20, 1500, WHITE)
    box_ = lambda x0, y0, x1, y1, fill: p.area([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], fill)
    box_(-0.37, 0.02, 0.37, 0.57, GREEN)
    # Out of danger onto a round green place.
    p.oval(0.150, 0.150, 0.185, 0.070, WHITE)
    p.oval(0.150, 0.150, 0.165, 0.058, GREEN)
    runner(p, -0.020, 0.160, 0.350, WHITE)
    p.area([(-0.30, 0.300), (-0.20, 0.300), (-0.20, 0.335), (-0.135, 0.275), (-0.20, 0.215), (-0.20, 0.250), (-0.30, 0.250)], WHITE)
    p.put(art.words("避難場所", 0.1150, INK, "tx", 0.10), 0, -0.070)
    p.put(art.words("Evacuation Area", 0.0560, INK, "bd", 0.04), 0, -0.170)
    p.put(art.words("水無瀬小学校 校庭", 0.0560, INK, "tx", 0.04), 0, -0.262).put(art.words("Minase Elementary School", 0.0300, INK, "bd", 0.03), 0, -0.322)
    # What it is safe from: flood wave, earthquake; and how high it lies.
    for x, name, english, safe in ((-0.275, "津波", "Tsunami", True), (-0.135, "地震", "Earthquake", True), (0.005, "土砂", "Landslide", False)):
        box_(x - 0.060, -0.485, x + 0.060, -0.365, "#1d4f9c" if safe else "#8d9396")
        if name == "津波":
            p.line([(x - 0.050 + q, -0.440 + 0.018 * np.sin(q * 160)) for q in np.linspace(0, 0.100, 24)], WHITE, 0.010)
            p.area([(x - 0.045, -0.415), (x - 0.005, -0.375), (x + 0.030, -0.385), (x + 0.012, -0.402), (x + 0.045, -0.418)], WHITE)
        elif name == "地震":
            p.line([(x - 0.045, -0.425), (x - 0.022, -0.425), (x - 0.010, -0.385), (x + 0.006, -0.468), (x + 0.020, -0.425), (x + 0.045, -0.425)], WHITE, 0.009)
        else:
            p.area([(x - 0.050, -0.475), (x - 0.050, -0.385), (x + 0.045, -0.475)], WHITE)
        p.put(art.words(name, 0.0230, INK, "tx"), x - 0.022, -0.512).put(art.words("○" if safe else "×", 0.0230, "#0b7a4b" if safe else "#c02a1e", "tx"), x + 0.035, -0.512)
        p.put(art.words(english, 0.0125, INK, "bd"), x, -0.538)
    box_(0.105, -0.485, 0.345, -0.365, GREEN)
    p.put(art.words("海抜 24 m", 0.0330, WHITE, "tx"), 0.225, -0.408).put(art.words("Above sea level", 0.0180, WHITE, "bd"), 0.225, -0.460)
    p.put(art.words("水無瀬町", 0.0260, INK, "tx", 0.10), 0.225, -0.520)
    c.print(p, Frame((SIGN[0] + 0.004, 0, SIGN[2]), (0, 1, 0), (0, 0, 1)), "sign", near=0.01, worn=0.02, rough=0.35)
    i = c.on("sign back")
    age.sheet(c, i, 0.55, 0.45)


# Letter box, the old round kind ------------------------------------------------------------------------------------------------


def letters():
    m = Model("post_box")
    n = m.node("post_box")
    foot = [(0, 0), (0.240, 0.0), (0.240, 0.050), (0.232, 0.060), (0.205, 0.062)]
    n.mesh("letter foot", "charcoal", lathe(foot, 18, sharp=35))
    body = [(0.196, 0.060), (0.198, 0.150), (0.190, 0.158), (0.188, 1.010), (0.196, 1.018), (0.196, 1.050), (0.190, 1.058), (0.190, 1.130), (0.206, 1.140), (0.222, 1.160), (0.226, 1.185), (0.216, 1.205), (0.170, 1.245), (0.095, 1.282), (0.040, 1.296), (0.036, 1.312), (0.020, 1.326), (0, 1.330)]
    n.mesh("letter box", "red", lathe(body, 20, sharp=35), weight=1.15)
    a = np.linspace(-0.42, 0.42, 7)
    arc = lambda r, z: [(r * np.cos(q), r * np.sin(q), z) for q in a]
    # The hood over the slot, and the door below it.
    n.mesh("letter hood", "red", loft(np.stack([np.r_[arc(0.186 + out, z), arc(0.186, z)[::-1]] for z, out in ((1.082, 0.014), (1.106, 0.034), (1.116, 0.030))]), limit=40), weight=1.3)
    b = np.linspace(-0.62, 0.62, 9)
    shell = [[(r * np.cos(q), r * np.sin(q), z) for q in b] for z, r in ((0.340, 0.190), (0.344, 0.199), (0.836, 0.199), (0.840, 0.190))]
    n.mesh("letter door", "red", sheet(np.array(shell), (b * 0.199)[None], np.array([[0], [0.009], [0.501], [0.510]]), limit=40), weight=1.4)
    n.mesh("letter lock", "brass", lathe([(0.017, 0), (0.017, 0.006), (0, 0.007)], 9, "x"), turn("z", 27) @ move(0.199, 0, 0.590))
    return m


def letters_paint(c):
    i = c.on("letter box", "letter hood", "letter door")
    age.stain(c, i, "#b3140f", np.ones(len(i), np.float32), 0.30)
    c.rgb[i] *= (0.88 + 0.22 * cloud(c.at[i], 0.25, 3))[:, None]
    f = lambda z, r=0.199: Frame((r, 0, z), (0, 1, 0), (0, 0, 1))
    c.fill(f(1.040, 0.196), rect(0.170, 0.020, 0.004), (0.10, 0.02), "black", "letter box", near=0.03)
    c.press(f(1.040, 0.196), rect(0.170, 0.020, 0.004), (0.10, 0.02), "letter box", near=0.03, depth=0.008)
    c.print(large("郵便", 0.062, WHITE, "tx", 0.25), f(0.925, 0.188), "letter box", near=0.03, worn=0.08)
    c.print(art.words("POST", 0.026, WHITE, "bd", 0.25), f(0.868, 0.188), "letter box", near=0.03, worn=0.08)
    p = Picture(0.130, 0.170, 2600, WHITE)
    p.area([(-0.065, 0.055), (0.065, 0.055), (0.065, 0.085), (-0.065, 0.085)], "#b3140f")
    p.put(art.words("取集時刻", 0.0150, WHITE, "tx", 0.1), 0, 0.070)
    for k, (day, hours) in enumerate((("平日", "9:40  15:20"), ("土曜", "10:10"), ("休日", "10:10"))):
        p.put(art.words(day, 0.0110, INK, "tx"), -0.046, 0.032 - 0.028 * k).put(art.words(hours, 0.0110, INK, "bd"), 0.016, 0.032 - 0.028 * k)
    p.put(art.words("水無瀬 浜町 3 番", 0.0100, INK, "ja"), 0, -0.062)
    c.print(p, f(0.735), "letter door", near=0.03, worn=0.04)
    c.outline(f(0.590), lambda s, t: np.maximum(np.abs(s) - 0.108, np.abs(t) - 0.240), (0.16, 0.26), "letter door", near=0.06, width=0.003, depth=0.002)


# Convex mirror, 0.80 across, 2.75 above the road, facing +x ----------------------------------------------------------------------

EYE = (0.150, 0, 2.750)


def mirror():
    m = Model("road_mirror")
    n = m.node("road_mirror")
    n.mesh("mirror pole", "orange", lathe([(0.0382, -0.25), (0.0382, 3.300), (0.034, 3.318), (0, 3.322)], 12, sharp=40), weight=0.8)
    tilt = move(*EYE) @ turn("y", 9)
    bulge = 0.075
    r = np.linspace(0.390, 0, 6)
    big = (0.390**2 + bulge**2) / (2 * bulge)
    n.mesh("mirror", "mirror", lathe([(q, np.sqrt(big * big - q * q) - (big - bulge)) for q in r], 36, "x", sharp=80), tilt, weight=0.9)
    n.mesh("mirror back", "orange", lathe([(0, -0.045), (0.250, -0.040), (0.405, -0.012), (0.412, 0.004), (0.404, 0.012), (0.388, 0.004)], 36, "x", sharp=45), tilt)
    # A hood against rain and low sun.
    a = np.radians(np.linspace(22, 158, 17))
    arc = lambda r, x: np.stack([np.full(17, x), r * np.cos(a), r * np.sin(a)], 1)
    top = np.stack([arc(0.4135, -0.006), arc(0.420, 0.080), arc(0.424, 0.120)])
    top[2, :, 0] += 0.090 * np.sin(a) ** 2
    skin = sheet(top[:, ::-1], (a * 0.42)[None], np.array([[0], [0.10], [0.20]]), limit=60)
    n.mesh("hood", "orange", merge([skin, behind(skin, 0.004)]), tilt)
    arm = tube([(0, 0, EYE[2]), (EYE[0] - 0.035, 0, EYE[2])], 0.021, 7)
    n.mesh("mirror arm", "galvanised", arm)
    n.mesh("mirror clamp", "galvanised", box(0.105, 0.110, 0.085, 0.006), move(0, 0, EYE[2]))
    n.mesh("mirror plate", "white", box(0.004, 0.420, 0.140, 0.001), move(0.044, 0, 2.170), weight=2.0)
    return m


def mirror_paint(c):
    p = Picture(0.420, 0.140, 2000, "#f0b90c")
    p.area([(-0.205, -0.065), (0.205, -0.065), (0.205, 0.065), (-0.205, 0.065)], None, INK, 0.004)
    p.put(art.words("注 意", 0.085, INK, "tx", 0.3), 0, 0)
    c.print(p, Frame((0.046, 0, 2.170), (0, 1, 0), (0, 0, 1)), "mirror plate", near=0.004, worn=0.05)
    i = c.on("mirror pole", "mirror back", "hood")
    c.rgb[i] *= (0.88 + 0.2 * cloud(c.at[i], 0.3, 3))[:, None]
    label = art.stack(art.words("水無瀬町", 0.018, WHITE, "tx"), art.words("No. 47", 0.016, WHITE, "bd"), gap=0.006, align="m")
    c.print(label, Frame((0.0382, 0, 1.45), (0, 1, 0), (0, 0, 1)), "mirror pole", near=0.03, worn=0.1)


# Guard rail, 4 m along x, the road on its right (-y) -----------------------------------------------------------------------------

BOLTS = (-1.93, -1.0, 1.0, 1.93)


def rail():
    m = Model("guard_rail")
    n = m.node("guard_rail")
    # Section of the beam: out towards the road and height above its middle.
    fold = [(0.012, -0.175), (0.000, -0.168), (0.000, -0.148), (0.050, -0.112), (0.050, -0.066), (0.000, -0.028), (0.000, 0.028), (0.050, 0.066), (0.050, 0.112), (0.000, 0.148), (0.000, 0.168), (0.012, 0.175)]
    fold = np.array(fold)
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(fold, axis=0), axis=1))]
    x = np.array([-2.0, 0.0, 2.0])
    skin = lambda lift: np.stack([np.stack([x, np.full(3, -0.115 - a - lift), np.full(3, 0.600 + b)], 1) for a, b in fold])
    front = sheet(skin(0.0), (x + 2)[None], run[:, None], limit=30)
    back = skin(-0.0032)[:, ::-1]
    n.mesh("rail", "white", front)
    n.mesh("rail back", "white", sheet(back, (2 - x)[None], run[:, None], limit=30), weight=0.8)
    n.mesh("rail post", "white", lathe([(0.0572, -0.30), (0.0572, 0.815), (0.050, 0.835), (0, 0.842)], 12, sharp=40), move(-1.0, 0, 0), move(1.0, 0, 0))
    n.mesh("rail bracket", "white", box(0.070, 0.062, 0.300, 0.006), move(-1.0, -0.085, 0.600), move(1.0, -0.085, 0.600))
    n.mesh("rail bolt", "galvanised", lathe([(0.018, 0), (0.017, 0.010), (0, 0.013)], 7, "y").moved(turn("z", 180)), *[move(x, -0.117, 0.600) for x in BOLTS])
    eye = lathe([(0.044, -0.006), (0.044, 0.006), (0.036, 0.010), (0, 0.010)], 12, "x", sharp=40)
    n.mesh("rail eye", "amber lamp", merge([eye, eye.moved(turn("z", 180))]), move(-1.0, 0, 0.885), weight=1.3)
    n.mesh("rail eye foot", "charcoal", box(0.014, 0.020, 0.050, 0.002), move(-1.0, 0, 0.845))
    return m


def rail_paint(c):
    i = c.on("rail", "rail back", "rail post", "rail bracket")
    age.stain(c, i, "#dcddd8", np.ones(len(i), np.float32), 0.42)
    # Where cars touched it.
    i = c.on("rail")
    scrape = np.clip((cloud(c.at[i] * np.float32([0.06, 1, 1]), 0.02, 41) - 0.70) / 0.08, 0, 1) * np.clip(cloud(c.at[i], 0.8, 42) * 3 - 2.0, 0, 1)
    age.stain(c, i, "#5d5f60", scrape * 0.45, 0.5, 0.3)
    # Rust that has run down from the bolts.
    x, _, z = c.at[i].T
    for at in BOLTS:
        off = (x - at + 0.004 * np.sin(z * 60 + at)) / (0.010 + 0.05 * np.clip(0.60 - z, 0, 0.2))
        age.stain(c, i, "#84502c", np.exp(-off * off) * (z < 0.605) * np.clip((z - 0.45) / 0.13, 0, 1) * 0.85, 0.85)
