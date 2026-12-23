"""Tobi, a heavy-lift hexacopter: carbon sandwich frame, six packs between six folding arms, camera, winch and cargo box."""

import numpy as np

import fittings
from kit import art
from kit.art import CHARCOAL, ORANGE, WHITE
from kit.field import ball, bar, box, half, plane, prism, ring, rod, turn, union
from kit.mesh import aim, box as block, circle, curve, fillet, lathe, loft, look, move, plate, screw, slot, tube
from kit.model import Model, around
from kit.paint import disc, face, poly, rect
from rotor import Drive

DRIVE = Drive(6, 0.5665, 0.10, 30.0)
REACH, FIRST = DRIVE.reach, DRIVE.first
ARM = 0.0335  # height of the arms
EYE = np.array([0.24, 0.0, -0.16])
ZOOM = 0.0175  # radius of the big lens
PANEL = -0.076  # middle of the recesses in the sides of the tub
SPINE = [(-0.170, -0.030), (0.080, -0.030), (0.150, -0.020), (0.150, 0.020), (0.080, 0.030), (-0.170, 0.030)]


def build():
    m = Model("hexa")
    body = m.node("body")
    frame(body)
    canopy(body)
    arms(body)
    tub(body)
    gear(body)
    hoist(m, body)
    speaker(body)
    aerials(m, body)
    camera(m, body)
    lights(m, body)
    DRIVE.nodes(m)
    return m


def frame(body):
    """Two carbon plates with the packs and hinges between them."""
    corner = np.array([(0.160, -0.052), (0.212, -0.026), (0.212, 0.026), (0.160, 0.052)])
    star = np.concatenate([corner @ turn("z", a)[:2, :2].T for a in FIRST + 60 * np.arange(6)])
    windows = [slot(0.022, 0.0065, count=5) @ turn("z", a)[:2, :2].T + 0.147 * np.array([np.cos(np.radians(a)), np.sin(np.radians(a))]) for a in 60 * np.arange(6)]
    sheet = plate(fillet(star, 0.010, 2), -0.0015, 0.0015, holes=windows)
    body.mesh("plate", "carbon", sheet, move(z=0.0595), move(z=0.0075))
    side = body.many(*around(6, FIRST))
    side.mesh("plate screw", "steel", screw(0.0036, 0.0028), *[move(x, y, 0.061) for x, y in ((0.200, 0.016), (0.200, -0.016))], *[move(x, y, 0.006) @ turn("x", 180) for x, y in ((0.200, 0.016), (0.200, -0.016))])
    side.mesh("hinge bolt", "steel", lathe([(0.0085, 0), (0.0085, 0.0010), (0.0062, 0.0010), (0.0062, 0.0046), (0.0055, 0.0053), (0, 0.0053)], 8), move(0.180, 0, 0.061), move(0.180, 0, 0.006) @ turn("x", 180))

    shell = box(0.0600, 0.0385, 0.0210, 0.0045)
    cap = shell.grow(0.0012) & half("x", 0.0385, -1)
    finger = rod(0.012, 0.06, "y", 0.003).at(0.063, 0, 0.0265)
    pack = body.many(*[turn("z", a) @ move(0.1405, 0, ARM) for a in (0, 60, 120, 180, 240, 300)])
    pack.mesh("pack", "white", block(0.1000, 0.0770, 0.0420, 0.0045, 2), move(-0.0100), weight=0.8, material="battery")
    pack.solid("pack cap", "charcoal", cap.carve(finger, 0.002), 320, step=0.0010, reach=0.09, weight=1.25, material="battery")
    pack.mesh("pack latch", "amber", block(0.0040, 0.0050, 0.0240, 0.0012), move(0.0622, 0.0345, -0.002), move(0.0622, -0.0345, -0.002), material="battery")


def canopy(body):
    """The moulded lid with its orange spine and the window for the forward sensors."""
    hexagon = [(0.187 * np.cos(np.radians(a)), 0.187 * np.sin(np.radians(a))) for a in FIRST + 60 * np.arange(6)]
    lid = prism(hexagon, 0.0615, 0.125, corner=0.040, r=0.004, draft=27)
    dome = ball(0.62).at(z=0.1105 - 0.62)
    shell = lid.meet(dome, 0.022)
    spine = prism(SPINE, 0.06, 0.13, corner=0.012, r=0.003) & lid.grow(0.0035).meet(dome.grow(0.0042), 0.020)
    body.solid("canopy", "white", shell.join(spine, 0.004), 2000, step=0.0016, reach=0.22, weight=1.25, bend=62)
    body.many(*around(6, FIRST)).mesh("canopy foot", "charcoal", lathe([(0.0068, 0), (0.0068, 0.0040), (0.0050, 0.0056), (0, 0.0056)], 14), move(0.1790, 0, 0.0605))
    # Optics behind the window.
    body.mesh("scout lens", "black", fittings.eye(), *[look((0.1545, y, 0.0755), (0.88, 0, 0.47)) for y in (0.036, -0.036)], weight=1.5)


