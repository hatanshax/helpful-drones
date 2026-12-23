"""A high-roof ambulance of the fire service, 5.60 x 1.90 x 2.50: white, a red band, red lamps front, side and rear."""

import numpy as np

import age
import coach
from coach import BOTH, Coach, gap, gaps, seals, side
from kit import mesh as meshes
from kit.field import half
from kit.field import box as block
from kit.mesh import box, look, move, tube
from kit.model import Model
from kit.paint import Frame, face, rect
from sheetmetal import Hole, Line, add, flanks, lid, prow, seen

SIZE, OVER = 2048, 1
FRONT, REAR, WHEEL, ARCH = 1.730, -1.380, (0.345, 0.195, 0.200), 0.388
ARCHES = ((FRONT, 0.352, ARCH), (REAR, 0.352, ARCH))
AXLES = ((FRONT, 0.830), (REAR, 0.830))
RED, INK = "#c0161b", "#1b2f57"

GLASS = {
    "front": side((2.270, 1.170), (1.850, 1.690), (1.730, 1.775), (1.190, 1.795), (1.190, 1.140), corner=0.035),
    "slide": side((0.980, 1.795), (-0.060, 1.795), (-0.060, 1.150), (0.980, 1.150), corner=0.050),
    "side": side((-0.330, 1.795), (-1.640, 1.780), (-1.640, 1.150), (-0.330, 1.150), corner=0.050),
}
SHIELD = Hole(seen(0, 40.0, (2.275, 0, 1.500)), [(-0.815, -0.485), (0.815, -0.485), (0.715, 0.465), (-0.715, 0.465)], 0.065, 0.35)
BACK = Hole(seen(180, 2.5, (-2.735, 0, 1.480)), [(-0.640, -0.300), (0.640, -0.300), (0.620, 0.300), (-0.620, 0.300)], 0.060, 0.25)
LAMP = Hole(seen(28, 6, (2.690, 0.720, 0.850)), [(-0.215, -0.115), (0.100, -0.140), (0.225, -0.040), (0.245, 0.170), (0.065, 0.150), (-0.215, 0.050)], 0.020, 0.32)
TAIL = Hole(seen(160, 0, (-2.740, 0.855, 1.080)), [(-0.100, -0.260), (0.045, -0.260), (0.045, 0.240), (-0.085, 0.240)], 0.014, 0.25)
GRILLE = Hole(face("+x", 2.7, 0, 0.810), [(-0.470, -0.055), (0.470, -0.055), (0.466, 0.055), (-0.466, 0.055)], 0.014, 0.28)
MOUTH = Hole(face("+x", 2.7, 0, 0.440), [(-0.560, -0.070), (0.560, -0.070), (0.600, 0.065), (-0.600, 0.065)], 0.028, 0.28)


def shell():
    front = Line((0.18, 2.715), (0.26, 2.775), (0.38, 2.798), (0.52, 2.800), (0.66, 2.792), (0.82, 2.764), (0.98, 2.706), (1.10, 2.622), (1.30, 2.452), (1.60, 2.198), (1.88, 1.962), (2.00, 1.878), (2.12, 1.815), (2.25, 1.720), (2.36, 1.560), (2.44, 1.300))
    nose = prow(front, 0.165, 0.76, 2.4)
    tail = prow(Line((0.20, -2.745), (0.28, -2.790), (0.42, -2.800), (0.56, -2.796), (0.66, -2.768), (1.20, -2.752), (1.80, -2.722), (2.45, -2.660)), 0.035, 0.76, 3.0, -1)
    roof = lid(Line((2.10, 2.375), (1.60, 2.415), (1.00, 2.438), (0.00, 2.450), (-1.40, 2.446), (-2.75, 2.422)), 0.050, 0.76, 2.8)
    section = Line((0.18, 0.888), (0.25, 0.916), (0.35, 0.930), (0.52, 0.937), (0.72, 0.9435), (0.90, 0.949), (1.02, 0.949), (1.12, 0.943), (1.35, 0.922), (1.65, 0.886), (1.90, 0.853), (2.15, 0.815), (2.45, 0.760))
    plan = Line((-2.80, -0.050), (-2.55, -0.014), (-2.00, -0.001), (-1.20, 0.0), (1.00, 0.0), (1.70, -0.004), (2.10, -0.022), (2.45, -0.070), (2.80, -0.150))
    return nose.meet(roof, 0.10).meet(tail, 0.05).meet(flanks(section, plan, ARCHES, 0.009), 0.085).meet(half("z", 0.220, -1), 0.03)


