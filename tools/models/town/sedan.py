"""A mid-size family saloon, 4.50 x 1.75 x 1.45."""

import numpy as np

import coach
from coach import BOTH, Coach, gap, gaps, seals, side
from kit.field import half
from kit.mesh import box, look, move, tube
from kit.model import Model
from kit.paint import Frame, face, rect
from sheetmetal import Hole, Line, flanks, lid, prow, rake, seen

SIZE, OVER = 2048, 1
FRONT, REAR, WHEEL, ARCH = 1.340, -1.290, (0.316, 0.185, 0.203), 0.350
ARCHES = ((FRONT, 0.322, ARCH), (REAR, 0.322, ARCH))
AXLES = ((FRONT, 0.765), (REAR, 0.765))

GLASS = {
    "front": side((0.985, 0.985), (0.520, 1.245), (0.330, 1.325), (0.130, 1.358), (-0.165, 1.372), (-0.165, 0.995), corner=0.022),
    "rear": side((-0.245, 1.372), (-0.560, 1.362), (-0.860, 1.310), (-1.070, 1.215), (-1.215, 1.085), (-1.185, 1.030), (-0.245, 0.997), corner=0.022),
}
SHIELD = Hole(seen(0, 62.0, (0.935, 0, 1.185)), [(-0.685, -0.470), (0.685, -0.470), (0.550, 0.425), (-0.550, 0.425)], 0.060, 0.30)
BACK = Hole(seen(180, 62.0, (-1.455, 0, 1.210)), [(-0.620, -0.355), (0.620, -0.355), (0.520, 0.390), (-0.520, 0.390)], 0.070, 0.25)
LAMP = Hole(seen(40, 12, (2.000, 0.660, 0.690)), [(-0.265, -0.050), (-0.105, -0.095), (0.105, -0.085), (0.340, 0.060), (0.300, 0.090), (0.080, 0.075), (-0.265, 0.020)], 0.014, 0.35)
TAIL = Hole(seen(148, 0, (-2.130, 0.700, 0.855)), [(-0.250, 0.010), (-0.130, -0.080), (0.150, -0.085), (0.165, 0.065), (-0.050, 0.095), (-0.235, 0.080)], 0.014, 0.30)
GRILLE = Hole(face("+x", 2.2, 0, 0.655), [(-0.385, -0.040), (0.385, -0.040), (0.430, 0.036), (-0.430, 0.036)], 0.012, 0.25)
MOUTH = Hole(face("+x", 2.2, 0, 0.375), [(-0.500, -0.095), (0.500, -0.095), (0.425, 0.080), (-0.425, 0.080)], 0.030, 0.25)
FOG = Hole(seen(18, 0, (2.150, 0.660, 0.375)), [(-0.090, -0.050), (0.080, -0.050), (0.080, 0.055), (-0.050, 0.055)], 0.020, 0.25)


