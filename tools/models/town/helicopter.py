"""A crewed rescue helicopter of a prefecture's disaster prevention fleet: main rotor 11 m, 13 m long with both rotors turning.

The origin is the middle of the cabin under the mast; its skids would stand 1.30 below it. The door on the right is open.
"""

import numpy as np
from PIL import Image

import age
from coach import BOTH, gap, large, side
from kit import mesh as meshes
from kit.field import half, prism, rod
from kit.field import box as block
from kit.mesh import TAU, Mesh, box, curve, lathe, loft, move, tube
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame, face, poly, rect
from pictures import Picture
from sheetmetal import Hole, Line, add, brink, drape, dressed, hull, inside_out, jamb, punch, seen, unfold, whole

SIZE, OVER = 2048, 1
RADIUS, TAIL = 5.50, 0.98
HUB, TAIL_HUB = (0.0, 0.0, 2.08), (-6.55, 0.33, 1.68)
HOIST = (0.45, -1.13, 0.735)
NOSE = 3.30
WHITE, RED, SLATE, INK = "#e4e5e3", "#bb1a20", "#43586e", "#1d3557"

SHIELD = Hole.around(seen(28, 30, (2.55, 0.40, 0.32)), (3.00, 0.040, 0.00), (1.80, 0.040, 0.72), (1.72, 0.56, 0.62), (2.36, 0.72, 0.07), (2.85, 0.47, -0.12), corner=0.07, near=0.5)
CHIN = Hole.around(seen(40, -25, (2.80, 0.36, -0.42)), (3.05, 0.12, -0.43), (2.98, 0.32, -0.29), (2.68, 0.54, -0.35), (2.64, 0.45, -0.60), (2.86, 0.16, -0.59), corner=0.05, near=0.4)
FRONT = side((2.25, 0.05), (1.88, 0.40), (1.62, 0.545), (1.25, 0.545), (1.25, -0.06), (2.18, -0.10), corner=0.07)
WINDOW = side((0.97, 0.49), (-0.11, 0.49), (-0.11, -0.05), (0.97, -0.05), corner=0.10)
REAR = side((-0.44, 0.45), (-0.98, 0.43), (-1.06, 0.09), (-0.44, 0.02), corner=0.08)
DOOR = side((1.08, 0.585), (-0.22, 0.585), (-0.22, -0.660), (1.08, -0.660), corner=0.09)
AFT = move(-1.36, -0.060, 0.0)  # where the open door has slid to


def pod():
    """Cabin and nose."""
    along = lambda *points: Line(*((np.sqrt(NOSE - x), v) for x, v in points))
    top = along((3.30, -0.300), (3.20, -0.085), (3.05, 0.045), (2.80, 0.190), (2.50, 0.360), (2.10, 0.580), (1.70, 0.735), (1.30, 0.810), (0.80, 0.835), (0.0, 0.840), (-0.8, 0.840), (-1.4, 0.830), (-2.0, 0.790), (-2.6, 0.720))
    low = along((3.30, -0.300), (3.20, -0.455), (3.05, -0.545), (2.80, -0.640), (2.50, -0.715), (2.10, -0.775), (1.60, -0.812), (1.0, -0.820), (0.0, -0.820), (-0.60, -0.812), (-0.95, -0.760), (-1.30, -0.590), (-1.65, -0.300), (-2.0, 0.010), (-2.3, 0.205), (-2.6, 0.300))
    wide = along((3.30, 0.0), (3.20, 0.235), (3.05, 0.375), (2.80, 0.530), (2.50, 0.655), (2.10, 0.765), (1.60, 0.838), (1.0, 0.865), (0.0, 0.865), (-0.6, 0.856), (-1.0, 0.812), (-1.4, 0.700), (-1.8, 0.545), (-2.2, 0.410), (-2.6, 0.310))
    power = along((3.30, 2.1), (2.80, 2.2), (2.10, 2.7), (1.40, 3.3), (0.0, 3.4), (-1.0, 3.2), (-1.8, 2.6), (-2.6, 2.2))
    return hull(top, low, wide, power, NOSE) & half("x", -2.60, -1)