def arms(body):
    """Hinge, lock ring, tube and motor pod, six times."""
    arm = body.many(*[a @ move(z=ARM) for a in around(6, FIRST)])
    tongue = box(0.036, 0.0205, 0.0243, 0.005).at(0.181, 0, 0)
    throat = rod(0.0215, 0.022, "x", 0.002).at(0.224, 0, 0)
    waist = union(*[box(0.012, 0.004, 0.017, 0.003).at(0.178, s * 0.0215, 0) for s in (1, -1)])
    arm.solid("hinge", "charcoal", tongue.join(throat, 0.012) - waist, 480, step=0.0012, reach=0.28)
    arm.mesh("lock ring", "charcoal", lathe([(0.0145, 0.243), (0.0238, 0.243), (0.0250, 0.2445), (0.0250, 0.2685), (0.0238, 0.270), (0.0200, 0.274), (0.0145, 0.274)], 24, "x"))
    arm.mesh("lock mark", "amber", lathe([(0.0215, 0.2405), (0.0242, 0.2405), (0.0242, 0.2432), (0.0215, 0.2432)], 24, "x"))
    arm.mesh("arm", "carbon", lathe([(0.0146, 0.262), (0.0146, 0.535)], 24, "x"))

    socket = rod(0.0192, 0.019, "x", 0.002).at(0.530, 0, 0)
    drum = rod(0.0312, 0.0190, r=0.003).at(REACH, 0, 0.0005)
    ears = union(*[box(0.005, 0.0075, 0.0065, 0.002).at(x, 0, -0.0215) for x in (0.520, 0.540)])
    arm.solid("pod", "charcoal", socket.join(drum, 0.016).join(ears, 0.004) - box(0.03, 0.0008, 0.03).at(0.510, 0, -0.03), 600, step=0.0012, reach=0.63)
    arm.mesh("pod screw", "steel", screw(0.0026, 0.0022), *[move(x, -0.0072, -0.0222) @ turn("x", 90) for x in (0.520, 0.540)])
    fins = [(0.0, -0.0300), (0.0245, -0.0300)]
    for k in range(2):
        z = -0.0290 + 0.0048 * k
        fins += [(0.0298, z), (0.0298, z + 0.0026), (0.0260, z + 0.0026), (0.0260, z + 0.0048)]
    arm.mesh("heat sink", "anodised", lathe(fins, 24), move(REACH), material="motor")
    DRIVE.motors(body.many(*DRIVE.spots))
    arm.mesh("pod window", "visor", block(0.0030, 0.026, 0.0120, 0.0012), move(REACH + 0.0308, 0, 0.0))


def tub(body):
    """The sealed box for flight computer, power and radio under the frame."""
    outline = [(-0.205, -0.052), (-0.170, -0.092), (0.085, -0.092), (0.132, -0.055), (0.132, 0.055), (0.085, 0.092), (-0.170, 0.092), (-0.205, 0.052)]
    hull = prism(outline, -0.080, 0.006, corner=0.016, r=0.007, draft=-9)
    belly = plane((-0.35, 0, -1), 0.110)
    side = box(0.043, 0.02, 0.018, 0.006).at(PANEL, 0.112, -0.046).both()
    body.solid("tub", "charcoal", hull.meet(belly, 0.012) - side, 1300, step=0.0016, reach=0.24, bend=55)
    body.mesh("tub screw", "steel", screw(0.0030, 0.0024), *[move(0.1322, y, -0.008) @ aim("x") for y in (0.044, -0.044)])
    # Eyes and rangefinder that look down.
    body.solid("floor eyes", "visor", box(0.016, 0.044, 0.006, 0.004).at(0.083, 0, -0.0815), 160, step=0.0010, reach=0.12, weight=1.4)
    body.mesh("floor lens", "black", fittings.eye(), *[move(0.083, y, -0.0870) @ turn("x", 180) for y in (0.028, -0.028)], weight=1.5)
    # Sockets at the back, under rubber lids.
    for y in (0.022, -0.022):
        body.mesh("socket lid", "rubber", block(0.006, 0.030, 0.018, 0.003, 2), move(-0.2005, y, -0.020) @ turn("y", -9))


