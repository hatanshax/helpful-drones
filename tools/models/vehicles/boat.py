"""Kawauso, a rescue boat: a moulded hull in a foam collar, an open deck to climb onto, two water jets and a slim mast."""

import numpy as np

import fittings
from kit import art
from kit.art import CHARCOAL, ORANGE, WHITE
from kit.field import ball, bar, box, half, rod, turn, union
from kit.mesh import aim, box as block, curve, fillet, flip, lathe, look, move, plate, screw, sheet, tube
from kit.model import HERE, Model
from kit.paint import face, poly, rect

BOTH = (HERE, flip("y"))
EYE = np.array([0.10, 0.0, 1.50])  # over the heads of whoever sits in front of it
DECK, SEAT, STERN, CONE = 0.22, 0.24, -1.17, -1.168  # height of the deck and of its pads, the transom, where the collar begins to taper
ROUND, WAIST, TURN, TIP = 0.110, 0.540, 0.45, 1.175  # the collar: radius; its middle's distance from the keel, where it turns in, how far it reaches
SPINE = 0.262  # top of the moulding along the middle of the deck
ARM = EYE[2] - 0.215  # height of the mast's crossarm
JET = np.array([-1.300, 0.320, -0.035])  # mouth of the left one
ZOOM, HEAT = 0.0125, 0.0095
WORDS = (-0.13, 53.0, 0.98, 0.104)  # the panel for the name: metres along the collar, degrees round it, length and width
FOREPAD = [(0.105, 0.085), (0.800, 0.085), (0.800, 0.355), (0.655, 0.452), (0.105, 0.452)]
PADS = {"fore pad": fillet(FOREPAD, 0.030, 5), "pad": fillet([(-0.275, 0.085), (0.275, 0.085), (0.275, 0.452), (-0.275, 0.452)], 0.030, 5)}
MIDDLES = (-0.240, -0.860)  # of the two pads that are alike


def keel(x, y):
    """Underside of the hull, as the physics has it."""
    return -0.16 + 0.24 * (np.maximum(np.asarray(x) - 0.45, 0) / 0.85) ** 2 + 0.10 * np.abs(y) / 0.65


def _turn():
    """The collar's middle from where it turns in to its tip: metres along it, x and y."""
    a = np.linspace(0, np.pi / 2, 4000)
    x, y = TURN + (TIP - TURN) * np.sin(a) ** 0.83, WAIST * np.cos(a)
    return TURN + np.r_[0, np.cumsum(np.hypot(np.diff(x), np.diff(y)))], x, y


ALONG, BOW_X, BOW_Y = _turn()
END = ALONG[-1]


def rim(s):
    """The collar's middle on the left and the way outwards, `s` metres along it; until it turns in, s is x."""
    s = np.asarray(s, float)
    bow = s > TURN
    x, y = np.where(bow, np.interp(s, ALONG, BOW_X), s), np.interp(s, ALONG, BOW_Y)
    dx = np.where(bow, np.interp(s, ALONG, np.gradient(BOW_X, ALONG)), 1.0)
    dy = np.where(bow, np.interp(s, ALONG, np.gradient(BOW_Y, ALONG)), 0.0)
    z = 0.125 + 0.060 * np.clip((x - 0.30) / 0.875, 0, 1) ** 2
    size = np.hypot(dx, dy)
    return np.stack([x, y, z], -1), np.stack([-dy / size, dx / size, 0 * z], -1)


def skin(s, angle, r=ROUND):
    """Points at `r` from the collar's middle, and the way out there. 0 degrees look outboard, 90 up."""
    at, out = rim(s)
    a = np.radians(np.asarray(angle, float))[..., None]
    n = np.cos(a) * out + np.sin(a) * np.array([0, 0, 1.0])
    return at + np.asarray(r, float)[..., None] * n, n


def perch(s, angle, r=ROUND):
    """A frame on the collar: z outwards, y up its side, x aft."""
    (p, n), up = skin(s, angle, r), skin(s, angle + 90)[1]
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = np.cross(up, n), up, n, p
    return m


def build():
    m = Model("boat")
    body = m.node("body")
    hull(body)
    collar(body)
    lines(body)
    deck(body)
    spine(m, body)
    bow(body)
    stern(m, body)
    mast(m, body)
    turret(m, body)
    return m


def meet(m):
    """Lets a surface run into its mirror image without a fold."""
    on = np.abs(m.v[m.t][..., 1]) < 1e-6
    m.n[on, 1] = 0
    m.n[on] /= np.linalg.norm(m.n[on], axis=1)[:, None]
    return m


