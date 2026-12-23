"""A small pumper of the fire service, 5.70 x 1.90 x 2.60: crew cab, pump bay, lockers with shutters, ladder and hose reel on top."""

import numpy as np

import age
import coach
from coach import BOTH, Coach, gap, gaps, large, seals, side
from kit import art
from kit.field import box as block
from kit.field import half, prism
from kit.mesh import box, curve, lathe, look, merge, move, tube
from kit.model import HERE, Model, turn
from kit.paint import Frame, face, rect
from pictures import Picture
from sheetmetal import Hole, Line, flanks, lid, prow, rake, seen

SIZE, OVER = 2048, 1
FRONT, REAR, WHEEL, ARCH = 1.740, -1.060, (0.372, 0.205, 0.215), 0.415
ARCHES, WELLS = ((FRONT, 0.380, ARCH),), ((REAR, 0.380, 0.440),)
AXLES = ((FRONT, 0.820), (REAR, 0.815))
RED, WHITE = "#b3131a", "#eceeec"
FORE, AFT, DECK = -0.170, -2.810, 1.660  # the locker body

GLASS = {
    "front": side((2.460, 1.225), (2.215, 1.830), (2.110, 1.950), (1.680, 1.965), (1.680, 1.190), corner=0.035),
    "crew": side((1.530, 1.965), (0.750, 1.955), (0.750, 1.190), (1.530, 1.190), corner=0.045),
}
SHIELD = Hole(seen(0, 23.1, (2.605, 0, 1.650)), [(-0.810, -0.455), (0.810, -0.455), (0.755, 0.440), (-0.755, 0.440)], 0.060, 0.30)
LAMP = Hole(seen(16, 0, (2.800, 0.665, 0.800)), [(-0.180, -0.090), (0.160, -0.090), (0.200, 0.080), (-0.180, 0.090)], 0.022, 0.30)
GRILLE = Hole(face("+x", 2.8, 0, 0.985), [(-0.640, -0.060), (0.640, -0.060), (0.620, 0.060), (-0.620, 0.060)], 0.016, 0.28)
MOUTH = Hole(face("+x", 2.8, 0, 0.520), [(-0.430, -0.048), (0.430, -0.048), (0.450, 0.048), (-0.450, 0.048)], 0.020, 0.28)
LOCKERS = {"one": side((-0.250, 1.575), (-1.360, 1.575), (-1.360, 0.905), (-0.250, 0.905), corner=0.012), "two": side((-1.440, 1.575), (-2.730, 1.575), (-2.730, 0.905), (-1.440, 0.905), corner=0.012)}
STERN = Hole(face("-x", -2.8, 0, 1.200), [(-0.560, -0.400), (0.560, -0.400), (0.560, 0.375), (-0.560, 0.375)], 0.012, 0.25)


def cab():
    nose = prow(Line((0.30, 2.800), (0.36, 2.832), (0.48, 2.850), (0.66, 2.850), (0.88, 2.843), (1.06, 2.826), (1.22, 2.800)), 0.090, 0.76, 3.0)
    screen = rake((2.815, 1.170), (2.405, 2.130), 0.075, 0.76, 2.4, 0.012)
    roof = lid(Line((2.60, 2.090), (2.42, 2.165), (2.20, 2.212), (1.90, 2.234), (1.40, 2.240), (0.90, 2.236), (0.50, 2.220)), 0.038, 0.76, 2.8)
    section = Line((0.30, 0.905), (0.38, 0.926), (0.55, 0.938), (0.80, 0.946), (1.02, 0.950), (1.18, 0.946), (1.45, 0.924), (1.80, 0.888), (2.05, 0.860), (2.25, 0.832))
    plan = Line((0.50, 0.0), (2.10, 0.0), (2.40, -0.008), (2.65, -0.036), (2.85, -0.095))
    front = nose.meet(screen, 0.030).meet(roof, 0.075).meet(half("x", 0.555, -1), 0.035)
    return front.meet(flanks(section, plan, ARCHES, 0.007), 0.070).meet(half("z", 0.360, -1), 0.025)