def gear(body):
    """One leg a side with its retracting strut; foam sleeves on the skids."""
    side = body.many(np.eye(4), turn("z", 180))
    a, b = np.array([0.0, 0.098, -0.034]), np.array([0.0, 0.2515, -0.418])
    along = (b - a) / np.linalg.norm(b - a)
    knuckle = box(0.024, 0.016, 0.020, 0.005).at(0, 0.100, -0.034).join(bar(a, a + along * 0.050, 0.0155), 0.012)
    side.solid("knuckle", "charcoal", knuckle, 420, step=0.0012, reach=0.2)
    side.mesh("knuckle pin", "steel", lathe([(0, -0.0275), (0.0065, -0.0275), (0.0072, -0.0265), (0.0072, 0.0265), (0.0065, 0.0275), (0, 0.0275)], 16, "x"), move(0, 0.100, -0.034))
    side.mesh("leg", "carbon", tube([a + along * 0.03, b], 0.0112, 20))
    side.mesh("leg ring", "amber", lathe([(0.0112, -0.004), (0.0134, -0.003), (0.0134, 0.003), (0.0112, 0.004)], 24), look(a + along * 0.075, along))
    # The strut that folds the leg.
    lug, eye = np.array([0.0, 0.084, -0.076]), a + along * 0.150
    way = (eye - lug) / np.linalg.norm(eye - lug)
    side.mesh("strut", "anodised", tube([lug, lug + way * 0.058], 0.0080, 16))
    side.mesh("strut rod", "steel", tube([lug + way * 0.05, eye], 0.0036, 10))
    side.solid("strut clamp", "charcoal", rod(0.0150, 0.0100, r=0.002).join(box(0.006, 0.011, 0.006, 0.002).at(0, -0.014, 0), 0.004), 220, look(eye, along, (0, 0, 1)), step=0.0010, reach=0.05)
    foot = bar((-0.030, 0.255, -0.430), (0.030, 0.255, -0.430), 0.0130).join(bar(b - along * 0.030, b + along * 0.006, 0.0150), 0.016)
    side.solid("foot", "charcoal", foot & half("x", 0.034) & half("x", -0.034, -1), 400, step=0.0012, reach=0.47)
    side.mesh("skid", "carbon", lathe([(0.0092, -0.232), (0.0092, 0.232)], 18, "x"), move(0, 0.255, -0.430))
    side.mesh("sleeve", "foam", lathe([(0.0092, -0.052), (0.0165, -0.052), (0.0180, -0.0495), (0.0180, 0.0495), (0.0165, 0.052), (0.0092, 0.052)], 22, "x"), move(0.150, 0.255, -0.430), move(-0.150, 0.255, -0.430))
    side.mesh("skid cap", "rubber", lathe([(0.0092, -0.012), (0.0112, -0.012), (0.0116, 0.004), (0.0085, 0.0078), (0, 0.0085)], 16, "x"), move(0.2315, 0.255, -0.430), move(-0.2315, 0.255, -0.430) @ turn("z", 180))


