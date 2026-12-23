"""A tall-boy kei wagon, 3.40 x 1.48 x 1.62."""

import numpy as np

import coach
from coach import BOTH, Coach, gap, gaps, seals, side
from kit.field import half
from kit.mesh import box, look, move, tube
from kit.model import Model
from kit.paint import Frame, face, rect
from sheetmetal import Hole, Line, flanks, lid, prow, rake, seen

SIZE, OVER = 2048, 1
FRONT, REAR, WHEEL, ARCH = 1.135, -1.290, (0.280, 0.155, 0.176), 0.318
ARCHES = ((FRONT, 0.285, ARCH), (REAR, 0.285, ARCH))
AXLES = ((FRONT, 0.648), (REAR, 0.648))

# Side view: the front door's glass, the rear door's, and the doors themselves.
GLASS = {
    "front": side((0.765, 1.030), (0.300, 1.425), (0.215, 1.468), (-0.105, 1.480), (-0.105, 1.012), corner=0.022),
    "rear": side((-0.205, 1.480), (-0.850, 1.468), (-0.975, 1.330), (-1.010, 1.055), (-0.205, 1.015), corner=0.035),
}
SHIELD = Hole(seen(0, 38.5, (0.665, 0, 1.285)), [(-0.655, -0.440), (0.655, -0.440), (0.535, 0.405), (-0.535, 0.405)], 0.050, 0.30)
BACK = Hole(seen(180, 7.0, (-1.585, 0, 1.250)), [(-0.560, -0.225), (0.560, -0.225), (0.520, 0.230), (-0.520, 0.230)], 0.060, 0.25)
LAMP = Hole(seen(38, 8, (1.520, 0.545, 0.790)), [(-0.235, -0.075), (-0.060, -0.135), (0.105, -0.130), (0.165, -0.020), (0.285, 0.125), (0.060, 0.095), (-0.225, 0.015)], 0.018, 0.30)
TAIL = Hole(seen(150, 0, (-1.610, 0.660, 0.985)), [(-0.085, -0.230), (0.060, -0.200), (0.075, 0.180), (0.045, 0.265), (-0.055, 0.265), (-0.055, 0.0)], 0.014, 0.25)
GRILLE = Hole(face("+x", 1.6, 0, 0.735), [(-0.352, -0.045), (0.352, -0.045), (0.346, 0.040), (-0.346, 0.040)], 0.012, 0.25)
MOUTH = Hole(face("+x", 1.6, 0, 0.415), [(-0.430, -0.105), (0.430, -0.105), (0.470, 0.090), (-0.470, 0.090)], 0.035, 0.25)
NUMBER = face("+x", 1.6, 0, 0.440), face("-x", -1.6, 0, 0.520)


