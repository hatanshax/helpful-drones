"""What stands about houses and roads: air conditioner, gas bottles, bicycle, bin, plant pots, cone, a tape between two cones."""

import numpy as np

import age
from coach import large
from kit import art
from kit.mesh import behind, box, curve, fillet, finish, lathe, loft, merge, move, plate, sheet, tube
from kit.model import HERE, Model, turn
from kit.noise import cloud, speck
from kit.paint import Frame, rect
from pictures import Picture

SIZE = 1024
CLEAN = "#e4e3dc"


def build():
    return [aircon(), gas(), bicycle(), bin_(), pots(), cone_alone(), tape()]


def paint(c):
    for f in (aircon_paint, gas_paint, bicycle_paint, bin_paint, pots_paint, cone_paint):
        f(c)
    c.weather(0.8)
    walls = c.on("ac case", "ac cover", "bottle", "collar")
    age.runs(c, walls, age.SOOT, 0.02, 0.4, 0.25, 0.28)
    age.rust(c, c.on("ac case", "collar", "bottle", "gas rail", "gas pipe"), 0.12, 0.035, edge=0.5)
    age.rust(c, c.on("frame*", "rim", "fender", "rack", "spoke"), 0.14, 0.02, edge=0.4)
    age.spatter(c, c.on("cone*", "bin", "ac case", "slab", "pot*", "planter", "fender", "tyre"), 0.22, age.MUD, 0.55)
    age.film(c, c.on("bin lid", "cone foot", "ac case"), amount=0.35, up=0.8)
    age.film(c, c.on("saddle"), amount=0.10, up=0.8)


# Air conditioner, 0.80 wide, front to +x --------------------------------------------------------------------------------

FAN = (0.146, -0.120, 0.335)


def aircon():
    m = Model("aircon")
    n = m.node("aircon")
    n.mesh("ac case", "cream", box(0.290, 0.780, 0.545, 0.012), move(0, 0, 0.3375), weight=1.1)
    n.mesh("ac lid", "cream", box(0.300, 0.790, 0.030, 0.008), move(0, 0, 0.604))
    n.mesh("ac foot", "charcoal", box(0.360, 0.075, 0.066, 0.008), move(0, -0.270, 0.033), move(0, 0.270, 0.033))
    ring = lathe([(0.224, 0), (0.220, 0.012), (0.208, 0.014), (0.200, 0.004), (0, 0.001)], 20, "x", sharp=30)
    n.mesh("ac fan", "cream", ring, move(*FAN), weight=1.5)
    n.mesh("ac cover", "cream", box(0.150, 0.045, 0.300, 0.012), move(-0.030, 0.408, 0.290))
    lag = curve([(-0.040, 0.415, 0.17), (-0.045, 0.435, 0.09), (-0.090, 0.440, 0.07), (-0.150, 0.425, 0.14), (-0.172, 0.420, 0.34), (-0.176, 0.420, 0.70)], 10)
    n.mesh("ac pipe", "cream", tube(lag, 0.027, 7), weight=0.9)
    drain = curve([(-0.08, 0.20, 0.075), (-0.02, 0.24, 0.05), (0.05, 0.30, 0.018), (0.20, 0.33, 0.012)], 6)
    n.mesh("ac drain", "grey", tube(drain, 0.010, 5))
    return m


