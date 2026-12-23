"""A kei truck, cab over the front wheels and an open bed with drop sides, 3.40 x 1.48 x 1.80."""

import numpy as np

import age
import coach
from coach import BOTH, Coach, gap, gaps, seals, side
from kit import mesh as meshes
from kit.field import half
from kit.mesh import box, curve, look, move, tube
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame, face, rect
from sheetmetal import Hole, Line, flanks, lid, prow, rake, seen

SIZE, OVER = 2048, 1
FRONT, REAR, WHEEL, ARCH = 1.020, -0.880, (0.268, 0.145, 0.152), 0.300
ARCHES = ((FRONT, 0.275, ARCH),)
AXLES = ((FRONT, 0.648), (REAR, 0.640))
FLOOR, GATE = 0.620, 0.280  # height of the bed, height of its sides
FORE, AFT, WIDE = 0.440, -1.680, 0.735

GLASS = {"door": side((1.480, 1.005), (1.215, 1.500), (1.135, 1.590), (0.690, 1.615), (0.690, 0.995), corner=0.028)}
SHIELD = Hole(seen(0, 30.1, (1.435, 0, 1.345)), [(-0.655, -0.365), (0.655, -0.365), (0.580, 0.350), (-0.580, 0.350)], 0.050, 0.30)
BACK = Hole(seen(180, -1.7, (0.520, 0, 1.320)), [(-0.510, -0.175), (0.510, -0.175), (0.480, 0.175), (-0.480, 0.175)], 0.040, 0.20)
LAMP = Hole(seen(30, 5, (1.640, 0.545, 0.765)), [(-0.165, -0.085), (0.080, -0.095), (0.150, -0.030), (0.160, 0.105), (0.020, 0.095), (-0.165, 0.045)], 0.016, 0.28)
GRILLE = Hole(face("+x", 1.65, 0, 0.750), [(-0.375, -0.045), (0.375, -0.045), (0.370, 0.035), (-0.370, 0.035)], 0.012, 0.25)
MOUTH = Hole(face("+x", 1.65, 0, 0.420), [(-0.400, -0.045), (0.400, -0.045), (0.420, 0.045), (-0.420, 0.045)], 0.022, 0.25)


def shell():
    nose = prow(Line((0.26, 1.645), (0.32, 1.686), (0.42, 1.700), (0.56, 1.699), (0.70, 1.690), (0.86, 1.664), (1.00, 1.632), (1.12, 1.598)), 0.100, 0.60, 2.6)
    screen = rake((1.645, 0.985), (1.228, 1.705), 0.075, 0.60, 2.2, 0.014)
    roof = lid(Line((1.42, 1.655), (1.24, 1.728), (1.05, 1.772), (0.85, 1.796), (0.66, 1.800), (0.45, 1.788)), 0.036, 0.60, 2.4)
    tail = rake((0.500, 0.300), (0.545, 1.780), 0.012, 0.60, 2.4, 0.0, -1)
    section = Line((0.26, 0.700), (0.34, 0.721), (0.45, 0.7285), (0.62, 0.7335), (0.80, 0.7385), (0.92, 0.7385), (1.02, 0.733), (1.20, 0.717), (1.45, 0.688), (1.65, 0.657), (1.80, 0.630))
    plan = Line((0.45, 0.0), (1.00, 0.0), (1.25, -0.006), (1.45, -0.028), (1.60, -0.064), (1.70, -0.100))
    front = nose.meet(screen, 0.030).meet(roof, 0.070).meet(tail, 0.030)
    return front.meet(flanks(section, plan, ARCHES, 0.006), 0.060).meet(half("z", 0.300, -1), 0.025)


