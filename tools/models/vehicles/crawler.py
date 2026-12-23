"""Mogura, a tracked rescue robot: belts on both sides, four flippers, a mast that rises, cargo tray, tether reel and fire nozzle."""

import numpy as np

import fittings
import track
from kit import art
from kit.art import CHARCOAL, ORANGE, WHITE
from kit.field import bar, box, half, prism, rod, turn, union
from kit.mesh import aim, box as block, curve, fillet, flip, lathe, look, move, plate, screw, tube
from kit.model import HERE, Model
from kit.paint import disc, face, rect

AXLE, GAUGE, WIDE, ROUND, LUG = 0.26, 0.21, 0.09, 0.09, 0.010  # tracks: pulleys at +-x, middle at +-y, width, outer radius
SIDE, NARROW, TIP, ROOT_R, TIP_R, SMALL = 0.295, 0.05, 0.59, 0.085, 0.050, 0.007  # flippers: the same, and x of the outer pulley
EYE = np.array([0.16, 0.0, 0.24])
STAGES = 5  # the mast consists of this many tubes
SPOUT = np.array([0.30, 0.0, 0.26])
LEAN = 40.2  # of the nose, degrees from upright
NOSE = np.array([0.2630, 0.0, 0.0660])
AHEAD = np.array([np.cos(np.radians(LEAN)), 0, np.sin(np.radians(LEAN))])
TRAY = (-0.285, 0.072, 0.130)  # stern, bow, half width
REEL = np.array([-0.303, 0.024, 0.044])
PIPE = -0.148  # the water pipe runs along this y
ZOOM, HEAT = 0.0150, 0.0105


def build():
    m = Model("crawler")
    body = m.node("body")
    hull(body)
    pods(body)
    tray(body)
    reel(body)
    stern(m, body)
    mast(m, body)
    nozzle(m, body)
    flippers(m)
    front, rear = (AXLE, ROUND), (-AXLE, ROUND)
    for name, s in (("belt_left", 1), ("belt_right", -1)):
        m.node(name, on=body).mesh("belt", "rubber", track.belt(s * GAUGE, WIDE, front, rear, LUG), material="belt")
    m.pictures |= {k: (lambda k=k: track.pictures()[k]) for k in ("belt_color.png", "belt_normal.jpg", "belt_arm.jpg")}
    return m


def hull(body):
    """A sealed tub and its white lid; lamps and a driver's camera look out of the nose."""
    side = [(-0.030, -0.222), (-0.030, 0.212), (0.002, 0.282), (0.034, 0.290), (0.098, 0.236), (0.098, -0.250), (-0.010, -0.250)]
    shape = prism(side, -0.155, 0.155, "y", corner=0.014, r=0.008)
    body.solid("tub", "charcoal", shape.grow(-0.0016) & half("z", 0.0425), 900, step=0.0018, reach=0.32)
    spots = (0.112, -0.112)
    lamps = union(*[rod(0.0262, 0.016).turn("y", 90 - LEAN).at(NOSE[0], y, NOSE[2]) for y in spots])
    window = box(0.0210, 0.0360, 0.0035, 0.003).turn("y", 90 - LEAN).at(*NOSE)
    boss = rod(0.0470, 0.0080, r=0.003).at(EYE[0], 0, 0.1000)
    lid = (shape & half("z", 0.0410, -1)).carve(lamps, 0.002) - window
    body.solid("lid", "white", lid.join(boss, 0.005), 2400, step=0.0016, reach=0.32, weight=1.3, bend=55)
    fittings.lamp(body, *[look(NOSE + [0, y, 0] + AHEAD * 0.0005, AHEAD) for y in spots], long=0.030, fins=0)
    fittings.optic(body, "pilot", 0.0085, look(NOSE + AHEAD * 0.0040, AHEAD), back=0.014, sides=26)
    body.mesh("scout lens", "black", fittings.eye(), *[look(NOSE + [0, y, 0] - AHEAD * 0.0030, AHEAD) for y in (0.0245, -0.0245)], weight=1.4)
    a = np.arange(6) * np.pi / 3 + 0.3
    body.mesh("boss screw", "steel", screw(0.0036, 0.0028), *[move(EYE[0] + 0.0405 * np.cos(t), 0.0405 * np.sin(t), 0.1080) for t in a])
    # Things to grab: bows on the deck, eyes at the nose.
    for y in (0.116, -0.116):
        bow = np.array([(0.128, 0.094), (0.128, 0.1290), (0.216, 0.1290), (0.216, 0.094)])
        p = fillet(bow, [0, 0.014, 0.014, 0], 5)
        body.mesh("bow", "orange", tube(np.stack([p[:, 0], np.full(len(p), y), p[:, 1]], 1), 0.0058, 12), weight=1.0)
    t = np.linspace(0, 2 * np.pi, 18, endpoint=False)
    body.mesh("tow eye", "orange", tube(np.stack([0.294 + 0.0130 * np.cos(t), 0 * t, 0.006 + 0.0130 * np.sin(t)], 1), 0.0042, 9, closed=True), move(y=0.052), move(y=-0.052))
    # Emergency stop.
    at = move(0.0985, -0.0900, 0.0980)
    body.mesh("stop ring", "yellow", lathe([(0.0200, 0), (0.0200, 0.0040), (0.0185, 0.0052), (0.0110, 0.0052), (0.0110, 0.0110)], 26, sharp=30), at)
    body.mesh("stop", "red", lathe([(0.0110, 0.0105), (0.0150, 0.0110), (0.0165, 0.0135), (0.0150, 0.0175), (0.0090, 0.0200), (0, 0.0206)], 24, sharp=50), at)