def aircon_paint(c):
    i = c.on("ac case", "ac lid", "ac cover", "ac pipe")
    age.stain(c, i, CLEAN, np.ones(len(i), np.float32), 0.45)
    i = c.on("ac fan")
    r, a = np.hypot(c.at[i, 1] - FAN[1], c.at[i, 2] - FAN[2]), np.arctan2(c.at[i, 2] - FAN[2], c.at[i, 1] - FAN[1])
    inside = r < 0.200
    # Dark within, three blades, and in front of them rings of wire on six stays.
    blade = np.clip(np.sin(3 * (a + r * 4)) * 4, 0, 1) * (r < 0.185) * (r > 0.045)
    age.stain(c, i, "#101112", inside * 1.0, 0.9)
    age.stain(c, i, "#3a3c3d", inside * blade * 0.8, 0.6)
    age.stain(c, i, "#4b4d4e", c._step(r - 0.045) * inside, 0.6)
    wire = np.maximum(c._step(np.abs(r / 0.0125 - np.round(r / 0.0125)) * 0.0125 - 0.0021), c._step(np.abs(np.angle(np.exp(6j * a))) / 6 * r - 0.004)) * inside
    age.stain(c, i, "#cfcec6", wire, 0.45)
    c.high[i] += (0.004 * wire).astype(np.float32)
    i = c.on("ac case")
    c.groove(i, np.where(c.normal[i, 0] > 0.7, c.at[i, 1] - 0.150, 1), 0.003, 0.003)
    c.print(large("MINASE", 0.024, "#5b646b", "bd", 0.12), Frame((0.145, 0.270, 0.545), (0, 1, 0), (0, 0, 1)), "ac case", near=0.01)
    c.vents(Frame((0, -0.390, 0.34), (1, 0, 0), (0, 0, 1)), 0.17, 0.42, 16, "ac case", near=0.01)
    back = Frame((-0.145, -0.040, 0.335), (0, -1, 0), (0, 0, 1))
    c.fill(back, rect(0.660, 0.440, 0.01), (0.4, 0.3), "charcoal", "ac case", near=0.01)
    c.vents(back, 0.640, 0.420, 40, "ac case", near=0.01, depth=0.003)
    lag = c.on("ac pipe")
    c.groove(lag, np.abs(((c.at[lag, 2] + 0.3 * c.at[lag, 1]) / 0.055) % 1 - 0.5) * 0.055 - 0.026, 0.0016, 0.0015, 0.5)


# Gas bottles, against a wall at -x ---------------------------------------------------------------------------------------


def gas():
    m = Model("gas_bottles")
    n = m.node("gas_bottles")
    stand = [move(0, y, 0.060) for y in (-0.205, 0.205)]
    n.mesh("slab", "concrete", box(0.460, 0.880, 0.060, 0.006), move(0, 0, 0.030), weight=0.8)
    body = [(0.150, 0.0), (0.158, 0.0), (0.160, 0.050), (0.181, 0.085), (0.1835, 0.110), (0.1835, 0.960), (0.176, 1.015), (0.150, 1.062), (0.105, 1.092), (0.045, 1.104), (0, 1.106)]
    n.mesh("bottle", "enamel", lathe(body, 16, sharp=38), *stand, weight=1.1, alone=True)
    a = np.radians(np.linspace(35, 325, 13))
    ring = lambda r, z: [(r * np.cos(k), r * np.sin(k), z) for k in a]
    hood = sheet(np.stack([ring(0.105, 1.080), ring(0.100, 1.215)]), (a * 0.1)[None], np.array([[0], [0.135]]))
    n.mesh("collar", "enamel", merge([hood, behind(hood, 0.004)]), *stand, alone=True)
    n.mesh("valve", "brass", merge([lathe([(0.018, 1.095), (0.018, 1.150), (0.012, 1.155), (0.012, 1.175)], 8), lathe([(0.030, 1.172), (0.032, 1.180), (0.030, 1.190), (0, 1.192)], 8), lathe([(0, 0), (0.012, 0), (0.012, 0.048), (0.016, 0.050), (0.016, 0.064), (0, 0.064)], 7, "x").moved(move(0, 0, 1.130) @ turn("z", 180))]), *stand)
    # Regulator between them on its bracket, hoses, and the pipe into the house.
    n.mesh("gas bracket", "galvanised", box(0.030, 0.240, 0.150, 0.003), move(-0.200, 0, 1.420))
    dial = merge([lathe([(0.062, 0), (0.066, 0.010), (0.066, 0.034), (0.030, 0.052), (0.026, 0.080), (0, 0.082)], 14, "x"), box(0.050, 0.150, 0.050, 0.006).moved(move(0.02, 0, -0.030))])
    n.mesh("regulator", "grey", dial, move(-0.185, 0, 1.430), weight=1.4)
    for k, s in enumerate((-1, 1)):
        way = curve([(-0.064, s * 0.205, 1.190), (-0.120, s * 0.205, 1.205), (-0.165, s * 0.200, 1.290), (-0.165, s * 0.150, 1.390), (-0.165, s * 0.075, 1.400)], 8)
        n.mesh(f"hose {k}", "red", tube(way, 0.0085, 5))
    n.mesh("gas pipe", "cream", tube(curve([(-0.165, 0, 1.375), (-0.165, 0, 1.25), (-0.170, 0.02, 0.60), (-0.170, 0.02, 0.10)], 6), 0.014, 7))
    n.mesh("gas rail", "galvanised", box(0.006, 0.860, 0.040, 0.001), move(-0.202, 0, 0.880))
    q = np.linspace(-0.43, 0.43, 19)
    way = np.stack([0.188 * np.sqrt(np.clip(1 - ((np.abs(q) - 0.205) / 0.225) ** 2, 0, 1)) - 0.005, q, 0.880 - 0.030 * np.cos(q * 7.3) ** 2], 1)
    way[[0, -1], 0] = -0.200
    n.mesh("chain", "steel", tube(way, 0.0060, 3))
    return m