def shell():
    """Cabin, engine cowling and tail boom in one skin."""
    rise = ((1.55, 0.700), (1.30, 0.865), (1.00, 1.060), (0.60, 1.270), (0.20, 1.400), (-0.30, 1.450), (-0.90, 1.430), (-1.50, 1.330), (-2.10, 1.130), (-2.70, 0.880), (-3.00, 0.760))
    wide = Line((1.55, 0.200), (1.30, 0.360), (1.00, 0.500), (0.60, 0.600), (0.0, 0.660), (-0.70, 0.665), (-1.30, 0.610), (-1.90, 0.480), (-2.50, 0.310), (-3.00, 0.200))
    cowl = hull(Line(*rise), Line(*((x, 1.2 - z) for x, z in rise)), wide, Line((-3.0, 2.3), (-1.0, 3.0), (1.5, 2.5))) & half("x", 1.55) & half("x", -3.0, -1)
    boom = hull(
        Line((-1.5, 0.900), (-2.2, 0.860), (-3.0, 0.845), (-4.5, 0.875), (-6.4, 0.925)),
        Line((-1.5, 0.020), (-2.2, 0.170), (-3.0, 0.305), (-4.5, 0.450), (-6.4, 0.585)),
        Line((-1.5, 0.400), (-2.2, 0.335), (-3.0, 0.268), (-4.5, 0.205), (-6.4, 0.140)),
        Line((-6.4, 2.2), (-1.5, 2.4)),
    )
    boom = boom & half("x", -1.5) & half("x", -6.42, -1)
    return pod().join(cowl, 0.10).join(boom, 0.16)


def foil(*stations, points=6):
    """A symmetrical aerofoil through stations: leading edge, way ahead, way up, chord, thickness share. It grows along ahead x up."""
    x = (1 - np.cos(np.linspace(0, np.pi, points))) / 2
    thick = 5 * (0.2969 * np.sqrt(x) - 0.1260 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1036 * x**4)
    rings = []
    for at, ahead, up, chord, share in stations:
        s = np.r_[np.stack([x[-2:0:-1], -share * thick[-2:0:-1]], 1), np.stack([x, share * thick], 1)] * chord
        rings.append(np.array(at) - s[:, :1] * np.array(ahead, float) + s[:, 1:] * np.array(up, float))
    return loft(rings, limit=75, bend=80)


def ring(centre, inner, outer, across, up, n=64):
    """A flat ring for turning blades: u once round, v from the axis to the tip."""
    a = np.arange(n + 1) * TAU / n
    across, up = np.array(across, float), np.array(up, float)
    v = np.concatenate([np.array(centre) + r * (np.cos(a)[:, None] * across + np.sin(a)[:, None] * up) for r in (inner, outer)])
    j = np.arange(n)
    t = np.concatenate([np.stack([j, j + n + 1, j + n + 2], 1), np.stack([j, j + n + 2, j + 1], 1)])
    uv = np.concatenate([np.stack([a / TAU, np.full(n + 1, r / outer)], 1) for r in (inner, outer)])
    normal = np.broadcast_to(np.cross(across, up), (len(t), 3, 3)).copy()
    return Mesh(v, t, normal, uv[t], np.zeros(len(t), int), uv[t])


def blur(width=1024, height=256):
    """Turning blades as the eye sees them: barely there, a little denser where one was a moment ago."""
    v = (np.arange(height) + 0.5) / height
    cover = 4 * 0.325 / (TAU * np.maximum(v, 0.12) * RADIUS) * np.clip((1 - v) / 0.008, 0, 1) * np.clip((v - 0.10) / 0.05, 0, 1)
    u = (np.arange(width) + 0.5) / width
    ghost = 0.75 + 1.5 * np.exp(-3.2 * ((4 * u) % 1.0))
    alpha = np.clip(2.0 * cover[:, None] * ghost, 0, 0.55)
    code = np.where((v > 0.945) & (v < 0.985), "#d8b01e", "#2a2c2e")
    rgb = np.array([[int(c[k : k + 2], 16) for k in (1, 3, 5)] for c in code])
    return Image.fromarray(np.concatenate([np.repeat(rgb[:, None], width, 1), alpha[..., None] * 255], 2).round().astype(np.uint8), "RGBA")


def build():
    m = Model("helicopter")
    skin, cabin = shell(), pod()
    n = m.node("helicopter")
    fuselage(n, skin, cabin)
    room(n, cabin)
    tail(n)
    gear(n)
    fittings(n)
    rotors(m)
    m.mark("hoist", HOIST)
    m.mark("nav_red", (-5.52, 1.330, 0.74))
    m.mark("nav_green", (-5.52, -1.330, 0.74))
    m.mark("beacon", (-6.50, 0.0, 2.045))
    return [m]