def pods(body):
    """Packs between the belt runs behind white covers; wheels at both ends."""
    side = body.many(HERE, turn("z", 180))
    core = box(0.2280, 0.0400, 0.0690, 0.005).at(0, 0.2065, 0).carve(rod(0.0795, 0.1, "y").at(AXLE, 0.2065, 0).both("x"), 0.004)
    side.solid("pod", "charcoal", core, 620, step=0.0018, reach=0.28)
    cover = [(-0.0540, -0.1480), (-0.0540, 0.1480), (-0.0300, 0.1660), (0.0300, 0.1660), (0.0540, 0.1480), (0.0540, -0.1480), (0.0300, -0.1660), (-0.0300, -0.1660)]
    side.solid("cover", "white", prism(cover, 0.2400, 0.2515, "y", corner=0.008, r=0.0022), 420, step=0.0014, reach=0.28, weight=1.25, material="battery")
    side.mesh("latch", "charcoal", lathe([(0.0150, 0.2500), (0.0150, 0.2525), (0.0138, 0.2535), (0.0100, 0.2535), (0, 0.2535)], 24, "y"), move(0.1440, 0, 0), move(-0.1440, 0, 0))
    side.mesh("latch bar", "amber", block(0.0220, 0.0050, 0.0062, 0.0014), move(0.1440, 0.2548, 0), move(-0.1440, 0.2548, 0))
    face_ = [(0.0290, 0.0390), (0.0340, 0.0310), (0.0580, 0.0310), (0.0640, 0.0390), (0.0745, 0.0390)]
    side.mesh("wheel", "charcoal", lathe([(0, -0.0390), *[(r, -y) for r, y in face_], *face_[::-1], (0, 0.0390)], 30, "y", sharp=30), move(AXLE, GAUGE), move(-AXLE, GAUGE) @ flip("x"), material="motor")
    a = np.arange(8) * np.pi / 4
    bolts = [move(AXLE + 0.0460 * np.cos(t), GAUGE - 0.0310, 0.0460 * np.sin(t)) @ turn("z", 180) @ aim("y") for t in a]
    side.mesh("wheel bolt", "steel", screw(0.0040, 0.0032), *bolts, *[flip("x") @ b for b in bolts])
    side.mesh("axle", "steel", lathe([(0.0230, 0.2460), (0.0230, 0.2720)], 20, "y"), move(AXLE), move(-AXLE))


def tray(body):
    """A basket of perforated sheet with an orange rail round it."""
    back, bow, half_ = TRAY
    middle, long = (back + bow) / 2, bow - back
    body.mesh("tray floor", "alu", block(long - 0.010, 2 * half_ - 0.010, 0.0030, 0.0008), move(middle, 0, 0.1030))
    body.mesh("tray mat", "deck", block(long - 0.050, 2 * half_ - 0.044, 0.0024, 0.0008), move(middle, 0, 0.1052))
    body.mesh("tray side", "anodised", block(long - 0.030, 0.0022, 0.0400, 0.0008), *[move(middle, s * (half_ - 0.004), 0.1235) for s in (1, -1)], weight=1.6)
    body.mesh("tray end", "anodised", block(0.0022, 2 * half_ - 0.030, 0.0400, 0.0008), move(back + 0.004, 0, 0.1235), move(bow - 0.004, 0, 0.1235))
    corners = fillet([(back, -half_), (bow, -half_), (bow, half_), (back, half_)], 0.026, 6)
    body.mesh("rail", "orange", tube(np.c_[corners, np.full(len(corners), 0.1600)], 0.0075, 12, closed=True), weight=0.9)
    posts = [(x, s * half_) for s in (1, -1) for x in (back + 0.040, middle, bow - 0.040)]
    body.mesh("post", "steel", lathe([(0.0048, 0.0960), (0.0048, 0.1560)], 12), *[move(x, y) for x, y in posts])
    body.mesh("post foot", "charcoal", lathe([(0.0110, 0.0965), (0.0110, 0.1010), (0.0085, 0.1040), (0.0048, 0.1040)], 16, sharp=30), *[move(x, y) for x, y in posts])