def hoist(m, body):
    """A drum winch under the belly, its hook, and the box it carries."""
    cheek = prism(fillet([(-0.040, -0.150), (0.040, -0.150), (0.052, -0.076), (-0.052, -0.076)], 0.010), 0, 0.004, r=0.0006)
    # Cheeks stand upright along x, one each side of the drum.
    stand = np.array([[1, 0, 0, 0], [0, 0, 1, 0], [0, 1, 0, 0], [0, 0, 0, 1.0]])
    body.solid("cheek", "anodised", cheek - rod(0.010, 0.02).at(0, -0.113, 0), 260, move(y=0.030) @ stand, move(y=-0.034) @ stand, step=0.0010, reach=0.16)
    flange = [(0.0095, -0.0290), (0.0275, -0.0290), (0.0285, -0.0275), (0.0285, -0.0262), (0.0215, -0.0255)]
    body.mesh("drum", "alu", lathe([*flange, (0.0215, 0.0255), *[(r, -h) for r, h in flange[::-1]]], 32, "y"), move(0, 0, -0.113))
    body.mesh("drum line", "rope", lathe([(0.0215, -0.0250), (0.0252, -0.0246), (0.0256, 0.0), (0.0252, 0.0246), (0.0215, 0.0250)], 32, "y"), move(0, 0, -0.113))
    engine = rod(0.0185, 0.0205, "y", 0.003).at(0, 0.0545, -0.113).join(box(0.020, 0.006, 0.026, 0.004).at(0, 0.0395, -0.108), 0.006)
    body.solid("winch motor", "charcoal", engine, 420, step=0.0011, reach=0.16)
    body.solid("winch brake", "charcoal", rod(0.0165, 0.0085, "y", 0.002).at(0, -0.0420, -0.113), 200, step=0.0011, reach=0.16)
    body.mesh("winch tie", "steel", lathe([(0.0030, -0.031), (0.0030, 0.031)], 10, "y"), *[move(x, 0, z) for x, z in ((0.036, -0.143), (-0.036, -0.143), (0.043, -0.090), (-0.043, -0.090))])
    mouth = [(0.0050, 0.013), (0.0050, 0.004), (0.0085, 0.0), (0.0125, 0.0010), (0.0125, 0.006), (0.0095, 0.013)]
    body.mesh("line guide", "steel", lathe(mouth, 20), move(0, 0, -0.1600))
    body.mesh("guide bar", "anodised", block(0.018, 0.066, 0.008, 0.0015), move(0, 0, -0.1455))

    body.mesh("line", "rope", tube([(0, 0, -0.118), (0, 0, -0.176)], 0.0016, 6))
    m.mark("hook", (0, 0, -0.166))
    hook = m.node("claw", (0, 0, -0.169))
    hook.mesh("hook weight", "amber", lathe([(0, -0.1850), (0.0050, -0.1850), (0.0085, -0.1815), (0.0085, -0.1745), (0.0040, -0.1695), (0, -0.1690)], 18, sharp=30))
    a = np.radians(np.linspace(95, -155, 14))
    claw = np.r_[[(0, 0, -0.1840)], np.stack([0.0085 * np.cos(a) - 0.0008, np.zeros(14), -0.1945 + 0.0085 * np.sin(a)], 1)]
    hook.mesh("claw", "steel", tube(claw, np.r_[0.0024, np.linspace(0.0025, 0.0014, 14)], 8))

    cargo = m.node("cargo", (0, 0, -0.190))
    chest = box(0.098, 0.118, 0.058, 0.010).at(-0.020, 0, -0.274)
    lid = box(0.101, 0.121, 0.018, 0.009).at(-0.020, 0, -0.2315)
    ribs = union(*[box(0.0045, 0.1195, 0.036, 0.002).at(x, 0, -0.281) for x in (-0.039, -0.005)])
    cargo.solid("chest", "orange", chest.join(ribs, 0.003) & half("z", -0.2495), 800, step=0.0014, reach=0.36)
    cargo.solid("chest lid", "white", lid - box(0.012, 0.03, 0.010, 0.004).at(-0.020, 0, -0.212), 620, step=0.0014, reach=0.36)
    cargo.mesh("chest latch", "charcoal", block(0.022, 0.006, 0.030, 0.0018), *[move(x, s * 0.1215, -0.2480) for x in (-0.065, 0.025) for s in (1, -1)])
    cargo.mesh("eye", "steel", tube([(-0.0095 * np.cos(t), 0, -0.2045 + 0.0085 * np.sin(t)) for t in np.linspace(-0.5, np.pi + 0.5, 12)], 0.0022, 8))
    cargo.mesh("eye plate", "anodised", block(0.040, 0.018, 0.0040, 0.0010), move(-0.006, 0, -0.2115))
    # Belly bands from the box to the eye.
    cargo.mesh("strap", "web", _ribbon([(-0.0050, 0, -0.2100), (-0.022, 0.060, -0.2125), (-0.022, 0.1225, -0.2150), (-0.022, 0.1235, -0.3310), (-0.022, 0.115, -0.3335), (-0.022, 0, -0.3335)], 0.022), np.eye(4), move(-0.044) @ turn("z", 180))


def _ribbon(path, width, thick=0.0016):
    """A flat strap along a line in a plane of constant x."""
    p = np.array(path, float)
    p[:, 0] = path[-1][0]
    d = np.gradient(p, axis=0)
    out = np.stack([np.zeros(len(p)), d[:, 2], -d[:, 1]], 1)
    out /= np.linalg.norm(out, axis=1)[:, None]
    w = np.array([width / 2, 0, 0])
    m = loft([[q - w, q - w - o * thick, q + w - o * thick, q + w] for q, o in zip(p, out)])
    v = m.v[m.t]
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    near = np.linalg.norm(v[..., None, 1:] - p[:, 1:], axis=-1).argmin(-1)
    m.grain = np.stack([v[..., 0], s[near]], 2)
    return m


def speaker(body):
    """A horn that talks to people below."""
    at = look((-0.158, 0, -0.092), (-0.36, 0, -1))
    throat = [(0, -0.020), (0.0230, -0.020), (0.0260, -0.017), (0.0260, 0.002), (0.0200, 0.006), (0.0215, 0.012), (0.0300, 0.022), (0.0440, 0.030), (0.0485, 0.0325), (0.0485, 0.0355), (0.0455, 0.0365), (0.0290, 0.0250), (0.0170, 0.013), (0.0150, 0.004)]
    body.mesh("horn", "white", lathe(throat, 36, sharp=32), at)
    body.mesh("horn plug", "charcoal", lathe([(0.0165, 0.004), (0.0120, 0.0155), (0.0060, 0.0200), (0, 0.0210)], 24, sharp=60), at)
    bracket = box(0.007, 0.030, 0.003, 0.001).at(0, 0, -0.030).join(box(0.007, 0.0025, 0.022, 0.001).at(0, 0.0275, -0.012).both(), 0.003)
    body.solid("horn bracket", "anodised", bracket, 200, at, step=0.0009, reach=0.08)