def fuselage(n, skin, cabin):
    cut = meshes.cut(skin, 3000, 0.018, box=((-6.5, 0.0, -0.9), (3.4, 0.95, 1.52)), half=True)
    v, t = whole(cut.v, unfold(skin, cut.v, cut.t))
    panes = {"shield": (SHIELD, 0.16), "chin": (CHIN, 0.20), "front": (FRONT, 0.24), "rear": (REAR, 0.30)}
    for hole, _ in panes.values():
        for h in (hole, hole.other):
            v, t = punch(v, t, skin, h)
    for h in (WINDOW, DOOR.other):
        v, t = punch(v, t, skin, h)
    add(n, "skin", "body", dressed(skin, v, t, 0.018), field=skin, weight=1.25)
    for name, (hole, cell) in panes.items():
        for tag, h in (("left", hole), ("right", hole.other)):
            add(n, f"glass {name} {tag}", "pane", drape(skin, h, -0.002, cell, 0.004), weight=0.8)
    add(n, "glass door left", "pane", drape(skin, WINDOW, -0.002, 0.30, 0.004), weight=0.8)
    add(n, "jamb", "alu", jamb(skin, brink(skin, v, t, DOOR.other), 0.052), weight=0.5)
    # The door that has slid back.
    leaf = drape(cabin, DOOR.other, 0.0, 0.20)
    v, t = punch(leaf.v, leaf.t, cabin, WINDOW.other)
    add(n, "leaf", "body", dressed(cabin, v, t, 0.018), AFT, weight=1.2)
    add(n, "leaf inside", "grey", inside_out(drape(cabin, DOOR.other, -0.034, 0.20)), AFT, weight=0.3)
    add(n, "leaf edge", "alu", inside_out(jamb(cabin, brink(cabin, v, t, DOOR.other), 0.034)), AFT, weight=0.4)
    add(n, "glass leaf", "pane", drape(cabin, WINDOW.other, -0.002, 0.30, 0.004), AFT, weight=0.8)
    n.mesh("rail", "alu", box(2.62, 0.028, 0.034, 0.006), move(-0.44, -0.790, 0.640), weight=0.6)


def room(n, cabin):
    """What the open door shows."""
    inner = cabin.grow(-0.050) & block(1.32, 1.0, 0.665).at(0.30, 0, -0.005)
    cut = meshes.cut(inner, 260, 0.022, box=((-1.1, 0.0, -0.75), (1.7, 0.9, 0.75)), half=True)
    v, t = whole(cut.v, cut.t)
    v, t = punch(v, t, inner, DOOR.other)
    add(n, "room", "grey", inside_out(dressed(inner, v, t, 0.022)), weight=0.45)
    back, seat = box(0.10, 0.44, 0.66, 0.03), box(0.42, 0.44, 0.10, 0.03)
    n.mesh("seat back", "web", back, move(-0.72, -0.36, -0.02) @ turn("y", -8), move(-0.72, 0.36, -0.02) @ turn("y", -8), move(1.36, -0.36, 0.02) @ turn("y", -6), move(1.36, 0.36, 0.02) @ turn("y", -6), weight=0.5)
    n.mesh("seat", "web", seat, move(-0.48, -0.36, -0.36), move(-0.48, 0.36, -0.36), move(1.60, -0.36, -0.34), move(1.60, 0.36, -0.34), weight=0.5)
    n.mesh("seat foot", "alu", box(0.34, 0.36, 0.26, 0), move(-0.50, -0.36, -0.54), move(-0.50, 0.36, -0.54), weight=0.3)
    n.mesh("litter", "orange", box(1.02, 0.44, 0.09, 0.03), move(0.42, 0.44, -0.46), weight=0.5)
    n.mesh("litter frame", "alu", box(1.08, 0.48, 0.03, 0.005), move(0.42, 0.44, -0.52), weight=0.3)
    n.mesh("litter foot", "alu", box(0.04, 0.44, 0.13, 0), move(-0.02, 0.44, -0.60), move(0.86, 0.44, -0.60), weight=0.3)
    n.mesh("bag", "red", box(0.44, 0.28, 0.30, 0.05), move(0.84, 0.02, -0.51), weight=0.7)
    n.mesh("grab rail", "yellow", tube([(0.98, -0.72, 0.52), (0.96, -0.70, 0.555), (-0.10, -0.70, 0.555), (-0.12, -0.72, 0.52)], 0.012, 5))


def tail(n):
    outline = [(-5.50, 0.800), (-5.95, 1.360), (-6.30, 2.000), (-6.72, 2.020), (-6.60, 1.300), (-6.50, 0.560), (-6.32, 0.270), (-6.04, 0.290), (-5.78, 0.640)]
    fin = prism([(z, x) for x, z in outline], -0.052, 0.052, "y", 0.05, 0.045)
    fin = fin.join(rod(0.105, 0.150, "y", 0.045).at(-6.55, 0.085, 1.68), 0.07)
    n.solid("fin", "body", fin, 620, step=0.011, reach=8.0, box=((-6.9, -0.2, 0.15), (-5.3, 0.35, 2.15)), weight=1.1)
    ahead, down, out = (1, 0, 0), (0, 0, -1), (0, 1, 0)
    wing = foil(*(((-5.33, y, 0.74), ahead, down, 0.42, 0.13) for y in (-1.28, 0.0, 1.28)))
    n.mesh("stabiliser", "body", wing)
    plate = foil(((-5.40, 0, 0.36), ahead, out, 0.40, 0.09), ((-5.28, 0, 0.72), ahead, out, 0.52, 0.09), ((-5.62, 0, 1.20), ahead, out, 0.36, 0.09))
    n.many(*(move(0, y, 0) for y in (-1.295, 1.295))).mesh("endplate", "body", plate)
    n.mesh("tail skid", "steel", tube([(-6.10, 0, 0.32), (-6.32, 0, 0.17), (-6.62, 0, 0.20)], 0.016, 6))
    lamp = [(0.034, 0), (0.034, 0.030), (0.022, 0.052), (0, 0.058)]
    n.mesh("lamp red", "red light", lathe(lamp, 8), move(-5.52, 1.305, 0.74) @ turn("x", -90))
    n.mesh("lamp green", "green light", lathe(lamp, 8), move(-5.52, -1.305, 0.74) @ turn("x", 90))
    n.mesh("lamp beacon", "red light", lathe([(0.045, 0), (0.045, 0.035), (0.030, 0.062), (0, 0.070)], 10), move(-6.50, 0, 2.005))