def gas_paint(c):
    i = c.on("bottle", "collar")
    age.stain(c, i, "#a9adab", np.ones(len(i), np.float32), 0.42)
    pose = c.pose("bottle")
    f = lambda z, a=0.0: Frame((0.1835 * np.cos(a), 0.1835 * np.sin(a), z), (-np.sin(a), np.cos(a), 0), (0, 0, 1)).under(pose)
    c.print(large("LPガス", 0.056, "#b3221a", "tx", 0.05), f(0.690), "bottle", near=0.10, worn=0.15)
    c.print(large("燃", 0.066, "#b3221a", "tx"), f(0.600), "bottle", near=0.10, worn=0.15)
    c.print(art.words("50 kg", 0.038, "#24272a", "bd", 0.05), f(0.475), "bottle", near=0.10, worn=0.15)
    c.print(art.words("水無瀬ガス", 0.027, "#24272a", "tx", 0.08), f(0.425), "bottle", near=0.10, worn=0.15)
    c.groove(c.on("bottle"), c.at[c.on("bottle"), 2] - 0.060 - 0.530, 0.004, 0.0012, 0.3)
    i = c.on("chain")
    c.high[i] += (0.004 * np.abs(np.sin(c.at[i, 1] * 160))).astype(np.float32)
    c.rgb[i] *= (0.35 + 0.65 * np.abs(np.sin(c.at[i, 1] * 160)))[:, None]


# Bicycle, 1.80 long ------------------------------------------------------------------------------------------------------

AXLES, WHEEL = (-0.560, 0.565), 0.335
# The saddle: half a section's outline (share of the width, share of the height), and along it: place, half width, underside, top.
SEAT = [(0, 0.12), (0.94, 0.0), (1.0, 0.45), (0.80, 0.90), (0, 1.0), (-0.80, 0.90), (-1.0, 0.45), (-0.94, 0.0)]
SADDLE = [(-0.143, 0.040, 0.862, 0.874), (-0.134, 0.076, 0.852, 0.887), (-0.108, 0.102, 0.843, 0.897), (-0.066, 0.107, 0.840, 0.898), (-0.018, 0.086, 0.843, 0.890), (0.034, 0.050, 0.849, 0.884), (0.084, 0.027, 0.853, 0.883), (0.124, 0.021, 0.856, 0.880), (0.143, 0.009, 0.862, 0.873)]


