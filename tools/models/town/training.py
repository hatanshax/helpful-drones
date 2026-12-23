"""What a training ground adds: a marker buoy, a chart for cameras to read, the mast of a wind sock, a dummy that floats."""

import numpy as np

import age
from kit import art
from kit.field import ball, bar, box as block, union
from kit.mesh import box, lathe, move, tube
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame
from pictures import Picture

SIZE = 1024
INK = "#141516"


def build():
    return [buoy(), chart(), mast(), dummy()]


def paint(c):
    buoy_paint(c)
    chart_paint(c)
    dummy_paint(c)
    c.weather(0.7)
    steel = c.on("chart post", "chart foot", "mast*")
    age.rust(c, steel, 0.10, 0.03, edge=0.5)
    # Weed and scum up to where it floats.
    i = c.on("buoy")
    z = c.at[i, 2]
    age.stain(c, i, "#4d4a2c", np.clip((0.31 + 0.03 * cloud(c.at[i], 0.05, 2) - z) / 0.04, 0, 1), 0.55)


# Marker buoy, 0.56 across, floats 0.30 deep --------------------------------------------------------------------------------


def buoy():
    m = Model("buoy")
    n = m.node("buoy")
    hull = [(0, 0), (0.110, 0.004), (0.205, 0.040), (0.262, 0.110), (0.280, 0.200), (0.280, 0.430), (0.262, 0.505), (0.205, 0.585), (0.120, 0.655), (0.082, 0.720), (0.074, 0.800)]
    n.mesh("buoy", "orange", lathe([*hull, (0.074, 0.806), (0, 0.806)], 28, sharp=50))
    ring = [(0.060 * np.cos(a), 0, 0.840 + 0.050 * np.sin(a)) for a in np.linspace(0, 2 * np.pi, 13)[:-1]]
    n.mesh("buoy eye", "galvanised", tube(ring, 0.0085, 7, closed=True))
    return m


def buoy_paint(c):
    i = c.on("buoy")
    z = c.at[i, 2]
    band = (z > 0.372) & (z < 0.432)
    c.coat(i[band], "reflector")
    for k in range(3):
        a = 2 * np.pi * k / 3
        out = np.array([np.cos(a), np.sin(a), 0])
        c.print(art.words("訓練", 0.070, "#ffffff", "tx", 0.2), Frame(tuple(out * 0.27 + [0, 0, 0.500]), (-np.sin(a), np.cos(a), 0), (0, 0, 1)), "buoy", near=0.06, worn=0.15)


# A chart of broken rings, each with a gap a fifth of its width, facing +x; its middle at 1.05 ----------------------------------------

BOARD = (0.030, 0, 1.050)


def chart():
    m = Model("placard")
    n = m.node("placard")
    n.mesh("chart", "white", box(0.006, 0.620, 0.620, 0.002), move(0.027, 0, 1.050), weight=2.4)
    n.mesh("chart rail", "alu", box(0.020, 0.560, 0.030, 0.003), *[move(0.014, 0, 1.050 + z) for z in (-0.20, 0.20)])
    n.mesh("chart post", "galvanised", box(0.040, 0.040, 1.300, 0.003), move(-0.016, 0, 0.660))
    n.mesh("chart foot", "galvanised", box(0.360, 0.360, 0.010, 0.002), move(-0.016, 0, 0.005))
    return m


def broken(p, x, y, gap, turn_):
    """A ring five gaps wide, open to one side: 0 right, 1 up, 2 left, 3 down."""
    p.oval(x, y, 2.5 * gap, 2.5 * gap, INK)
    p.oval(x, y, 1.5 * gap, 1.5 * gap, "#f4f5f1")
    a, b = (0.0, gap / 2) if turn_ % 2 == 0 else (gap / 2, 0.0)
    s = 1 if turn_ in (0, 1) else -1
    far = 2.6 * gap * s
    along = (far, 0) if turn_ % 2 == 0 else (0, far)
    p.area([(x + a, y + b), (x + a + along[0], y + b + along[1]), (x - a + along[0], y - b + along[1]), (x - a, y - b)], "#f4f5f1")


def chart_paint(c):
    p = Picture(0.62, 0.62, 2600, "#f4f5f1")
    p.area([(-0.300, -0.300), (0.300, -0.300), (0.300, 0.300), (-0.300, 0.300)], None, INK, 0.004)
    rng = np.random.default_rng(4)
    y = 0.262
    for gap, count in ((0.024, 3), (0.014, 5), (0.008, 7), (0.0045, 8), (0.0025, 9)):
        y -= 2.5 * gap
        for k in range(count):
            broken(p, -0.045 + 0.46 * ((k + 0.5) / count - 0.5), y, gap, int(rng.integers(4)))
        p.put(art.words(f"{gap * 1000:g} mm", 0.0150, INK, "bd"), 0.240, y)
        y -= 2.5 * gap + 0.024
    p.put(art.words("切れ目はどちら", 0.0210, INK, "tx", 0.06), -0.150, -0.268).put(art.words("Which way does each ring open?", 0.0150, INK, "bd"), 0.110, -0.268)
    c.print(p, Frame(BOARD, (0, 1, 0), (0, 0, 1)), "chart", near=0.004, worn=0.0, rough=0.45)


# Mast of the wind sock, 5.0 high. The sock itself is the display's business. ------------------------------------------------------------