def hull(body):
    """A shallow vee with a spray rail at the chine, a keel guard and a flat transom."""
    side = body.many(*BOTH)
    s = np.r_[STERN, STERN + 0.015, -0.6, 0.0, np.linspace(TURN, END, 28)]
    at, out = rim(s)
    chine = at - 0.050 * out
    x, y = chine[:, :1], chine[:, 1:2] * np.linspace(0, 1, 5)
    side.mesh("bottom", "charcoal", sheet(np.stack([np.broadcast_to(x, y.shape), y, keel(x, y)], 2), y, x), weight=0.5)
    low = keel(chine[:, 0], chine[:, 1])
    rail = [(0.0, 0.0), (0.0130, 0.0030), (0.0130, 0.0110), (0.0010, 0.0190)]
    full = np.r_[0, np.ones(len(s) - 1)][:, None]
    rows = [chine * [1, 1, 0] + a * full * out + [0, 0, 1] * (low + b)[:, None] for a, b in rail]
    rows.append(at * [1, 1, 0] - 0.030 * out + [0, 0, 1] * (at[:, 2:] - 0.090))
    side.mesh("topside", "white", sheet(np.stack(rows, 1), np.array([0, 0.014, 0.022, 0.036, 0.11]), s[:, None], limit=35), weight=0.8)
    x = np.linspace(-1.10, 0.90, 16)
    side.mesh("lifting rail", "charcoal", tube(np.stack([x, 0 * x + 0.255, keel(x, 0.255) + 0.001], 1), 0.0095, 6), weight=0.5)
    x = np.r_[np.linspace(-1.165, 1.105, 26), 1.133, 1.138]
    body.mesh("keel guard", "alu", tube(np.stack([x, 0 * x, np.r_[keel(x[:-2], 0) - 0.001, 0.010, 0.080]], 1), 0.0110, 8), weight=0.6)
    low = float(keel(0, 0.489)) + 0.001
    end = [(0, -0.159), (0.489, low), (0.489, 0.120), (0.440, DECK + 0.004), (-0.440, DECK + 0.004), (-0.489, 0.120), (-0.489, low)]
    body.mesh("transom", "white", plate(fillet(end, [0.02, 0.006, 0.03, 0.03, 0.03, 0.03, 0.006], 4), STERN - 0.016, STERN + 0.014, bevel=0.004, rounds=2, axis="x").open((1, 0, 0)))


def collar(body):
    """Closed-cell foam under orange fabric: cones at the stern, straight sides, a round bow; a rubbing strake and a bow fender."""
    side = body.many(*BOTH)

    def skinned(s, angles, r=ROUND):
        s, angles = np.asarray(s, float)[:, None], np.asarray(angles, float)[None]
        return skin(s, angles, np.asarray(r, float))[0], np.radians(angles) * ROUND, s

    cone = [(-1.300, 0), (-1.299, 0.022), (-1.294, 0.034), (-1.282, 0.046), (-1.255, 0.067), (-1.228, 0.0870), (-1.204, 0.1010), (-1.184, 0.1083), (CONE, ROUND)]
    s, r = np.array(cone).T
    side.mesh("collar cone", "orange", sheet(*skinned(s, np.linspace(-180, 180, 33), r[:, None]), limit=60), weight=0.85)
    round_ = np.linspace(-115, 168, 28)
    for name, s in (("collar side", np.array([CONE, -0.60, -0.10, 0.30])), ("collar bow", np.linspace(0.30, END, 32))):
        side.mesh(name, "orange", sheet(*skinned(s, round_), normal=skin(s[:, None], round_[None])[1]), weight=0.85)

    strake = np.array([(-40, -2), (-38, 6), (-34, 10), (-29, 10), (-27, 6.5), (-19, 6.5), (-17, 10), (-12, 10), (-8, 6), (-6, -2)])
    s = np.r_[-1.178, -1.170, -0.60, -0.10, np.linspace(0.30, END, 30)]
    r = ROUND + np.where(np.arange(len(s))[:, None] > 0, strake[None, :, 1], -2) / 1000
    side.mesh("strake", "rubber", meet(sheet(*skinned(s, strake[:, 0], r), limit=40)), weight=0.7)
    pad = np.array([(-50, -2), (-49, 10), (-45, 14), (-30, 14), (-15, 14), (0, 14), (15, 14), (30, 14), (40, 14), (44, 10), (45, -2)])
    s = np.r_[1.180, 1.182, 1.190, np.linspace(1.22, END, 9)]
    r = ROUND + np.minimum(pad[None, :, 1], np.r_[-2, 9, 14, np.full(9, 14)][:, None]) / 1000
    side.mesh("fender", "rubber", meet(sheet(*skinned(s, pad[:, 0], r), limit=40)), weight=0.8)

    # The panel that carries the name fits both sides, being half a cylinder's worth of straight collar.
    at, angle, long, wide = WORDS
    turns, s = angle + np.degrees(np.linspace(-0.5, 0.5, 9) * wide / ROUND), at + np.array([0.5, 0, -0.5]) * long
    p, n = skin(s[None], turns[:, None], ROUND + 0.0008)
    panel = sheet(p, (at - s)[None], (np.radians(turns - angle) * ROUND)[:, None], normal=n)
    body.mesh("name panel", "orange", panel, HERE, move(2 * at) @ np.diag([-1.0, -1.0, 1.0, 1.0]), weight=1.35)