def bicycle():
    m = Model("bicycle")
    n = m.node("bicycle")
    hubs = [move(x, 0, WHEEL) @ turn("x", 90) for x in AXLES]
    a = np.linspace(0, 2 * np.pi, 27)[:-1]
    circle = np.stack([np.cos(a), np.sin(a), 0 * a], 1)
    n.mesh("tyre", "tyre", tube(circle * (WHEEL - 0.0185), 0.0185, 5, closed=True), *hubs, weight=0.9)
    n.mesh("rim", "steel", lathe([(0.301, 0.013), (0.284, 0.011), (0.284, -0.011), (0.301, -0.013)], 26, sharp=40), *hubs, weight=0.8)
    n.mesh("hub", "steel", lathe([(0, -0.055), (0.018, -0.052), (0.016, 0.0), (0.018, 0.052), (0, 0.055)], 7), *hubs)
    spoke = [tube([(0.016 * np.cos(q + 0.5 * s), 0.016 * np.sin(q + 0.5 * s), s * 0.034), (0.287 * np.cos(q), 0.287 * np.sin(q), 0)], 0.0016, 3, caps=False) for q, s in zip(np.linspace(0, 2 * np.pi, 19)[:-1], [1, -1] * 9)]
    n.mesh("spoke", "steel", merge(spoke), *hubs, weight=0.5)
    # Fenders over both wheels.
    for name, x, lo, hi in (("fender", AXLES[0], 12, 178), ("fender front", AXLES[1], 28, 150)):
        q = np.radians(np.linspace(lo, hi, 14))
        rows = np.stack([np.stack([x + r * np.cos(q), np.full(14, y), WHEEL + r * np.sin(q)], 1) for r, y in ((0.346, 0.028), (0.362, 0.014), (0.362, -0.014), (0.346, -0.028))])
        skin = sheet(rows, (q * 0.36)[None], np.array([[0], [0.02], [0.05], [0.07]]), limit=80)
        n.mesh(name, "steel", merge([skin, behind(skin)]), weight=0.8)
    rod = lambda *p, r=0.014, k=5: tube(p, r, k)
    foot, seat, head, crown = (-0.085, 0, 0.285), (-0.245, 0, 0.735), (0.395, 0, 0.880), (0.432, 0, 0.735)
    n.mesh("frame main", "blue", tube(curve([foot, (0.05, 0, 0.345), (0.25, 0, 0.52), (0.422, 0, 0.775)], 7), 0.0215, 7))
    n.mesh("frame seat", "blue", rod(foot, seat, r=0.0160))
    n.mesh("frame top", "blue", tube(curve([(-0.180, 0, 0.545), (0.02, 0, 0.520), (0.25, 0, 0.640), (0.405, 0, 0.840)], 7), 0.0130, 6))
    n.mesh("frame head", "blue", rod(crown, head, r=0.0205))
    for s, tag in ((1, "left"), (-1, "right")):
        hub = (AXLES[0], s * 0.060, WHEEL)
        n.mesh(f"frame stay {tag}", "blue", merge([rod(foot, (-0.20, s * 0.045, 0.30), hub, r=0.0095, k=5), rod((-0.215, s * 0.018, 0.650), hub, r=0.0080, k=5)]))
        n.mesh(f"frame fork {tag}", "blue", tube(curve([(0.434, s * 0.028, 0.725), (0.462, s * 0.052, 0.620), (0.500, s * 0.055, 0.470), (AXLES[1], s * 0.055, WHEEL)], 6), [0.014, 0.014, 0.013, 0.012, 0.010, 0.008], 5))
        bar = curve([(0.372, 0, 0.985), (0.400, s * 0.10, 1.005), (0.330, s * 0.235, 1.035), (0.120, s * 0.292, 1.014)], 11)
        n.mesh(f"bar {tag}", "chrome", tube(bar[:8], 0.0110, 6))
        n.mesh(f"grip {tag}", "black", tube(bar[7:], [0.0175, 0.0160, 0.0165, 0.0185], 7))
        n.mesh(f"lever {tag}", "steel", rod((0.285, s * 0.262, 1.020), (0.245, s * 0.275, 0.985), (0.160, s * 0.300, 0.972), r=0.0055, k=4))
        n.mesh(f"stand {tag}", "steel", rod((AXLES[0] - 0.015, s * 0.075, WHEEL - 0.02), (AXLES[0] - 0.075, s * 0.115, 0.030), (AXLES[0] - 0.045, s * 0.130, 0.006), r=0.0080, k=5))
    n.mesh("stem", "chrome", rod(head, (0.372, 0, 0.990), r=0.0125))
    n.mesh("post", "chrome", rod(seat, (-0.283, 0, 0.840), r=0.0125))
    n.mesh("saddle", "black", loft([[(-0.300 + x, y * w, lo + (hi - lo) * h) for y, h in SEAT] for x, w, lo, hi in SADDLE], limit=80), weight=1.2)
    spring = [(0.0, 0.0), (0.017, 0.0), (0.013, 0.007), (0.017, 0.014), (0.013, 0.021), (0.017, 0.028), (0.0, 0.028)]
    n.mesh("spring", "steel", lathe(spring, 7, sharp=80), *[move(-0.375, y, 0.822) for y in (-0.058, 0.058)], weight=0.6)
    n.mesh("crank", "steel", merge([rod((-0.085, -0.075, 0.285), (0.035, -0.090, 0.165), r=0.0085, k=5), rod((-0.085, 0.070, 0.285), (-0.205, 0.085, 0.405), r=0.0085, k=5), rod((-0.085, -0.075, 0.285), (-0.085, 0.070, 0.285), r=0.016)]))
    n.mesh("pedal", "black", box(0.095, 0.085, 0.022, 0.004), move(0.035, -0.135, 0.165), move(-0.205, 0.130, 0.405))
    case = fillet([(-0.660, 0.300), (-0.640, 0.390), (-0.060, 0.385), (0.005, 0.330), (0.000, 0.230), (-0.070, 0.190), (-0.600, 0.270)], 0.03, 1)
    n.mesh("chain case", "black", _upright(case, -0.072, -0.046), weight=2.0)
    n.mesh("rack", "steel", merge([rod((-0.29, s * 0.055, 0.700), (-0.40, s * 0.060, 0.722), (-0.80, s * 0.060, 0.722), r=0.0055, k=4) for s in (1, -1)] + [rod((q, -0.060, 0.722), (q, 0.060, 0.722), r=0.0045, k=4) for q in (-0.45, -0.57, -0.69, -0.80)] + [rod((-0.72, s * 0.060, 0.722), (AXLES[0] - 0.01, s * 0.066, WHEEL), r=0.0050, k=4) for s in (1, -1)]))
    # A plastic basket woven like cane, a lamp, a reflector.
    ring = lambda w, d, z, x0: [(x0 + a, b, z) for a, b in fillet([(-d, -w), (d, -w), (d, w), (-d, w)], 0.03, 1)]
    n.mesh("basket", "brown porcelain", loft([ring(0.135, 0.085, 0.800, 0.585), ring(0.190, 0.125, 1.045, 0.600), ring(0.197, 0.132, 1.055, 0.600), ring(0.180, 0.115, 1.050, 0.600), ring(0.128, 0.078, 0.812, 0.585)], limit=40), weight=1.1)
    n.mesh("basket stay", "steel", merge([rod((0.400, 0, 0.850), (0.520, 0, 0.900), r=0.009), *(rod((AXLES[1], s * 0.066, WHEEL), (0.625, s * 0.080, 0.802), r=0.0045, k=4) for s in (1, -1))]))
    n.mesh("lamp", "charcoal", lathe([(0, -0.050), (0.022, -0.045), (0.034, 0.0), (0.034, 0.010), (0, 0.012)], 9, "x"), move(0.640, 0.085, 0.640))
    n.mesh("lamp glass", "clear lamp", lathe([(0.031, 0), (0.024, 0.008), (0, 0.011)], 9, "x"), move(0.651, 0.085, 0.640))
    n.mesh("lamp arm", "steel", rod((0.500, 0.060, 0.470), (0.600, 0.085, 0.625), r=0.0055, k=4))
    n.mesh("tail", "red lamp", box(0.014, 0.060, 0.040, 0.004), move(-0.925, 0, 0.445))
    return m