def aerials(m, body):
    """Two satellite antennas for position and heading, two whips for the radio."""
    fittings.mushroom(body.many(move(-0.080, 0.098, 0), move(-0.080, -0.098, 0)), 0.088, 0.046)
    base = [look((-0.190, s * 0.030, 0.061), (-0.20, s * 0.22, 1)) for s in (1, -1)]
    body.mesh("whip", "black", fittings.whip(), *base)
    m.mark("antenna", (base[0] @ [0, 0, 0.112, 1])[:3])


def camera(m, body):
    """Rails and dampers on the body; the yoke turns about the upright, the head tips within it, lamps on its axle."""
    x, _, z = EYE
    body.mesh("rail", "carbon", lathe([(0, 0.120), (0.0060, 0.120), (0.0060, 0.286), (0.0052, 0.2875), (0, 0.2875)], 16, "x"), *[move(0, y, -0.0345) for y in (0.033, -0.033)])
    body.solid("rail seat", "charcoal", rod(0.0105, 0.010, "x", 0.002).at(0.133, 0.033, -0.0345).both(), 260, step=0.0010, reach=0.16)
    grip = box(0.010, 0.0095, 0.0085, 0.002) - box(0.02, 0.02, 0.0006).at(0, 0, -0.001)
    body.solid("rail grip", "anodised", grip, 150, *[move(x + a, y, -0.0350) for a in (-0.030, 0.030) for y in (0.033, -0.033)], step=0.0008, reach=0.03)
    square = fillet([(-0.045, -0.043), (0.045, -0.043), (0.045, 0.043), (-0.045, 0.043)], 0.010)
    body.mesh("damper plate", "carbon", plate(square, -0.0455, -0.0435, bevel=0.0003, holes=[circle(0.015, 20)]), move(x))
    cushion = [(0.0040, -0.0600), (0.0052, -0.0592), (0.0074, -0.0560), (0.0082, -0.0525), (0.0074, -0.0490), (0.0052, -0.0458), (0.0040, -0.0450)]
    body.mesh("damper", "rubber", lathe(cushion, 16, sharp=60), *[move(x + a, b) for a in (-0.034, 0.034) for b in (0.033, -0.033)])
    body.mesh("lower plate", "anodised", plate(fillet(np.array([(-0.042, -0.041), (0.042, -0.041), (0.042, 0.041), (-0.042, 0.041)]), 0.009), -0.0620, -0.0600, bevel=0.0003), move(x))
    body.mesh("yaw stator", "charcoal", lathe([(0.0238, -0.0790), (0.0250, -0.0780), (0.0250, -0.0625), (0.0238, -0.0615), (0, -0.0615)], 32), move(x))
    body.mesh("camera lead", "cable", tube(curve([(0.131, 0.010, -0.052), (0.150, 0.012, -0.058), (0.178, 0.006, -0.0745), (0.205, 0.002, -0.0735), (0.218, 0.0, -0.0705)], 18), 0.0026, 8))

    yaw = m.node("gimbal_yaw", EYE)
    yaw.mesh("yaw rotor", "anodised", lathe([(0.0, -0.0915), (0.0235, -0.0915), (0.0245, -0.0905), (0.0245, -0.0805), (0.0235, -0.0795)], 32), move(x))
    bow = box(0.0150, 0.0830, 0.0055, 0.0030).at(0, 0, 0.0655)
    bow = bow.join(rod(0.0225, 0.0050, r=0.002).at(0, 0, 0.0660), 0.008)
    drop = box(0.0150, 0.0050, 0.0320, 0.0030).at(0, 0.0780, 0.0370).both()
    drums = rod(0.0225, 0.0095, "y", 0.0022).at(0, 0.0765, 0).both()
    yaw.solid("yoke", "charcoal", bow.join(drop, 0.016).join(drums, 0.010), 1000, move(*EYE), step=0.0011, reach=0.11)
    yaw.mesh("yoke cap", "amber", lathe([(0.0185, 0.0855), (0.0205, 0.0855), (0.0205, 0.0866), (0.0185, 0.0866)], 28, "y"), move(*EYE), move(*EYE) @ turn("z", 180))

    head = m.node("gimbal_pitch", EYE, yaw)
    here = move(*EYE)
    case = box(0.0455, 0.0555, 0.0410, 0.0085).meet(rod(0.0575, 0.10, "y"), 0.006)
    fore, aft = half("x", 0.0300, -1), half("x", -0.0320)
    head.solid("head", "white", case - fore - aft - ring(0.0575, 0.0016, "y").at(0, 0.0420, 0).both(), 900, here, step=0.0010, reach=0.08, weight=1.3)
    lens, heat, wide = (0.0165, 0.0055), (-0.0300, 0.0100), (-0.0310, -0.0160)
    mask = (case.grow(-0.0008) & fore) - rod(0.0215, 0.02, "x").at(0.0500, *lens) - rod(0.0125, 0.02, "x").at(0.0560, *heat)
    head.solid("mask", "charcoal", mask, 700, here, step=0.0009, reach=0.08, weight=1.4)
    back = case.grow(-0.0008) & aft
    slots = union(*[box(0.004, 0.0016, 0.026).at(-0.0455, y, 0) for y in np.arange(-0.040, 0.041, 0.0052)])
    head.solid("cooler", "anodised", back - slots, 700, here, step=0.0009, reach=0.08)
    fittings.optic(head, "zoom", ZOOM, here @ move(0.0568, *lens) @ aim("x"), back=0.025, sides=40)
    fittings.optic(head, "heat", 0.0102, here @ move(0.0523, *heat) @ aim("x"), glass="germanium", barrel="anodised")
    head.mesh("wide glass", "lens", lathe([(0.0066, 0.0430), (0.0066, 0.0464), (0.0056, 0.0470), (0.0040, 0.0458), (0, 0.0464)], 22, "x", sharp=30), here @ move(0, *wide), weight=1.6)
    head.mesh("axle", "steel", lathe([(0.0180, 0.0862), (0.0180, 0.0885), (0.0100, 0.0890), (0.0100, 0.0945)], 26, "y"), here, here @ turn("x", 180))
    fittings.lamp(head, *[here @ move(0.0295, s * 0.1150, 0) @ aim("x") for s in (1, -1)])
    for i, s in enumerate((1, -1)):
        m.mark(f"lamp_{i}", EYE + [0.030, s * 0.1150, 0], head)