def reel(body):
    """The tether for places where no radio reaches."""
    here = move(*REEL)
    flange = [(0.0100, -0.0600), (0.0440, -0.0600), (0.0500, -0.0590), (0.0500, -0.0565), (0.0440, -0.0555), (0.0405, -0.0550)]
    body.mesh("reel", "alu", lathe([*flange, (0.0405, 0.0550), *[(r, -y) for r, y in flange[::-1]]], 40, "y", sharp=30), here)
    body.mesh("reel line", "tether", lathe([(0.0400, -0.0548), (0.0452, -0.0540), (0.0458, 0.0), (0.0452, 0.0540), (0.0400, 0.0548)], 40, "y"), here)
    cheek = prism(fillet([(0.034, 0.062), (0.034, -0.012), (0.012, -0.022), (-0.012, -0.022), (-0.020, -0.008), (-0.020, 0.062)], 0.008), 0.0625, 0.0665, "y", r=0.0008)
    body.solid("reel cheek", "anodised", cheek, 200, here, step=0.0011, reach=0.09)
    body.solid("reel stay", "anodised", cheek, 200, here @ move(y=-0.1290), step=0.0011, reach=0.09)
    body.solid("reel motor", "charcoal", rod(0.0210, 0.0110, "y", 0.003).at(0, 0.0770, 0).join(box(0.014, 0.0060, 0.0080, 0.002).at(0.0180, 0.0720, 0), 0.005), 300, here, step=0.0011, reach=0.11, material="motor")
    # The free end leaves through a funnel.
    at = look((-0.3360, 0.024, 0.1000), (-1, 0, 0.25))
    body.mesh("funnel", "steel", lathe([(0.0070, -0.012), (0.0070, 0.004), (0.0115, 0.0100), (0.0145, 0.0115), (0.0145, 0.0130), (0.0120, 0.0135), (0.0062, 0.0060), (0.0055, -0.012)], 22, sharp=60), at)
    body.solid("funnel arm", "anodised", box(0.034, 0.010, 0.0022, 0.001).at(-0.3050, 0.024, 0.0935), 90, step=0.0010, reach=0.36)
    way = curve([(-0.3030, 0.024, 0.0890), (-0.3180, 0.024, 0.0960), (-0.3360, 0.024, 0.1002), (-0.3560, 0.024, 0.1035), (-0.3700, 0.026, 0.0980)], 12)
    body.mesh("tether end", "tether", tube(way, 0.0028, 8))
    body.mesh("plug", "steel", lathe([(0, -0.003), (0.0062, -0.003), (0.0070, 0), (0.0070, 0.0160), (0.0050, 0.0190), (0, 0.0190)], 16, sharp=30), look(way[-1], (-0.85, 0.1, -0.55)))


def stern(m, body):
    """Sockets under caps, radio whips and the flashing light."""
    for name, r, y, z in (("power socket", 0.0170, -0.0800, 0.0350), ("data socket", 0.0130, -0.0800, 0.0760)):
        body.mesh(name, "charcoal", lathe([(r, 0.0), (r, 0.0090), (r - 0.0015, 0.0105), (r * 0.62, 0.0105), (r * 0.55, 0.0125), (0, 0.0125)], 24, sharp=30), look((-0.2500, y, z), (-1, 0, 0)))
    base = [look((x, 0.1430, 0.0975), (-0.10, 0.16, 1)) for x in (-0.2450, 0.0560)]
    fittings.aerial(body, 0.290, *base)
    m.mark("antenna", (base[0] @ [0, 0, 0.290, 1])[:3])
    at = move(TRAY[0] + 0.0100, 0.1200, 0.1600)
    body.mesh("beacon stem", "charcoal", lathe([(0.0062, -0.004), (0.0062, 0.0125)], 14), at)
    m.mark("beacon", fittings.beacon(body, at @ move(z=0.0165), h=0.0165))