def lockers():
    outline = [(FORE, 0.500), (FORE, DECK), (AFT, DECK), (AFT, 0.560), (REAR, 0.560), (REAR, 0.500)]
    return prism([(z, x) for x, z in outline], -0.940, 0.940, "y", 0.022, 0.018)


def build():
    m = Model("fire_engine")
    n = m.node("fire_engine")
    c = Coach(cab(), ARCHES, 0.600, ((0.48, 0.0, 0.30), (2.92, 1.02, 2.30)))
    c.holes = [LAMP, GRILLE]
    c.deep = [*((h, True) for h in GLASS.values()), (SHIELD, False), (MOUTH, False)]
    c.body(n, 1250, step=0.009, twin=False, floor=0.42, depth=0.018, material="atlas")
    for name, hole in GLASS.items():
        c.pane(n, f"glass {name}", "pane", hole, -0.007, (0.24, 0.22), weight=0.8)
    c.pane(n, "glass shield", "pane", SHIELD, -0.003, (0.14, 0.15), both=False, weight=0.8)
    c.pane(n, "headlamp", "clear lamp", LAMP, -0.001, 0.090, material="atlas", weight=1.5)
    c.pane(n, "mouth", "plastic", MOUTH, -0.016, (0.15, 0.14), both=False, material="atlas", weight=0.7)
    c.pane(n, "grille", "plastic", GRILLE, -0.004, (0.14, 0.11), both=False, material="atlas")
    s = np.linspace(-1, 1, 9)
    for k, z in enumerate((-0.030, 0.0, 0.030)):
        c.strip(n, f"slat {k}", "chrome", GRILLE.frame, np.stack([s * 0.615, 0 * s + z], 1), 0.012, 0.005)
    b = Coach(lockers(), WELLS, 0.560, ((AFT - 0.05, 0.0, 0.44), (FORE + 0.05, 1.0, DECK + 0.05)))
    b.deep = [*((h, True) for h in LOCKERS.values()), (STERN, False)]
    b.body(n, 420, step=0.011, twin=False, floor=0.60, name="rear", depth=0.030, material="atlas")
    for name, hole in LOCKERS.items():
        b.pane(n, f"shutter {name}", "alu", hole, -0.028, 0.70, material="atlas", weight=0.9)
    b.pane(n, "shutter stern", "alu", STERN, -0.028, 0.70, both=False, material="atlas", weight=0.9)
    coach.wheels(n, AXLES, *WHEEL, "steel")
    n.mesh("inner tyre", "tyre", coach.tyre(WHEEL[0], WHEEL[1], WHEEL[2], 14), *coach.stand(REAR, 0.590, WHEEL[0]), weight=0.3)
    fittings(n, c)
    pump(n)
    top(n)
    signals(n)
    m.mark("beacon", (2.06, 0, 2.56))
    return [m]


def fittings(n, c):
    coach.mirrors(n, (2.640, 1.090, 1.560), "charcoal", "atlas", (0.050, 0.085, 0.170), (-0.12, -0.17, 0.10))
    coach.wipers(n, c.shell, [((2.800, 0.450, 1.215), (2.745, -0.300, 1.330)), ((2.805, -0.350, 1.210), (2.725, -0.760, 1.320))], 0.02)
    n.many(*BOTH).mesh("handle", "plastic", box(0.150, 0.028, 0.032, 0.009, 1), move(1.760, 0.958, 1.065), move(0.860, 0.958, 1.065))
    coach.plates(n, look((2.858, 0, 0.660), (1, 0, 0)), look((AFT - 0.012, 0.0, 0.680), (-1, 0, 0)))
    n.many(*BOTH).mesh("rail", "under", box(3.10, 0.060, 0.170, 0), move(-1.10, 0.340, 0.570))
    n.mesh("axle", "under", tube([(REAR, -0.60, 0.365), (REAR, 0.60, 0.365)], 0.055, 6, caps=False))
    n.mesh("differential", "under", box(0.30, 0.32, 0.28, 0.07), move(REAR, 0, 0.365))
    n.mesh("tank", "under", box(0.62, 0.36, 0.30, 0.04), move(0.20, 0.66, 0.560), move(0.20, -0.66, 0.560))
    n.many(*BOTH).mesh("cab step", "alu", box(0.420, 0.150, 0.030, 0.006), move(1.080, 0.900, 0.420))
    n.many(*BOTH).mesh("mud flap", "plastic", box(0.008, 0.420, 0.260, 0), move(REAR - 0.455, 0.710, 0.310))
    n.many(*BOTH).mesh("side lamp", "amber lamp", box(0.055, 0.012, 0.028, 0.003), move(2.330, 0.945, 0.900), move(-0.60, 0.945, 0.640), move(-2.30, 0.945, 0.640))
    n.mesh("tail step", "alu", box(0.150, 1.700, 0.036, 0.008), move(AFT - 0.050, 0, 0.500))
    grab = tube([(0, 0, -0.26), (-0.045, 0, -0.26), (-0.045, 0, 0.26), (0, 0, 0.26)], 0.012, 6)
    n.many(*BOTH).mesh("grab bar", "chrome", grab, move(AFT, 0.740, 1.260))
    hold = tube([(0, 0, -0.30), (0, 0.045, -0.30), (0, 0.045, 0.30), (0, 0, 0.30)], 0.012, 6)
    n.many(*BOTH).mesh("hand rail", "chrome", hold, move(0.660, 0.935, 1.320))