def shell():
    nose = prow(Line((0.14, 2.180), (0.20, 2.222), (0.30, 2.246), (0.42, 2.250), (0.54, 2.240), (0.64, 2.212), (0.72, 2.165), (0.80, 2.090)), 0.225, 0.70, 2.3)
    bonnet = lid(
        Line((2.20, 0.690), (2.05, 0.752), (1.85, 0.815), (1.60, 0.872), (1.35, 0.918), (1.05, 0.950), (0.40, 0.975), (-0.60, 0.990), (-1.30, 1.008), (-1.70, 1.030), (-1.95, 1.045), (-2.12, 1.046), (-2.25, 1.020)),
        0.052,
        0.70,
        2.3,
    )
    tail = prow(Line((0.16, -2.160), (0.24, -2.222), (0.36, -2.248), (0.52, -2.250), (0.62, -2.238), (0.72, -2.205), (0.90, -2.185), (1.04, -2.180)), 0.125, 0.70, 2.4, -1)
    section = Line((0.14, 0.812), (0.20, 0.838), (0.28, 0.852), (0.40, 0.858), (0.55, 0.866), (0.70, 0.8740), (0.79, 0.8735), (0.88, 0.860), (0.97, 0.832), (1.06, 0.790))
    plan = Line((-2.25, -0.130), (-2.00, -0.050), (-1.65, -0.012), (-1.20, 0.0), (0.0, 0.0), (1.00, 0.0), (1.50, -0.016), (1.90, -0.072), (2.15, -0.150), (2.25, -0.195))
    lower = nose.meet(bonnet, 0.055).meet(tail, 0.060).meet(flanks(section, plan, ARCHES, 0.010), 0.070).meet(half("z", 0.180, -1), 0.03)
    screen = rake((1.420, 0.930), (0.470, 1.420), 0.115, 0.62, 2.2, 0.026)
    roof = lid(Line((0.75, 1.330), (0.45, 1.402), (0.15, 1.438), (-0.15, 1.4495), (-0.50, 1.446), (-0.85, 1.422), (-1.15, 1.378), (-1.40, 1.320)), 0.045, 0.60, 2.2)
    glass = rake((-1.890, 0.980), (-1.020, 1.432), 0.080, 0.62, 2.3, 0.026, -1)
    upper = flanks(Line((0.88, 0.852), (0.96, 0.826), (1.06, 0.790), (1.18, 0.742), (1.30, 0.685), (1.40, 0.632), (1.46, 0.596)), Line((-1.90, -0.130), (-1.50, -0.050), (-1.10, -0.012), (-0.60, 0.0), (0.10, -0.004), (0.60, -0.026), (1.00, -0.062), (1.45, -0.120)))
    cabin = screen.meet(roof, 0.10).meet(glass, 0.12).meet(upper, 0.075).meet(half("z", 0.80, -1), 0.01)
    return lower.join(cabin, 0.030)


def build():
    m = Model("sedan")
    c = Coach(shell(), ARCHES, 0.580, ((-2.31, 0.0, 0.13), (2.31, 0.94, 1.50)))
    c.holes = [LAMP, TAIL, GRILLE, FOG]
    c.deep = [(GLASS["front"], True), (GLASS["rear"], True), (SHIELD, False), (BACK, False), (MOUTH, False)]
    near = m.node("near")
    c.body(near, 1500, depth=0.020)
    for name, hole in GLASS.items():
        c.pane(near, f"glass {name}", "pane", hole, -0.007, (0.20, 0.13))
    c.pane(near, "glass shield", "pane", SHIELD, -0.003, (0.11, 0.11), both=False)
    c.pane(near, "glass back", "pane", BACK, -0.003, (0.14, 0.13), both=False)
    c.pane(near, "headlamp", "clear lamp", LAMP, -0.001, 0.075, material="atlas", weight=1.3)
    c.pane(near, "tail lamp", "red lamp", TAIL, 0.001, 0.080, material="atlas", weight=1.3)
    c.pane(near, "mouth", "plastic", MOUTH, -0.020, (0.13, 0.12), both=False, material="atlas")
    c.pane(near, "fog", "plastic", FOG, -0.010, 0.10, material="atlas")
    c.pane(near, "grille", "plastic", GRILLE, -0.004, (0.10, 0.10), both=False, material="atlas")
    s = np.linspace(-1, 1, 9)
    for k, z in enumerate((-0.016, 0.014)):
        c.strip(near, f"slat {k}", "chrome", GRILLE.frame, np.stack([s * (0.385 + 0.55 * z), 0 * s + z], 1), 0.009, 0.005)
    coach.wheels(near, AXLES, *WHEEL, "alloy", faces=360)
    fittings(near, c)
    far = m.node("far")
    windows = [(f"glass {k}", "pane", h, True) for k, h in GLASS.items()]
    windows += [("glass shield", "pane", SHIELD, False), ("glass back", "pane", BACK, False)]
    c.far(far, 175, [*windows, ("headlamp", "clear lamp", LAMP, True), ("tail lamp", "red lamp", TAIL, True), ("mouth", "plastic", MOUTH, False)])
    coach.far_wheels(far, AXLES, WHEEL[0], WHEEL[1], 0.878)
    return [m]