def mast(m, body):
    """Tubes within tubes. The innermost carries scanner, nose for gas, microphone, and the head."""
    here = move(EYE[0])
    collar = lambda r, z, h: lathe([(r - 0.004, z), (r + 0.0034, z), (r + 0.0040, z + 0.0006), (r + 0.0040, z + h - 0.0006), (r + 0.0034, z + h), (r - 0.004, z + h)], 32, sharp=30)
    body.mesh("mast foot", "anodised", lathe([(0.0360, 0.1060), (0.0360, 0.1230), (0.0375, 0.1238), (0.0375, 0.1290), (0.0365, 0.1300), (0.0260, 0.1300)], 34, sharp=30), here)
    foot = -0.0270
    for k in range(1, STAGES + 1):
        r, top = 0.0330 - 0.0036 * k, 0.1300 + 0.0036 * k
        node = m.node(f"mast_{k}" if k < STAGES else "mast", (EYE[0], 0, top))
        node.mesh(f"stage {k}", "alu", lathe([(r, foot), (r, top - 0.0030)], 28), here, weight=0.8)
        node.mesh(f"collar {k}", "amber" if k == STAGES else "anodised", collar(r, top - 0.0036, 0.0034), here)
    # `node` is the mast now.
    deck = fillet([(-0.0760, -0.0400), (0.0400, -0.0400), (0.0480, -0.0200), (0.0480, 0.0200), (0.0400, 0.0400), (-0.0760, 0.0400)], 0.010, 3)
    node.mesh("carriage", "anodised", plate(deck, 0.1490, 0.1515), here)
    fittings.scanner(node, here @ move(z=0.1515), h=0.0400)
    node.solid("gas sensor", "white", box(0.0165, 0.0340, 0.0150, 0.005), 320, here @ move(-0.0610, 0, 0.1335), step=0.0011, reach=0.05, weight=1.2)
    node.mesh("gas cap", "steel", lathe([(0.0085, 0), (0.0085, 0.0060), (0.0074, 0.0072), (0, 0.0072)], 18, sharp=30), *[here @ move(-0.0610, y, 0.1190) @ turn("x", 180) for y in (0.0200, 0.0, -0.0200)], weight=1.2)
    neck = curve([(0, 0.0330, 0.1510), (0.001, 0.0440, 0.1560), (0.002, 0.0560, 0.1640), (0.002, 0.0620, 0.1760)], 10)
    node.mesh("microphone neck", "cable", tube(neck, 0.0022, 8), here)
    node.mesh("microphone", "foam", lathe([(0.0030, -0.004), (0.0085, -0.002), (0.0115, 0.0050), (0.0115, 0.0110), (0.0090, 0.0170), (0.0045, 0.0200), (0, 0.0205)], 18, sharp=80), here @ move(0.002, 0.0620, 0.1760))
    head(m, node)


def head(m, mast_):
    """A pan unit with a fork, and the camera housing that tips between a pair of lamps."""
    here = move(*EYE)
    yaw = m.node("gimbal_yaw", EYE, mast_)
    yaw.mesh("pan", "charcoal", lathe([(0.0300, -0.0480), (0.0315, -0.0468), (0.0315, -0.0385), (0.0290, -0.0355), (0, -0.0355)], 34, sharp=30), here)
    fork = box(0.0160, 0.0640, 0.0040, 0.0025).at(0, 0, -0.0360)
    fork = fork.join(box(0.0160, 0.0050, 0.0190, 0.0025).at(0, 0.0605, -0.0190).both(), 0.010).join(rod(0.0200, 0.0065, "y", 0.002).at(0, 0.0605, 0).both(), 0.006)
    yaw.solid("fork", "charcoal", fork, 820, here, step=0.0011, reach=0.09)

    pitch = m.node("gimbal_pitch", EYE, yaw)
    case = box(0.0420, 0.0500, 0.0290, 0.0060).meet(rod(0.0480, 0.1, "y"), 0.005)
    fore, aft = half("x", 0.0270, -1), half("x", -0.0270)
    pitch.solid("head", "white", case - fore - aft, 420, here, step=0.0010, reach=0.08, weight=1.3)
    lens, heat = (0.0190, 0.0020), (-0.0230, 0.0050)
    pitch.solid("mask", "charcoal", (case.grow(-0.0008) & fore) - rod(1.30 * ZOOM, 0.02, "x").at(0.0420, *lens) - rod(1.30 * HEAT, 0.02, "x").at(0.0440, *heat), 620, here, step=0.0009, reach=0.08, weight=1.4)
    slots = union(*[box(0.0040, 0.0016, 0.0180).at(-0.0425, y, 0) for y in np.arange(-0.0364, 0.0365, 0.0052)])
    pitch.solid("cooler", "anodised", (case.grow(-0.0008) & aft) - slots, 560, here, step=0.0009, reach=0.08)
    fittings.optic(pitch, "zoom", ZOOM, here @ move(0.0500, *lens) @ aim("x"), back=0.024, sides=36)
    fittings.optic(pitch, "heat", HEAT, here @ move(0.0470, *heat) @ aim("x"), back=0.018, glass="germanium", barrel="anodised", sides=30)
    pitch.mesh("spindle", "steel", lathe([(0.0140, 0.0660), (0.0140, 0.0680), (0.0085, 0.0685), (0.0085, 0.0760)], 22, "y"), here, here @ turn("z", 180))
    spots = [0.0940, -0.0940]
    fittings.lamp(pitch, *[here @ move(0.0230, y, 0) @ aim("x") for y in spots], long=0.0440, fins=1)
    for i, y in enumerate(spots):
        m.mark(f"lamp_{i}", EYE + [0.0235, y, 0], pitch)