def gear(n):
    path = curve([(2.36, 1.165, -0.900), (2.24, 1.180, -1.060), (2.04, 1.195, -1.190), (1.76, 1.200, -1.245), (0.60, 1.200, -1.255), (-1.32, 1.200, -1.255)], 12)
    n.many(*BOTH).mesh("skid", "grey", tube(path, 0.045, 9))
    for k, x in enumerate((1.15, -0.72)):
        half_ = [(x, 1.200, -1.215), (x, 1.150, -1.110), (x, 0.960, -0.950), (x, 0.660, -0.850), (x, 0.0, -0.815)]
        arc = curve([*half_, *((a, -b, c) for a, b, c in half_[-2::-1])], 17)
        n.mesh(f"cross tube {k}", "grey", tube(arc, 0.046, 8, caps=False))
    n.many(*BOTH).mesh("step", "charcoal", box(2.05, 0.150, 0.030, 0.008), move(0.62, 1.020, -0.905))
    n.many(*BOTH).mesh("saddle", "steel", box(0.110, 0.110, 0.120, 0.02), move(1.15, 1.200, -1.235), move(-0.72, 1.200, -1.235), weight=0.6)


def fittings(n):
    # Hoist: drum and motor on an arm over the door, the hook drawn up beneath.
    x, y, z = HOIST
    n.mesh("hoist arm", "white", tube([(x, -0.50, 0.980), (x, -0.86, 1.010), (x, y, 1.000)], 0.052, 8))
    n.mesh("hoist strut", "steel", tube([(x + 0.05, -0.640, 0.700), (x + 0.03, y + 0.05, 0.930)], 0.018, 6))
    drum = rod(0.140, 0.150, "x", 0.03).at(x, y, 0.955) | rod(0.085, 0.13, "x", 0.02).at(x - 0.25, y, 0.985) | block(0.055, 0.060, 0.090, 0.02).at(x, y, 0.835)
    n.solid("hoist drum", "white", drum, 520, step=0.007, reach=2.0, box=((-0.1, -1.4, 0.6), (0.8, -0.9, 1.2)))
    n.mesh("hoist guide", "charcoal", lathe([(0, 0), (0.030, 0), (0.042, 0.030), (0.042, 0.055)], 10), move(*HOIST))
    n.mesh("hook bumper", "rubber", lathe([(0, -0.055), (0.036, -0.055), (0.036, -0.012), (0.012, 0), (0.012, 0.02)], 10), move(x, y, z - 0.015))
    a = np.radians(np.linspace(80, -200, 9))
    hook = np.stack([0.036 * np.cos(a), 0 * a, -0.125 + 0.036 * np.sin(a)], 1)
    n.mesh("hook", "steel", tube(np.r_[[(0, 0, -0.06)], hook], 0.0085, 6), move(x, y, z - 0.015))
    # Exhausts, search light, camera, aerials, wire cutters, pitot tubes.
    pipe = lathe([(0, 0.02), (0.108, 0.02), (0.112, 0.36), (0.126, 0.36), (0.122, 0)], 14, "x")
    n.mesh("exhaust", "steel", pipe, *(move(-1.42, 0.40 * s, 1.170) @ turn("z", 180 - 24 * s) @ turn("y", -8) for s in (1, -1)))
    lamp = lathe([(0, -0.20), (0.075, -0.19), (0.120, -0.13), (0.150, 0.02), (0.150, 0.15), (0.138, 0.155), (0.130, 0.130), (0, 0.120)], 16, "x")
    n.mesh("search light", "charcoal", lamp, move(1.86, 0.74, -1.010) @ turn("y", 12))
    n.mesh("search light arm", "charcoal", box(0.06, 0.06, 0.22, 0.01), move(1.80, 0.70, -0.870))
    n.mesh("camera", "charcoal", lathe([(0, -0.330), (0.085, -0.305), (0.150, -0.235), (0.165, -0.160), (0.150, -0.085), (0.105, -0.045), (0.105, 0.03)], 14), move(2.30, -0.30, -0.735))
    fin = foil(((0, 0, 0), (1, 0, 0), (0, 1, 0), 0.20, 0.12), ((-0.07, 0, 0.20), (1, 0, 0), (0, 1, 0), 0.10, 0.12), points=5)
    n.mesh("aerial", "white", fin, move(-2.92, 0, 0.300) @ turn("x", 180), move(0.10, 0.20, -0.810) @ turn("x", 180), move(-0.55, -0.20, -0.800) @ turn("x", 180), move(-3.40, 0, 0.830))
    blade = [(0.0, -0.10), (0.34, -0.10), (0.44, 0.20), (0.39, 0.20)]
    n.mesh("wire cutter", "charcoal", meshes.plate([(z, x) for x, z in blade], -0.007, 0.007, axis="y", bevel=0.002), move(1.45, 0, 0.840), move(2.10, 0, -0.790) @ turn("x", 180))
    probe = tube([(0, 0, 0), (0.02, 0, -0.05), (0.18, 0, -0.055)], 0.011, 6)
    n.many(*BOTH).mesh("pitot", "steel", probe, move(2.86, 0.34, -0.555))
    n.many(*BOTH).mesh("wiper", "plastic", tube([(2.93, 0.10, 0.115), (2.62, 0.17, 0.330), (2.30, 0.20, 0.500)], [0.014, 0.009, 0.006], 5))
    n.mesh("mast", "alu", lathe([(0.330, 1.380), (0.270, 1.475), (0.170, 1.590), (0.125, 1.720), (0.105, 1.980)], 16, sharp=40))
    n.mesh("swash plate", "steel", lathe([(0.12, 1.655), (0.265, 1.655), (0.275, 1.690), (0.265, 1.725), (0.12, 1.725)], 16, sharp=30))