def build():
    m = Model("kei_truck")
    c = Coach(shell(), ARCHES, 0.480, ((0.44, 0.0, 0.25), (1.76, 0.80, 1.86)))
    c.holes = [LAMP, GRILLE]
    c.deep = [(GLASS["door"], True), (SHIELD, False), (BACK, False), (MOUTH, False)]
    near = m.node("near")
    c.body(near, 940, step=0.007, floor=0.36, depth=0.018)
    c.pane(near, "glass door", "pane", GLASS["door"], -0.007, (0.20, 0.17))
    c.pane(near, "glass shield", "pane", SHIELD, -0.003, (0.11, 0.11), both=False)
    c.pane(near, "glass back", "pane", BACK, -0.003, (0.30, 0.30), both=False)
    c.pane(near, "headlamp", "clear lamp", LAMP, -0.001, 0.080, material="atlas", weight=1.3)
    c.pane(near, "mouth", "plastic", MOUTH, -0.018, (0.13, 0.12), both=False, material="atlas")
    c.pane(near, "grille", "plastic", GRILLE, -0.004, (0.11, 0.10), both=False, material="atlas")
    coach.wheels(near, AXLES, *WHEEL, "steel", sides=24)
    fittings(near, c)
    bed(near)
    chassis(near)
    far = m.node("far")
    windows = [("glass door", "pane", GLASS["door"], True), ("glass shield", "pane", SHIELD, False), ("glass back", "pane", BACK, False)]
    c.far(far, 120, [*windows, ("headlamp", "clear lamp", LAMP, True), ("grille", "plastic", GRILLE, False)])
    bed(far, True)
    far.mesh("chassis far", "under", box(2.30, 0.80, 0.16, 0), move(-0.45, 0, 0.47), weight=0.3)
    coach.far_wheels(far, AXLES, WHEEL[0], WHEEL[1], 0.728)
    return [m]


def fittings(n, c):
    coach.mirrors(n, (1.480, 0.880, 1.165), "plastic", "atlas", (0.045, 0.080, 0.110), (-0.03, -0.14, -0.05), 130)
    coach.wipers(n, c.shell, [((1.615, 0.330, 1.030), (1.520, -0.300, 1.130)), ((1.625, -0.250, 1.025), (1.500, -0.600, 1.120))], 0.02)
    n.many(*BOTH).mesh("handle", "plastic", box(0.140, 0.026, 0.028, 0.009, 1), move(0.735, 0.742, 0.905))
    coach.plates(n, look((1.706, 0, 0.545), (1, 0, 0.02)), look((-1.712, -0.02, 0.470), (-1, 0, 0)))
    n.many(*BOTH).mesh("side lamp", "amber lamp", box(0.050, 0.010, 0.024, 0.003), move(1.430, 0.722, 0.800))
    n.mesh("aerial", "plastic", tube([(1.27, -0.60, 1.660), (1.21, -0.61, 1.720), (0.98, -0.62, 1.94)], [0.010, 0.006, 0.003], 5))