def fittings(n, c):
    coach.mirrors(n, (0.800, 0.930, 1.020), size=(0.062, 0.112, 0.070), arm=(-0.005, -0.135, -0.060))
    coach.wipers(n, c.shell, [((1.330, 0.380, 0.985), (1.190, -0.330, 1.070)), ((1.340, -0.280, 0.980), (1.160, -0.660, 1.060))], 0.02)
    handle = box(0.170, 0.026, 0.026, 0.009, 1)
    n.many(*BOTH).mesh("handle", "body", handle, move(-0.060, 0.866, 0.865), move(-1.050, 0.864, 0.880), material="paint")
    coach.plates(n, look((2.256, 0, 0.455), (1, 0, 0.02)), look((-2.212, 0, 0.790), (-1, 0, 0.02)))
    n.mesh("garnish", "chrome", box(0.016, 0.66, 0.030, 0.006), move(-2.190, 0, 0.920))
    n.mesh("aerial", "plastic", tube([(-0.92, 0, 1.418), (-0.97, 0, 1.440), (-1.10, 0, 1.560)], [0.015, 0.008, 0.004], 5))
    n.mesh("exhaust", "steel", tube([(-1.80, -0.52, 0.250), (-2.21, -0.53, 0.240)], 0.026, 8))
    n.mesh("silencer", "under", box(0.30, 0.50, 0.16, 0.04), move(-1.92, -0.32, 0.290))
    n.mesh("axle", "under", tube([(REAR, -0.68, 0.30), (REAR, 0.68, 0.30)], 0.040, 6))
    n.many(*BOTH).mesh("side lamp", "amber lamp", box(0.060, 0.010, 0.020, 0.003), move(1.030, 0.866, 0.820))
    n.mesh("stop lamp", "red lamp", box(0.050, 0.170, 0.020, 0.004), move(-1.180, 0, 1.352))


def paint(c):
    lines(c)
    # Black between the side windows, chrome-less trim along them.
    for x in (-0.205,):
        c.fill(Frame((x, 0.75, 1.180), coach.LEFT.right, coach.LEFT.up), rect(0.120, 0.420, 0.004), (0.10, 0.24), "plastic", "body*", near=0.4)
    seals(c, [*GLASS.values()], wide=0.013)
    seals(c, [SHIELD, BACK], wide=0.012)
    seals(c, [LAMP, TAIL], wide=0.0035)
    seals(c, [GRILLE, FOG], wide=0.006)
    seals(c, [MOUTH], wide=0.008)
    c.fill(SHIELD.frame, lambda s, t: np.maximum(np.abs(t + 0.500) - 0.045, np.abs(s) - 0.70), (0.8, 0.6), "plastic", "body*", near=0.3)
    coach.bars(c, "mouth*", 0.028, (0.28,))
    light, tinted = (50, 56, 58, 255), (28, 31, 32, 255)
    opposite = [([(0.88, 1.00), (0.40, 1.27), (-0.14, 1.35), (-0.14, 1.00)], light), ([(-0.27, 1.35), (-0.80, 1.31), (-1.10, 1.12), (-1.05, 1.02), (-0.27, 1.00)], tinted)]
    coach.indoors(c, ("glass front*", "glass rear*"), (0, 1.17), opposite, [(-0.02, 1.225, (26, 28, 29, 255)), (-1.00, 1.200, (17, 18, 19, 255))], (0.520, 1.010), [(1.00, 0.90), (0.98, 1.02), (0.68, 1.00), (0.64, 0.90)])
    coach.ahead(c, SHIELD, "glass shield*", 0.36, 1.04)
    coach.frit(c, SHIELD, "glass shield*", 0.028)
    coach.frit(c, BACK, "glass back*", 0.036)
    for name, hole in GLASS.items():
        coach.frit(c, hole, f"glass {name}*", 0.010)
    coach.heater(c, BACK, "glass back*", 0.50)
    a = coach.reflector(LAMP, [(-0.105, -0.034, 0.046), (0.020, -0.018, 0.046)], amber=[(0.110, 0.000), (0.300, 0.075), (0.220, 0.070), (0.090, 0.050)])
    c.print(a, LAMP.frame, "headlamp*", near=0.45, facing=-1, worn=0, film=0, rough=0.06)
    b = coach.red_lamp(0.62, 0.30, [(-0.085, -0.030, "#9c9fa0")], [(0.02, 0.035, 0.05), (-0.12, 0.020, 0.04)])
    c.print(b, TAIL.frame, "tail lamp*", near=0.45, facing=-1, worn=0, film=0, rough=0.07)
    for h, name in ((LAMP, "headlamp*"), (TAIL, "tail lamp*")):
        coach.frit(c, h, name, 0.003)
    f = FOG.frame
    c.fill(f, lambda s, t: np.hypot(s, t) - 0.034, (0.05, 0.05), "clear lamp", "fog*", near=0.3, facing=-1)
    coach.lettered(c, kind="501", number="37", kana="お")
    coach.finish(c, WHEEL, ARCHES, "alloy", 0.70, size="195/65R15 91S")