def lights(m, body):
    """Red to the left, green to the right, white behind, and a flashing beacon on the spine."""
    for name, index in (("red", 1), ("green", 4)):
        at = turn("z", FIRST + 60 * index)
        body.mesh(f"nav {name}", f"{name} light", fittings.pane(0.0200, 0.0065), at @ move(REACH + 0.0328, 0, ARM), material="light_nav")
        m.mark(f"nav_{name}", (at @ [REACH + 0.034, 0, ARM, 1])[:3])
    body.mesh("nav white", "white light", fittings.pane(0.0360, 0.0060, 0.0030), move(-0.2050, 0, -0.0420) @ turn("y", -9), material="light_nav")
    m.mark("nav_white", (-0.207, 0, -0.042), x=(-1, 0, 0))
    m.mark("beacon", fittings.beacon(body, move(-0.120, 0, 0.1060)))


def paint(c):
    marks(c)
    livery(c)
    for name, r in (("plate screw", 0.0036), ("hinge bolt", 0.0062), ("canopy foot", 0.0056), ("pod screw", 0.0026), ("tub screw", 0.0030)):
        c.sockets(name, r)
    c.weather(0.8)


def marks(c):
    """Gaps, vents, screws and windows that are too fine for the mesh."""
    top = face("+z")
    c.seam(["canopy"], (0, 0, 1), 0.0670, 0.0012, 0.0010)
    # The window in front, on the slope of the canopy.
    front = face("+x", 0.150, 0, 0.0780).tilt(28)
    pane = rect(0.108, 0.0215, 0.0095)
    c.press(front, pane, (0.07, 0.02), "canopy", depth=0.0009, soft=0.0010)
    c.fill(front, pane, (0.07, 0.02), "visor", "canopy")
    c.glass(face("+x", 0.150, 0.0110, 0.0780).tilt(28), 0.0062, "canopy")
    c.holes(front, [(-0.010, 0.0032), (-0.010, -0.0032)], 0.0022, "canopy")
    # Louvres behind, screws around, and the hatch over the flight computer.
    c.vents(face("-x", -0.150, 0, 0.0800).tilt(28), 0.052, 0.0110, 9, "canopy")
    for y in (0.085, -0.085):
        c.vents(face("+z", -0.128, y, 0.09).roll(np.sign(y) * -30), 0.036, 0.0130, 6, "canopy", near=0.04)
    hatch = rect(0.030, 0.052, 0.006)
    c.outline(face("+z", 0.020, 0, 0.11), hatch, (0.03, 0.04), "canopy", width=0.0010)
    c.screws(face("+z", 0.020, 0, 0.11), [(x, y) for x in (-0.011, 0.011) for y in (-0.022, 0.022)], 0.0021, "canopy")
    for a in (51, 111, 249, 309):
        c.screws(top.under(turn("z", a) @ move(0.1555, 0, 0.074)), [(0, 0)], 0.0024, "canopy", near=0.03)

    c.outline(face("+y", PANEL, 0.092, -0.046), rect(0.082, 0.034, 0.005), (0.05, 0.03), "tub", width=0.0010)
    for side, y in (("+y", 0.092), ("-y", -0.092)):
        c.vents(face(side, 0.066, y, -0.034), 0.036, 0.022, 7, "tub")
        c.screws(face(side, PANEL, y, -0.046), [(x, z) for x in (-0.049, 0.049) for z in (-0.022, 0.022)], 0.0022, "tub")
    c.seam(["tub"], (0, 0, 1), -0.0065, 0.0010, 0.0010)
    c.screws(face("+x", 0.128, 0, -0.045), [(-0.040, -0.018), (0.040, -0.018), (-0.040, 0.020), (0.040, 0.020)], 0.0022, "tub", near=0.03)
    c.vents(face("+x", 0.128, 0, -0.055), 0.044, 0.0080, 8, "tub", near=0.03)
    c.outline(face("-z", -0.055, 0, -0.08), rect(0.120, 0.150, 0.010), (0.08, 0.09), "tub", near=0.03)
    c.screws(face("-z", -0.055, 0, -0.08), [(x, y) for x in (-0.054, 0.054) for y in (-0.068, 0.0, 0.068)], 0.0024, "tub", near=0.03)

    here = c.pose("pack cap")
    front = face("+x", 0.0615).under(here)
    c.press(front, rect(0.052, 0.026, 0.004), (0.04, 0.02), "pack cap", depth=0.0008)
    c.holes(front, [(0.004 + 0.0062 * k, 0.0075) for k in range(4)], 0.0011, "pack cap", depth=0.0002)
    c.outline(front, disc(0.0062, -0.015, 0.0050), (0.03, 0.02), "pack cap", width=0.0008)
    c.tint(front, disc(0.0040, -0.015, 0.0050), (0.03, 0.02), "#c8cbc8", "pack cap")
    for k in range(4):
        c.tint(front, disc(0.0010, 0.004 + 0.0062 * k, 0.0075), (0.03, 0.02), "#7dff9a", "pack cap")

    fittings.engraved(c)
    here = c.pose("hinge")
    for side in ("+y", "-y"):
        c.screws(face(side, 0.204, 0.0205 if side == "+y" else -0.0205, 0).under(here), [(0, 0.014), (0, -0.014)], 0.0024, "hinge")
    grip = c.on("lock ring")
    c.ribs(grip, c.grain[grip, 0], 0.0062, 0.0011, 0.38)
    DRIVE.paint(c)
    here = c.pose("head")
    for side, y in (("+y", 0.0555), ("-y", -0.0555)):
        c.outline(face(side, 0, y, 0).under(here), disc(0.0300), (0.04, 0.04), "head", width=0.0007)
    c.screws(face("+x", 0.045, 0, 0).under(here), [(x, z) for x in (-0.049, 0.049) for z in (-0.034, 0.034)], 0.0019, "mask")
    c.fill(face("+x", 0.045, -0.0030, -0.0300).under(here), rect(0.030, 0.0085, 0.0040), (0.02, 0.01), "visor", "mask")
    c.press(face("+x", 0.045, -0.0030, -0.0300).under(here), rect(0.030, 0.0085, 0.0040), (0.02, 0.01), "mask", depth=0.0006)
    c.holes(face("+x", 0.045, -0.0030, -0.0300).under(here), [(-0.009, 0), (0.009, 0)], 0.0026, "mask", depth=0.0004)
    fittings.coated(c, "zoom", ZOOM)
    c.glass(face("+x", 0.05, -0.0310, -0.0160).under(here), 0.0060, "wide glass", tint=("#0c1a30", "#2a1030"))

    for name in ("chest", "chest lid"):
        for side, y in (("+y", 0.12), ("-y", -0.12)):
            c.screws(face(side, -0.020, y, -0.262), [(-0.088, 0), (0.088, 0)], 0.0024, name)
    c.mesh(face("-z", -0.150, 0, -0.10), rect(0.2, 0.2), (0.1, 0.1), "horn plug", pitch=0.0030, r=0.0009, near=0.08)