def pump(n):
    """The bay between cab and lockers: gauges, valves and couplings on either side."""
    n.many(*(HERE, turn("z", 180) @ move(-0.385, 0, 0))).mesh("panel", "alu", box(0.640, 0.030, 0.860, 0.006), move(0.1925, 0.810, 1.110), weight=1.2)
    n.mesh("bay", "red", box(0.690, 1.600, 0.970, 0), move(0.190, 0, 1.080), weight=0.35)
    n.mesh("bay lid", "alu", box(0.700, 1.880, 0.040, 0.008), move(0.190, 0, 1.580), weight=0.7)
    n.mesh("bay floor", "alu", box(0.700, 1.880, 0.040, 0.008), move(0.190, 0, 0.690), weight=0.5)
    pipe = lathe([(0.040, -0.02), (0.040, 0.050), (0.056, 0.055), (0.056, 0.080), (0.050, 0.085), (0.058, 0.090), (0.058, 0.125), (0.030, 0.130), (0, 0.130)], 14, sharp=30)
    out = [q @ move(x, 0.825, z) @ turn("x", -90) for q in BOTH[:1] for x, z in ((0.045, 0.870), (0.335, 0.870))]
    out += [turn("z", 180) @ move(-0.385 + x, 0.825, z) @ turn("x", -90) for x, z in ((0.045, 0.870), (0.335, 0.870))]
    n.mesh("coupling", "brass", pipe, *out)
    big = lathe([(0.070, -0.02), (0.070, 0.040), (0.092, 0.045), (0.092, 0.110), (0.040, 0.116), (0, 0.116)], 16, sharp=30)
    spots = [move(0.190, 0.825, 1.060) @ turn("x", -90), turn("z", 180) @ move(-0.195, 0.825, 1.060) @ turn("x", -90)]
    n.mesh("intake", "alu", big, *spots)
    lever = merge([tube([(0, 0, 0), (0, 0.075, 0)], 0.009, 6), tube([(0, 0.070, 0), (0, 0.082, 0.120)], 0.007, 6), lathe([(0, 0.112), (0.015, 0.118), (0.017, 0.135), (0.010, 0.150), (0, 0.152)], 8).moved(move(0, 0.082, 0))])
    n.mesh("lever", "red", lever, *(m @ move(x, 0.825, 1.200) for m in (HERE, turn("z", 180) @ move(-0.385, 0, 0)) for x in (0.045, 0.335)))
    dial = lathe([(0.062, 0), (0.062, 0.022), (0.054, 0.024), (0.052, 0.018), (0, 0.018)], 16, sharp=30)
    n.mesh("gauge", "chrome", dial, *(m @ move(x, 0.825, 1.430) @ turn("x", -90) for m in (HERE, turn("z", 180) @ move(-0.385, 0, 0)) for x in (0.055, 0.1925, 0.330)), weight=1.8)
    # The reel behind the cab, hose wound on it.
    turns = [(0.045, -0.36)]
    for k in range(11):
        y = -0.35 + 0.0640 * k
        turns += [(0.205, y), (0.226, y + 0.016), (0.230, y + 0.032), (0.226, y + 0.048)]
    turns += [(0.205, 0.354), (0.045, 0.36)]
    n.mesh("reel hose", "red", lathe(turns, 18, "y", sharp=50), move(0.190, 0.310, 1.900))
    flange = lathe([(0.0, -0.007), (0.295, -0.007), (0.295, 0.007), (0, 0.007)], 22, "y", sharp=30)
    n.mesh("reel flange", "alu", flange, move(0.190, -0.055, 1.900) @ turn("z", 180), move(0.190, 0.675, 1.900))
    foot = merge([tube([(-0.24, 0, -0.30), (0, 0, 0)], 0.018, 6), tube([(0.24, 0, -0.30), (0, 0, 0)], 0.018, 6)])
    n.mesh("reel foot", "grey", foot, move(0.190, -0.085, 1.900), move(0.190, 0.705, 1.900))