def build():
    m = Model("ambulance")
    c = Coach(shell(), ARCHES, 0.620, ((-2.86, 0.0, 0.16), (2.86, 1.02, 2.50)))
    c.holes = [LAMP, TAIL, GRILLE]
    c.deep = [*((h, True) for h in GLASS.values()), (SHIELD, False), (BACK, False), (MOUTH, False)]
    n = m.node("ambulance")
    c.body(n, 1700, step=0.010, twin=False, depth=0.018, material="atlas")
    for name, hole in GLASS.items():
        c.pane(n, f"glass {name}", "pane", hole, -0.007, (0.26, 0.22), weight=0.8)
    c.pane(n, "glass shield", "pane", SHIELD, -0.003, (0.13, 0.13), both=False, weight=0.8)
    c.pane(n, "glass back", "pane", BACK, -0.003, (0.20, 0.16), both=False, weight=0.8)
    c.pane(n, "headlamp", "clear lamp", LAMP, -0.001, 0.090, material="atlas", weight=1.5)
    c.pane(n, "tail lamp", "red lamp", TAIL, 0.003, 0.085, material="atlas", weight=1.4)
    c.pane(n, "mouth", "plastic", MOUTH, -0.018, (0.15, 0.14), both=False, material="atlas", weight=0.7)
    c.pane(n, "grille", "plastic", GRILLE, -0.004, (0.12, 0.11), both=False, material="atlas")
    s = np.linspace(-1, 1, 9)
    for k, z in enumerate((-0.026, 0.002, 0.030)):
        c.strip(n, f"slat {k}", "chrome", GRILLE.frame, np.stack([s * 0.458, 0 * s + z], 1), 0.010, 0.005)
    coach.wheels(n, AXLES, *WHEEL, "steel")
    beacons(n, c)
    fittings(n, c)
    m.mark("beacon", (1.78, 0, 2.33))
    return [m]


def beacons(n, c):
    """Red lenses that follow the roof: a pair across its front, more at the sides and the rear corners."""
    skin = c.shell
    for name, keep, faces in (
        ("beacon front", block(0.30, 0.300, 0.075, 0.03).at(1.83, 0.420, 2.180), 300),
        ("beacon side", block(0.260, 0.12, 0.045, 0.02).at(0.35, 0.80, 2.200), 110),
        ("beacon rear", block(0.09, 0.170, 0.055, 0.02).at(-2.70, 0.560, 2.200), 110),
    ):
        lens = skin.grow(0.040).meet(keep, 0.016)
        cut = meshes.cut(lens, faces, 0.007, 3.0, box=((-2.95, 0.0, 1.9), (2.4, 1.0, 2.5)))
        out = skin(cut.v[cut.t].mean(1).T.astype(np.float32)) > -0.004
        add(n, name, "red lamp", cut.only(out), *BOTH, field=lens, weight=1.4, material="light_red")
    n.mesh("beacon middle", "white", box(0.10, 0.200, 0.110, 0.02), move(1.835, 0, 2.160))
    n.mesh("speaker", "charcoal", box(0.03, 0.150, 0.070, 0.008), move(1.885, 0, 2.160))


