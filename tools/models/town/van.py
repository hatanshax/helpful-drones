"""A cab-over delivery van, 4.20 x 1.70 x 1.95."""

import numpy as np

import coach
from coach import BOTH, Coach, gap, gaps, seals, side
from kit.field import half
from kit.mesh import box, look, move, tube
from kit.model import Model
from kit.paint import Frame, face, rect
from sheetmetal import Hole, Line, flanks, lid, prow, rake, seen

SIZE, OVER = 2048, 1
FRONT, REAR, WHEEL, ARCH = 1.170, -1.150, (0.312, 0.175, 0.191), 0.352
ARCHES = ((FRONT, 0.318, ARCH), (REAR, 0.318, ARCH))
AXLES = ((FRONT, 0.745), (REAR, 0.745))

GLASS = {
    "front": side((1.655, 1.075), (1.250, 1.640), (1.170, 1.690), (0.690, 1.705), (0.690, 1.055), corner=0.030),
    "slide": side((0.530, 1.705), (-0.430, 1.705), (-0.430, 1.060), (0.530, 1.060), corner=0.045),
    "quarter": side((-0.600, 1.705), (-1.780, 1.690), (-1.830, 1.085), (-0.600, 1.060), corner=0.045),
}
SHIELD = Hole(seen(0, 36.5, (1.690, 0, 1.430)), [(-0.725, -0.455), (0.725, -0.455), (0.620, 0.430), (-0.620, 0.430)], 0.060, 0.30)
BACK = Hole(seen(180, 5.0, (-2.045, 0, 1.415)), [(-0.625, -0.265), (0.625, -0.265), (0.590, 0.265), (-0.590, 0.265)], 0.060, 0.25)
LAMP = Hole(seen(30, 6, (2.010, 0.640, 0.800)), [(-0.200, -0.095), (0.090, -0.120), (0.205, -0.030), (0.225, 0.150), (0.060, 0.130), (-0.200, 0.045)], 0.018, 0.30)
TAIL = Hole(seen(158, 0, (-2.060, 0.755, 1.000)), [(-0.100, -0.230), (0.042, -0.230), (0.042, 0.215), (-0.085, 0.215)], 0.014, 0.25)
GRILLE = Hole(face("+x", 2.0, 0, 0.775), [(-0.440, -0.048), (0.440, -0.048), (0.436, 0.048), (-0.436, 0.048)], 0.012, 0.25)
MOUTH = Hole(face("+x", 2.0, 0, 0.415), [(-0.520, -0.062), (0.520, -0.062), (0.560, 0.055), (-0.560, 0.055)], 0.025, 0.25)


def shell():
    nose = prow(Line((0.16, 2.035), (0.23, 2.080), (0.34, 2.098), (0.46, 2.100), (0.58, 2.096), (0.72, 2.078), (0.88, 2.040), (1.02, 1.995), (1.15, 1.945)), 0.155, 0.70, 2.4)
    tail = prow(Line((0.18, -2.055), (0.25, -2.092), (0.38, -2.100), (0.52, -2.098), (0.62, -2.075), (0.90, -2.068), (1.30, -2.050), (1.65, -2.022), (1.95, -1.985)), 0.045, 0.70, 3.0, -1)
    screen = rake((2.000, 1.010), (1.360, 1.865), 0.115, 0.70, 2.2, 0.020)
    roof = lid(Line((1.60, 1.810), (1.35, 1.872), (1.10, 1.912), (0.70, 1.938), (0.10, 1.949), (-0.60, 1.9495), (-1.40, 1.940), (-2.05, 1.915)), 0.045, 0.70, 2.4)
    section = Line((0.16, 0.795), (0.22, 0.820), (0.30, 0.832), (0.45, 0.838), (0.62, 0.843), (0.80, 0.8485), (0.92, 0.849), (1.02, 0.843), (1.20, 0.826), (1.50, 0.791), (1.75, 0.754), (1.92, 0.722))
    plan = Line((-2.10, -0.055), (-1.90, -0.016), (-1.50, -0.002), (-0.80, 0.0), (0.60, 0.0), (1.20, -0.004), (1.55, -0.022), (1.85, -0.066), (2.10, -0.130))
    front = nose.meet(screen, 0.035).meet(roof, 0.090)
    return front.meet(tail, 0.05).meet(flanks(section, plan, ARCHES, 0.008), 0.080).meet(half("z", 0.200, -1), 0.03)