def bed(n, far=False):
    """Floor, three drop sides with latches, and the guard frame behind the cab."""
    tag, w = (" far", 0.3) if far else ("", 1.0)
    long, mid = FORE - AFT, (FORE + AFT) / 2
    bevel = 0 if far else 0.006
    n.mesh(f"floor{tag}", "body", box(long, 2 * WIDE - 0.05, 0.045, 0), move(mid, 0, FLOOR - 0.0225), weight=0.8 * w, material="paint")
    n.many(*BOTH).mesh(f"gate side{tag}", "body", box(long - 0.02, 0.030, GATE, bevel), move(mid, WIDE - 0.015, FLOOR - 0.02 + GATE / 2), weight=w, material="paint")
    n.mesh(f"gate back{tag}", "body", box(0.030, 2 * WIDE - 0.075, GATE, bevel), move(AFT + 0.015, 0, FLOOR - 0.02 + GATE / 2), weight=w, material="paint")
    n.mesh(f"bulkhead{tag}", "body", box(0.030, 2 * WIDE - 0.075, GATE, bevel), move(FORE - 0.015, 0, FLOOR - 0.02 + GATE / 2), weight=w, material="paint")
    if far:
        for z in (1.54,):
            n.mesh("guard far", "body", box(0.035, 1.20, 0.035, 0).open((0, 0, -1)), move(FORE - 0.02, 0, z), weight=0.3, material="paint")
        n.many(*BOTH).mesh("guard post far", "body", box(0.035, 0.035, 0.70, 0).open((0, 0, -1)).open((0, 0, 1)), move(FORE - 0.02, 0.585, 1.21), weight=0.3, material="paint")
        n.many(*BOTH).mesh("rear lamp far", "red lamp", box(0.04, 0.32, 0.10, 0), move(AFT - 0.005, 0.520, 0.475), weight=0.4)
        return
    # The frame that keeps a load off the cab: a bent tube, a crossbar and thin uprights.
    x, r = FORE - 0.020, 0.017
    hoop = [(x, -0.600, 0.86), (x, -0.600, 1.44), (x, -0.585, 1.51), (x, -0.53, 1.555), (x, 0.53, 1.555), (x, 0.585, 1.51), (x, 0.600, 1.44), (x, 0.600, 0.86)]
    n.mesh("guard", "body", tube(hoop, r, 7), material="paint")
    n.mesh("guard bar", "body", tube([(x, -0.60, 1.14), (x, 0.60, 1.14)], 0.013, 6, caps=False), material="paint")
    n.many(*(move(0, y, 0) for y in (-0.36, -0.12, 0.12, 0.36))).mesh("guard rod", "body", tube([(x, 0, 0.88), (x, 0, 1.545)], 0.008, 5, caps=False), material="paint", weight=0.7)
    # Latches at the ends of the sides, hinges below them, hooks for ropes.
    ends = [q @ move(a, WIDE + 0.004, FLOOR + GATE - 0.070) for q in BOTH for a in (AFT + 0.055, FORE - 0.055)]
    n.mesh("latch", "steel", box(0.060, 0.016, 0.075, 0.004), *ends)
    n.mesh("latch lever", "steel", tube([(0, 0.010, 0.02), (0.0, 0.020, -0.01), (0.0, 0.016, -0.075)], [0.007, 0.007, 0.005], 5), *ends)
    under = [q @ move(a, WIDE - 0.004, FLOOR - 0.022) for q in BOTH for a in (-1.45, -0.62, 0.21)]
    back = [move(AFT + 0.004, y, FLOOR - 0.022) @ turn("z", 90) for y in (-0.48, 0.48)]
    n.mesh("hinge", "steel", box(0.090, 0.022, 0.034, 0.005), *under, *back)
    hook = tube(curve([(-0.05, 0.0, 0.03), (-0.045, 0.016, -0.02), (0, 0.022, -0.035), (0.045, 0.016, -0.02), (0.05, 0.0, 0.03)], 7), 0.0055, 5, caps=False)
    n.mesh("hook", "steel", hook, *(q @ move(a, WIDE - 0.018, FLOOR - 0.050) for q in BOTH for a in (-1.20, -0.35, 0.00)))
    n.many(*BOTH).mesh("rear lamp", "red lamp", box(0.050, 0.320, 0.100, 0.008), move(AFT - 0.005, 0.520, 0.475), weight=1.3)


