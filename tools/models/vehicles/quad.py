"""Tsubame, a long-endurance quadcopter: sealed fuselage, two packs side by side, eyes on all six sides, camera on a one-sided arm."""

import numpy as np

import fittings
from kit import art
from kit.art import CHARCOAL, ORANGE, WHITE
from kit.field import bar, box, half, plane, prism, rod, turn, union
from kit.mesh import aim, box as block, curve, fillet, flip, lathe, look, move, plate, screw, tube
from kit.model import HERE, Model
from kit.paint import disc, face, poly, rect
from rotor import Drive

DRIVE = Drive(4, 0.4475, 0.06, 45.0, 0.0285)
POD = DRIVE.reach * np.array([np.sqrt(0.5), np.sqrt(0.5), 0]) + [0, 0, -0.0045]  # middle of the front left motor pod
ROOT = np.array([0.112, 0.086, -0.030])  # where that arm leaves the body
ALONG = (POD - ROOT) / np.linalg.norm(POD - ROOT)
LONG = np.linalg.norm(POD - ROOT)
CORNERS = [HERE, flip("y"), flip("x"), flip("x") @ flip("y")]
PACK = [move(-0.1235, y, 0.0445) for y in (0.0366, -0.0366)]
EYE = np.array([0.20, 0.0, -0.13])
SPINE = [(-0.066, -0.021), (0.088, -0.021), (0.140, -0.014), (0.140, 0.014), (0.088, 0.021), (-0.066, 0.021)]
NOSE = 21.0  # how far the face leans back, degrees
ZOOM, HEAT, WIDE = 0.0158, 0.0098, 0.0072  # radii of the lenses
PORT = np.array([-0.052, 0.0, -0.0680])  # payloads hang here


def build():
    m = Model("quad")
    body = m.node("body")
    shell(body)
    packs(body)
    chassis(body)
    arms(body)
    gear(body)
    aerials(m, body)
    camera(m, body)
    lights(m, body)
    DRIVE.nodes(m)
    m.mark("hook", PORT)
    return m


def shell(body):
    """The white upper housing with its spine and the glass face."""
    side = [(-0.010, -0.064), (0.0930, -0.064), (0.0960, 0.030), (0.0850, 0.118), (0.0600, 0.152), (-0.010, 0.179)]
    top = [(-0.066, -0.0750), (0.080, -0.0750), (0.150, -0.0520), (0.182, -0.0380), (0.182, 0.0380), (0.150, 0.0520), (0.080, 0.0750), (-0.066, 0.0750)]
    lid = prism(top, -0.010, 0.2, corner=0.014, draft=5).meet(prism(side, -0.2, 0.2, "y", corner=0.012), 0.014)
    spine = prism(SPINE, 0.05, 0.2, corner=0.009, r=0.003) & lid.grow(0.0026)
    grips = union(*[box(0.030, 0.006, 0.011, 0.005).at(-0.020, s * 0.0790, 0.006) for s in (1, -1)])
    body.solid("shell", "white", lid.join(spine, 0.003).carve(grips, 0.003), 2600, step=0.0014, reach=0.24, weight=1.25, bend=60)
    # Pairs of eyes: ahead, to the sides, above.
    lens = fittings.eye()
    ahead = look((0.1665, 0, 0.0335), (np.cos(np.radians(NOSE)), 0, np.sin(np.radians(NOSE))))
    aside = [look((x, s * 0.0712, 0.0655), (0, s, 0.09)) for s in (1, -1) for x in (0.010, 0.064)]
    above = [move(0.052, y, 0.0958) for y in (0.036, -0.036)]
    body.mesh("scout lens", "black", lens, *[ahead @ move(y, 0, 0) for y in (0.0245, -0.0245)], *aside, *above, weight=1.4)
    fittings.optic(body, "pilot", 0.0080, ahead @ move(0, 0, 0.0040), back=0.012, sides=26)