def fittings(n, c):
    coach.mirrors(n, (2.250, 1.075, 1.290), "white", "atlas", (0.055, 0.100, 0.150), (-0.03, -0.14, -0.07))
    coach.wipers(n, c.shell, [((2.575, 0.480, 1.140), (2.440, -0.330, 1.260)), ((2.585, -0.330, 1.135), (2.420, -0.780, 1.250))], 0.02)
    n.mesh("back wiper", "plastic", tube([(-2.785, 0.02, 1.150), (-2.785, 0.10, 1.170), (-2.772, 0.46, 1.215)], [0.018, 0.010, 0.007], 5))
    n.many(*BOTH).mesh("handle", "plastic", box(0.160, 0.028, 0.032, 0.009, 1), move(1.300, 0.955, 1.050), move(0.850, 0.955, 1.010))
    coach.plates(n, look((2.806, 0, 0.600), (1, 0, 0.02)), look((-2.788, 0, 0.850), (-1, 0, 0.03)))
    n.mesh("garnish", "chrome", box(0.030, 0.70, 0.040, 0.010), move(-2.772, 0, 0.965))
    n.mesh("step", "charcoal", box(0.140, 1.560, 0.035, 0.008), move(-2.840, 0, 0.395))
    n.mesh("step edge", "yellow", box(0.012, 1.560, 0.037, 0.003), move(-2.912, 0, 0.395))
    n.many(*BOTH).mesh("side step", "charcoal", box(1.060, 0.110, 0.030, 0.006), move(0.45, 0.935, 0.300))
    n.mesh("aerial", "plastic", tube([(0.95, 0.42, 2.425), (0.93, 0.42, 2.470), (0.86, 0.42, 2.86)], [0.018, 0.007, 0.004], 5))
    n.mesh("vent", "white", box(0.62, 0.66, 0.070, 0.022, 2), move(-0.85, 0, 2.465))
    n.mesh("exhaust", "steel", tube([(-1.95, 0.56, 0.285), (-2.60, 0.60, 0.270)], 0.028, 8))
    n.mesh("silencer", "under", box(0.65, 0.28, 0.16, 0), move(-2.02, 0.28, 0.320))
    n.mesh("axle", "under", tube([(REAR, -0.72, 0.34), (REAR, 0.72, 0.34)], 0.050, 6, caps=False))
    n.mesh("differential", "under", box(0.26, 0.28, 0.24, 0.06), move(REAR, 0, 0.34))
    n.mesh("shaft", "under", tube([(REAR + 0.1, 0, 0.36), (1.3, 0, 0.40)], 0.038, 6, caps=False))
    n.many(*BOTH).mesh("mud flap", "plastic", box(0.008, 0.200, 0.230, 0), move(REAR - 0.402, 0.825, 0.270), move(FRONT - 0.402, 0.825, 0.270))
    n.many(*BOTH).mesh("side lamp", "amber lamp", box(0.055, 0.010, 0.028, 0.003), move(2.250, 0.925, 0.880))
    n.many(*BOTH).mesh("work lamp", "clear lamp", box(0.180, 0.030, 0.070, 0.010), move(-0.55, 0.832, 2.120))