def rotors(m):
    at = np.array(HUB)
    main = m.node("rotor_main", HUB)
    here = main.many(move(*HUB))
    arm = block(0.40, 0.078, 0.046, 0.030).at(0.50, 0, 0.0)
    star = rod(0.215, 0.070, "z", 0.03).join(arm.ring(4), 0.05)
    here.solid("hub", "charcoal", star, 820, step=0.009, reach=1.0)
    here.mesh("hub cap", "grey", lathe([(0.175, 0.060), (0.165, 0.105), (0.110, 0.135), (0, 0.145)], 14))
    spokes = [move(*HUB) @ turn("z", 90 * k) for k in range(4)]
    main.mesh("pitch link", "steel", tube([(0.245, 0.10, -0.375), (0.330, 0.125, -0.030)], 0.014, 6), *spokes)
    stations = []
    for r, chord, lead, twist in ((0.82, 0.130, 0.065, 9.0), (1.10, 0.200, 0.080, 8.5), (1.42, 0.325, 0.095, 8.0), (2.40, 0.325, 0.095, 6.0), (3.60, 0.325, 0.095, 3.5), (4.80, 0.325, 0.095, 1.2), (5.25, 0.320, 0.090, 0.5), (5.44, 0.235, 0.030, 0.0), (RADIUS, 0.140, -0.040, 0.0)):
        a = np.radians(twist)
        ahead, up = np.array([0, np.cos(a), np.sin(a)]), np.array([0, -np.sin(a), np.cos(a)])
        stations.append((np.array([r, 0, 0.010 * r - 0.0032 * r * r]) + ahead * lead, ahead, up, chord, 0.30 if r < 1.0 else 0.18 if r < 1.3 else 0.12))
    main.mesh("blade", "blade", foil(*stations), *spokes, weight=0.42)
    m.node("disc_main", HUB, on=main).mesh("disc main", "blade", ring(at, 0.55, RADIUS, (1, 0, 0), (0, 1, 0)), material="disc")
    m.pictures["helicopter_disc.png"] = blur
    # Two blades on the left of the fin.
    small = m.node("rotor_tail", TAIL_HUB)
    here = [move(*TAIL_HUB) @ turn("y", 35 + 180 * k) for k in range(2)]
    small.mesh("tail hub", "charcoal", lathe([(0.055, -0.090), (0.060, 0.050), (0.040, 0.075), (0, 0.080)], 10, "y"), move(*TAIL_HUB))
    x, o = (1, 0, 0), (0, 1, 0)
    fan = foil(((0.040, 0, 0.05), x, o, 0.080, 0.40), ((0.050, 0, 0.18), x, o, 0.110, 0.24), ((0.070, 0, 0.28), x, o, 0.220, 0.12), ((0.070, 0, 0.90), x, o, 0.220, 0.12), ((0.050, 0, TAIL), x, o, 0.180, 0.11))
    small.mesh("tail blade", "blade", fan, *here, weight=0.8)
    m.node("disc_tail", TAIL_HUB, on=small).mesh("disc tail", "blade", ring(TAIL_HUB, 0.10, TAIL, (0, 0, 1), (1, 0, 0)), material="disc")