def packs(body):
    """Two smart batteries that slide in from behind, on a bright frame."""
    pack = body.many(*PACK)
    cell = box(0.0565, 0.0352, 0.0465, 0.0085)
    scoop = rod(0.0135, 0.05, "y", 0.003).at(-0.0640, 0, 0.0265)
    ribs = union(*[box(0.0290, 0.0022, 0.0030, 0.001).at(0.012, y, 0.0470) for y in np.linspace(-0.020, 0.020, 5)])
    pack.solid("pack", "charcoal", cell.carve(scoop, 0.003) - ribs, 1100, step=0.0011, reach=0.09, weight=1.15, material="battery")
    pack.mesh("pack latch", "amber", block(0.0050, 0.0300, 0.0070, 0.0016), move(-0.0530, 0, 0.0300), material="battery")
    rib = prism([(-0.0765, -0.006), (0.0765, -0.006), (0.0745, 0.0885), (0.0690, 0.0945), (-0.0690, 0.0945), (-0.0745, 0.0885)], -0.0655, -0.0625, "x", corner=0.003, r=0.0008)
    body.solid("frame", "amber", rib, 220, step=0.0012, reach=0.12)


def chassis(body):
    """The dark lower half that carries arms, legs and camera."""
    outline = [(0.168, -0.030), (0.168, 0.030), (0.128, 0.061), (-0.146, 0.061), (-0.174, 0.044), (-0.174, -0.044), (-0.146, -0.061), (0.128, -0.061)]
    hull = prism(outline, -0.0600, -0.0055, corner=0.014, r=0.0055, draft=-9)
    horn = bar(ROOT - [0.02, 0.026, 0], ROOT, 0.0235, 0.0215) & half("z", -0.0095)
    shoulder = horn.join(rod(0.0255, 0.0215, r=0.004).at(*ROOT), 0.010)
    hull = hull.join(shoulder.both("x").both("y"), 0.018)
    tray = prism(fillet([(0.090, -0.046), (0.196, -0.046), (0.240, -0.026), (0.240, 0.026), (0.196, 0.046), (0.090, 0.046)], 0.010), -0.0655, -0.0595, r=0.0012)
    tray = tray - box(0.0085, 0.0170, 0.02, 0.006).at(0.2000, 0, -0.0625)
    port = box(0.030, 0.021, 0.006, 0.003).at(*PORT).at(z=0.0060)
    body.solid("chassis", "charcoal", hull.join(tray, 0.007).join(port, 0.002), 3200, step=0.0014, reach=0.26, bend=55)
    body.mesh("floor lens", "black", fittings.eye(), *[move(x, 0, -0.0600) @ turn("x", 180) for x in (0.052, 0.004)], weight=1.4)
    body.mesh("stern lens", "black", fittings.eye(), *[look((-0.1765, y, -0.030), (-1, 0, 0.0)) for y in (0.027, -0.027)], weight=1.4)
    body.mesh("chassis screw", "steel", screw(0.0028, 0.0022), *[move(x, s * 0.0490, -0.0598) @ turn("x", 180) for x in (0.110, 0.030, -0.075, -0.135) for s in (1, -1)])


def arms(body):
    """A hinge with its lock collar, the tube, and the pod under the motor, four times."""
    corner = body.many(*CORNERS)
    root = rod(0.0225, 0.0205, r=0.003).at(*ROOT)
    neck = bar(ROOT, ROOT + ALONG * 0.052, 0.0192)
    corner.solid("hinge", "charcoal", root.join(neck, 0.010) & _behind(0.047), 620, step=0.0011, reach=0.22)
    corner.mesh("hinge bolt", "steel", lathe([(0.0105, 0), (0.0105, 0.0012), (0.0078, 0.0012), (0.0078, 0.0040), (0.0068, 0.0048), (0, 0.0048)], 12), move(ROOT[0], ROOT[1], ROOT[2] + 0.0203))
    # Tubes and collars are turned, not mirrored, so that their print reads the same way.
    tube_ = body.many(*[look(q[:3, :3] @ ROOT, q[:3, :3] @ ALONG) for q in CORNERS])
    tube_.mesh("collar", "charcoal", lathe([(0.0140, 0.046), (0.0216, 0.046), (0.0228, 0.0475), (0.0228, 0.0745), (0.0216, 0.076), (0.0180, 0.080), (0.0140, 0.080)], 24))
    tube_.mesh("collar mark", "amber", lathe([(0.0195, 0.0435), (0.0222, 0.0435), (0.0222, 0.0462), (0.0195, 0.0462)], 24))
    tube_.mesh("arm", "carbon", lathe([(0.0136, 0.074), (0.0136, LONG - 0.026)], 22))

    socket = bar(POD - ALONG * 0.050, POD - ALONG * 0.005, 0.0182) & -_behind(LONG - 0.052)
    drum = rod(0.0292, 0.0165, r=0.003).at(*POD)
    corner.solid("pod", "charcoal", socket.join(drum, 0.014), 620, step=0.0012, reach=0.36)
    pod = body.many(*DRIVE.spots)
    z = POD[2] - 0.0165
    fins = [(0.0, z - 0.0100), (0.0225, z - 0.0100), (0.0278, z - 0.0090), (0.0278, z - 0.0066), (0.0240, z - 0.0066), (0.0240, z - 0.0044), (0.0278, z - 0.0044), (0.0278, z - 0.0018), (0.0240, z - 0.0018), (0.0240, z + 0.0004)]
    pod.mesh("heat sink", "anodised", lathe(fins, 24), material="motor")
    pod.mesh("pod window", "visor", block(0.0030, 0.0240, 0.0110, 0.0012), move(0.0288, 0, POD[2]))
    DRIVE.motors(pod)