def nozzle(m, body):
    """Everything for water, from the coupling at the stern to the jet; hidden as one when the robot goes without."""
    kit = m.node("nozzle", on=body)
    way = [(-0.2960, PIPE, 0.1220), (0.1500, PIPE, 0.1220), (0.1850, PIPE + 0.004, 0.1240), (0.2240, -0.1240, 0.1360), (0.2620, -0.0760, 0.1570), (0.2900, -0.0240, 0.1800), (0.2995, -0.0040, 0.1980), (0.3000, 0, 0.2150)]
    pipe = np.r_[[way[0]], curve(way[1:], 26)]
    kit.mesh("pipe", "steel", tube(pipe, 0.0120, 16), weight=0.9)
    clamp = rod(0.0165, 0.0070, "x", 0.0015).join(box(0.0060, 0.0100, 0.0060, 0.001).at(0, 0.0040, -0.0190), 0.004)
    kit.solid("clamp", "charcoal", clamp, 200, *[move(x, PIPE, 0.1220) for x in (-0.2300, -0.0600, 0.1250)], step=0.0010, reach=0.05)
    # A quarter-turn coupling with its two claws.
    at = look((-0.2960, PIPE, 0.1220), (-1, 0, 0))
    kit.mesh("coupling", "alu", lathe([(0.0125, -0.0160), (0.0175, -0.0140), (0.0200, -0.0060), (0.0265, -0.0040), (0.0275, -0.0030), (0.0275, 0.0070), (0.0265, 0.0080), (0.0230, 0.0100), (0.0230, 0.0160), (0.0200, 0.0165), (0.0190, 0.0040), (0, 0.0040)], 30, sharp=30), at)
    claw = box(0.0080, 0.0045, 0.0120, 0.0018).at(0, 0.0255, 0.0120).join(box(0.0130, 0.0040, 0.0035, 0.0012).at(0.0050, 0.0245, 0.0215), 0.002)
    kit.solid("coupling claw", "alu", claw, 160, at, at @ turn("z", 180), step=0.0009, reach=0.05)
    strut = bar((0.2420, 0.0360, 0.0920), (0.2960, 0.0130, 0.1960), 0.0062).join(rod(0.0120, 0.0030, r=0.001).at(0.2420, 0.0360, 0.0965), 0.004)
    kit.solid("strut", "anodised", strut.both().join(rod(0.0185, 0.0080, r=0.002).at(0.3000, 0, 0.2020), 0.008), 620, step=0.0012, reach=0.33)
    mount = move(*SPOUT)
    kit.mesh("swivel", "steel", lathe([(0.0180, -0.0480), (0.0240, -0.0470), (0.0250, -0.0455), (0.0250, -0.0390), (0.0240, -0.0380), (0, -0.0380)], 28, sharp=30), mount)

    yaw = m.node("nozzle_yaw", SPOUT, kit)
    fork = rod(0.0235, 0.0060, r=0.002).at(0, 0, -0.0310)
    fork = fork.join(box(0.0110, 0.0040, 0.0180, 0.002).at(0, 0.0255, -0.0150).both(), 0.006).join(rod(0.0135, 0.0045, "y", 0.0015).at(0, 0.0255, 0).both(), 0.004)
    yaw.solid("nozzle fork", "charcoal", fork, 620, mount, step=0.0010, reach=0.06)
    yaw.mesh("nozzle drive", "charcoal", lathe([(0.0110, 0.0295), (0.0110, 0.0510), (0.0098, 0.0525), (0, 0.0525)], 20, "y", sharp=30), mount, material="motor")

    pitch = m.node("nozzle_pitch", SPOUT, yaw)
    barrel = [(0, -0.0340), (0.0120, -0.0340), (0.0180, -0.0300), (0.0195, -0.0220), (0.0195, 0.0120), (0.0170, 0.0180), (0.0150, 0.0240), (0.0150, 0.0560), (0.0185, 0.0600)]
    pitch.mesh("barrel", "alu", lathe(barrel, 28, "x", sharp=30), mount)
    pitch.mesh("grip ring", "orange", lathe([(0.0185, 0.0600), (0.0215, 0.0615), (0.0215, 0.0770), (0.0200, 0.0785)], 28, "x", sharp=30), mount)
    pitch.mesh("bumper", "rubber", lathe([(0.0200, 0.0785), (0.0245, 0.0800), (0.0255, 0.0815), (0.0255, 0.1000), (0.0240, 0.1020), (0.0200, 0.1020), (0.0180, 0.0900), (0.0085, 0.0860)], 28, "x", sharp=30), mount)
    pitch.mesh("deflector", "brass", lathe([(0.0085, 0.0855), (0.0045, 0.0900), (0.0045, 0.0970), (0.0120, 0.0985), (0.0120, 0.1000), (0, 0.1005)], 20, "x", sharp=30), mount)
    pitch.mesh("trunnion", "steel", lathe([(0.0062, -0.0220), (0.0062, 0.0220)], 14, "y"), mount)
    m.mark("spout", SPOUT + [0.103, 0, 0], pitch)