def shell():
    """The closed skin: a lower body and the cabin that grows out of it."""
    nose = prow(Line((0.14, 1.640), (0.21, 1.678), (0.31, 1.694), (0.42, 1.700), (0.54, 1.692), (0.64, 1.668), (0.74, 1.640), (0.82, 1.605), (0.90, 1.560)), 0.130, 0.60, 2.5)
    bonnet = lid(Line((1.62, 0.795), (1.50, 0.862), (1.30, 0.925), (1.10, 0.972), (0.95, 1.000), (0.60, 1.030), (-0.5, 1.035), (-1.7, 1.035)), 0.045, 0.60, 2.4)
    tail = prow(Line((0.15, -1.640), (0.23, -1.680), (0.38, -1.700), (0.56, -1.692), (0.66, -1.668), (0.90, -1.660), (1.05, -1.645)), 0.050, 0.60, 2.6, -1)
    section = Line((0.14, 0.684), (0.20, 0.704), (0.26, 0.715), (0.32, 0.717), (0.46, 0.724), (0.62, 0.733), (0.76, 0.7385), (0.86, 0.7375), (0.95, 0.730), (1.05, 0.712))
    plan = Line((-1.70, -0.070), (-1.55, -0.028), (-1.30, -0.006), (-0.80, 0.0), (0.0, 0.0), (0.80, 0.0), (1.15, -0.010), (1.40, -0.045), (1.60, -0.110), (1.70, -0.160))
    lower = nose.meet(bonnet, 0.050).meet(tail, 0.06).meet(flanks(section, plan, ARCHES, 0.006), 0.075).meet(half("z", 0.170, -1), 0.03)
    roof = lid(Line((0.45, 1.500), (0.20, 1.572), (-0.10, 1.606), (-0.50, 1.619), (-0.95, 1.614), (-1.30, 1.592), (-1.60, 1.548)), 0.040, 0.60, 2.2)
    screen = rake((1.045, 0.985), (0.245, 1.560), 0.085, 0.60, 2.2, 0.018)
    gate = rake((-1.652, 1.000), (-1.500, 1.590), 0.040, 0.60, 2.4, 0.016, -1)
    upper = flanks(Line((0.90, 0.724), (1.00, 0.712), (1.20, 0.680), (1.40, 0.640), (1.52, 0.608), (1.62, 0.572)), Line((-1.65, -0.045), (-1.35, -0.014), (-0.90, -0.002), (-0.30, 0.0), (0.30, -0.012), (0.70, -0.032), (1.05, -0.060)))
    cabin = screen.meet(roof, 0.085).meet(gate, 0.10).meet(upper, 0.085).meet(half("z", 0.80, -1), 0.01)
    return lower.join(cabin, 0.022)


def build():
    m = Model("kei_car")
    c = Coach(shell(), ARCHES, 0.470, ((-1.76, 0.0, 0.12), (1.76, 0.80, 1.68)))
    c.holes = [LAMP, TAIL, GRILLE]
    c.deep = [(GLASS["front"], True), (GLASS["rear"], True), (SHIELD, False), (BACK, False), (MOUTH, False)]
    near = m.node("near")
    c.body(near, 1400, depth=0.022)
    for name, hole in GLASS.items():
        c.pane(near, f"glass {name}", "pane", hole, -0.007, (0.20, 0.17))
    c.pane(near, "glass shield", "pane", SHIELD, -0.003, (0.10, 0.10), both=False)
    c.pane(near, "glass back", "pane", BACK, -0.003, (0.13, 0.12), both=False)
    c.pane(near, "headlamp", "clear lamp", LAMP, -0.001, 0.075, material="atlas", weight=1.3)
    c.pane(near, "tail lamp", "red lamp", TAIL, 0.001, 0.080, material="atlas", weight=1.3)
    c.pane(near, "mouth", "plastic", MOUTH, -0.020, (0.12, 0.12), both=False, material="atlas")
    c.pane(near, "grille", "plastic", GRILLE, -0.004, (0.10, 0.10), both=False, material="atlas")
    s = np.linspace(-1, 1, 9)
    for k, z in enumerate((-0.026, 0.000, 0.026)):
        c.strip(near, f"slat {k}", "chrome", GRILLE.frame, np.stack([s * (0.340 - 0.07 * z), 0 * s + z], 1), 0.009, 0.004)
    coach.wheels(near, AXLES, *WHEEL, "cover")
    fittings(near, c)
    far = m.node("far")
    windows = [(f"glass {k}", "pane", h, True) for k, h in GLASS.items()]
    windows += [("glass shield", "pane", SHIELD, False), ("glass back", "pane", BACK, False)]
    c.far(far, 170, [*windows, ("headlamp", "clear lamp", LAMP, True), ("tail lamp", "red lamp", TAIL, True), ("grille", "plastic", GRILLE, False), ("mouth", "plastic", MOUTH, False)])
    coach.far_wheels(far, AXLES, WHEEL[0], WHEEL[1], 0.742)
    return [m]