def glued(a, b, h, power=2.6):
    """A rounded patch of half size `a` by `b`, moulded to the collar on whose frame it lies."""
    t = np.linspace(0, 2 * np.pi, 21)
    c, s = np.cos(t), np.sin(t)
    k = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power)
    rows = []
    for share, up in ((1.0, -0.002), (0.985, 0.7 * h), (0.93, h), (0.5, h), (0.0, h)):
        x, y = a * share * k * c, b * share * k * s
        rows.append(np.stack([x, y, np.sqrt(ROUND**2 - y * y) - ROUND + up], 1))
    p = np.array(rows)
    return sheet(p, p[..., 0], p[..., 1], limit=40)


def lines(body):
    """Grab lines looped along the collar and straps on top of it, for those who climb in."""
    side = body.many(*BOTH)
    holds = np.linspace(-1.000, 1.040, 7)
    side.mesh("patch", "rubber", glued(0.034, 0.024, 0.0022), *[perch(s, 9) for s in holds], weight=1.1)
    side.mesh("loop", "rubber", block(0.0260, 0.0180, 0.0200, 0.0050, 2, at=(0, 0, 0.0080)), *[perch(s, 9) for s in holds])
    f = np.linspace(0, 1, 15)[:-1]
    s = np.r_[(holds[:-1, None] + np.diff(holds)[:, None] * f).ravel(), holds[-1]]
    sag = np.r_[np.tile(4 * f * (1 - f), len(holds) - 1), 0]
    side.mesh("grab line", "cord", tube(skin(s, 9 - 46 * sag, ROUND + 0.0090 + 0.0130 * sag**0.5)[0], 0.0050, 7), weight=1.1)
    straps = [perch(s, 106) for s in (-0.550, 0.085)]
    side.mesh("strap patch", "rubber", glued(0.140, 0.026, 0.0022, 6), *straps, weight=0.9)
    x = np.linspace(-0.105, 0.105, 15)
    side.mesh("strap", "web", tube(np.stack([x, 0 * x, 0.0010 + 0.0270 * (1 - (np.abs(x) / 0.105) ** 3.5)], 1), 0.0150, 10, squash=0.17), *straps)
    side.mesh("valve", "black", lathe([(0.0230, -0.002), (0.0230, 0.0030), (0.0215, 0.0045), (0.0170, 0.0045), (0.0160, 0.0075), (0.0060, 0.0085), (0, 0.0085)], 24, sharp=30), perch(-0.920, 128), perch(0.760, 140))


def deck(body):
    """A white moulding inside the collar, with foam pads where people sit."""
    side = body.many(*BOTH)
    s = np.r_[STERN + 0.006, -0.6, 0.0, np.linspace(0.30, END, 24)]
    at, out = rim(s)
    edge = (at - 0.040 * out) * [1, 1, 0]
    y = edge[:, 1:2] * np.array([1, 0.5, 0])
    x = np.broadcast_to(edge[:, :1], y.shape)
    side.mesh("deck", "white", sheet(np.stack([x, y, 0 * x + DECK], 2), -y, x), weight=0.8)
    # A bead closes the joint between deck and collar.
    gap = np.sqrt(ROUND**2 - (DECK - at[:, 2]) ** 2)[:, None]
    side.mesh("bead", "rubber", tube((at - gap * out) * [1, 1, 0] + [0, 0, DECK + 0.001], 0.0070, 6), weight=0.7)
    for name, outline in PADS.items():
        poses = [HERE] if name == "fore pad" else [move(x) for x in MIDDLES]
        side.mesh(name, "deck", plate(outline, DECK, SEAT, bevel=0.004, rounds=1).open((0, 0, -1)), *poses)
    side.mesh("drain", "steel", lathe([(0.0220, 0), (0.0220, 0.0012), (0.0205, 0.0022), (0, 0.0022)], 24, sharp=30), move(-0.550, 0.250, DECK), move(0.070, 0.250, DECK))