def top(n):
    """Deck with rails, ladder on the right, suction hose on the left, a tool chest between."""
    long, mid = FORE - AFT, (FORE + AFT) / 2
    n.mesh("deck", "alu", box(long - 0.03, 1.840, 0.012, 0), move(mid, 0, DECK + 0.006), weight=0.6)
    rail = tube(curve([(FORE - 0.05, 0, 0), (FORE - 0.05, 0, 0.17), (FORE - 0.10, 0, 0.215), (AFT + 0.10, 0, 0.215), (AFT + 0.05, 0, 0.17), (AFT + 0.05, 0, 0)], 11), 0.016, 6)
    post = tube([(0, 0, 0), (0, 0, 0.215)], 0.014, 6, caps=False)
    n.many(*BOTH).mesh("deck rail", "chrome", merge([rail, *(post.moved(move(x, 0, 0)) for x in (-0.95, -1.62, -2.25))]), move(0, 0.895, DECK))
    rack = tube([(0, -0.86, 0.0), (0, -0.86, 0.33), (0, -0.30, 0.33), (0, -0.30, 0.0)], 0.018, 6)
    n.mesh("ladder rack", "grey", rack, move(-0.45, 0, DECK), move(-2.50, 0, DECK))
    ladder = lambda half_, reach, z: merge([*(box(reach, 0.024, 0.066, 0.004).moved(move(0, s * half_, z)) for s in (1, -1)), *(tube([(x, -half_, z), (x, half_, z)], 0.0145, 6, caps=False) for x in np.arange(-reach / 2 + 0.16, reach / 2 - 0.05, 0.31))])
    n.mesh("ladder", "alu", merge([ladder(0.205, 3.25, 0.0), ladder(0.165, 3.10, 0.075).moved(move(0.05, 0, 0))]), move(-1.10, -0.580, DECK + 0.385), weight=1.1)
    path = curve([(-0.45, 0.60, 0.085), (-1.5, 0.60, 0.085), (-2.45, 0.60, 0.085), (-2.66, 0.50, 0.085), (-2.62, 0.38, 0.085), (-2.3, 0.36, 0.085), (-1.2, 0.36, 0.085), (-0.50, 0.36, 0.085)], 24)
    n.mesh("suction hose", "rubber", tube(path, 0.055, 9), move(0, 0, DECK))
    n.mesh("suction coupling", "brass", lathe([(0.052, 0), (0.068, 0.004), (0.068, 0.095), (0.030, 0.100), (0, 0.100)], 12, "x"), move(-0.46, 0.60, DECK + 0.085), move(-0.51, 0.36, DECK + 0.085))
    n.mesh("chest", "alu", box(1.05, 0.40, 0.30, 0.008), move(-1.55, 0.02, DECK + 0.162))
    n.mesh("extinguisher", "red", lathe([(0, 0), (0.070, 0.006), (0.075, 0.03), (0.075, 0.38), (0.050, 0.43), (0.022, 0.445), (0.022, 0.49), (0, 0.49)], 12, "x"), move(-0.98, 0.10, DECK + 0.085))