def _upright(outline, lo, hi):
    """A plate in the x-z plane between two values of y."""
    lift = np.array([[1, 0, 0, 0], [0, 0, 1, 0], [0, 1, 0, 0], [0, 0, 0, 1.0]])
    return plate(outline[::-1], lo, hi, bevel=0.004).moved(lift)


def bicycle_paint(c):
    i = c.on("basket")
    u, v = c.at[i, 0] + c.at[i, 1], c.at[i, 2]
    a, b = np.sin(u / 0.012 * np.pi), np.sin(v / 0.012 * np.pi)
    weave = np.where(np.sin(u / 0.024 * np.pi) * np.sin(v / 0.024 * np.pi) > 0, np.abs(a), np.abs(b))
    age.stain(c, i, "#5a4030", np.ones(len(i), np.float32), 0.6)
    c.rgb[i] *= (0.35 + 0.85 * weave)[:, None]
    c.high[i] += (0.0025 * weave).astype(np.float32)
    f = c.on("frame*")
    age.stain(c, f, "#23395c", np.ones(len(f), np.float32), 0.28)
    c.print(art.words("みなせ号", 0.034, "#e6e6e0", "tx", 0.08), Frame((-0.30, -0.072, 0.300), (1, 0, 0), (0, 0, 1)), "chain case", near=0.01, worn=0.2)


# Bin ----------------------------------------------------------------------------------------------------------------------