def fittings(n, c):
    coach.mirrors(n, (0.625, 0.850, 1.098), size=(0.056, 0.112, 0.084))
    coach.wipers(n, c.shell, [((1.000, 0.300, 1.020), (0.880, -0.330, 1.100)), ((1.010, -0.290, 1.015), (0.870, -0.560, 1.090))])
    n.mesh("back wiper", "plastic", tube([(-1.668, 0.02, 1.045), (-1.668, 0.10, 1.060), (-1.660, 0.36, 1.085)], [0.016, 0.009, 0.006], 5))
    handle = box(0.145, 0.026, 0.028, 0.009, 1)
    n.many(*BOTH).mesh("handle", "body", handle, move(-0.020, 0.748, 0.905), move(-0.905, 0.744, 0.920), material="paint")
    coach.plates(n, look((1.706, 0, 0.415), (1, 0, 0.04)), look((-1.708, 0, 0.520), (-1, 0, 0.06)))
    n.mesh("aerial", "plastic", tube([(-1.20, 0.42, 1.560), (-1.24, 0.42, 1.590), (-1.33, 0.42, 1.665)], [0.016, 0.009, 0.004], 5))
    n.mesh("exhaust", "steel", tube([(-1.30, -0.42, 0.215), (-1.64, -0.42, 0.205)], 0.024, 8))
    n.mesh("silencer", "under", box(0.40, 0.24, 0.13, 0.03), move(-1.42, -0.30, 0.235))
    n.mesh("axle", "under", tube([(REAR, -0.58, 0.28), (REAR, 0.58, 0.28)], 0.035, 6))
    n.many(*BOTH).mesh("mud flap", "plastic", box(0.008, 0.150, 0.170, 0), move(REAR - 0.325, 0.640, 0.215))
    n.many(*BOTH).mesh("side lamp", "amber lamp", box(0.040, 0.008, 0.022, 0.003), move(0.745, 0.7415, 0.80))
    n.mesh("stop lamp", "red lamp", box(0.012, 0.150, 0.026, 0.004), move(-1.532, 0, 1.522))


def paint(c):
    gaps_(c)
    seals(c, [*GLASS.values(), SHIELD, BACK], wide=0.014)
    seals(c, [LAMP, TAIL], wide=0.004)
    seals(c, [MOUTH, GRILLE], wide=0.006)
    # The cowl below the windscreen.
    c.fill(SHIELD.frame, lambda s, t: np.maximum(np.abs(t + 0.450) - 0.045, np.abs(s) - 0.62), (0.7, 0.6), "plastic", "body*", near=0.3)
    coach.bars(c, "mouth*", 0.030, (0.36,))
    panes(c)
    lamps(c)
    coach.lettered(c, yellow=True)
    coach.finish(c, WHEEL, ARCHES, "cover")