def spine(m, body):
    """The box along the middle: batteries ahead of the mast, stores behind it under a rail to hold on to."""
    outline = fillet([(-1.100, -0.062), (0.850, -0.062), (0.850, 0.062), (-1.100, 0.062)], 0.030, 5)
    body.mesh("spine", "white", plate(outline, DECK - 0.012, SPINE, bevel=0.011, rounds=2).open((0, 0, -1)))
    for name, x0, x1, matter in (("battery lid", 0.240, 0.790, "battery"), ("locker lid", -0.980, -0.170, "atlas")):
        lid = fillet([(x0, -0.044), (x1, -0.044), (x1, 0.044), (x0, 0.044)], 0.012, 4)
        body.mesh(name, "charcoal", plate(lid, SPINE - 0.002, SPINE + 0.005, bevel=0.0022, rounds=1).open((0, 0, -1)), material=matter)
    latches = [move(x, 0, SPINE + 0.0050) for x in (0.268, 0.762, -0.952, -0.198)]
    body.mesh("latch", "amber", block(0.0220, 0.0360, 0.0050, 0.0015, at=(0, 0, 0.0025)), *latches)
    way = fillet([(-1.040, 0.255), (-1.040, 0.345), (-0.110, 0.345), (-0.110, 0.255)], [0, 0.040, 0.040, 0], 6)
    body.mesh("rail", "orange", tube(np.stack([way[:, 0], 0 * way[:, 0], way[:, 1]], 1), 0.0110, 14))
    body.mesh("rail foot", "steel", lathe([(0.0230, 0), (0.0230, 0.0030), (0.0215, 0.0045), (0.0120, 0.0045), (0.0112, 0.0140)], 22, sharp=30), move(-1.040, 0, SPINE), move(-0.110, 0, SPINE))
    foot = move(-1.082, 0, SPINE - 0.002)
    fittings.aerial(body, 0.560, foot)
    m.mark("antenna", (foot @ [0, 0, 0.560, 1])[:3])


def bow(body):
    """A towing eye at the stem, a bitt and a number that reads from the air."""
    t = np.linspace(0, 2 * np.pi, 22, endpoint=False)
    body.mesh("tow eye", "steel", tube(np.stack([1.148 + 0.0220 * np.cos(t), 0 * t, 0.030 + 0.0220 * np.sin(t)], 1), 0.0060, 10, closed=True))
    plaque = fillet([(0.880, -0.200), (1.000, -0.125), (1.000, 0.125), (0.880, 0.200)], 0.014, 4)
    body.mesh("bow plaque", "charcoal", plate(plaque, DECK, DECK + 0.006, bevel=0.002, rounds=1).open((0, 0, -1)), weight=1.2)
    at = move(1.035, 0, DECK)
    body.mesh("bitt", "steel", lathe([(0.0240, 0), (0.0240, 0.0040), (0.0225, 0.0055), (0.0125, 0.0055), (0.0125, 0.0560), (0.0160, 0.0590), (0.0160, 0.0640), (0.0140, 0.0660), (0, 0.0660)], 24, sharp=30), at)
    body.mesh("bitt pin", "steel", lathe([(0, -0.044), (0.0050, -0.044), (0.0062, -0.0425), (0.0062, 0.0425), (0.0050, 0.044), (0, 0.044)], 14, "y", sharp=50), at @ move(z=0.0380))