def chassis(n):
    n.many(*BOTH).mesh("rail", "under", box(2.40, 0.055, 0.110, 0), move(-0.42, 0.340, 0.490))
    n.mesh("cross member", "under", box(0.050, 1.36, 0.060, 0), *(move(x, 0, 0.560) for x in (-1.60, -1.10, -0.55, 0.0, 0.40)))
    n.mesh("axle", "under", tube([(REAR, -0.57, 0.265), (REAR, 0.57, 0.265)], 0.038, 7))
    n.mesh("differential", "under", box(0.21, 0.21, 0.20, 0.05), move(REAR, 0, 0.265))
    n.mesh("shaft", "under", tube([(REAR + 0.1, 0, 0.27), (0.6, 0, 0.36)], 0.028, 6))
    spring = tube(curve([(-0.46, 0, 0.13), (-0.2, 0, 0.055), (0, 0, 0.035), (0.2, 0, 0.055), (0.46, 0, 0.12)], 8), 0.026, 4, squash=0.8)
    n.many(*BOTH).mesh("spring", "under", spring, move(REAR, 0.480, 0.290))
    n.mesh("tank", "under", box(0.56, 0.30, 0.21, 0.035), move(-0.16, 0.510, 0.440))
    n.mesh("battery", "plastic", box(0.24, 0.18, 0.20, 0.010), move(0.08, -0.500, 0.450))
    n.mesh("spare", "tyre", coach.tyre(0.262, 0.130, 0.152, 16, 0.0), move(-1.340, 0, 0.440))
    n.mesh("exhaust", "steel", tube([(0.3, -0.26, 0.38), (-0.6, -0.27, 0.36), (-0.75, -0.42, 0.42), (-1.10, -0.42, 0.40), (-1.66, -0.44, 0.355)], 0.021, 7))
    n.mesh("silencer", "steel", tube([(-1.12, -0.42, 0.395), (-1.50, -0.43, 0.375)], 0.065, 10))
    # Mudguards over the rear wheels, the bar below the tail.
    a = np.radians(np.linspace(12, 168, 9))
    arc = np.stack([REAR + 0.325 * np.cos(a), 0.275 + 0.325 * np.sin(a)], 1)
    top = np.stack([np.stack([arc[:, 0], np.full(9, y), arc[:, 1]], 1) for y in (0.545, 0.715)])
    out = np.stack([np.cos(a), 0 * a, np.sin(a)], 1)
    s = np.linspace(0, 0.9, 9)[None]
    n.many(*BOTH).mesh("mudguard", "plastic", meshes.sheet(top, s, np.array([[0.0], [0.17]]), np.stack([out, out]), limit=40))
    n.many(*BOTH).mesh("mudguard inside", "under", meshes.sheet(top[::-1] - 0.004 * out, s, np.array([[0.0], [0.17]]), np.stack([-out, -out]), limit=40), weight=0.5)
    n.many(*BOTH).mesh("mud flap", "plastic", box(0.007, 0.165, 0.170, 0), move(REAR - 0.325, 0.630, 0.260))
    n.mesh("rear bar", "plastic", box(0.040, 1.30, 0.055, 0.008), move(-1.640, 0, 0.385))