def livery(c):
    """Colours, names and labels."""
    top = face("+z")
    band = poly([(-y, x) for x, y in SPINE], 0.012)
    c.fill(top, lambda s, t: band(s, t) - 0.0022, (0.06, 0.2), "orange", "canopy", near=0.2, facing=0.05)
    c.outline(top, lambda s, t: band(s, t) - 0.0026, (0.06, 0.2), "canopy", width=0.0010, depth=0.0006, near=0.2)
    right = (art.words("TOBI", 0.031, CHARCOAL, track=0.02), art.words("RESCUE", 0.0135, ORANGE, track=0.12), art.logo(0.0080))
    left = (art.words("トビ", 0.031, CHARCOAL, "ja"), art.words("救助", 0.0140, ORANGE, "ja", track=0.5), art.words("東青消防本部 特別高度救助隊", 0.0052, CHARCOAL, "bd", track=0.06))
    for y, lines in ((-0.0885, right), (0.0885, left)):
        for picture, x in zip(lines, (0.042, 0.0120, -0.0110)):
            c.print(picture, face("+z", x, y, 0.1), "canopy", near=0.05)
    c.print(art.words("HD-600", 0.0105, WHITE, track=0.05), face("+z", -0.058, 0, 0.11), "canopy", near=0.05)
    c.print(art.words("▲", 0.0100, WHITE, "ja"), face("+z", 0.118, 0, 0.10), "canopy", near=0.05, worn=0)

    plate_ = art.nameplate(0.066, "HD-600", "トビ", "HD6-2607-0142", ("22.2 V  27 Ah  6 × Li-ion", "MTOW 15.5 kg   IP54", "登録記号 JU322610A9C4"))
    c.print(plate_, face("-y", PANEL, -0.0925, -0.046), "tub", rough=0.32, metal=0.9, film=0.0004, near=0.03)
    c.print(art.logo(0.0085, "#b9bbbd"), face("+y", PANEL, 0.0925, -0.046), "tub", near=0.03, worn=0)
    warning = art.caution(0.048, "警告 WARNING", ("整備前に全電池を外す", "Remove all batteries", "before servicing"), "bolt")
    for s in (1, -1):
        # On the slanted walls beside the nose.
        c.print(warning, face("+x", 0.1249, -0.0398 * s, -0.036).under(turn("z", 51.8 * s)), "tub", near=0.03)
    for y, s in ((0.022, "CHARGE"), (-0.022, "DATA")):
        c.print(art.words(s, 0.0042, "#c9cbcc", track=0.1), face("-x", -0.203, y, -0.0345), "tub", near=0.03)

    along = art.beside(art.words("HD-600", 0.0082, "#d9dad8", track=0.08), art.words("TOBI", 0.0082, ORANGE, track=0.08), gap=0.008)
    c.wrap(along, (0.0229, 0.055), "arm", quarters=1)
    c.wrap(art.sheet(0.0917, 0.0080, ORANGE), (0.0459, 0.2385), "arm", rough=0.5)
    c.wrap(art.sheet(0.0917, 0.0030, WHITE), (0.0459, 0.2460), "arm", rough=0.5)
    c.wrap(art.caution(0.036, "プロペラ注意", ("回転中は近づかない", "Keep clear of", "propellers"), "rotor"), (0.0229, 0.150), "arm", quarters=1)

    here = c.pose("pack cap")
    c.print(art.words("22.2 V  4.5 Ah", 0.0040, "#c9cbcc", track=0.05), face("+x", 0.062, 0.002, -0.0045).under(here), "pack cap")
    c.print(art.words("HD-B47", 0.0040, ORANGE, track=0.05), face("+x", 0.062, 0.002, -0.0098).under(here), "pack cap")
    head = c.pose("head")
    c.print(art.words("VT-30", 0.0090, CHARCOAL, track=0.06), face("+z", -0.0235, 0, 0.041).under(head), "head", worn=0)
    c.print(art.words("可視 / 熱画像", 0.0050, ORANGE, "bd"), face("+z", 0.0220, 0, 0.041).under(head), "head")
    c.print(art.words("30× 4K", 0.0050, "#b9bbbd", track=0.1), face("+x", 0.045, 0.0165, 0.0335).under(head), "mask", worn=0)
    c.print(art.words("LWIR", 0.0050, "#b9bbbd", track=0.1), face("+x", 0.045, -0.0330, 0.0300).under(head), "mask")

    for side, y in (("+y", 0.118), ("-y", -0.118)):
        # Two characters on each side of the strap.
        for s, x in (("救援", 1), ("物資", -1)):
            c.print(art.words(s, 0.0230, WHITE, "ja", track=0.1), face(side, -0.022 + 0.053 * x * np.sign(y), y, -0.2850), "chest", near=0.03)
        for s, x in (("RELIEF", 1), ("SUPPLIES", -1)):
            c.print(art.words(s, 0.0078, WHITE, track=0.12), face(side, -0.022 + 0.053 * x * np.sign(y), y, -0.3100), "chest", near=0.03)
    for side, x in (("+x", 0.078), ("-x", -0.118)):
        c.print(cross(0.044), face(side, x, 0.0, -0.2900), "chest", near=0.03)
    c.print(art.words("最大 6 kg", 0.0110, CHARCOAL, "bd"), face("+z", 0.045, 0.066, -0.215), "chest lid", near=0.03)
    c.print(art.logo(0.0100), face("+z", 0.045, -0.064, -0.215), "chest lid", near=0.03)


def cross(size, back=WHITE, fill="#2f8f4e"):
    """First aid: a white cross on green."""
    a = art.sheet(size, size, fill, size * 0.12, back, size * 0.05)
    b = art.sheet(size * 0.22, size * 0.66, back)
    for bit in (b, art.turned(b, 1)):
        a.image.alpha_composite(bit.image, ((a.image.width - bit.image.width) // 2, (a.image.height - bit.image.height) // 2))
    return a