def build():
    m = Model("van")
    c = Coach(shell(), ARCHES, 0.560, ((-2.16, 0.0, 0.15), (2.16, 0.92, 2.00)))
    c.holes = [LAMP, TAIL, GRILLE]
    c.deep = [(GLASS["front"], True), (GLASS["slide"], True), (GLASS["quarter"], True), (SHIELD, False), (BACK, False), (MOUTH, False)]
    near = m.node("near")
    c.body(near, 1270, depth=0.018)
    for name, hole in GLASS.items():
        c.pane(near, f"glass {name}", "pane", hole, -0.007, (0.24, 0.20))
    c.pane(near, "glass shield", "pane", SHIELD, -0.003, (0.11, 0.11), both=False)
    c.pane(near, "glass back", "pane", BACK, -0.003, (0.16, 0.14), both=False)
    c.pane(near, "headlamp", "clear lamp", LAMP, -0.001, 0.085, material="atlas", weight=1.3)
    c.pane(near, "tail lamp", "red lamp", TAIL, 0.003, 0.080, material="atlas", weight=1.3)
    c.pane(near, "mouth", "plastic", MOUTH, -0.018, (0.14, 0.12), both=False, material="atlas")
    c.pane(near, "grille", "plastic", GRILLE, -0.004, (0.11, 0.10), both=False, material="atlas")
    s = np.linspace(-1, 1, 9)
    for k, z in enumerate((-0.022, 0.014)):
        c.strip(near, f"slat {k}", "plastic", GRILLE.frame, np.stack([s * 0.428, 0 * s + z], 1), 0.016, 0.005)
    coach.wheels(near, AXLES, *WHEEL, "steel")
    fittings(near, c)
    far = m.node("far")
    windows = [(f"glass {k}", "pane", h, True) for k, h in GLASS.items()]
    windows += [("glass shield", "pane", SHIELD, False), ("glass back", "pane", BACK, False)]
    c.far(far, 150, [*windows, ("headlamp", "clear lamp", LAMP, True), ("tail lamp", "red lamp", TAIL, True), ("grille", "plastic", GRILLE, False)])
    coach.far_wheels(far, AXLES, WHEEL[0], WHEEL[1], 0.852)
    return [m]


def fittings(n, c):
    coach.mirrors(n, (1.660, 0.985, 1.185), "plastic", "atlas", (0.050, 0.090, 0.130), (-0.02, -0.13, -0.06))
    coach.wipers(n, c.shell, [((1.955, 0.420, 1.050), (1.850, -0.300, 1.160)), ((1.965, -0.280, 1.045), (1.830, -0.680, 1.150))], 0.02)
    n.mesh("back wiper", "plastic", tube([(-2.092, 0.02, 1.120), (-2.092, 0.10, 1.140), (-2.080, 0.42, 1.180)], [0.018, 0.010, 0.007], 5))
    handle = box(0.150, 0.028, 0.030, 0.009, 1)
    n.many(*BOTH).mesh("handle", "plastic", handle, move(0.780, 0.853, 0.985), move(0.440, 0.856, 0.945))
    coach.plates(n, look((2.106, 0, 0.560), (1, 0, 0.02)), look((-2.086, 0, 0.745), (-1, 0, 0.03)))
    n.mesh("garnish", "plastic", box(0.045, 0.62, 0.045, 0.010), move(-2.085, 0, 0.865))
    n.mesh("aerial", "plastic", tube([(1.42, -0.60, 1.800), (1.36, -0.61, 1.850), (1.02, -0.62, 2.10)], [0.012, 0.006, 0.003], 5))
    n.mesh("exhaust", "steel", tube([(-1.60, 0.50, 0.265), (-2.06, 0.52, 0.255)], 0.026, 8))
    n.mesh("silencer", "under", box(0.55, 0.26, 0.15, 0.03), move(-1.72, 0.28, 0.290))
    n.mesh("axle", "under", tube([(REAR, -0.64, 0.31), (REAR, 0.64, 0.31)], 0.045, 6))
    n.mesh("differential", "under", box(0.24, 0.26, 0.22, 0.06), move(REAR, 0, 0.31))
    n.mesh("shaft", "under", tube([(REAR + 0.1, 0, 0.33), (0.9, 0, 0.36)], 0.035, 6))
    n.many(*BOTH).mesh("mud flap", "plastic", box(0.008, 0.180, 0.200, 0), move(REAR - 0.365, 0.735, 0.250), move(FRONT - 0.365, 0.735, 0.250))
    n.many(*BOTH).mesh("side lamp", "amber lamp", box(0.050, 0.010, 0.026, 0.003), move(1.640, 0.822, 0.800))
    n.mesh("stop lamp", "red lamp", box(0.016, 0.180, 0.028, 0.004), move(-2.020, 0, 1.765))