def gaps_(c):
    frame = lambda *p, **k: gaps(c, p, **k)
    # Front door, rear door, bonnet, gate, bumpers.
    frame((0.905, 1.010), (0.850, 0.960), (0.800, 0.840), (0.775, 0.650), (0.765, 0.420), (0.745, 0.265), smooth=40)
    frame((0.905, 1.010), (0.610, 1.262), (0.345, 1.470), (0.235, 1.512), (0.080, 1.524), (-1.000, 1.512), (-1.080, 1.430), (-1.120, 1.250), (-1.125, 1.000), (-1.115, 0.860), (-1.070, 0.740), (-1.000, 0.620), (-0.945, 0.500), (-0.925, 0.380), (-0.925, 0.258), smooth=120)
    frame((-0.155, 1.522), (-0.152, 1.000), (-0.120, 0.600), (-0.100, 0.265), smooth=40)
    frame((0.745, 0.265), (-0.100, 0.258), (-0.925, 0.258))
    frame((1.300, 0.560), (1.420, 0.590), (1.560, 0.635), width=0.004)
    frame((-1.480, 0.500), (-1.560, 0.560), (-1.640, 0.640), width=0.004)
    gap(c, Frame((0, 0, 1.0), (0, -1, 0), (1, 0, 0)), [(-0.600, 0.985), (-0.560, 1.200), (-0.470, 1.440), (-0.400, 1.555), (-0.2, 1.605), (0, 1.612), (0.2, 1.605), (0.400, 1.555), (0.470, 1.440), (0.560, 1.200), (0.600, 0.985)], "body*", near=0.5, smooth=80)
    back = face("-x", -1.6, 0, 0)
    gap(c, back, [(-0.555, 0.660), (-0.565, 0.900), (-0.560, 1.300), (-0.520, 1.500), (-0.420, 1.556), (0, 1.572), (0.420, 1.556), (0.520, 1.500), (0.560, 1.300), (0.565, 0.900), (0.555, 0.660), (0.500, 0.625), (0, 0.618), (-0.500, 0.625), (-0.555, 0.660)], "body*", near=0.4, smooth=160)
    c.outline(Frame((-1.66, 0, 0.850), back.right, back.up), rect(0.150, 0.080, 0.012), (0.1, 0.06), "body*", near=0.1, width=0.003)
    c.press(Frame((-1.66, 0, 0.850), back.right, back.up), rect(0.120, 0.050, 0.012), (0.1, 0.06), "body*", near=0.1, depth=0.006, soft=0.01)
    c.outline(Frame((-1.235, 0.74, 0.800), coach.LEFT.right, coach.LEFT.up), lambda s, t: np.hypot(s, t) - 0.072, (0.1, 0.1), "body*", near=0.2, width=0.0035)
    for x in (-0.020, -0.905):
        c.press(Frame((x, 0.74, 0.905), coach.LEFT.right, coach.LEFT.up), rect(0.120, 0.058, 0.028), (0.1, 0.06), "body*", near=0.2, depth=0.010, soft=0.012)
    # A rubber strip along either edge of the roof.
    i, s, t = c._near(face("+z", 0, 0, 1.55), ("body*",), (0.7, 1.7), 0.2, 0.5)
    c.groove(i, np.where((t < 0.20) & (t > -1.46), np.abs(np.abs(s) - 0.565), 1), 0.010, 0.004, 0.75)


def panes(c):
    """Black borders and a hint of what is inside."""
    light, tinted = (50, 56, 58, 255), (24, 27, 28, 255)
    opposite = [([(0.60, 1.01), (0.12, 1.45), (-0.10, 1.46), (-0.10, 1.01)], light), ([(-0.24, 1.46), (-0.92, 1.45), (-0.98, 1.03), (-0.24, 1.01)], tinted)]
    seats = [(0.02, 1.34, (26, 28, 29, 255)), (-0.86, 1.34, (15, 16, 17, 255))]
    coach.indoors(c, ("glass front*", "glass rear*"), (0, 1.25), opposite, seats, (0.42, 1.05), [(0.80, 0.94), (0.78, 1.05), (0.50, 1.025), (0.46, 0.94)])
    coach.ahead(c, SHIELD, "glass shield*")
    coach.frit(c, SHIELD, "glass shield*", 0.028)
    coach.frit(c, BACK, "glass back*", 0.034)
    for h, name in zip(GLASS.values(), ("glass front*", "glass rear*")):
        coach.frit(c, h, name, 0.010)
    coach.heater(c, BACK, "glass back*", 0.46)


def lamps(c):
    a = coach.reflector(LAMP, [(-0.070, -0.050, 0.052), (0.055, -0.048, 0.036)], amber=[(0.120, 0.012), (0.228, 0.106), (0.150, 0.084), (0.090, 0.030)])
    c.print(a, LAMP.frame, "headlamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.06)
    b = coach.red_lamp(0.36, 0.60, [(0.075, 0.130, "#a9adae"), (0.130, 0.185, "#a8621f")], [(0.005, -0.09, 0.05), (0.0, 0.225, 0.04)])
    c.print(b, TAIL.frame, "tail lamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.07)
    for h, name in ((LAMP, "headlamp*"), (TAIL, "tail lamp*")):
        coach.frit(c, h, name, 0.0035)