def bin_():
    m = Model("bin")
    n = m.node("bin")
    side = [(0, 0.0), (0.178, 0.0), (0.186, 0.010), (0.203, 0.330), (0.206, 0.335), (0.214, 0.505)]
    n.mesh("bin", "blue", lathe(side, 16, sharp=35), weight=1.3)
    lid = [(0.232, 0.500), (0.236, 0.503), (0.236, 0.528), (0.226, 0.540), (0.180, 0.556), (0.174, 0.549), (0.102, 0.560), (0, 0.568)]
    n.mesh("bin lid", "blue", lathe(lid, 16, sharp=35))
    n.mesh("bin knob", "blue", tube(curve([(-0.062, 0, 0.560), (-0.050, 0, 0.592), (0.050, 0, 0.592), (0.062, 0, 0.560)], 7), 0.011, 6))
    ear = merge([box(0.020, 0.080, 0.085, 0.006).moved(move(0.236, 0, 0.490)), tube(curve([(0.215, -0.055, 0.440), (0.262, -0.050, 0.420), (0.262, 0.050, 0.420), (0.215, 0.055, 0.440)], 7), 0.0080, 5)])
    n.mesh("bin clip", "blue", ear, *[turn("z", a) for a in (90, 270)])
    return m


def bin_paint(c):
    i = c.on("bin*")
    c.rgb[i] = c.rgb[i] * (0.72 + 0.28 * cloud(c.at[i], 0.20, 3)[:, None])
    age.stain(c, i, "#9fb4c8", np.clip(c.normal[i, 2], 0, 1) * 0.22, 0.6)
    label = art.stack(art.words("もえるゴミ", 0.034, "#e9eae6", "tx", 0.05), art.words("浜町 3 組", 0.022, "#e9eae6", "ja", 0.05), gap=0.014, align="m")
    c.print(label, Frame((0.200, 0, 0.225), (0, 1, 0), (0, 0, 1)), "bin", near=0.09, worn=0.18)


# Plant pots ----------------------------------------------------------------------------------------------------------------


def pots():
    m = Model("plant_pots")
    n = m.node("plant_pots")
    pot = lambda r, h: lathe([(0, 0.0), (r * 0.66, 0.0), (r * 0.70, 0.006), (r * 0.93, h * 0.82), (r * 1.04, h * 0.83), (r * 1.06, h), (r * 0.95, h), (r * 0.90, h * 0.88), (0, h * 0.90)], 11, sharp=40)
    n.mesh("pot big", "brown porcelain", pot(0.175, 0.300), move(-0.10, -0.33, 0))
    n.mesh("pot small", "brown porcelain", pot(0.105, 0.170), move(0.14, -0.10, 0), move(0.13, 0.52, 0) @ turn("z", 100))
    ring = lambda x, y, z: [(a, b, z) for a, b in fillet([(-x, -y), (x, -y), (x, y), (-x, y)], 0.03, 1)]
    n.mesh("planter", "white", loft([ring(0.080, 0.290, 0), ring(0.105, 0.320, 0.170), ring(0.118, 0.332, 0.172), ring(0.118, 0.332, 0.186), ring(0.104, 0.318, 0.186), ring(0.100, 0.314, 0.160)], limit=40), move(-0.13, 0.22, 0))
    # An aloe, a hydrangea in bloom, onions, another aloe.
    rng = np.random.default_rng(3)
    leaf = lambda long, r, bow=1.0: loft([[(r * k * np.cos(q), long * s * bow, r * k * np.sin(q) * 0.5 + long * lift) for q in (0.2, 2.3, 4.4)] for s, k, lift in ((0.0, 0.8, 0.0), (0.42, 1.0, 0.27), (1.0, 0.05, 0.98))], start=False, end=False, limit=70)
    rosette = lambda count, long, r, lean, less: merge([leaf(long, r).moved(turn("z", 137.5 * k) @ turn("x", lean - less * k)) for k in range(count)])
    n.mesh("aloe", "green", rosette(13, 0.27, 0.027, 38, 5.0), move(-0.10, -0.33, 0.262))
    n.mesh("aloe small", "green", rosette(9, 0.16, 0.019, 40, 7.0), move(0.13, 0.52, 0.146))
    n.mesh("bush", "green", _bush(0.150, 5, 42), move(0.14, -0.10, 0.255))
    bloom = lathe([(0, -0.016), (0.040, -0.014), (0.053, 0.006), (0.047, 0.030), (0.026, 0.047), (0, 0.052)], 9, sharp=80)
    n.mesh("bloom", "green", bloom, move(0.17, -0.16, 0.365) @ turn("x", 14), move(0.08, -0.06, 0.372) @ turn("z", 80) @ turn("x", 10), move(0.225, -0.050, 0.325) @ turn("z", 200) @ turn("x", -28), weight=2.6)
    tuft = merge([leaf(rng.uniform(0.16, 0.30), 0.0075, 0.35).moved(turn("z", 137.5 * k) @ turn("x", rng.uniform(-14, 6)) @ move(0, 0.008)) for k in range(8)])
    n.mesh("onions", "green", tuft, *[move(-0.13 + rng.uniform(-0.03, 0.03), y, 0.150) @ turn("z", 77 * k) for k, y in enumerate((-0.02, 0.10, 0.22, 0.34, 0.46))])
    return m