def stern(m, body):
    """Two jets with steering nozzles and lifted reverse buckets, and what else a transom carries."""
    side = body.many(*BOTH)
    mouth = look(JET, (-1, 0, 0))
    side.mesh("jet flange", "alu", lathe([(0.0860, -0.118), (0.0860, -0.1080), (0.0835, -0.1055), (0.0680, -0.1050)], 40, sharp=30), mouth)
    side.mesh("jet housing", "anodised", lathe([(0.0670, -0.108), (0.0670, -0.0930), (0.0650, -0.0890), (0.0580, -0.0600), (0.0560, -0.0520)], 36, sharp=30), mouth)
    nozzle = [(0.0605, -0.0600), (0.0620, -0.0580), (0.0620, -0.0400), (0.0600, -0.0370), (0.0515, -0.0040), (0.0500, 0), (0.0440, 0), (0.0425, -0.0050), (0.0450, -0.0550), (0, -0.0560)]
    side.mesh("jet nozzle", "charcoal", lathe(nozzle, 36, sharp=30), mouth, weight=1.2)
    side.mesh("jet hub", "alu", lathe([(0.0170, -0.056), (0.0150, -0.0360), (0.0080, -0.0230), (0, -0.0190)], 18, sharp=60), mouth)
    side.mesh("jet vane", "alu", block(0.0030, 0.0330, 0.0260, 0.0008, at=(0, 0.0290, -0.0400)), *[mouth @ turn("z", 72 * k) for k in range(5)])
    side.mesh("flange bolt", "steel", screw(0.0062, 0.0060), *[mouth @ turn("z", 45 * k + 22.5) @ move(0.0768, 0, -0.1056) for k in range(8)])
    # Lifted clear of the stream; each swings on the nozzle's sides.
    pivot = move(*(JET + [0.0480, 0, 0]))
    shell = rod(0.0820, 0.0540, "y").hollow(0.0022).at(-0.0060, 0, 0) & half("z", 0.0480, -1) & half("x", -0.0420, -1) & rod(0.090, 0.0555, "y", 0.004)
    arms = bar((0, 0.0660, 0), (-0.0060, 0.0560, 0.0640), 0.0085).meet(box(0.05, 0.0035, 0.1).turn("x", 8.9).at(0, 0.0610, 0.0320), 0.002).join(rod(0.0130, 0.0050, "y", 0.0015).at(0, 0.0665, 0), 0.003)
    side.solid("bucket", "alu", shell.join(arms.both(), 0.005), 900, pivot, step=0.0012, reach=0.10)
    side.mesh("bucket pin", "steel", lathe([(0.0075, 0.0700), (0.0075, 0.0755), (0.0060, 0.0770), (0, 0.0770)], 14, "y", sharp=30), pivot, pivot @ flip("y"))
    push = look((STERN - 0.016, 0.2350, 0.0250), (-1, 0, 0))
    bellows = [(0.0190, 0)] + [(r, 0.0040 + 0.0045 * k) for k, r in enumerate((0.0170, 0.0120) * 5)] + [(0.0070, 0.0520)]
    side.mesh("bellows", "rubber", lathe(bellows, 18, sharp=20), push)
    side.mesh("push rod", "steel", tube([(STERN - 0.060, 0.2350, 0.0250), (-1.262, 0.2430, 0.0180)], 0.0050, 10))
    link = [(-1.262, -0.2580, -0.0350), (-1.262, 0.2580, -0.0350)]
    body.mesh("steering link", "steel", tube(link, 0.0060, 10))
    side.mesh("anode", "alu", lathe([(0.0300, 0), (0.0300, 0.0080), (0.0250, 0.0120), (0.0080, 0.0120), (0.0070, 0.0080), (0, 0.0080)], 24, sharp=30), look((STERN - 0.016, 0.1500, -0.0700), (-1, 0, 0)))
    t = np.linspace(-0.5 * np.pi, 0.5 * np.pi, 10)
    eye = np.r_[[(STERN - 0.012, 0.3500, 0.095)], np.stack([STERN - 0.020 - 0.0260 * np.cos(t), 0 * t + 0.3500, 0.1200 + 0.0200 * np.sin(t)], 1), [(STERN - 0.012, 0.3500, 0.145)]]
    side.mesh("stern eye", "steel", tube(eye, 0.0055, 10))
    body.mesh("shore socket", "charcoal", lathe([(0.0260, 0), (0.0260, 0.0100), (0.0240, 0.0120), (0.0150, 0.0120), (0.0140, 0.0150), (0, 0.0150)], 26, sharp=30), look((STERN - 0.016, 0, 0.0200), (-1, 0, 0)))
    m.mark("jet_0", JET)
    m.mark("jet_1", JET * [1, -1, 1])