def signals(n):
    """Light bar on two stays with a speaker in the middle, red lamps astern and on the nose."""
    n.many(*BOTH).mesh("bar stay", "red", box(0.150, 0.050, 0.220, 0.008).open((0, 0, 1)).open((0, 0, -1)), move(2.060, 0.480, 2.300))
    n.mesh("bar foot", "charcoal", box(0.240, 1.420, 0.050, 0.012), move(2.060, 0, 2.422))
    lens = block(0.130, 0.270, 0.075, 0.045)
    n.solid("beacon bar", "red lamp", lens, 260, *(q @ move(2.060, 0.425, 2.515) for q in BOTH), step=0.007, reach=0.6, weight=1.4, material="light_red")
    n.mesh("speaker", "grey", box(0.200, 0.290, 0.125, 0.025, 2), move(2.060, 0, 2.510))
    n.mesh("speaker horn", "charcoal", box(0.012, 0.220, 0.080, 0.006), move(2.162, 0, 2.510))
    dome = lathe([(0.062, 0), (0.062, 0.055), (0.048, 0.092), (0, 0.104)], 12, sharp=50)
    n.mesh("beacon stern", "red lamp", dome, *(q @ move(AFT + 0.120, 0.800, DECK + 0.225) for q in BOTH), material="light_red")
    n.mesh("beacon stern foot", "charcoal", box(0.130, 0.130, 0.225, 0.008), *(q @ move(AFT + 0.120, 0.800, DECK + 0.112) for q in BOTH))
    n.mesh("beacon nose", "red lamp", box(0.024, 0.130, 0.050, 0.008), *(q @ move(2.846, 0.330, 1.105) for q in BOTH), material="light_red")
    n.many(*BOTH).mesh("tail lamp", "red lamp", box(0.036, 0.300, 0.110, 0.008), move(AFT - 0.014, 0.740, 0.700), weight=1.4)
    n.many(*BOTH).mesh("work lamp", "clear lamp", box(0.040, 0.160, 0.090, 0.010), move(AFT - 0.018, 0.460, 1.625))