def _bush(r, seed, count):
    """A dome of folded, pointed leaves over a dark core."""
    rng = np.random.default_rng(seed)
    core = lathe([(0, -0.60 * r), (0.46 * r, -0.36 * r), (0.52 * r, 0.10 * r), (0, 0.50 * r)], 8, sharp=80)
    k = np.arange(count) + 0.5
    lift, around = 1 - 1.35 * k / count, k * np.pi * (1 + 5**0.5)
    outline = np.array([(0, 0, 0), (0.30, -0.42, 0.10), (0.68, -0.36, 0.08), (1, 0, -0.22), (0.68, 0.36, 0.08), (0.30, 0.42, 0.10)])
    halves = np.array([[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]])
    leaves = []
    for z, q in zip(lift, around):
        out = np.array([np.sqrt(1 - z * z) * np.cos(q), np.sqrt(1 - z * z) * np.sin(q), z])
        flat = np.array([np.cos(q + 0.5), np.sin(q + 0.5), -0.15 + 0.55 * z])
        along = flat / np.linalg.norm(flat)
        side = np.cross(out + [0, 0, 0.7], along) + rng.normal(size=3) * 0.12
        side /= np.linalg.norm(side)
        long, wide = r * rng.uniform(0.62, 0.88), r * rng.uniform(0.46, 0.62)
        leaves.append(finish(out * r * [0.50, 0.50, 0.62] + outline @ np.array([along * long, side * wide, np.cross(along, side) * long]), halves, 80))
    top = merge(leaves)
    return merge([core, top, behind(top, 0.0008)])


def pots_paint(c):
    i = c.on("pot *")
    age.stain(c, i, "#a5603d", np.ones(len(i), np.float32), 0.88)
    c.rgb[i] *= (0.75 + 0.5 * cloud(c.at[i], 0.07, 3))[:, None]
    age.stain(c, i, "#d8cfc2", np.clip(cloud(c.at[i], 0.05, 4) * 2 - 1.1, 0, 1) * 0.55, 0.95)
    age.moss(c, i, 0.35, up=0.1)
    # Earth within.
    for name, z in (("pot big", 0.255), ("pot small", 0.143), ("planter", 0.150)):
        i = c.on(name)
        level = (c.normal[i, 2] > 0.6) & (c.at[i, 2] < z + 0.022) & (c.at[i, 2] > z - 0.02)
        age.stain(c, i, "#3a2c20", level * 1.0, 0.98)
        c.rgb[i[level]] *= (0.5 + speck(c.at[i[level]], 0.010, 5))[:, None]
    i = c.on("planter")
    age.runs(c, i, "#6d7457", 0.02, 0.2, 0.3, 0.45)
    i = c.on("bush")
    deep = np.clip(np.linalg.norm(c.at[i] - np.float32([0.14, -0.10, 0.247]), axis=1) / 0.150 - 0.55, 0, 0.5)[:, None] * 2
    c.rgb[i] = (np.float32([0.014, 0.028, 0.010]) + np.float32([0.075, 0.150, 0.040]) * deep * (0.45 + cloud(c.at[i], 0.07, 8))[:, None]) * (0.8 + 0.4 * speck(c.at[i], 0.010, 9))[:, None]
    c.rough[i] = 0.50
    i = c.on("bloom")
    floret = np.clip(0.75 * speck(c.at[i], 0.017, 10) + 0.45 * speck(c.at[i], 0.007, 12) - 0.10, 0, 1)
    c.rgb[i] = (np.float32([0.20, 0.27, 0.62]) + np.float32([0.20, 0.03, 0.02]) * (cloud(c.at[i], 0.06, 11) * 1.6 - 0.3).clip(0, 1)[:, None]) * (0.12 + 1.25 * floret**1.4)[:, None]
    c.high[i] = 0.005 * floret
    c.rough[i] = 0.75
    i = c.on("onions")
    age.stain(c, i, "#4f8a45", np.ones(len(i), np.float32), 0.5)
    c.rgb[i] *= (0.45 + 3.2 * np.clip(c.at[i, 2] - 0.15, 0, 0.25))[:, None]
    i = c.on("aloe*")
    age.stain(c, i, "#5f8060", np.ones(len(i), np.float32), 0.5)
    c.rgb[i] *= (0.7 + 0.6 * cloud(c.at[i], 0.03, 6))[:, None]
    age.stain(c, i, "#a08a55", np.clip(c.at[i, 2] - 0.42, 0, 0.1) * 4 * cloud(c.at[i], 0.05, 7), 0.7)