def flippers(m):
    """Front left, front right, rear left, rear right. Frames are mirrored, but every belt runs its own way round."""
    lead = m.node("flipper_0", (AXLE, SIDE, 0))
    flipper(lead)
    for i, q in enumerate((HERE, flip("y"), flip("x"), flip("x") @ flip("y"))):
        s, end = q[1, 1], q[0, 0]
        node = lead if i == 0 else m.again(f"flipper_{i}", lead, (end * AXLE, s * SIDE, 0), under=q)
        tip, root = (end * TIP, TIP_R), (end * AXLE, ROOT_R)
        front, rear = (tip, root) if end > 0 else (root, tip)
        m.node(f"flipper_belt_{i}", (0, 0, 0), node, on=node).mesh("belt", "rubber", track.belt(s * SIDE, NARROW, front, rear, SMALL), material="belt")


def flipper(node):
    """Frame and pulleys of the front left one."""
    inner = SMALL + track.THICK
    here = move(0, SIDE, 0)
    rim = track.outline((TIP, TIP_R - inner - 0.0060), (AXLE, ROOT_R - inner - 0.0080), 12)
    frame = prism(rim[:, ::-1], -0.0258, 0.0258, "y", r=0.0030)
    pocket = prism([(0.0410, 0.3420), (0.0215, 0.5440), (-0.0215, 0.5440), (-0.0410, 0.3420)], 0.0195, 0.04, "y", corner=0.011).both()
    pocket = pocket - rib((0.342, -0.040), (0.440, 0.032)) - rib((0.440, 0.032), (0.544, -0.022))
    holes = union(*[rod(r, 0.1, "y").at(x, 0, z) for x, z, r in ((0.3680, 0.0140, 0.0120), (0.4380, -0.0080, 0.0125), (0.5080, 0.0060, 0.0085))])
    node.solid("flipper frame", "charcoal", frame.carve(pocket, 0.0015) - holes, 1500, here, step=0.0014, reach=0.68, weight=1.05)
    for name, x, r in (("root pulley", AXLE, ROOT_R - inner - 0.0004), ("tip pulley", TIP, TIP_R - inner - 0.0004)):
        node.mesh(name, "charcoal", lathe([(r - 0.012, -0.0235), (r - 0.0010, -0.0235), (r, -0.0225), (r, 0.0225), (r - 0.0010, 0.0235), (r - 0.012, 0.0235)], 30, "y", sharp=30), here @ move(x))
    cap = [(0.0420, 0.0250), (0.0420, 0.0285), (0.0405, 0.0300), (0.0225, 0.0300)]
    node.mesh("hub", "orange", lathe(cap, 32, "y", sharp=30), here @ move(AXLE), material="motor")
    node.mesh("hub cap", "anodised", lathe([(0.0225, 0.0300), (0.0215, 0.0325), (0.0060, 0.0335), (0, 0.0335)], 24, "y", sharp=30), here @ move(AXLE), material="motor")
    a = np.arange(6) * np.pi / 3
    node.mesh("hub bolt", "steel", screw(0.0036, 0.0030), *[here @ move(AXLE + 0.0305 * np.cos(t), 0.0300, 0.0305 * np.sin(t)) @ aim("y") for t in a])
    node.mesh("tip cap", "orange", lathe([(0.0170, 0.0250), (0.0170, 0.0280), (0.0155, 0.0295), (0.0060, 0.0295), (0.0060, 0.0315), (0, 0.0315)], 22, "y", sharp=30), here @ move(TIP))


def rib(a, b):
    """A wall across a flipper's frame from one (x, z) to another."""
    (x, z), way = (np.array(a) + b) / 2, np.subtract(b, a)
    return box(np.hypot(*way) / 2, 0.1, 0.0055).turn("y", -np.degrees(np.arctan2(way[1], way[0]))).at(x, 0, z)