def mast(m, body):
    """A tube that folds down for transport; lights, horn, receivers and scanner sit on it below the camera."""
    here = move(EYE[0])
    ears = box(0.0200, 0.0035, 0.0300, 0.002).at(0, 0.0290, SPINE + 0.0300).join(box(0.0420, 0.0380, 0.0035, 0.002).at(0, 0, SPINE + 0.0035), 0.006).both()
    body.solid("mast foot", "anodised", ears, 420, here, step=0.0013, reach=0.33)
    body.mesh("hinge pin", "steel", lathe([(0, -0.0390), (0.0080, -0.0390), (0.0080, -0.0335), (0.0050, -0.0330), (0.0050, 0.0330), (0.0080, 0.0335), (0.0080, 0.0390), (0, 0.0390)], 14, "y", sharp=30), here @ move(z=SPINE + 0.0440))
    body.mesh("lock pin", "red", lathe([(0.0090, -0.0520), (0.0110, -0.0500), (0.0110, -0.0400), (0.0050, -0.0360)], 14, "y", sharp=30), here @ move(0.0120, 0, SPINE + 0.0180))
    body.solid("mast shoe", "charcoal", box(0.0250, 0.0240, 0.0330, 0.004).at(0, 0, SPINE + 0.0420).join(rod(0.0265, 0.0200, r=0.002).at(0, 0, SPINE + 0.0820), 0.004), 260, here, step=0.0013, reach=0.38)
    body.mesh("mast tube", "white", lathe([(0.0215, SPINE + 0.09), (0.0215, EYE[2] - 0.1080)], 30), here, weight=1.2)
    body.mesh("strut", "black", lathe([(0.0110, 0.0100), (0.0120, 0.0110), (0.0120, 0.1500), (0.0105, 0.1520), (0.0050, 0.1530)], 16, sharp=30), look((-0.0200, 0, SPINE + 0.0100), (0.1010, 0, 0.2300)))
    body.mesh("strut rod", "steel", tube([(-0.0200, 0, SPINE + 0.0100), (0.0810, 0, SPINE + 0.2400)], 0.0048, 10))
    body.mesh("strut eye", "steel", lathe([(0, -0.0120), (0.0090, -0.0120), (0.0090, 0.0120), (0, 0.0120)], 14, "y", sharp=30), move(-0.0200, 0, SPINE + 0.0100), move(0.0780, 0, SPINE + 0.2400))
    way = curve([(0.052, 0.012, SPINE), (0.060, 0.012, SPINE + 0.050), (0.0760, 0.006, SPINE + 0.120), (0.0745, 0, 0.480), (0.0745, 0, ARM - 0.045), (0.0800, 0, ARM - 0.005)], 30)
    body.mesh("mast cable", "cable", tube(way, 0.0042, 8))
    body.mesh("cable clip", "black", lathe([(0.0222, -0.005), (0.0232, -0.004), (0.0232, 0.004), (0.0222, 0.005)], 26, sharp=30), *[here @ move(z=z) for z in np.linspace(0.440, ARM - 0.085, 6)])

    arm = box(0.0150, 0.2550, 0.0100, 0.0060).join(box(0.0330, 0.0360, 0.0170, 0.005), 0.012)
    body.solid("crossarm", "charcoal", arm, 620, here @ move(z=ARM), step=0.0014, reach=0.30)
    top = ARM + 0.0095
    for name, s in (("red", 1), ("green", -1)):
        at = here @ move(0, s * 0.2400, top)
        body.mesh("position light", "charcoal", lathe([(0.0190, -0.001), (0.0190, 0.0060), (0.0175, 0.0075), (0.0150, 0.0075)], 24, sharp=30), at)
        body.mesh(f"nav {name}", f"{name} light", lathe([(0.0160, 0.0070), (0.0160, 0.0330)], 24), at, material="light_nav")
        body.mesh("position cap", "charcoal", lathe([(0.0150, 0.0325), (0.0180, 0.0330), (0.0180, 0.0370), (0.0150, 0.0400), (0, 0.0405)], 24, sharp=30), at)
        # A screen keeps each to its own side.
        body.mesh("position screen", "charcoal", block(0.0420, 0.0030, 0.0360, 0.0010, at=(-0.0040, -s * 0.0175, 0.0200)), at)
        m.mark(f"nav_{name}", (at @ [0.010, s * 0.012, 0.020, 1])[:3])
    fittings.mushroom(body.many(here @ move(y=0.1350)), top, 0.0, lead=False)
    m.mark("beacon", fittings.beacon(body, here @ move(y=-0.1350, z=top + 0.003), r=0.0190, h=0.0260))

    # Search lights and horn look ahead.
    lamps = [here @ move(0.0460, y, ARM - 0.0420) @ aim("x") for y in (0.0850, -0.0850)]
    fittings.lamp(body, *lamps, long=0.0450, fins=1)
    body.mesh("lamp bracket", "anodised", block(0.0200, 0.0160, 0.0400, 0.0020), *[here @ move(0.0080, y, ARM - 0.0230) for y in (0.0850, -0.0850)])
    m.mark("lamp_1", EYE * [1, 1, 0] + [0.0470, 0, ARM - 0.0420])
    horn = here @ move(0.1450, 0, ARM - 0.135) @ aim("x")
    bell = [(0, -0.1200), (0.0290, -0.1200), (0.0320, -0.1180), (0.0320, -0.0820), (0.0290, -0.0790), (0.0200, -0.0760), (0.0215, -0.0500), (0.0290, -0.0280), (0.0440, -0.0100), (0.0620, -0.0020), (0.0640, 0.0010), (0.0620, 0.0030), (0.0420, -0.0060), (0.0250, -0.0260), (0.0160, -0.0500), (0, -0.0520)]
    body.mesh("horn", "white", lathe(bell, 40, sharp=30), horn, weight=1.2)
    body.mesh("horn plug", "charcoal", lathe([(0.0090, -0.0510), (0.0130, -0.0230), (0.0110, -0.0170), (0, -0.0150)], 20, sharp=60), horn)
    body.solid("horn bracket", "anodised", rod(0.0260, 0.0140, r=0.002).join(box(0.0170, 0.0100, 0.0090, 0.002).at(0.0300, 0, 0), 0.004), 220, here @ move(z=ARM - 0.135), step=0.0012, reach=0.06)

    body.mesh("mast head", "anodised", lathe([(0.0216, -0.0180), (0.0300, -0.0130), (0.0480, -0.0050), (0.0480, 0), (0, 0)], 36, sharp=30), here @ move(z=EYE[2] - 0.1070))
    fittings.scanner(body, here @ move(z=EYE[2] - 0.1075), r=0.0480, h=0.0460)
    way = fillet([(0.070, ARM), (0.0180, ARM), (0.0180, EYE[2] + 0.1100)], [0, 0.030, 0], 6)
    body.mesh("light pole", "black", tube(np.stack([way[:, 0], 0 * way[:, 0], way[:, 1]], 1), 0.0060, 10))
    at = move(0.0180, 0, EYE[2] + 0.1080)
    body.mesh("pole foot", "charcoal", lathe([(0.0062, -0.0120), (0.0170, -0.0020), (0.0190, 0), (0.0190, 0.0060), (0.0160, 0.0070)], 24, sharp=30), at)
    body.mesh("nav white", "white light", lathe([(0.0160, 0.0065), (0.0160, 0.0330)], 24), at, material="light_nav")
    body.mesh("pole cap", "charcoal", lathe([(0.0150, 0.0325), (0.0190, 0.0330), (0.0190, 0.0370), (0.0150, 0.0410), (0, 0.0420)], 24, sharp=30), at)
    m.mark("nav_white", (at @ [0, 0, 0.020, 1])[:3])