def _behind(length):
    """What of the front left arm lies nearer to the body than `length`."""
    return plane(ALONG, float(ALONG @ ROOT + length))


def gear(body):
    """Two legs that click into the chassis, each on a T-shaped foot."""
    side = body.many(HERE, turn("z", 180))
    a, b = np.array([0.0, 0.0700, -0.0380]), np.array([0.0, 0.1965, -0.4080])
    along = (b - a) / np.linalg.norm(b - a)
    side.solid("leg socket", "charcoal", bar(a, a + along * 0.040, 0.0190, 0.0168).join(box(0.026, 0.010, 0.015, 0.004).at(0, 0.066, -0.040), 0.008), 380, step=0.0012, reach=0.12)
    side.mesh("leg", "carbon", tube([a + along * 0.03, b], 0.0112, 20))
    side.mesh("leg ring", "amber", lathe([(0.0112, -0.004), (0.0146, -0.003), (0.0146, 0.003), (0.0112, 0.004)], 24), look(a + along * 0.066, along))
    foot = bar((-0.034, 0.200, -0.4235), (0.034, 0.200, -0.4235), 0.0128).join(bar(b - along * 0.034, b + along * 0.006, 0.0148), 0.018)
    side.solid("foot", "charcoal", foot & half("x", 0.040) & half("x", -0.040, -1), 420, step=0.0012, reach=0.46)
    side.mesh("skid", "carbon", lathe([(0.0092, -0.226), (0.0092, 0.226)], 18, "x"), move(0, 0.200, -0.4235))
    cap = [(0.0092, -0.030), (0.0130, -0.030), (0.0145, -0.0280), (0.0145, 0.0060), (0.0125, 0.0100), (0.0080, 0.0120), (0, 0.0122)]
    side.mesh("skid cap", "rubber", lathe(cap, 18, "x"), move(0.2278, 0.200, -0.4235), move(-0.2278, 0.200, -0.4235) @ turn("z", 180))


def aerials(m, body):
    """Two satellite antennas on top, two paddles for the radio under the stern."""
    fittings.mushroom(body.many(move(-0.030, 0.049, 0), move(-0.030, -0.049, 0)), 0.0905, 0.010, lead=False)
    paddle = box(0.0026, 0.0085, 0.0420, 0.0024).at(0, 0, 0.050).join(rod(0.0052, 0.010, r=0.0015).at(0, 0, 0.006), 0.004)
    base = [look((-0.148, s * 0.036, -0.0560), (-0.72, s * 0.35, -1), (1, 0, 0)) for s in (1, -1)]
    body.solid("paddle", "black", paddle, 200, *base, step=0.0008, reach=0.11)
    m.mark("antenna", (base[0] @ [0, 0, 0.092, 1])[:3])