def paint(c):
    marks(c)
    livery(c)
    for name, r in (("boss screw", 0.0036), ("hub bolt", 0.0036)):
        c.sockets(name, r)
    c.weather(1.1, low=-0.02)


def marks(c):
    """Gaps, vents, holes and screws that are too fine for the mesh."""
    up = face("+z")
    nose = face("+x", *NOSE).tilt(LEAN)
    pane = rect(0.0700, 0.0400, 0.0040)
    c.fill(nose, pane, (0.05, 0.04), "visor", "lid")
    c.holes(nose, [(0.0, 0.0140), (0.0, -0.0140)], 0.0024, "lid", depth=0.0004)
    fittings.coated(c, "pilot", 0.0085)
    c.outline(up, rect(0.2860, 0.4380, 0.012), (0.17, 0.26), "lid", width=0.0012, near=0.2)
    c.screws(face("+z", 0, 0, 0.098), [(y, x) for y in (-0.1485, 0.1485) for x in np.linspace(-0.232, 0.222, 7)], 0.0030, "lid", near=0.03)
    c.seam(["lid"], (0, 0, 1), 0.0500, 0.0010, 0.0010, keep=lambda p: p[:, 0] > 0.2)
    c.vents(face("+x", 0.286, 0, 0.0100), 0.120, 0.0120, 14, "tub", near=0.03)
    c.outline(face("-x", -0.25, 0.0240, 0.0180), rect(0.0900, 0.0420, 0.0040), (0.06, 0.03), "tub")
    c.outline(face("-z", 0, 0, -0.03), rect(0.2200, 0.3600, 0.0100), (0.15, 0.2), "tub", width=0.0014)
    c.screws(face("-z", 0, 0, -0.03), [(y, x) for y in (-0.100, 0.100) for x in np.linspace(-0.170, 0.170, 5)], 0.0032, "tub")

    for x in (-0.136, 0.136):
        c.vents(face("+y", (TRAY[0] + TRAY[1]) / 2 + x, 0.126, 0.1235), 0.0450, 0.0200, 3, "tray side", share=0.6)
    here = c.pose("tray end")
    for side in ("+x", "-x"):
        c.vents(face(side).under(here), 0.200, 0.0200, 14, "tray end", share=0.6)
    middle = (TRAY[0] + TRAY[1]) / 2
    for y in np.arange(-0.104, 0.105, 0.0130):
        c.vents(face("+z", middle, y, 0.107).roll(90), 0.300, 0.0075, 20, "tray mat", share=0.55)
    c.holes(face("+y", *REEL).under(HERE), [(0.0270 * np.cos(t), 0.0270 * np.sin(t)) for t in np.arange(6) * np.pi / 3], 0.0068, "reel", near=0.09)
    c.holes(face("-y", *REEL).under(HERE), [(0.0270 * np.cos(t), 0.0270 * np.sin(t)) for t in np.arange(6) * np.pi / 3], 0.0068, "reel", near=0.09)

    c.outline(face("+y", 0, 0.2515, 0), rect(0.2580, 0.0900, 0.0070), (0.15, 0.06), "cover", width=0.0011)
    c.screws(face("+y", 0, 0.2515, 0), [(x, z) for x in (-0.1520, 0.1520) for z in (-0.0290, 0.0290)], 0.0030, "cover")
    here = c.pose("latch")
    c.press(face("+y", 0, 0.2535, 0).under(here), rect(0.0250, 0.0100, 0.0030), (0.02, 0.01), "latch", depth=0.0012)
    grip = c.on("grip ring")
    c.ribs(grip, c.grain[grip, 0], 0.0056, 0.0010, 0.4)
    grip = c.on("bumper")
    c.ribs(grip, c.grain[grip, 0], 0.0133, 0.0012, 0.25)
    for part in ("root pulley", "tip pulley"):
        i = c.on(part)
        c.ribs(i, c.grain[i, 0], 0.0125, 0.0012, 0.4)

    here = c.pose("head")
    for side, y in (("+y", 0.050), ("-y", -0.050)):
        c.outline(face(side, 0, y, 0).under(here), disc(0.0225), (0.03, 0.03), "head", width=0.0007)
    c.screws(face("+x", 0.042, 0, 0).under(here), [(x, z) for x in (-0.0445, 0.0445) for z in (-0.0235, 0.0235)], 0.0018, "mask")
    low = face("+x", 0.042, -0.0230, -0.0180).under(here)
    c.fill(low, rect(0.0300, 0.0080, 0.0038), (0.02, 0.01), "visor", "mask")
    c.press(low, rect(0.0300, 0.0080, 0.0038), (0.02, 0.01), "mask", depth=0.0006)
    c.holes(low, [(-0.009, 0), (0.009, 0)], 0.0025, "mask", depth=0.0004)
    fittings.coated(c, "zoom", ZOOM)
    c.holes(face("+z", 0, 0, 0.0072).under(c.pose("gas cap")), [(0, 0)], 0.0055, "gas cap", depth=0.0006)