# Paint --------------------------------------------------------------------------------------------------------------

EDGE = Line((3.40, -0.250), (2.40, -0.285), (1.20, -0.330), (0.20, -0.310), (-0.80, -0.170), (-1.80, 0.140), (-3.00, 0.430), (-4.60, 0.655), (-6.80, 0.880))
DEEP = Line((3.40, 0.060), (1.50, 0.150), (0.00, 0.210), (-1.50, 0.235), (-3.00, 0.180), (-5.00, 0.090), (-6.80, 0.030))


def paint(c):
    livery(c)
    lines(c)
    glass(c)
    lettering(c)
    details(c)
    soot = c.on("skin", "fin", "stabiliser")
    p = c.at[soot]
    plume = np.clip((p[:, 2] - 0.62) / 0.35, 0, 1) * np.clip((-1.6 - p[:, 0]) / 0.5, 0, 1) * np.clip((p[:, 0] + 6.0) / 3.0, 0, 1)
    age.stain(c, soot, "#2b2826", plume * (0.12 + 0.30 * cloud(p * np.array([0.25, 1, 1], np.float32), 0.10, 17)), 0.6)
    c.weather(0.42)
    dirt = c.on("skin", "leaf")
    low = np.clip((-0.45 - c.at[dirt, 2]) / 0.35, 0, 1)
    age.stain(c, dirt, "#6f695d", low * 0.28 * cloud(c.at[dirt], 0.12, 18), 0.7)


def livery(c):
    i = c.on("skin", "leaf", "fin", "endplate", "stabiliser")
    p = c.at[i].copy()
    leaf = np.isin(i, c.on("leaf"))
    p[leaf] -= np.array(AFT[:3, 3], np.float32)
    age.stain(c, i, WHITE, np.ones(len(i), np.float32), 0.20)
    top, deep = EDGE(p[:, 0])[0], DEEP(p[:, 0])[0]
    rough = c.rough[i].copy()
    red = c._step(p[:, 2] - top) * c._step(top - deep - p[:, 2])
    slate = c._step(p[:, 2] - (top - deep - 0.032))
    age.stain(c, i, RED, red, 0.20)
    age.stain(c, i, SLATE, slate, 0.20)
    c.rough[i] = rough
    # Red fin with a white band, red ends of the stabiliser.
    f = c.on("fin")
    z = c.at[f, 2]
    age.stain(c, f, RED, c._step(1.02 - z), 0.2)
    age.stain(c, f, WHITE, c._step(np.abs(z - 1.22) - 0.05), 0.2)
    e = c.on("endplate")
    age.stain(c, e, RED, np.ones(len(e), np.float32), 0.2)
    s = c.on("stabiliser")
    age.stain(c, s, WHITE, np.ones(len(s), np.float32), 0.2)
    # Dull black ahead of the windscreen, so that the sun does not blind the pilots.
    k = c.on("skin")
    q = c.at[k]
    on = c._step(np.maximum(np.abs(q[:, 1]) - (0.30 + 0.16 * (3.2 - q[:, 0])), 0.02 - q[:, 2])) * (c.normal[k, 2] > 0.25) * (q[:, 0] > 1.2) * (q[:, 2] < 0.62)
    age.stain(c, k, "#1b1c1d", on, 0.8)