def camera(m, body):
    """Dampers under the nose; an arm turns about the upright, the head tips at its end, a lamp on the other side."""
    x = EYE[0]
    body.mesh("damper", "rubber", lathe([(0.0038, -0.0765), (0.0052, -0.0755), (0.0070, -0.0730), (0.0070, -0.0690), (0.0052, -0.0662), (0.0038, -0.0650)], 16, sharp=60), *[move(x + a, b) for a in (-0.029, 0.029) for b in (0.026, -0.026)])
    body.mesh("damper screw", "steel", screw(0.0034, 0.0024), *[move(x + a, b, -0.0596) for a in (-0.029, 0.029) for b in (0.026, -0.026)])
    body.mesh("gimbal plate", "anodised", plate(fillet([(-0.037, -0.034), (0.037, -0.034), (0.037, 0.034), (-0.037, 0.034)], 0.009), -0.0785, -0.0763), move(x))
    body.mesh("yaw stator", "charcoal", lathe([(0.0208, -0.0850), (0.0220, -0.0840), (0.0220, -0.0790), (0.0208, -0.0780)], 30), move(x))
    body.mesh("camera lead", "cable", tube(curve([(0.1660, 0.0060, -0.0400), (0.1790, 0.0060, -0.0410), (0.1930, 0.0050, -0.0480), (0.1990, 0.0040, -0.0600), (0.2000, 0.0030, -0.0760)], 20), 0.0026, 8))

    yaw = m.node("gimbal_yaw", EYE)
    here = move(*EYE)
    way = [(0, 0, 0.0400), (-0.020, -0.034, 0.0405), (-0.027, -0.0610, 0.0300), (-0.016, -0.0670, 0.0080), (0, -0.0670, 0)]
    limb = bar(way[0], way[1], 0.0052)
    for p, q in zip(way[1:-1], way[2:]):
        limb = limb.join(bar(p, q, 0.0056), 0.004)
    crown = rod(0.0212, 0.0042, r=0.0016).at(0, 0, 0.0400)
    hub = rod(0.0212, 0.0088, "y", 0.0022).at(0, -0.0640, 0)
    yaw.solid("limb", "charcoal", limb.join(crown, 0.008).join(hub, 0.010), 1100, here, step=0.0010, reach=0.09)
    yaw.mesh("limb cap", "amber", lathe([(0.0172, 0.0727), (0.0192, 0.0727), (0.0192, 0.0738), (0.0172, 0.0738)], 28, "y"), here @ turn("z", 180))

    head = m.node("gimbal_pitch", EYE, yaw)
    # Round about the axle behind, so that it clears the arm when it tips.
    drum = rod(0.0365, 0.0480, "y", 0.004)
    snout = box(0.0260, 0.0480, 0.0310, 0.0060).at(0.0180, 0, 0)
    case = drum.join(snout, 0.010)
    fore = half("x", 0.0250, -1)
    head.solid("head", "white", case - fore, 760, here, step=0.0010, reach=0.08, weight=1.3)
    lens, heat, wide = (0.0120, 0.0065), (-0.0265, 0.0105), (-0.0280, -0.0135)
    mask = (case.grow(-0.0008) & fore) - rod(1.30 * ZOOM, 0.02, "x").at(0.0400, *lens) - rod(1.30 * HEAT, 0.02, "x").at(0.0420, *heat)
    head.solid("mask", "charcoal", mask, 720, here, step=0.0009, reach=0.08, weight=1.4)
    fittings.optic(head, "zoom", ZOOM, here @ move(0.0520, *lens) @ aim("x"), back=0.030, sides=38)
    fittings.optic(head, "heat", HEAT, here @ move(0.0480, *heat) @ aim("x"), back=0.024, glass="germanium", barrel="anodised", sides=30)
    head.mesh("wide glass", "lens", lathe([(WIDE, 0.0400), (WIDE, 0.0448), (WIDE * 0.86, 0.0455), (WIDE * 0.62, 0.0442), (0, 0.0449)], 22, "x", sharp=30), here @ move(0, *wide), weight=1.6)
    head.mesh("axle", "steel", lathe([(0.0160, 0.0478), (0.0160, 0.0500), (0.0090, 0.0505), (0.0090, 0.0560)], 24, "y"), here, here @ turn("z", 180))
    fittings.lamp(head, here @ move(0.0275, 0.0740, 0) @ aim("x"), long=0.0520)
    m.mark("lamp_0", EYE + [0.028, 0.0740, 0], head)


def lights(m, body):
    """Red to the left, green to the right, white behind, and a flashing beacon on the spine."""
    for name, index in (("red", 0), ("green", 3)):
        at = DRIVE.spots[index]
        body.mesh(f"nav {name}", f"{name} light", fittings.pane(0.0180, 0.0060), at @ move(0.0306, 0, POD[2]), material="light_nav")
        m.mark(f"nav_{name}", (at @ [0.032, 0, POD[2], 1])[:3])
    body.mesh("nav white", "white light", fittings.pane(0.0300, 0.0055, 0.0030), move(-0.1795, 0, -0.0150), material="light_nav")
    m.mark("nav_white", (-0.1815, 0, -0.015), x=(-1, 0, 0))
    m.mark("beacon", fittings.beacon(body, move(-0.052, 0, 0.0945), r=0.0110, h=0.0100))