def paint(c):
    livery(c)
    lines(c)
    seals(c, [*GLASS.values(), SHIELD], wide=0.016)
    seals(c, [LAMP], wide=0.005, kind="chrome")
    seals(c, [GRILLE], wide=0.014)
    c.fill(SHIELD.frame, lambda s, t: np.maximum(np.abs(t + 0.482) - 0.036, np.abs(s) - 0.80), (0.9, 0.7), "plastic", "body*", near=0.3)
    coach.bars(c, "mouth*", 0.032)
    light, tinted = (52, 58, 60, 255), (40, 45, 47, 255)
    opposite = [([(2.35, 1.22), (2.08, 1.92), (1.72, 1.93), (1.72, 1.22)], light), ([(1.50, 1.93), (0.78, 1.92), (0.78, 1.22), (1.50, 1.22)], tinted)]
    seats = [(1.80, 1.80, (26, 28, 29, 255)), (0.92, 1.80, (24, 26, 27, 255))]
    coach.indoors(c, ("glass front*", "glass crew*"), (1.6, 1.57), opposite, seats, (2.18, 1.42), [(2.60, 1.14), (2.56, 1.32), (2.28, 1.30), (2.24, 1.14)], size=(2.4, 0.90))
    coach.ahead(c, SHIELD, "glass shield*", 0.42, 1.18)
    coach.frit(c, SHIELD, "glass shield*", 0.030)
    for name, hole in GLASS.items():
        coach.frit(c, hole, f"glass {name}*", 0.014)
    a = coach.reflector(LAMP, [(-0.095, 0.0, 0.066), (0.055, 0.0, 0.066)], amber=[(0.125, -0.085), (0.185, -0.080), (0.195, 0.075), (0.140, 0.080)])
    c.print(a, LAMP.frame, "headlamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.06)
    coach.frit(c, LAMP, "headlamp*", 0.004)
    coach.lenses(c, "beacon bar", "beacon stern", "beacon nose")
    i = c.on("tail lamp")
    y = np.abs(c.at[i, 1]) - 0.740
    c.coat(i[y < -0.060], "clear lamp")
    c.coat(i[y > 0.060], "amber lamp")
    for at in (-0.060, 0.060):
        c.groove(i, np.abs(y - at), 0.005, 0.003, 0.7)
    shutters(c)
    machinery(c)
    coach.lettered(c, kind="800", number="33", kana="さ")
    coach.finish(c, WHEEL, (*ARCHES, *WELLS), "steel", 0.85, size="205/75R16 113L")
    coach.road(c, 0.85, [(REAR, 0.44)], 0.45, ("rear", "shutter*"))


def livery(c):
    i = c.on("body", "rear", "bay")
    p = c.at[i]
    age.stain(c, i, RED, np.ones(len(i), np.float32), 0.18)
    # White bumper, a white line that runs the whole length.
    b = c.on("body")
    x, z = c.at[b, 0], c.at[b, 2]
    age.stain(c, b, "#dfe1e0", c._step(np.maximum(z - 0.665, 2.36 - x)), 0.28)
    c.groove(b, np.where(x > 2.34, np.abs(z - 0.665), 1), 0.007, 0.006, 0.8)
    age.stain(c, i, WHITE, c._step(np.maximum(np.abs(p[:, 2] - 0.862) - 0.016, p[:, 0] - 2.40)) * (np.abs(c.normal[i, 2]) < 0.6), 0.22)
    for k, y in (("+y", 0.94), ("-y", -0.94)):
        c.print(large("東青消防本部", 0.092, WHITE, track=0.12), face(k, 1.140, y, 0.985), "body", near=0.25, worn=0.02)
        c.print(large("水無瀬 1", 0.110, WHITE, track=0.08), face(k, 2.060, y, 0.985), "body", near=0.25, worn=0.02)
        c.print(large("水無瀬町", 0.105, WHITE, track=0.20), face(k, -2.140, y, 0.720), "rear", near=0.2, worn=0.02)
        c.print(large("FIRE", 0.085, WHITE, "bd", 0.25), face(k, -0.385, y, 0.700), "rear", near=0.2, worn=0.02)
    c.print(large("水無瀬 1", 0.075, WHITE, track=0.15), Frame((2.83, 0, 1.095), (0, 1, 0), (0, 0, 1)), "body", near=0.2, worn=0.02)
    c.print(large("東青消防本部", 0.070, WHITE, track=0.12), face("-x", AFT, 0, 1.6225), "rear", near=0.1, worn=0.02)
    for s, x in (("水無瀬", 1.52), ("消防 1", 1.02)):
        c.print(large(s, 0.29, WHITE, track=0.1), Frame((x, 0, 2.24), (0, -1, 0), (1, 0, 0)), "body", near=0.15, worn=0.03)


def lines(c):
    frame = lambda *p, **k: gaps(c, p, **k)
    frame((2.180, 0.700), (2.320, 0.800), (2.480, 1.000), (2.545, 1.180), (2.500, 1.290), (2.275, 1.850), (2.160, 1.985), (2.020, 2.030), (1.640, 2.040), (1.620, 1.960), (1.620, 0.520), (1.632, 0.480), (1.340, 0.476), smooth=110)
    frame((1.590, 0.480), (1.590, 2.040), (0.700, 2.035), (0.672, 1.990), (0.672, 0.520), (0.700, 0.480), (1.590, 0.480))
    gap(c, face("+x", 2.8, 0, 0), [(-0.800, 1.150), (0, 1.140), (0.800, 1.150)], "body*", near=0.4, smooth=20)
    for x in (1.760, 0.860):
        for f in (coach.LEFT, coach.RIGHT):
            c.press(Frame((x, 0, 1.065), f.right, f.up), rect(0.128, 0.064, 0.030), (0.1, 0.06), "body*", near=2.0, depth=0.010, soft=0.012)
    # Doors of the low lockers behind the wheels.
    for f in (coach.LEFT, coach.RIGHT):
        c.outline(Frame((-2.160, 0, 0.720), f.right, f.up), rect(1.120, 0.250, 0.012), (0.7, 0.3), "rear", near=2.0, width=0.005)
    i, s, t = c._near(face("+z", 0, 0, 2.20), ("body*",), (0.9, 2.8), 0.2, 0.5)
    for y in (-0.60, -0.20, 0.20, 0.60):
        c.groove(i, np.where((t < 1.90) & (t > 0.70), np.abs(s - y), 1), 0.030, 0.005, 0.05)


def shutters(c):
    """Slats, a bar to lift them by, rubber at the sides."""
    for name, h in (*LOCKERS.items(), ("stern", STERN)):
        i, s, t = c._near(h.frame, (f"shutter {name}",), h.reach, 3.0, -1)
        row = t / 0.045
        d = np.abs(row - np.round(row)) * 0.045
        c.groove(i, d, 0.008, 0.005, 0.55)
        c.high[i] += (0.004 * np.sqrt(np.clip(d / 0.0225, 0, 1))).astype(np.float32)
        low = h.points[:, 1].min()
        bar = np.abs(t - low - 0.060) < 0.022
        c.coat(i[bar], "charcoal")
        c.rough[i] += 0.06
        c.metal[i[~bar]] = 0.75
        c.fill(h.frame, lambda a, b, h=h: -(h.flat(a, b) + 0.014), h.reach, "rubber", f"shutter {name}", near=3.0, facing=-1)


def machinery(c):
    age.sheet(c, c.on("panel", "chest", "reel flange", "ladder", "deck", "bay lid", "tail step", "cab step"))
    at = lambda x, z: Frame((x, 0.825, z), (-1, 0, 0), (0, 0, 1))
    for x in (0.055, 0.1925, 0.330):
        g = Picture(0.106, 0.106, 3000)
        g.oval(0, 0, 0.0505, 0.0505, "#eceade")
        for k in range(11):
            a = np.radians(225 - 27 * k)
            g.line([(0.036 * np.cos(a), 0.036 * np.sin(a)), (0.046 * np.cos(a), 0.046 * np.sin(a))], "#1c1c1c", 0.0016)
        a = np.radians(200 - 400 * (x - 0.05))
        g.line([(-0.010 * np.cos(a), -0.010 * np.sin(a)), (0.040 * np.cos(a), 0.040 * np.sin(a))], "#b3131a", 0.0024).oval(0, 0, 0.006, 0.006, "#1c1c1c")
        g.put(art.words("MPa", 0.008, "#1c1c1c"), 0, -0.022)
        c.print(g, Frame((x, 0.85, 1.430), (-1, 0, 0), (0, 0, 1)), "gauge", near=0.04, worn=0, film=0, rough=0.12)
    for x, z, s in ((0.045, 0.790, "放水口 1"), (0.335, 0.790, "放水口 2"), (0.190, 0.950, "吸水口"), (0.190, 1.340, "ポンプ操作盤")):
        c.print(art.words(s, 0.016, "#17191b", "ja"), at(x, z), "panel", near=0.01)
    c.screws(at(0, 0), [(-x, z) for x in (-0.110, 0.495) for z in (0.72, 1.11, 1.50)], 0.010, "panel", near=0.01)
    k = c.on("deck", "bay lid", "tail step", "cab step")
    p = c.at[k]
    # Tread plate: short ridges, crosswise by turns.
    a, b = (p[:, 0] + p[:, 1]) / 0.050, (p[:, 0] - p[:, 1]) / 0.050
    odd = (np.floor(a) + np.floor(b)) % 2 == 0
    u, v = a % 1 - 0.5, b % 1 - 0.5
    ridge = np.where(odd, np.hypot(np.maximum(np.abs(u) - 0.30, 0), v), np.hypot(np.maximum(np.abs(v) - 0.30, 0), u))
    c.high[k] += (0.003 * np.clip((0.14 - ridge) / 0.07, 0, 1)).astype(np.float32)
    c.rough[k] = np.where(ridge < 0.10, 0.30, 0.50)
    age.film(c, k, "#5f5b52", 0.55, 81, rough=0.8, up=0.3)
    i = c.on("suction hose")
    along = np.where(np.abs(c.at[i, 0]) < 2.45, c.at[i, 0], c.at[i, 1])
    c.groove(i, np.abs(along / 0.030 - np.round(along / 0.030)) * 0.030, 0.012, 0.006, 0.4)
    i = c.on("chest")
    c.groove(i, np.abs(c.at[i, 2] - DECK - 0.250), 0.005, 0.004, 0.8)
    c.print(art.words("救助器具", 0.045, "#17191b", "tx"), Frame((-1.55, 0.22, DECK + 0.13), (-1, 0, 0), (0, 0, 1)), "chest", near=0.02)