def paint(c):
    livery(c)
    lines(c)
    seals(c, [*GLASS.values(), SHIELD, BACK], wide=0.016)
    seals(c, [LAMP, TAIL], wide=0.004)
    seals(c, [GRILLE], wide=0.010)
    c.fill(SHIELD.frame, lambda s, t: np.maximum(np.abs(t + 0.512) - 0.040, np.abs(s) - 0.78), (0.9, 0.7), "plastic", "body*", near=0.3)
    coach.bars(c, "mouth*", 0.034, (0.38,))
    light = (52, 58, 60, 255)
    opposite = [([(2.10, 1.18), (1.72, 1.76), (1.22, 1.78), (1.22, 1.18)], light)]
    seats = [(1.36, 1.62, (26, 28, 29, 255))]
    coach.indoors(c, ("glass front*",), (0.4, 1.47), opposite, seats, (1.86, 1.31), [(2.35, 1.10), (2.30, 1.24), (1.96, 1.22), (1.92, 1.10)], size=(5.2, 0.90))
    coach.ahead(c, SHIELD, "glass shield*", 0.42, 1.18)
    # Film on the windows of the ward, clear only at the top.
    for name in ("slide", "side"):
        i = c.on(f"glass {name}*")
        age.stain(c, i, "#7d888c", c._step(c.at[i, 2] - 1.615) * 0.85, 0.10)
    i = c.on("glass back*")
    age.stain(c, i, "#7d888c", c._step(c.at[i, 2] - 1.560) * 0.85, 0.10)
    coach.frit(c, SHIELD, "glass shield*", 0.032)
    coach.frit(c, BACK, "glass back*", 0.034)
    for name, hole in GLASS.items():
        coach.frit(c, hole, f"glass {name}*", 0.014)
    a = coach.reflector(LAMP, [(-0.090, -0.030, 0.064), (0.075, -0.018, 0.064)], amber=[(0.150, -0.075), (0.212, -0.020), (0.228, 0.150), (0.160, 0.140)])
    c.print(a, LAMP.frame, "headlamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.06)
    b = coach.red_lamp(0.40, 0.70, [(-0.255, -0.150, "#a9adae"), (0.130, 0.240, "#a8621f")], [(-0.02, 0.00, 0.06), (-0.02, 0.185, 0.045)])
    c.print(b, TAIL.frame, "tail lamp*", near=0.4, facing=-1, worn=0, film=0, rough=0.07)
    for h, name in ((LAMP, "headlamp*"), (TAIL, "tail lamp*")):
        coach.frit(c, h, name, 0.004)
    coach.lenses(c, "beacon front", "beacon side", "beacon rear")
    coach.lettered(c, kind="800", number="19", kana="さ")
    coach.finish(c, WHEEL, ARCHES, "steel", 0.80, size="195/80R15 107L")


def livery(c):
    i = c.on("body")
    p = c.at[i]
    age.stain(c, i, "#e8e9e8", np.ones(len(i), np.float32), 0.19)
    z = p[:, 2]
    # The band dips under the windscreen at the front and runs round the rear.
    centre = 1.010 - 0.075 * np.clip((p[:, 0] - 2.20) / 0.45, 0, 1)
    age.stain(c, i, RED, c._step(np.abs(z - centre) - 0.062), 0.20)
    age.stain(c, i, RED, c._step(np.abs(z - centre + 0.092) - 0.009), 0.20)
    big = coach.large
    for k, y in (("+y", 0.94), ("-y", -0.94)):
        way = 1 if k == "+y" else -1
        c.print(big("東青消防本部", 0.105, INK, track=0.18), face(k, 0.46, y, 0.800), "body", near=0.2, worn=0.02)
        c.print(big("救急", 0.170, RED, track=0.15), face(k, -1.00, y, 2.060), "body", near=0.3, worn=0.02)
        c.print(big("水無瀬 救急 1", 0.060, INK, "ja", 0.1), face(k, 1.72 - 0.02 * way, y, 0.838), "body", near=0.2, worn=0.02)
        c.print(big("AMBULANCE", 0.090, INK, "bd", 0.16), face(k, -2.05, y, 0.800), "body", near=0.2, worn=0.02)
    c.print(big("救急", 0.075, "#f0f1f0", track=0.5), Frame((2.72, 0, 0.945), (0, 1, 0), (0, 0, 1)), "body", near=0.2, worn=0.02)
    c.print(big("救急", 0.130, RED, track=0.3), face("-x", -2.72, 0, 1.950), "body", near=0.2, worn=0.02)
    c.print(big("AMBULANCE", 0.055, INK, "bd", 0.15), face("-x", -2.77, 0.52, 0.720), "body", near=0.2, worn=0.02)
    for s, height, x in (("東青消防", 0.23, 0.68), ("救急 1", 0.34, 0.20)):
        c.print(big(s, height, INK, track=0.1), Frame((x, 0, 2.45), (0, -1, 0), (1, 0, 0)), "body", near=0.15, worn=0.03)


def lines(c):
    frame = lambda *p, **k: gaps(c, p, **k)
    frame((2.080, 0.660), (2.190, 0.790), (2.290, 0.960), (2.345, 1.130), (2.280, 1.230), (1.930, 1.665), (1.800, 1.800), (1.660, 1.850), (1.140, 1.870), (1.120, 1.780), (1.120, 0.330), (1.135, 0.290), (1.400, 0.285), smooth=120)
    frame((1.075, 0.290), (1.075, 1.990), (1.040, 2.030), (-0.130, 2.030), (-0.165, 1.990), (-0.165, 0.330), (-0.130, 0.290), (1.075, 0.290))
    frame((-0.165, 1.075), (-1.500, 1.075), width=0.028, depth=0.012, dark=0.75)
    # Where the high roof has been set on.
    frame((2.050, 1.915), (1.500, 1.925), (-2.700, 1.905), width=0.010, depth=0.006, dark=0.45)
    for x, z, w, h in ((-2.240, 0.640, 0.190, 0.170), (-1.95, 1.50, 0.30, 0.52)):
        for f in (coach.LEFT, coach.RIGHT):
            c.outline(Frame((x, 0, z), f.right, f.up), rect(w, h, 0.022), (w, h), "body", near=2.0, width=0.004)
    back = face("-x", -2.7, 0, 0)
    gap(c, back, [(-0.780, 0.670), (-0.795, 0.900), (-0.800, 1.300), (-0.760, 1.830), (-0.700, 2.060), (-0.560, 2.120), (0, 2.135), (0.560, 2.120), (0.700, 2.060), (0.760, 1.830), (0.800, 1.300), (0.795, 0.900), (0.780, 0.670), (-0.780, 0.670)], "body*", near=0.4)
    gap(c, face("+x", 2.7, 0, 0), [(-0.720, 1.020), (-0.480, 0.995), (0, 0.988), (0.480, 0.995), (0.720, 1.020)], "body*", near=0.4, smooth=30)
    for x, z in ((1.300, 1.050), (0.850, 1.010)):
        for f in (coach.LEFT, coach.RIGHT):
            c.press(Frame((x, 0, z), f.right, f.up), rect(0.135, 0.066, 0.030), (0.1, 0.06), "body*", near=2.0, depth=0.010, soft=0.012)
    i, s, t = c._near(face("+z", 0, 0, 2.40), ("body*",), (0.9, 2.8), 0.2, 0.5)
    for y in (-0.55, -0.275, 0.0, 0.275, 0.55):
        c.groove(i, np.where((t < 1.20) & (t > -2.55), np.abs(s - y), 1), 0.035, 0.005, 0.05)