def paint(c):
    lines(c)
    bumpers(c)
    seals(c, [*GLASS.values(), SHIELD, BACK], wide=0.015)
    seals(c, [LAMP, TAIL], wide=0.004)
    seals(c, [GRILLE], wide=0.012)
    c.fill(SHIELD.frame, lambda s, t: np.maximum(np.abs(t + 0.482) - 0.040, np.abs(s) - 0.70), (0.8, 0.6), "plastic", "body*", near=0.3)
    coach.bars(c, "mouth*", 0.032, (0.34,))
    light, tinted = (50, 56, 58, 255), (23, 26, 27, 255)
    opposite = [([(1.50, 1.08), (1.16, 1.68), (0.72, 1.69), (0.72, 1.08)], light), ([(0.50, 1.69), (-0.40, 1.69), (-0.40, 1.08), (0.50, 1.08)], tinted), ([(-0.63, 1.69), (-1.75, 1.67), (-1.78, 1.10), (-0.63, 1.08)], tinted)]
    coach.indoors(c, ("glass front*", "glass slide*", "glass quarter*"), (0, 1.38), opposite, [(0.86, 1.55, (26, 28, 29, 255)), (0.02, 1.50, (15, 16, 17, 255))], (1.30, 1.22), [(1.75, 1.0), (1.72, 1.14), (1.42, 1.12), (1.38, 1.0)])
    coach.ahead(c, SHIELD, "glass shield*", 0.38, 1.08)
    coach.frit(c, SHIELD, "glass shield*", 0.030)
    coach.frit(c, BACK, "glass back*", 0.036)
    for name, hole in GLASS.items():
        coach.frit(c, hole, f"glass {name}*", 0.012)
    coach.heater(c, BACK, "glass back*", 0.52)
    a = coach.reflector(LAMP, [(-0.085, -0.025, 0.056), (0.060, -0.015, 0.056)], amber=[(0.130, -0.060), (0.190, -0.015), (0.208, 0.130), (0.140, 0.120)])
    c.print(a, LAMP.frame, "headlamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.06)
    b = coach.red_lamp(0.36, 0.60, [(-0.225, -0.135, "#a9adae"), (0.110, 0.215, "#a8621f")], [(-0.02, 0.00, 0.05), (-0.02, 0.165, 0.04)])
    c.print(b, TAIL.frame, "tail lamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.07)
    for h, name in ((LAMP, "headlamp*"), (TAIL, "tail lamp*")):
        coach.frit(c, h, name, 0.0035)
    coach.lettered(c, kind="400", number="48", kana="お")
    coach.finish(c, WHEEL, ARCHES, "steel", 0.85, size="165R14 8PR")


def lines(c):
    frame = lambda *p, **k: gaps(c, p, **k)
    # Front door over the wheel, sliding door with its rail, the filler, the bonnet's edge.
    frame((1.505, 0.590), (1.600, 0.700), (1.680, 0.860), (1.720, 1.020), (1.660, 1.140), (1.330, 1.610), (1.210, 1.730), (1.080, 1.765), (0.640, 1.775), (0.625, 1.700), (0.625, 0.300), (0.640, 0.265), (0.860, 0.260), smooth=120)
    frame((0.590, 0.265), (0.590, 1.740), (0.560, 1.775), (-0.480, 1.775), (-0.510, 1.740), (-0.510, 0.300), (-0.480, 0.265), (0.590, 0.265))
    frame((-0.510, 0.985), (-1.820, 0.985), width=0.026, depth=0.012, dark=0.75)
    frame((-0.700, 0.600), (-1.900, 0.600), width=0.004, dark=0.35)
    c.outline(Frame((-1.640, 0.85, 0.800), coach.LEFT.right, coach.LEFT.up), rect(0.170, 0.150, 0.020), (0.15, 0.15), "body*", near=0.2, width=0.0035)
    back = face("-x", -2.0, 0, 0)
    gap(c, back, [(-0.700, 0.605), (-0.712, 0.780), (-0.715, 1.220), (-0.680, 1.700), (-0.640, 1.815), (-0.540, 1.850), (0, 1.862), (0.540, 1.850), (0.640, 1.815), (0.680, 1.700), (0.715, 1.220), (0.712, 0.780), (0.700, 0.605), (-0.700, 0.605)], "body*", near=0.4)
    ahead = face("+x", 2.0, 0, 0)
    gap(c, ahead, [(-0.640, 0.955), (-0.440, 0.930), (0, 0.922), (0.440, 0.930), (0.640, 0.955)], "body*", near=0.4, smooth=30)
    for x, z in ((0.780, 0.985), (0.440, 0.945)):
        c.press(Frame((x, 0.85, z), coach.LEFT.right, coach.LEFT.up), rect(0.125, 0.060, 0.028), (0.1, 0.06), "body*", near=0.2, depth=0.010, soft=0.012)
    i, s, t = c._near(face("+z", 0, 0, 1.90), ("body*",), (0.8, 2.1), 0.2, 0.5)
    c.groove(i, np.where((t < 1.20) & (t > -1.95), np.abs(np.abs(s) - 0.672), 1), 0.014, 0.004, 0.75)
    # Beads pressed into the roof.
    for y in (-0.42, -0.14, 0.14, 0.42):
        c.groove(i, np.where((t < 1.00) & (t > -1.80), np.abs(s - y), 1), 0.030, 0.004, 0.06)


def bumpers(c):
    """Unpainted bumpers and lower edge, as on every working van."""
    i = c.on("body*")
    x, z = c.at[i, 0], c.at[i, 2]
    edge = np.where(x > 0, 0.640 - 0.10 * np.clip((1.95 - x) / 0.3, 0, 1), 0.590)
    on = ((x > 1.50) | (x < -1.85)) & (z < edge)
    c.coat(i[on], "grey", None)
    c.groove(i[((x > 1.45) | (x < -1.80))], np.abs(z - edge)[((x > 1.45) | (x < -1.80))], 0.006, 0.005, 0.85)