def paint(c):
    marks(c)
    DRIVE.paint(c)
    livery(c)
    for name, r in (("chassis screw", 0.0028), ("damper screw", 0.0034), ("hinge bolt", 0.0078)):
        c.sockets(name, r)
    c.weather(0.7)


def marks(c):
    """Windows, gaps, vents and screws that are too fine for the mesh."""
    glass = face("+x", 0.1665, 0, 0.0335).tilt(NOSE)
    pane = rect(0.0690, 0.0440, 0.0110)
    c.press(glass, pane, (0.05, 0.04), "shell", depth=0.0010, soft=0.0010, near=0.03)
    c.fill(glass, pane, (0.05, 0.04), "visor", "shell", near=0.03)
    c.outline(glass, pane, (0.05, 0.04), "shell", width=0.0010, near=0.03)
    c.holes(glass, [(-0.007, 0.0165), (0.007, 0.0165), (0, -0.0165)], 0.0024, "shell", depth=0.0004, near=0.03)
    fittings.coated(c, "pilot", 0.0080)
    strip = rect(0.0820, 0.0170, 0.0080)
    for side, y in (("+y", 0.0712), ("-y", -0.0712)):
        band = face(side, 0.037, y, 0.0655)
        c.press(band, strip, (0.06, 0.02), "shell", depth=0.0008, soft=0.0010)
        c.fill(band, strip, (0.06, 0.02), "visor", "shell")
        c.holes(band, [(-0.006, 0), (0.006, 0)], 0.0024, "shell", depth=0.0004)
    top = face("+z", 0.052, 0, 0.096)
    for y in (0.036, -0.036):
        c.fill(top, lambda s, t, y=y: rect(0.0250, 0.0250, 0.0080)(s + y, t), (0.06, 0.02), "visor", "shell")
        c.outline(top, lambda s, t, y=y: rect(0.0250, 0.0250, 0.0080)(s + y, t), (0.06, 0.02), "shell")
    c.seam(["shell"], (0, 0, 1), 0.0120, 0.0011, 0.0010, keep=lambda p: p[:, 0] > -0.05)
    c.seam(["shell"], (1, 0, 0), -0.0500, 0.0009, 0.0009)
    for side, y in (("+y", 0.076), ("-y", -0.076)):
        c.screws(face(side, 0, y, 0.0), [(x * np.sign(-y), z) for x in (-0.058, 0.090) for z in (0.0030, 0.0860)], 0.0021, "shell", near=0.03)

    here = c.pose("pack")
    back = face("-x", -0.0565).under(here)
    c.outline(back, rect(0.0540, 0.0440, 0.0050), (0.04, 0.04), "pack", width=0.0009)
    c.outline(back, disc(0.0068, -0.0165, 0.0060), (0.03, 0.03), "pack", width=0.0008)
    c.tint(back, disc(0.0044, -0.0165, 0.0060), (0.03, 0.03), "#c8cbc8", "pack")
    for k in range(4):
        c.holes(back, [(0.0010 + 0.0066 * k, 0.0060)], 0.0012, "pack", depth=0.0002)
        c.tint(back, disc(0.0011, 0.0010 + 0.0066 * k, 0.0060), (0.03, 0.03), "#7dff9a", "pack")
    for side in ("+y", "-y"):
        c.outline(face(side, 0, 0.0352 * (1 if side == "+y" else -1), -0.002).under(here), rect(0.0880, 0.0640, 0.0070), (0.06, 0.05), "pack", width=0.0009)
    c.seam(["pack"], (1, 0, 0), here[0, 3] - 0.0400, 0.0009, 0.0009)

    under = face("-z", 0, 0, -0.060)
    c.fill(face("-z", 0.028, 0, -0.060), rect(0.0230, 0.0760, 0.0110), (0.03, 0.05), "visor", "chassis")
    c.outline(face("-z", 0.028, 0, -0.060), rect(0.0230, 0.0760, 0.0110), (0.03, 0.05), "chassis", width=0.0010)
    c.holes(face("-z", 0.028, 0, -0.060), [(0, 0.0055), (0, -0.0055)], 0.0024, "chassis", depth=0.0004)
    for y in (0.034, -0.034):
        c.press(face("-z", 0.028, y, -0.060), disc(0.0085), (0.012, 0.012), "chassis", depth=0.0012)
        c.fill(face("-z", 0.028, y, -0.060), disc(0.0078), (0.012, 0.012), "mirror", "chassis")
        c.tint(face("-z", 0.028, y, -0.060), disc(0.0036), (0.012, 0.012), "#fff6cf", "chassis")
    c.outline(under, lambda s, t: rect(0.0370, 0.0540, 0.0020)(s, t + 0.052), (0.05, 0.12), "chassis", near=0.012)
    c.vents(face("-z", -0.112, 0, -0.060), 0.060, 0.026, 11, "chassis")
    for side, y in (("+y", 0.066), ("-y", -0.066)):
        c.vents(face(side, -0.052, y, -0.030), 0.040, 0.020, 8, "chassis")
        c.outline(face(side, 0.052, y, -0.032), rect(0.036, 0.024, 0.004), (0.03, 0.02), "chassis")
        c.screws(face(side, 0.052, y, -0.032), [(-0.015, 0.0085), (0.015, -0.0085)], 0.0018, "chassis", near=0.02)
    c.fill(face("-x", -0.178, 0, -0.030), rect(0.078, 0.0190, 0.0090), (0.05, 0.02), "visor", "chassis")
    c.outline(face("-x", -0.178, 0, -0.030), rect(0.078, 0.0190, 0.0090), (0.05, 0.02), "chassis", width=0.0010)
    # The nose: a service lid between two intakes.
    nose = face("+x", 0.172, 0, -0.0300)
    c.outline(nose, rect(0.0400, 0.0230, 0.0040), (0.04, 0.03), "chassis", near=0.03)
    c.screws(nose, [(x, z) for x in (-0.0160, 0.0160) for z in (-0.0075, 0.0075)], 0.0018, "chassis", near=0.03)
    for y in (0.044, -0.044):
        c.vents(face("+x", 0.150, y, -0.0300).tilt(0), 0.0220, 0.0180, 5, "chassis", near=0.05)
    grip = c.on("collar")
    c.ribs(grip, c.grain[grip, 0], 0.0060, 0.0011, 0.38)

    here = c.pose("head")
    for side, y in (("+y", 0.048), ("-y", -0.048)):
        c.outline(face(side, 0, y, 0).under(here), disc(0.0250), (0.04, 0.04), "head", width=0.0007)
    fittings.engraved(c)
    c.vents(face("-x", -0.0365, 0, 0).under(here), 0.066, 0.026, 13, "head", near=0.02)
    front = face("+x", 0.044, 0, 0).under(here)
    c.screws(front, [(x, z) for x in (-0.0425, 0.0425) for z in (-0.0255, 0.0255)], 0.0018, "mask")
    range_ = face("+x", 0.044, 0.0100, -0.0235).under(here)
    c.fill(range_, rect(0.0300, 0.0080, 0.0038), (0.02, 0.01), "visor", "mask")
    c.press(range_, rect(0.0300, 0.0080, 0.0038), (0.02, 0.01), "mask", depth=0.0006)
    c.holes(range_, [(-0.009, 0), (0.009, 0)], 0.0025, "mask", depth=0.0004)
    fittings.coated(c, "zoom", ZOOM)
    c.glass(face("+x", 0.045, -0.0280, -0.0135).under(here), WIDE, "wide glass", tint=("#0c1a30", "#2a1030"))