def lines(c):
    skin = ("skin",)
    door = np.r_[DOOR.rim, DOOR.rim[:1]]
    gap(c, DOOR.frame, door, *skin, width=0.010, depth=0.006)
    pilot = [(2.42, 0.02), (1.98, 0.49), (1.66, 0.645), (1.18, 0.645), (1.17, 0.10), (1.18, -0.56), (1.32, -0.66), (1.95, -0.64), (2.28, -0.52), (2.46, -0.24), (2.42, 0.02)]
    for frame, s in ((DOOR.frame, -1), (DOOR.other.frame, 1)):
        gap(c, frame, np.array(pilot) * [s, 1], *skin, width=0.010, depth=0.006, smooth=70)
        gap(c, frame, np.array([(-0.95, -0.80), (-1.02, -0.30), (-1.16, 0.10), (-1.30, 0.62)]) * [s, 1], *skin, width=0.009, depth=0.005, smooth=20)
        gap(c, frame, np.array([(1.30, 0.86), (0.60, 0.88), (-0.60, 0.88), (-1.60, 0.86), (-2.30, 0.80)]) * [s, 1], *skin, width=0.009, depth=0.005, smooth=30, near=0.86)
        for x in (0.75, -0.18, -1.05):
            gap(c, frame, np.array([(x, 0.88), (x + 0.04, 1.42)]) * [s, 1], *skin, width=0.009, depth=0.005)
        # Handles, steps, fuel cap, access panels.
        for x, z, w, h in ((1.30, -0.22, 0.16, 0.05), (-0.70, -0.35, 0.14, 0.14), (-1.62, 0.52, 0.26, 0.18), (0.28, 1.10, 0.60, 0.30), (-0.62, 1.12, 0.58, 0.32), (-2.60, 0.60, 0.24, 0.16), (-4.10, 0.68, 0.22, 0.12)):
            c.outline(Frame((x, 0, z), frame.right, frame.up), rect(w, h, 0.02), (w, h), *skin, near=2.0, width=0.007, depth=0.003)
    i = c.on("skin")
    x, y, z = c.at[i].T
    for at in (-2.42, -3.30, -4.25, -5.15, -5.75):
        c.groove(i, np.abs(x - at), 0.007, 0.003, 0.5)
        rows = np.arctan2(z - 0.66, y) / (TAU / 34)
        rivet = np.hypot((rows - np.round(rows)) * 0.045, np.abs(np.abs(x - at) - 0.028))
        c.high[i] += (0.0010 * np.clip((0.008 - rivet) / 0.004, 0, 1)).astype(np.float32)
    c.groove(i, np.where((x < -1.0) & (z < 0.5), np.abs(y), 1), 0.010, 0.006, 0.8)
    # The rail that the closed door on the left runs along.
    j = i[(y > 0.3)]
    q = c.at[j]
    c.groove(j, np.where((q[:, 0] < -0.22) & (q[:, 0] > -1.62), np.abs(q[:, 2] - 0.62), 1), 0.030, 0.014, 0.75)


def glass(c):
    """Rims of the panes, and the crew behind them."""
    for hole, name in ((SHIELD, "shield"), (CHIN, "chin"), (FRONT, "front"), (REAR, "rear")):
        for h in (hole, hole.other):
            c.outline(h.frame, h.grown(0.022).flat, h.reach, "skin", near=h.near, width=0.006, depth=0.003)
            c.fill(h.frame, h.grown(0.010).flat, h.reach, "rubber", "skin", near=h.near)
    c.fill(WINDOW.frame, WINDOW.grown(0.012).flat, WINDOW.reach, "rubber", "skin", near=2.0)
    leaf = WINDOW.other
    c.fill(leaf.frame.under(AFT), leaf.grown(0.012).flat, leaf.reach, "rubber", "leaf", near=2.0)
    for s, sides in ((1, "left"), (-1, "right")):
        view = Picture(1.6, 1.5, 500, (26, 30, 32, 255))
        view.area([(-0.8, 0.10), (0.8, 0.10), (0.8, 0.75), (-0.8, 0.75)], (58, 66, 70, 255)).soft(0.10)
        view.area([(-0.75, -0.75), (0.75, -0.75), (0.75, -0.30), (-0.75, -0.22)], (15, 16, 17, 255)).soft(0.02)
        # A pilot, no more than a shape in the dark.
        k = 0.16 * s
        view.area([(k - 0.20, -0.30), (k - 0.17, 0.02), (k - 0.07, 0.09), (k + 0.07, 0.09), (k + 0.17, 0.02), (k + 0.20, -0.30)], (34, 32, 31, 255))
        view.oval(k, 0.175, 0.082, 0.098, (62, 64, 64, 255)).oval(k, 0.150, 0.070, 0.045, (24, 25, 26, 255)).soft(0.016)
        f = (SHIELD if s > 0 else SHIELD.other).frame
        c.print(view, f, f"glass shield {sides}", near=0.7, facing=-1, worn=0, film=0, rough=0.045)
    cabin = Picture(3.6, 0.8, 500, (22, 25, 27, 255))
    cabin.area([(-1.05, -0.20), (0.10, -0.20), (0.10, 0.25), (-1.05, 0.25)], (62, 70, 74, 255)).area([(-2.2, -0.20), (-1.25, -0.20), (-1.25, 0.25), (-1.9, 0.20)], (62, 70, 74, 255)).soft(0.03)
    for frame, names in ((face("+y", 0, 0.8, 0.22), ("glass front left", "glass door left", "glass rear left")), (face("-y", 0, -0.8, 0.22), ("glass front right", "glass rear right", "glass leaf"))):
        c.print(cabin, frame, *names, near=0.9, facing=-1, worn=0, film=0, rough=0.045)
    i = c.on("glass*")
    c.high[i] = 0
    c.map.edge[i] = 0