def lines(c):
    frame = lambda *p, **k: gaps(c, p, **k)
    frame((1.130, 0.985), (1.085, 0.900), (1.050, 0.780), (1.035, 0.600), (1.020, 0.400), (0.990, 0.265), smooth=40)
    frame((1.130, 0.985), (0.560, 1.290), (0.340, 1.375), (0.100, 1.408), (-0.250, 1.416), (-0.620, 1.402), (-0.920, 1.345), (-1.130, 1.245), (-1.285, 1.090), (-1.270, 0.960), (-1.180, 0.780), (-1.050, 0.620), (-0.945, 0.470), (-0.920, 0.262), smooth=140)
    frame((-0.205, 1.410), (-0.205, 1.000), (-0.175, 0.640), (-0.150, 0.262), smooth=30)
    frame((0.990, 0.265), (-0.150, 0.262), (-0.920, 0.262))
    frame((1.700, 0.560), (1.860, 0.605), (1.960, 0.640), width=0.004)
    frame((-1.620, 0.560), (-1.800, 0.610), (-1.960, 0.700), (-2.000, 0.780), width=0.004)
    top = Frame((0, 0, 0.9), (0, -1, 0), (1, 0, 0))
    gap(c, top, [(-0.690, 1.200), (-0.705, 1.500), (-0.655, 1.800), (-0.530, 2.010), (-0.380, 2.115), (0, 2.150), (0.380, 2.115), (0.530, 2.010), (0.655, 1.800), (0.705, 1.500), (0.690, 1.200)], "body*", near=0.5, smooth=90)
    gap(c, top, [(-0.640, -1.780), (-0.650, -1.950), (-0.640, -2.140)], "body*", near=0.3, smooth=20)
    gap(c, top, [(0.640, -1.780), (0.650, -1.950), (0.640, -2.140)], "body*", near=0.3, smooth=20)
    back = face("-x", -2.1, 0, 0)
    gap(c, back, [(-0.640, 1.020), (-0.600, 0.820), (-0.540, 0.700), (-0.300, 0.665), (0, 0.660), (0.300, 0.665), (0.540, 0.700), (0.600, 0.820), (0.640, 1.020)], "body*", near=0.4, smooth=60)
    c.press(Frame((-2.19, 0, 0.800), back.right, back.up), rect(0.460, 0.190, 0.025), (0.3, 0.14), "body*", near=0.2, depth=0.012, soft=0.02)
    c.outline(Frame((-1.480, 0.86, 0.810), coach.LEFT.right, coach.LEFT.up), rect(0.150, 0.150, 0.030), (0.12, 0.12), "body*", near=0.2, width=0.0035)
    for x, z in ((-0.060, 0.865), (-1.050, 0.880)):
        c.press(Frame((x, 0.86, z), coach.LEFT.right, coach.LEFT.up), rect(0.130, 0.056, 0.027), (0.1, 0.06), "body*", near=0.2, depth=0.010, soft=0.012)
    i, s, t = c._near(face("+z", 0, 0, 1.40), ("body*",), (0.7, 1.2), 0.2, 0.5)
    c.groove(i, np.where((t < 0.42) & (t > -1.02), np.abs(np.abs(s) - 0.545), 1), 0.010, 0.004, 0.75)