def livery(c):
    """Colours, names and labels."""
    side = lambda x, z: face("+y", x, 0.2515, z)
    name = art.beside(art.words("MOGURA", 0.0270, CHARCOAL, track=0.03), art.words("モグラ", 0.0230, ORANGE, "ja", track=0.04), gap=0.012, align="m")
    c.print(name, side(0, 0.0100), "cover", near=0.01)
    c.print(art.words("HD-T52  RESCUE CRAWLER", 0.0078, CHARCOAL, track=0.10), side(0.0480, -0.0220), "cover", near=0.01)
    c.print(art.words("44.4 V  8 Ah  Li-ion", 0.0060, "#6b6d70", "la", track=0.08), side(-0.0790, -0.0220), "cover", near=0.01)
    # An orange stripe runs from the nose to the mast.
    top = face("+z")
    band = lambda s, t: np.maximum(np.abs(s) - 0.0400, 0.1200 - t)
    c.fill(top, band, (0.05, 0.4), "orange", "lid", near=0.3, facing=0.2)
    c.fill(face("+x", *NOSE).tilt(LEAN), rect(0.0700, 0.0400, 0.0040), (0.05, 0.04), "visor", "lid")
    c.outline(top, band, (0.05, 0.4), "lid", width=0.0008, depth=0.0003, near=0.3)
    c.print(art.words("01", 0.0230, CHARCOAL, track=0.02), face("+x", NOSE[0], -0.0630, NOSE[2]).tilt(LEAN), "lid", near=0.03)
    c.print(art.words("救助", 0.0160, CHARCOAL, "ja"), face("+x", NOSE[0], 0.0630, NOSE[2]).tilt(LEAN), "lid", near=0.03)
    # On both sides of the middle post.
    for s, way in (("+y", 1), ("-y", -1)):
        for text, style, x in (("RESCUE", "la", 0.052), ("救助", "ja", -0.040)):
            c.print(art.words(text, 0.0200, WHITE, style, track=0.05), face(s, (TRAY[0] + TRAY[1]) / 2 + way * x, way * 0.127, 0.1235), "tray side", near=0.01)
    c.print(art.words("非常停止", 0.0060, CHARCOAL, "bd"), face("+z", 0.0720 + 0.056, -0.0880, 0.098), "lid")
    c.print(art.caution(0.046, "はさまれ注意", ("可動部に手を", "入れないこと", "Pinch point"), "!"), face("+z", 0.2050, 0.0760, 0.098), "lid")
    c.print(art.logo(0.0090), face("+z", 0.2050, -0.0800, 0.098), "lid")
    c.print(art.nameplate(0.060, "HD-T52", "MOGURA モグラ", "HDT-2604-0031", ("44.4 V  16 Ah   IP67 / 1 m", "52 kg   1.5 m/s", "東青消防本部  特別高度救助隊")), face("+z", 0.1000, 0.0860, 0.098), "lid", rough=0.32, metal=0.9, film=0.0004)
    for name, s, ink in (("power socket", "CHARGE", "#b9bbbd"), ("data socket", "DATA", CHARCOAL)):
        at = c.pose(name)[:3, 3]
        c.print(art.words(s, 0.0060, ink, track=0.1), face("-x", -0.25, at[1] - 0.0330, at[2]), "tub", "lid", near=0.02)
    here = c.pose("head")
    c.print(art.words("LWIR", 0.0042, "#b9bbbd", track=0.1), face("+x", 0.042, -0.0230, 0.0235).under(here), "mask")
    c.print(art.words("20×", 0.0042, "#b9bbbd", track=0.1), face("+x", 0.042, 0.0400, -0.0200).under(here), "mask")
    c.print(art.words("VT-20", 0.0090, CHARCOAL, track=0.06), face("+z", 0, 0, 0.029).under(here), "head", near=0.03)
    gas = c.pose("gas sensor")
    c.print(art.words("O₂ CO H₂S CH₄", 0.0052, CHARCOAL, "tx"), face("-x", -0.0165, 0, 0.0040).under(gas), "gas sensor")
    c.print(art.words("GAS", 0.0068, ORANGE, track=0.1), face("-x", -0.0165, 0, -0.0060).under(gas), "gas sensor")
    c.wrap(art.sheet(0.0754, 0.0100, ORANGE), (0.0377, 0.0300), "pipe", rough=0.5)
    c.print(art.triangle(0.0200), face("+y", 0.2985, 0.0258, 0.0).under(c.pose("flipper frame")), "flipper frame", near=0.01)