def lettering(c):
    for side_, y in (("+y", 0.3), ("-y", -0.3)):
        c.print(large("東青県防災", 0.200, INK, track=0.10), face(side_, -3.22, y, 0.700), "skin", near=0.6, worn=0.02)
        c.print(large("JA00MN", 0.100, INK, "bd", 0.08), face(side_, -4.92, y, 0.800), "skin", near=0.6, worn=0.02)
        # In the red band, which climbs towards the nose.
        x = np.array([1.50, 1.70, 1.90])
        low, mid, high = EDGE(x)[0] - DEEP(x)[0] / 2
        ahead, up = np.array([0.40, 0, high - low]), np.array([low - high, 0, 0.40])
        c.print(large("RESCUE", 0.090, "#eef0ee", "bd", 0.22), Frame((1.70, y * 3, mid), tuple(-np.sign(y) * ahead / np.linalg.norm(ahead)), tuple(up / np.linalg.norm(up))), "skin", near=0.9, worn=0.02)
        c.print(large("危険 DANGER", 0.050, "#eef0ee", "ja"), face(side_, -5.55, y, 0.760), "skin", near=0.6)
    white = "#eef0ee"
    c.print(large("防災", 0.180, INK, track=0.35), face("+y", 0.43, 0.8, -0.190), "skin", near=0.5, worn=0.02)
    c.print(large("防災", 0.180, INK, track=0.35), face("-y", 0.43, -0.8, -0.190).under(AFT), "leaf", near=0.5, worn=0.02)
    # Read from below.
    c.print(large("防災", 0.46, white, track=0.10), Frame((0.40, 0, -0.80), (0, 1, 0), (1, 0, 0)), "skin", near=0.08, facing=0.9, worn=0.02)


def details(c):
    i = c.on("room")
    n, p = c.normal[i], c.at[i]
    c.coat(i[n[:, 2] > 0.6], "deck")
    for f, h in ((WINDOW.frame, WINDOW), (FRONT.frame, FRONT)):
        s, t, _ = f.local(p)
        on = i[(h.flat(s, t) < 0) & (p[:, 1] > 0.3)]
        age.stain(c, on, "#9fb2bc", np.ones(len(on), np.float32), 0.2)
    pad = 0.24
    q = np.minimum(np.abs(p[:, 0] / pad - np.round(p[:, 0] / pad)), np.abs(p[:, 2] / pad - np.round(p[:, 2] / pad))) * pad
    c.groove(i[np.abs(n[:, 2]) < 0.6], q[np.abs(n[:, 2]) < 0.6], 0.020, 0.010, 0.25)
    b = c.on("seat back")
    age.stain(c, b, "#a3161a", (np.abs(np.abs(np.abs(c.at[b, 1]) - 0.36) - 0.10) < 0.025).astype(np.float32), 0.8)
    b = c.on("litter")
    age.stain(c, b, "#1b1c1e", (np.abs((c.at[b, 0] - 0.42) / 0.30 - np.round((c.at[b, 0] - 0.42) / 0.30)) < 0.08).astype(np.float32), 0.8)
    # Air intakes with their screens, louvres, burnt exhausts.
    for s in ("+y", "-y"):
        y = 0.6 if s == "+y" else -0.6
        f = face(s, 0.34, y, 1.055)
        shape = poly([(-0.27, -0.10), (0.27, -0.10), (0.22, 0.10), (-0.20, 0.13)] if s == "+y" else [(0.27, -0.10), (-0.27, -0.10), (-0.22, 0.10), (0.20, 0.13)][::-1], 0.05)
        c.fill(f, shape, (0.35, 0.2), "under", "skin", near=0.35)
        c.mesh(f, shape, (0.35, 0.2), "skin", pitch=0.030, r=0.011, near=0.35)
        c.vents(face(s, -0.62, y, 1.110), 0.40, 0.16, 7, "skin", near=0.35, depth=0.008)
    e = c.on("exhaust")
    age.stain(c, e, "#3a2f2a", 0.35 + 0.5 * cloud(c.at[e], 0.05, 5), 0.6)
    b = c.on("blade")
    r = np.hypot(c.at[b, 0], c.at[b, 1])
    for lo, hi, kind in ((5.20, 5.42, "yellow"), (4.75, 4.90, "white")):
        c.coat(b[(r > lo) & (r < hi)], kind)
    b = c.on("tail blade")
    r = np.hypot(c.at[b, 0] - TAIL_HUB[0], c.at[b, 2] - TAIL_HUB[2])
    for lo, hi, kind in ((0.86, 0.98, "red"), (0.72, 0.86, "white"), (0.58, 0.72, "red")):
        c.coat(b[(r > lo) & (r < hi)], kind)
    k = c.on("search light")
    c.coat(k[(c.at[k, 0] > 1.93) & (c.normal[k, 0] > 0.9)], "mirror")
    k = c.on("camera")
    d = np.hypot(c.at[k, 1] + 0.30, c.at[k, 2] + 0.915)
    c.coat(k[(d < 0.060) & (c.normal[k, 0] > 0.4)], "lens")
    k = c.on("step")
    c.coat(k[c.normal[k, 2] > 0.7], "deck")