def paint(c):
    lines(c)
    seals(c, [*GLASS.values(), SHIELD, BACK], wide=0.014)
    seals(c, [LAMP], wide=0.004)
    seals(c, [GRILLE], wide=0.010)
    c.fill(SHIELD.frame, lambda s, t: np.maximum(np.abs(t + 0.395) - 0.040, np.abs(s) - 0.62), (0.7, 0.5), "plastic", "body*", near=0.3)
    coach.bars(c, "mouth*", 0.030)
    coach.bars(c, "grille*", 0.026)
    light = (50, 56, 58, 255)
    coach.indoors(c, ("glass door*",), (0, 1.30), [([(1.32, 1.02), (1.10, 1.56), (0.72, 1.59), (0.72, 1.02)], light)], [(0.80, 1.47, (24, 26, 27, 255))], (1.20, 1.14), [(1.60, 0.94), (1.57, 1.05), (1.30, 1.04), (1.26, 0.94)])
    coach.ahead(c, SHIELD, "glass shield*", 0.33, 0.93, light=(96, 104, 106, 255))
    coach.frit(c, SHIELD, "glass shield*", 0.024)
    coach.frit(c, BACK, "glass back*", 0.012)
    coach.frit(c, GLASS["door"], "glass door*", 0.010)
    a = coach.reflector(LAMP, [(-0.045, 0.000, 0.066)], amber=[(0.070, -0.075), (0.140, -0.026), (0.148, 0.095), (0.085, 0.092)])
    c.print(a, LAMP.frame, "headlamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.06)
    coach.frit(c, LAMP, "headlamp*", 0.0035)
    boards(c)
    i = c.on("rear lamp*")
    y = np.abs(c.at[i, 1]) - 0.520
    c.coat(i[y < -0.075], "clear lamp")
    c.coat(i[y > 0.060], "amber lamp")
    for at in (-0.075, 0.060):
        c.groove(i, np.abs(y - at), 0.004, 0.003, 0.7)
    coach.lettered(c, yellow=True, kind="480", number="56", kana="し")
    coach.finish(c, WHEEL, ARCHES, "steel", 0.80, size="145R12 6PR")
    coach.road(c, 0.95, [(REAR, ARCH)], 0.55, ("gate*", "floor*", "bulkhead*", "guard*"))


def boards(c):
    """Panels pressed into the sides; a ribbed floor that loads have scratched through to the metal."""
    z = FLOOR - 0.02 + GATE / 2
    for x in (-1.32, -0.62, 0.08):
        for y in (WIDE, WIDE - 0.03, -WIDE, -WIDE + 0.03):
            f = Frame((x, y, z), (-1, 0, 0), (0, 0, 1)) if y in (WIDE, -WIDE + 0.03) else Frame((x, y, z), (1, 0, 0), (0, 0, 1))
            c.press(f, rect(0.600, 0.165, 0.020), (0.33, 0.12), "gate side*", near=0.012, depth=0.008, soft=0.012)
    for y in (-0.46, 0.0, 0.46):
        for x, way in ((AFT, -1), (AFT + 0.03, 1)):
            c.press(Frame((x, y, z), (0, way, 0), (0, 0, 1)), rect(0.390, 0.165, 0.020), (0.22, 0.12), "gate back*", near=0.012, depth=0.008, soft=0.012)
    i = c.on("floor*")
    y = c.at[i, 1]
    rib = np.abs(y / 0.115 - np.round(y / 0.115)) * 0.115
    c.high[i] += (0.005 * np.clip((0.030 - rib) / 0.012, 0, 1)).astype(np.float32)
    # Scuffs run lengthwise, most of them on top of the ribs and in the middle; rust starts there and in the corners.
    i = i[c.normal[i, 2] > 0.7]
    p = c.at[i]
    along = p * np.array([0.10, 1.0, 1.0], np.float32)
    worn = 0.55 * cloud(along, 0.030, 71) + 0.45 * cloud(along, 0.009, 72) + 0.12 * (np.abs(p[:, 1] / 0.115 - np.round(p[:, 1] / 0.115)) < 0.20)
    middle = np.clip(1.15 - np.abs(p[:, 1]) / 0.75, 0, 1)
    m = np.clip((worn - 0.74 + 0.10 * middle) / 0.07, 0, 1)
    age.stain(c, i, "#8a8a86", m * 0.75, 0.42)
    c.metal[i] += (0.55 - c.metal[i]) * m * 0.7
    patch = 0.6 * cloud(p, 0.22, 73) + 0.4 * cloud(along, 0.012, 74)
    age.stain(c, i, "#7a4524", np.clip((patch - 0.60) / 0.10, 0, 1) * (0.35 + 0.5 * m), 0.88)
    age.film(c, i, "#7d776a", 0.30, 75)
    low = c.on("gate*", "bulkhead*", "guard*")
    age.rust(c, low, 0.10)


def lines(c):
    frame = lambda *p, **k: gaps(c, p, **k)
    frame((1.315, 0.545), (1.430, 0.600), (1.510, 0.720), (1.545, 0.880), (1.540, 0.990), (1.495, 1.060), (1.280, 1.490), (1.170, 1.625), (1.060, 1.660), (0.660, 1.678), (0.630, 1.655), (0.625, 1.500), (0.622, 0.420), (0.632, 0.385), (0.735, 0.380), smooth=120)
    ahead = face("+x", 1.65, 0, 0)
    gap(c, ahead, [(-0.480, 0.905), (-0.300, 0.888), (0, 0.882), (0.300, 0.888), (0.480, 0.905)], "body*", near=0.4, smooth=30)
    gap(c, ahead, [(-0.740, 0.612), (-0.500, 0.625), (0, 0.630), (0.500, 0.625), (0.740, 0.612)], "body*", near=0.6, smooth=30)
    c.press(Frame((0.735, 0.735, 0.905), coach.LEFT.right, coach.LEFT.up), rect(0.120, 0.058, 0.027), (0.1, 0.06), "body*", near=0.2, depth=0.010, soft=0.012)
    i, s, t = c._near(face("+z", 0, 0, 1.75), ("body*",), (0.7, 1.8), 0.2, 0.5)
    c.groove(i, np.where((t < 1.20) & (t > 0.56), np.abs(np.abs(s) - 0.572), 1), 0.012, 0.004, 0.75)
    for y in (-0.30, -0.10, 0.10, 0.30):
        c.groove(i, np.where((t < 1.08) & (t > 0.62), np.abs(s - y), 1), 0.028, 0.004, 0.05)