def mast():
    m = Model("windsock")
    n = m.node("windsock")
    n.mesh("mast", "white", lathe([(0.0445, 0.010), (0.0445, 2.500), (0.0380, 2.520), (0.0380, 4.900), (0.0300, 4.915), (0.0300, 5.020), (0, 5.026)], 12, sharp=40), weight=0.5)
    n.mesh("mast foot", "galvanised", box(0.300, 0.300, 0.012, 0.002), move(0, 0, 0.006))
    n.mesh("mast rib", "galvanised", box(0.110, 0.008, 0.110, 0.002), *[turn("z", a) @ move(0.095, 0, 0.065) for a in (0, 90, 180, 270)])
    m.mark("sock", (0, 0, 4.960))
    return m


# A dummy in overalls, on its back, head towards +x, floats 0.15 deep ----------------------------------------------------------------------


def dummy():
    m = Model("dummy")
    n = m.node("dummy")
    both = lambda a, b, ra, rb: union(*[bar((a[0], s * a[1], a[2]), (b[0], s * b[1], b[2]), ra, rb) for s in (-1, 1)])
    chest = both((0.42, 0.080, 0.130), (0.16, 0.055, 0.125), 0.112, 0.105)
    hips = bar((0.03, -0.065, 0.115), (0.03, 0.065, 0.115), 0.110, 0.110)
    legs = both((0.00, 0.085, 0.110), (-0.42, 0.135, 0.105), 0.088, 0.066).join(both((-0.42, 0.135, 0.105), (-0.80, 0.160, 0.075), 0.066, 0.052), 0.03)
    arms = both((0.44, 0.185, 0.130), (0.24, 0.400, 0.095), 0.064, 0.054).join(both((0.24, 0.400, 0.095), (0.05, 0.560, 0.090), 0.054, 0.045), 0.02)
    suit = chest.join(hips, 0.10).join(legs, 0.05).join(arms, 0.06).join(bar((0.50, 0, 0.140), (0.565, 0, 0.150), 0.072, 0.066), 0.04)
    n.solid("dummy suit", "orange", suit, 2300, step=0.007, reach=0.5, box=((-0.95, -0.72, -0.05), (0.66, 0.72, 0.32)), weight=1.2)
    skull = ball(0.098).at(0.700, 0, 0.160).join(ball(0.080).at(0.655, 0, 0.175), 0.05).join(bar((0.560, 0, 0.150), (0.640, 0, 0.158), 0.050, 0.052), 0.02)
    face = skull.join(bar((0.690, 0, 0.250), (0.668, 0, 0.268), 0.012, 0.015), 0.018).join(bar((0.630, -0.016, 0.243), (0.630, 0.016, 0.243), 0.010, 0.010), 0.014)
    for s in (-1, 1):
        face = face.carve(ball(0.020).at(0.706, s * 0.032, 0.256), 0.016).join(bar((0.690, s * 0.097, 0.150), (0.722, s * 0.100, 0.150), 0.012, 0.014), 0.010)
    n.solid("dummy head", "cream", face, 1050, step=0.004, reach=0.2, box=((0.52, -0.14, 0.03), (0.84, 0.14, 0.31)), weight=1.8)
    hand = union(*[ball(0.040).at(0.020, s * 0.590, 0.090).join(bar((0.010, s * 0.600, 0.090), (-0.055, s * 0.655, 0.085), 0.030, 0.020), 0.02) for s in (-1, 1)])
    n.solid("dummy hand", "cream", hand, 420, step=0.005, reach=0.2, box=((-0.12, -0.72, 0.02), (0.10, 0.72, 0.16)))
    boot = union(*[bar((-0.790, s * 0.160, 0.080), (-0.880, s * 0.165, 0.075), 0.056, 0.052).join(bar((-0.880, s * 0.165, 0.070), (-0.905, s * 0.195, 0.235), 0.050, 0.038), 0.04) for s in (-1, 1)])
    n.solid("dummy boot", "rubber", boot, 520, step=0.006, reach=0.3, box=((-1.02, -0.28, -0.02), (-0.70, 0.28, 0.32)))
    for s in (-1, 1):
        n.solid(f"dummy strap {s + 1}", "reflector", suit.grow(0.0025) & block(0.022, 0.9, 0.5).at(-0.60, s * 0.9, 0.1), 260, step=0.006, reach=0.3, box=((-0.65, min(0, s * 0.3), -0.03), (-0.55, max(0, s * 0.3), 0.25)))
    return m


def dummy_paint(c):
    i = c.on("dummy suit")
    x = c.at[i, 0]
    for lo, hi in ((0.205, 0.255),):
        c.coat(i[(x > lo) & (x < hi) & (np.abs(c.at[i, 1]) < 0.24)], "reflector")
    c.rgb[i] *= (0.86 + 0.24 * cloud(c.at[i], 0.10, 3))[:, None]
    # A zip down the middle, and what it is.
    c.groove(i[(c.normal[i, 2] > 0.3)], np.abs(c.at[i[c.normal[i, 2] > 0.3], 1]), 0.005, 0.003, 0.5)
    f = Frame((0.350, 0, 0.245), (0, -1, 0), (1, 0, 0))
    c.print(art.words("訓練用", 0.062, INK, "tx", 0.2), f, "dummy suit", near=0.06, worn=0.05)
    c.print(art.words("75 kg", 0.040, INK, "bd", 0.1), Frame((0.120, 0, 0.235), (0, -1, 0), (1, 0, 0)), "dummy suit", near=0.06, worn=0.05)