def livery(c):
    """Colours, names and labels."""
    band = poly([(-y, x) for x, y in SPINE], 0.009)
    top = face("+z")
    c.fill(top, lambda s, t: band(s, t) - 0.0012, (0.05, 0.2), "orange", "shell", near=0.2, facing=0.05)
    c.outline(top, lambda s, t: band(s, t) - 0.0016, (0.05, 0.2), "shell", width=0.0010, depth=0.0006, near=0.2)
    for side, y in (("+y", 0.0750), ("-y", -0.0750)):
        wall = lambda x, z, side=side, y=y: face(side, x, y, z)
        c.print(art.words("TSUBAME", 0.0205, CHARCOAL, track=0.04), wall(0.0230, 0.0395), "shell", near=0.03)
        c.print(art.words("ツバメ", 0.0100, ORANGE, "ja", track=0.2), wall(0.0230 + 0.029 * np.sign(y), 0.0215), "shell", near=0.03)
        c.print(art.words("HD-350", 0.0088, CHARCOAL, track=0.08), wall(0.0230 - 0.026 * np.sign(y), 0.0215), "shell", near=0.03, worn=0)
    c.print(art.words("HD-350", 0.0078, WHITE, track=0.05), face("+z", 0.074, 0, 0.10), "shell", near=0.05, worn=0)
    c.print(art.words("▲", 0.0090, WHITE, "ja"), face("+z", 0.112, 0, 0.09), "shell", near=0.05, worn=0)
    c.print(art.words("救助", 0.0105, ORANGE, "ja", track=0.2), face("+z", 0.022, 0.0415, 0.096), "shell", near=0.03)
    c.print(art.words("RESCUE", 0.0066, ORANGE, track=0.06), face("+z", 0.022, -0.0415, 0.096), "shell", near=0.03)

    here = c.pose("pack")
    back = lambda y, z: face("-x", -0.0565, y, z).under(here)
    c.print(art.words("HD-B65", 0.0062, ORANGE, track=0.06), back(0.0, -0.0050), "pack")
    c.print(art.words("44.76 V  5.88 Ah", 0.0044, "#c9cbcc", track=0.05), back(0.0, -0.0135), "pack")
    for side, y in (("+y", 0.0352), ("-y", -0.0352)):
        c.print(art.logo(0.0090, "#b9bbbd"), face(side, 0.0, y, 0.0100).under(here), "pack")
        c.print(art.words("リチウムイオン電池  263 Wh", 0.0044, "#9fa2a4", "tx"), face(side, 0.0, y, -0.0080).under(here), "pack")
        c.print(art.caution(0.040, "取扱注意 CAUTION", ("分解・加熱しないこと", "Do not open, heat", "or short-circuit"), "bolt"), face(side, 0.0, y, -0.0230).under(here), "pack")

    c.print(art.nameplate(0.052, "HD-350", "ツバメ", "HD3-2611-0087", ("44.76 V  11.76 Ah  2 × Li-ion", "MTOW 9.2 kg   IP55", "登録記号 JU3226114F7B")), face("-z", -0.150, 0, -0.06), "chassis", rough=0.32, metal=0.9, film=0.0003, near=0.02)
    c.print(art.words("E-PORT", 0.0052, "#b9bbbd", track=0.12), face("+x", 0.172, 0, -0.0300), "chassis", near=0.03)
    c.print(art.words("PAYLOAD", 0.0046, "#c9cbcc", track=0.12), face("-z", -0.052, 0, -0.068), "chassis")
    along = art.beside(art.words("HD-350", 0.0080, "#d9dad8", track=0.08), art.words("TSUBAME", 0.0080, ORANGE, track=0.08), gap=0.008)
    girth = 0.0136 * 2 * np.pi
    # Print runs up the side of the tube that faces the sky.
    c.wrap(along, (girth / 4, 0.055), "arm", quarters=1)
    c.wrap(art.caution(0.034, "プロペラ注意", ("回転中は近づかない", "Keep clear of", "propellers"), "rotor"), (girth / 4, 0.128), "arm", quarters=1)
    c.wrap(art.sheet(girth, 0.0080, ORANGE), (girth / 2, LONG - 0.1365), "arm", rough=0.5)
    c.wrap(art.sheet(girth, 0.0030, WHITE), (girth / 2, LONG - 0.1290), "arm", rough=0.5)

    head = c.pose("head")
    c.print(art.words("VT-40", 0.0080, CHARCOAL, track=0.06), face("-x", -0.0365, 0, 0.0215).under(head), "head", worn=0)
    c.print(art.words("LWIR", 0.0042, "#b9bbbd", track=0.1), face("+x", 0.044, -0.0265, 0.0265).under(head), "mask")
    c.print(art.words("30×", 0.0042, "#b9bbbd", track=0.1), face("+x", 0.044, 0.0400, -0.0150).under(head), "mask", worn=0)
    c.print(art.words("可視 / 熱画像", 0.0050, ORANGE, "bd"), face("-x", -0.0365, 0, -0.0215).under(head), "head")