def turret(m, body):
    """A ball that turns in a fork: day and thermal cameras over a small search light."""
    here = move(*EYE)
    body.mesh("turret foot", "charcoal", lathe([(0.0460, -0.0615), (0.0460, -0.0550), (0.0440, -0.0530), (0, -0.0530)], 36, sharp=30), here)
    yaw = m.node("gimbal_yaw", EYE)
    fork = rod(0.0420, 0.0050, r=0.002).at(0, 0, -0.0465).join(box(0.0190, 0.0600, 0.0035, 0.002).at(0, 0, -0.0450), 0.004)
    fork = fork.join(box(0.0170, 0.0050, 0.0210, 0.003).at(0, 0.0630, -0.0230).both(), 0.008).join(rod(0.0200, 0.0060, "y", 0.002).at(0, 0.0630, 0).both(), 0.005)
    yaw.solid("turret fork", "charcoal", fork, 760, here, step=0.0012, reach=0.09, weight=1.2)
    pitch = m.node("gimbal_pitch", EYE, yaw)
    shell = ball(0.0520) & half("y", 0.0540) & half("y", -0.0540, -1)
    front = half("x", 0.0300, -1)
    eyes = union(rod(1.30 * ZOOM, 0.02, "x").at(0.0440, 0.0145, 0.0060), rod(1.30 * HEAT, 0.02, "x").at(0.0440, -0.0165, 0.0080), rod(0.0085, 0.02, "x").at(0.0480, 0, -0.0215))
    pitch.solid("ball", "white", shell - front, 460, here, step=0.0011, reach=0.06, weight=1.2)
    pitch.solid("ball mask", "charcoal", (shell.grow(-0.0008) & front & half("x", 0.0410)) - eyes, 620, here, step=0.0009, reach=0.06, weight=1.4)
    fittings.optic(pitch, "zoom", ZOOM, here @ move(0.0440, 0.0145, 0.0060) @ aim("x"), back=0.018, sides=34)
    fittings.optic(pitch, "heat", HEAT, here @ move(0.0425, -0.0165, 0.0080) @ aim("x"), back=0.016, glass="germanium", barrel="anodised", sides=28)
    pitch.mesh("spot dish", "mirror", lathe([(0.0082, 0), (0.0060, -0.0060), (0.0035, -0.0080)], 20, sharp=60), here @ move(0.0400, 0, -0.0215) @ aim("x"))
    pitch.mesh("spot chip", "white light", lathe([(0.0040, -0.0082), (0.0020, -0.0060), (0, -0.0055)], 14, sharp=60), here @ move(0.0400, 0, -0.0215) @ aim("x"), material="light_lamp")
    m.mark("lamp_0", EYE + [0.0420, 0, -0.0215], pitch)


def paint(c):
    marks(c)
    livery(c)
    c.sockets("flange bolt", 0.0062)
    c.weather(0.8)