# Cones -----------------------------------------------------------------------------------------------------------------------


def _cones(n, *poses):
    side = [(0.168, 0.022), (0.158, 0.034), (0.0320, 0.672), (0.0300, 0.694), (0.022, 0.700), (0.012, 0.700), (0.012, 0.66)]
    n.mesh("cone", "orange", lathe(side, 18, sharp=40), *poses, weight=1.4, alone=True)
    foot = fillet([(-0.190, -0.190), (0.190, -0.190), (0.190, 0.190), (-0.190, 0.190)], 0.045, 2)
    n.mesh("cone foot", "black", plate(foot, 0, 0.026, bevel=0.006), *poses, alone=True)


def cone_alone():
    m = Model("road_cone")
    _cones(m.node("road_cone"), HERE)
    return m


def tape():
    m = Model("no_entry_tape")
    n = m.node("no_entry_tape")
    _cones(n, move(-1.38, 0, 0), move(1.38, 0.03, 0) @ turn("z", 40))
    # The tape hangs, turns over once and flutters a little; its ends are knotted round the cones.
    s = np.r_[np.linspace(-1.355, 0.35, 11), np.linspace(0.45, 1.05, 9), 1.15, 1.25, 1.355]
    mid = np.stack([s, 0.015 + 0.030 * np.sin(s * 3.1), 0.500 + 0.115 * (s / 1.355) ** 2], 1)
    roll = np.radians(12 * np.sin(s * 2.3) + 180 / (1 + np.exp(-(s - 0.75) * 14)))
    up = np.stack([0 * s, np.sin(roll), np.cos(roll)], 1) * 0.035
    front = sheet(np.stack([mid - up, mid + up]), s[None], np.array([[-0.035], [0.035]]), limit=80)
    n.mesh("tape", "yellow", front, weight=1.5)
    n.mesh("tape back", "yellow", behind(front), weight=1.5)
    band = lathe([(0.0455, -0.030), (0.0475, -0.028), (0.0445, 0.030), (0.0425, 0.028)], 12)
    n.mesh("knot", "yellow", band, move(-1.38, 0, 0.605), move(1.38, 0.03, 0.605))
    tails = [tube([(x, y, 0.60), (x + dx, y + 0.03, 0.53), (x + dx * 1.6, y + 0.05, 0.40)], 0.018, 4, squash=0.08) for x, y, dx in ((-1.43, 0.02, -0.03), (1.43, 0.05, 0.04))]
    n.mesh("tails", "yellow", merge(tails))
    return m


def cone_paint(c):
    i = c.on("cone")
    z = c.at[i, 2]
    c.rgb[i] *= 0.9 + 0.15 * cloud(c.at[i], 0.12, 3)[:, None]
    band = np.maximum(c._step(np.abs(z - 0.300) - 0.050), c._step(np.abs(z - 0.480) - 0.050))
    age.stain(c, i, "#dfe1df", band, 0.35)
    c.high[i] += (0.0006 * band).astype(np.float32)
    age.stain(c, i, "#6a5a4a", np.clip(cloud(c.at[i], 0.03, 5) - 0.68, 0, 0.2) * 3, 0.9)
    for name in ("tape", "tape back"):
        i = c.on(name)
        u, v = c.grain[i, 0], c.grain[i, 1]
        age.stain(c, i, "#eebb0c", np.ones(len(i), np.float32), 0.35)
        cell = u - np.round(u / 0.68) * 0.68
        words = Picture(0.50, 0.066, 2000, "#eebb0c")
        words.put(art.words("立入禁止", 0.042, "#141413", "tx", 0.12), -0.120, 0.0).put(art.words("KEEP OUT", 0.034, "#141413", "bd", 0.08), 0.125, 0.0)
        c._ink(words, i, cell, v, worn=0.03)
        bars = c._step(np.abs(((u + v) / 0.060) % 1 - 0.5) * 0.060 - 0.015) * (np.abs(cell) > 0.260)
        age.stain(c, i, "#161615", bars, 0.4)