def marks(c):
    """Seams, gaps, grooves and everything else too fine for the mesh."""
    # Fabric seams: a second layer a hand wide, glued across.
    for name in ("collar cone", "collar side", "collar bow"):
        i = c.on(name)
        s = c.grain[i, 1]
        d = np.min([np.abs(s - at) for at in (CONE + 0.020, -0.685, 0.420, 0.930)], 0) - 0.0140
        c.high[i] += 0.0007 * c._step(d)
        c.groove(i, d - 0.0006, 0.0012, 0.0003, 0.35)
        length = np.abs(c.grain[i, 0] - np.radians(-60) * ROUND) - 0.0130
        c.high[i] += 0.0007 * c._step(length)
        c.groove(i, length - 0.0006, 0.0012, 0.0003, 0.35)
    for name, at in (("collar side", -0.880), ("collar bow", 0.620)):
        i = c.on(name)
        share = c._step(rect(0.052, 0.150, 0.004)(c.grain[i, 0] - np.radians(48) * ROUND, c.grain[i, 1] - at))
        c.coat(i[share > 0], "reflector", share[share > 0])
    i = c.on("fender")
    c.ribs(i, c.grain[i, 0], 0.0200, 0.0030, 0.3, 0.3)
    intake = face("-z", -0.900, JET[1], float(keel(0, JET[1])))
    c.outline(intake, rect(0.150, 0.300, 0.020), (0.1, 0.18), "bottom", width=0.0025, near=0.05)
    c.vents(intake, 0.120, 0.250, 9, "bottom", share=0.6, near=0.05, depth=0.008)
    c.screws(intake, [(s, t) for s in (-0.066, 0.066) for t in (-0.138, 0.138)], 0.0050, "bottom", near=0.05)
    pads(c)
    for name, x0, x1 in (("battery lid", 0.240, 0.790), ("locker lid", -0.980, -0.170)):
        c.outline(face("+z", (x0 + x1) / 2, 0, SPINE), rect(0.0940, x1 - x0 + 0.006, 0.0140), (0.06, 0.5), "spine", width=0.0030, depth=0.002)
        c.outline(face("+z", (x0 + x1) / 2, 0, SPINE + 0.005), rect(0.0640, x1 - x0 - 0.090, 0.0080), (0.06, 0.5), name, width=0.0016)
    c.holes(face("+z", z=0.0022).under(c.pose("drain")), [(0.0120 * np.cos(t), 0.0120 * np.sin(t)) for t in np.arange(6) * np.pi / 3] + [(0, 0)], 0.0036, "drain")
    c.seam(["transom"], (0, 0, 1), 0.0780, 0.0016, 0.0012)
    c.screws(face("-x", STERN - 0.016, 0, 0), [(s, t) for s in (-0.4100, 0.4100) for t in (0.0950, 0.1900)], 0.0050, "transom")
    fittings.coated(c, "zoom", ZOOM)
    fittings.engraved(c)
    c.screws(face("+z", 0, 0, DECK + 0.006), [(-y, x) for x, y in ((0.893, 0.176), (0.893, -0.176), (0.987, 0.112), (0.987, -0.112))], 0.0045, "bow plaque")


def pads(c):
    """Foam decking: crossed grooves inside a plain border, with a line in orange let into it."""
    for name, outline in PADS.items():
        i = c.on(name)
        x, y = c.at[i, 0] - (0 if name == "fore pad" else MIDDLES[0]), c.at[i, 1]
        inside = poly(outline)(x, y)
        top = c.normal[i, 2] > 0.8
        for a, b in ((0.7071, 0.7071), (0.7071, -0.7071)):
            w = (x * a + y * b) / 0.0300
            line = np.maximum(np.abs(w - np.round(w)) * 0.0300 - 0.0016, inside + 0.0330)
            c.groove(i[top], line[top] + 0.0008, 0.0016, 0.0022, 0.5)
        band = np.abs(inside + 0.0230) - 0.0040
        share = c._step(band) * top
        c.coat(i[share > 0], "orange", share[share > 0])


def livery(c):
    """Names, numbers and labels."""
    at, _, long, _ = WORDS
    left = art.beside(art.words("RESCUE", 0.0800, WHITE, track=0.04), art.words("救助", 0.0800, WHITE, "ja", track=0.04), gap=0.045, align="m")
    right = art.stack(art.words("カワウソ", 0.0330, WHITE, "ja", track=0.04), art.words("KAWAUSO", 0.0260, WHITE, track=0.08), gap=0.012)
    c.wrap(art.beside(left, right, gap=0.050, align="m"), (0, 0), "name panel", worn=0.2)
    panel = c.on("name panel")
    c.groove(panel, rect(long - 0.004, WORDS[3] - 0.004, 0.012)(*c.grain[panel].T), 0.0012, 0.0004, 0.35)

    aft = lambda y, z: face("-x", STERN - 0.016, y, z)
    c.print(art.beside(art.words("KAWAUSO", 0.0420, CHARCOAL, track=0.05), art.words("カワウソ", 0.0360, ORANGE, "ja", track=0.04), gap=0.020, align="m"), aft(0, 0.1500), "transom")
    c.print(art.words("HD-S26   東青消防本部  特別高度救助隊   定員 6名 / 300 kg", 0.0150, CHARCOAL, "bd", track=0.04), aft(0, 0.1020), "transom")
    c.print(art.words("CHARGE 48 V", 0.0100, CHARCOAL, track=0.08), aft(0, -0.0200), "transom")
    plaque = face("+z", 0.940, 0, DECK + 0.006)
    c.print(art.beside(art.words("01", 0.0820, WHITE, track=0.02), art.words("救助", 0.0620, WHITE, "ja"), gap=0.032, align="m"), plaque, "bow plaque")
    along = lambda x, z=SPINE + 0.005: face("+z", x, 0, z).roll(90)
    c.print(art.words("48 V  80 Ah  Li-ion", 0.0200, WHITE, track=0.08), along(0.515), "battery lid")
    c.print(art.words("RESCUE GEAR  救助資機材", 0.0200, WHITE, "bd", track=0.06), along(-0.575), "locker lid")
    c.print(art.caution(0.120, "巻込み注意", ("ジェットに", "近づかないこと", "Keep clear of jets"), "!"), aft(-0.1550, 0.0280), "transom")
