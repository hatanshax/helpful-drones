"""The utility pole, and what some poles carry besides: a street lamp, a transformer.

Wires run along x; the hooks for them are where the game draws them: 9.32 high at y -0.75 and 0.75 and 9.36 in the middle,
low voltage at y 0.28, 7.65 and 7.35 high, telephone at y -0.24, 5.90 and 5.62 high.
"""

import numpy as np
from PIL import ImageDraw

import age
from kit import art
from kit.mesh import aim, box, curve, flip, lathe, move, plate, tube
from kit.model import HERE, Model, turn
from kit.noise import speck
from kit.paint import Frame, face
from photo import clad

SIZE = 1024
TOP, FOOT = 9.6, -0.35  # it goes on below the ground, which is seldom level
HIGH, MIDDLE, LOW, PHONE = 9.32, 9.36, (7.65, 7.35), (5.90, 5.62)
ARM = 9.02  # height of the crossarms' middle


def radius(z):
    return 0.17 - 0.07 * np.asarray(z, float) / TOP


def build():
    return [pole(), lamp(), transformer()]


def pole():
    m = Model("pole")
    n = m.node("pole")
    shaft(n)
    guard(n)
    bolts(n)
    crossarms(n)
    racks(n)
    return m


def shaft(n):
    r = lambda *zs: [(float(radius(z)), z) for z in zs]
    n.mesh("shaft foot", "concrete", lathe(r(FOOT, 0, 3.1), 18), weight=1.15)
    n.mesh("shaft", "concrete", lathe([*r(3.1, 6.2, 9.58), (0.088, TOP), (0, TOP + 0.004)], 14, sharp=40), weight=0.62)


def guard(n):
    """The striped sleeve that drivers see, and the sheet above it that no bill sticks to."""
    around = lambda lo, hi, out: lathe([(radius(lo), lo), (radius(lo) + out, lo + out), (radius(hi) + out, hi - out), (radius(hi), hi)], 18, sharp=30)
    n.mesh("sleeve", "yellow", around(0.42, 1.62, 0.005), weight=1.25)
    n.mesh("bill guard", "grey", around(1.66, 2.62, 0.004))
    at = move(radius(2.90) - 0.002, 0, 2.90)
    n.mesh("number plate", "enamel", box(0.006, 0.150, 0.300, 0.0015), at, weight=2.2)


def bolts(n, first=50):
    """Steps for the linesmen, by turns on either side."""
    step = lathe([(0.0085, -0.02), (0.0085, 0.150), (0.0170, 0.150), (0.0170, 0.164), (0, 0.166)], 5, "x", sharp=40)
    zs = np.arange(3.25, 8.5, 0.45)
    n.mesh("step", "galvanised", step, *[turn("z", first + 180 * (k % 2)) @ move(float(radius(z)), 0, z) for k, z in enumerate(zs)])


def pin():
    """A high-voltage pin insulator standing on z = 0, the wire's groove at 0.262."""
    skirt = [(0.0130, 0.052), (0.0600, 0.066), (0.0720, 0.080), (0.0560, 0.120), (0.0400, 0.150), (0.0560, 0.172), (0.0420, 0.226), (0.0330, 0.262), (0.0430, 0.280), (0, 0.300)]
    return lathe(skirt, 8, sharp=50)


def crossarms(n):
    side = float(radius(ARM)) + 0.0375
    arms = [move(s * side, 0, ARM) for s in (1, -1)]
    n.mesh("arm", "galvanised", box(0.075, 1.80, 0.075, 0.004), *arms, weight=0.9)
    n.mesh("arm bolt", "galvanised", lathe([(0, -0.215), (0.013, -0.215), (0.013, 0.215), (0, 0.215)], 6, "x", sharp=40), *[move(0, y, ARM) for y in (-0.60, -0.16, 0.16, 0.60)])
    strap = tube([(0, 0.125, ARM - 0.62), (0.100, 0.60, ARM - 0.030)], 0.013, 4, squash=0.4)
    n.mesh("arm stay", "galvanised", strap, *[HERE, turn("z", 180), flip("x"), flip("y")])
    top = ARM + 0.0375
    lift = HIGH - top - 0.262
    seats = [arms[k] @ move(0, y, top - ARM + lift) for k in range(2) for y in (-0.75, 0.75)]
    n.mesh("pin insulator", "porcelain", pin(), *seats, weight=1.2)
    n.mesh("pin foot", "galvanised", lathe([(0.026, -lift), (0.026, 0.020), (0.012, 0.026), (0.012, 0.054)], 6, sharp=40), *seats)
    # The middle wire ends on either side of the pole and is led round it.
    end = float(radius(MIDDLE))
    string = [(0.010, 0.0), (0.010, 0.075), (0.034, 0.080), (0.030, 0.102), (0.073, 0.128), (0.030, 0.140), (0.030, 0.182), (0.073, 0.208), (0.030, 0.220), (0.026, 0.255), (0.013, 0.262), (0.013, 0.400)]
    pulls = [move(z=MIDDLE) @ turn("z", a) @ move(end - 0.004) @ aim("x") for a in (0, 180)]
    n.mesh("strain insulator", "porcelain", lathe(string, 8, sharp=50), *pulls)
    a = np.linspace(0, np.pi, 11)
    way = np.stack([-(end + 0.370) * np.cos(a), 0.270 * np.sin(a) ** 1.3, MIDDLE - 0.010 - 0.200 * np.sin(a)], 1)
    n.mesh("jumper", "cable", tube(way, 0.0075, 5), weight=0.7)


def racks(n):
    """Low voltage on one side of the pole, telephone on the other."""
    r = float(radius(7.5))
    n.mesh("rack", "galvanised", box(0.040, 0.012, 0.52, 0.002), move(0, 0.185, 7.50))
    n.mesh("rack arm", "galvanised", box(0.050, 0.190 - r + 0.01, 0.010, 0), *[move(0, (0.190 + r - 0.01) / 2, z) for z in (7.28, 7.50, 7.72)])
    spool = [(0, -0.052), (0.040, -0.046), (0.027, -0.008), (0.027, 0.008), (0.040, 0.046), (0, 0.052)]
    seats = [move(0, 0.243, z) for z in LOW]
    n.mesh("spool", "porcelain", lathe(spool, 9, sharp=50), *seats, weight=1.2)
    n.mesh("spool clip", "galvanised", box(0.030, 0.085, 0.006, 0), *[s @ move(0, -0.020, z) for s in seats for z in (-0.056, 0.056)])
    r = float(radius(5.75))
    for z in PHONE:
        n.mesh("phone arm", "galvanised", box(0.036, 0.265 - r, 0.036, 0), move(0, -(0.255 + r) / 2, z + 0.040))
        n.mesh("phone clamp", "black", box(0.110, 0.034, 0.060, 0.006), move(0, -0.240, z + 0.004))
    # The box where the glass fibre is joined, and its drop loop.
    n.mesh("joint box", "charcoal", box(0.170, 0.115, 0.380, 0.012), move(0.02, -float(radius(5.15)) - 0.066, 5.15))
    loop = curve([(0.05, -0.24, 5.60), (0.16, -0.25, 5.45), (0.13, -0.23, 5.02), (0.05, -0.21, 4.90), (0.02, -0.21, 4.97)], 9)
    n.mesh("drop loop", "cable", tube(loop, 0.0080, 5))
    n.mesh("riser", "grey", tube([(0.02, -float(radius(4.9)) - 0.012, 4.95), (0.02, -float(radius(0)) - 0.016, FOOT + 0.05)], 0.0170, 6, caps=False), weight=0.7)


def lamp():
    """An LED street lamp on a bent arm, with its switch box."""
    m = Model("pole_lamp")
    n = m.node("pole_lamp")
    r = float(radius(5.3))
    way = curve([(r - 0.02, 0, 5.16), (r + 0.16, 0, 5.22), (r + 0.46, 0, 5.395), (r + 0.72, 0, 5.470), (r + 0.80, 0, 5.480)], 9)
    n.mesh("lamp arm", "galvanised", tube(way, 0.0210, 8))
    n.mesh("lamp band", "galvanised", lathe([(r + 0.0010, 5.115), (r + 0.0045, 5.115), (r + 0.0045, 5.205), (r + 0.0005, 5.205)], 16, sharp=40), HERE)
    n.mesh("lamp ear", "galvanised", box(0.050, 0.075, 0.110, 0.006), move(r + 0.012, 0, 5.16))
    x0, x1 = r + 0.70, r + 1.22
    head = [(x0, -0.035), (x0 + 0.10, -0.085), (x0 + 0.18, -0.110), (x1 - 0.05, -0.110), (x1, -0.080), (x1, 0.080), (x1 - 0.05, 0.110), (x0 + 0.18, 0.110), (x0 + 0.10, 0.085), (x0, 0.035)]
    n.mesh("lamp head", "enamel", plate(head, 5.455, 5.520, bevel=0.014, rounds=1), weight=1.3)
    n.mesh("lamp fins", "enamel", box(0.200, 0.140, 0.022, 0.004), move(x0 + 0.29, 0, 5.529), weight=1.2)
    n.mesh("lamp eye", "charcoal", lathe([(0.026, 0), (0.026, 0.030), (0.018, 0.042), (0, 0.044)], 9, sharp=40), move(x0 + 0.120, 0, 5.518))
    n.mesh("lamp glass", "white light", box(0.300, 0.170, 0.010, 0.003), move(x0 + 0.330, 0, 5.4515), material="light_lamp")
    n.mesh("switch box", "enamel", box(0.075, 0.130, 0.200, 0.008), move(-r + 0.004 - 0.045, 0, 4.86))
    n.mesh("switch lead", "cable", tube(curve([(-r - 0.040, 0.03, 4.96), (-r - 0.035, 0.05, 5.05), (-0.05, r + 0.012, 5.13), (0.09, r - 0.02, 5.16), (r + 0.03, 0.02, 5.20)], 9), 0.0075, 5))
    return m


def transformer():
    """A 30 kVA tank with its cutouts, hung on the side away from the low voltage rack."""
    m = Model("pole_transformer")
    n = m.node("pole_transformer")
    y, z, r = -0.445, 7.60, 0.235
    here = move(0, y, z)
    body = [(0, -0.360), (0.180, -0.360), (r - 0.012, -0.350), (r, -0.335), (r, 0.285), (r + 0.016, 0.290), (r + 0.016, 0.318), (r + 0.004, 0.322), (0.200, 0.362), (0.110, 0.385), (0, 0.390)]
    n.mesh("tank", "enamel", lathe(body, 20, sharp=30), here, weight=1.1)
    fin = box(0.050, 0.006, 0.460, 0)
    n.mesh("tank fin", "enamel", fin, *[here @ turn("z", a) @ move(r + 0.022, 0, -0.03) for a in (-60, -45, -30, -15, 195, 210, 225, 240)], weight=0.8)
    p = float(radius(z))
    n.mesh("hanger", "galvanised", box(0.090, -y - r - p + 0.05, 0.060, 0.004), *[move(0, (y + r - p) / 2, z + h) for h in (0.200, -0.220)])
    n.mesh("hanger band", "galvanised", lathe([(p + 0.001, -0.030), (p + 0.005, -0.030), (p + 0.005, 0.030), (p + 0.001, 0.030)], 16, sharp=40), move(z=z + 0.200), move(z=z - 0.220))
    bush = [(0.030, 0), (0.030, 0.020), (0.050, 0.030), (0.026, 0.045), (0.046, 0.070), (0.024, 0.085), (0.040, 0.108), (0.018, 0.122), (0.010, 0.124), (0.010, 0.158), (0, 0.160)]
    high = [here @ move(s * 0.105, -0.030, 0.366) @ turn("y", s * 14) for s in (1, -1)]
    n.mesh("bushing", "porcelain", lathe(bush, 9, sharp=50), *high, weight=1.2)
    low = [here @ turn("z", 270 + a) @ move(r - 0.006, 0, 0.215) for a in (-32, 0, 32)]
    n.mesh("terminal", "black", lathe([(0.030, 0), (0.030, 0.050), (0.022, 0.070), (0, 0.072)], 8, "x", sharp=40), *low)
    # Its own crossarm with two fuse cutouts, fed from the outer wire and the middle one.
    a = 8.42
    q = float(radius(a))
    n.mesh("fuse arm", "galvanised", box(0.075, 1.05, 0.075, 0.004), move(q + 0.0375, -0.32, a))
    n.mesh("fuse stay", "galvanised", tube([(q + 0.02, -0.10, a - 0.42), (q + 0.035, -0.62, a - 0.03)], 0.012, 4, squash=0.4))
    cut = [(0.034, -0.150), (0.052, -0.146), (0.056, -0.120), (0.056, 0.090), (0.047, 0.110), (0.047, 0.140), (0.030, 0.158), (0, 0.160)]
    fuses = [move(q + 0.135, k, a - 0.060) for k in (-0.40, -0.74)]
    n.mesh("cutout", "porcelain", lathe(cut, 10, sharp=40), *fuses, weight=1.2)
    n.mesh("cutout clip", "galvanised", box(0.070, 0.030, 0.050, 0), *[f @ move(-0.055, 0, 0.055) for f in fuses])
    arrester = [(0.022, -0.110), (0.040, -0.095), (0.022, -0.075), (0.040, -0.055), (0.022, -0.035), (0.040, -0.015), (0.022, 0.005), (0.040, 0.025), (0.018, 0.045), (0, 0.050)]
    n.mesh("arrester", "brown porcelain", lathe(arrester, 8, sharp=50), move(q + 0.120, -0.57, a - 0.075))
    lead = lambda *p: tube(curve(p, 11), 0.0080, 5)
    f0, f1 = fuses[0][:3, 3], fuses[1][:3, 3]
    n.mesh("lead", "cable", lead((0.12, -0.75, HIGH + 0.004), (0.20, -0.74, HIGH - 0.10), (0.26, -0.75, a + 0.36), f1 + [0, 0, 0.150]))
    n.mesh("lead b", "cable", lead((0.42, 0.0, MIDDLE - 0.02), (0.42, -0.10, MIDDLE - 0.20), (0.34, -0.33, a + 0.40), f0 + [0, 0, 0.150]))
    tops = [(h @ [0, 0, 0.155, 1])[:3] for h in high]
    n.mesh("lead c", "cable", lead(f0 + [0, 0, -0.145], f0 + [0.01, 0.0, -0.22], f0 + [0.03, -0.01, -0.30], tops[0] + [0.05, 0.02, 0.11], tops[0] + [0.01, 0, 0.05], tops[0]))
    n.mesh("lead d", "cable", lead(f1 + [0, 0, -0.145], f1 + [0, 0, -0.22], f1 + [-0.05, 0.02, -0.33], (tops[1] + f1) / 2 + [-0.04, 0.0, -0.05], tops[1] + [0.03, -0.05, 0.10], tops[1]))
    ends = [(t @ [0.068, 0, 0, 1])[:3] for t in low]
    for k, (e, h) in enumerate(zip(ends, (*LOW, 7.50))):
        n.mesh(f"low lead {k}", "cable", tube(curve([e, e + [0.02 * (k - 1), -0.05, -0.06], (0.30 - 0.05 * k, y - 0.13, z - 0.34), (0.26, -0.02, z - 0.46 - 0.03 * k), (0.10, 0.20, h - 0.12), (0.03, 0.275, h - 0.004)], 11), 0.0090, 5))
    return m


def paint(c):
    concrete(c)
    sleeve(c)
    number(c)
    labels(c)
    c.vents(face("+z", float(radius(5.3)) + 0.70 + 0.29, 0, 5.540).roll(90), 0.130, 0.190, 9, "lamp fins", share=0.5, near=0.02)
    c.weather(0.9)
    metal = c.on("arm", "step", "arm bolt", "arm stay", "pin foot", "rack", "rack arm", "phone arm", "lamp arm", "lamp band", "lamp ear", "hanger", "hanger band", "fuse arm", "fuse stay", "spool clip")
    age.rust(c, metal, 0.16, 0.04, edge=0.5)
    age.runs(c, c.on("tank", "tank fin", "switch box", "lamp head"), age.SOOT, 0.03, 0.5, 0.35, 0.35)
    age.rust(c, c.on("tank", "tank fin"), 0.13, 0.05, edge=0.5)
    age.film(c, c.on("pin insulator", "strain insulator", "spool", "bushing", "cutout"), "#6d675c", 0.30, up=0.7)


def concrete(c):
    """Spun concrete: smooth and pale, one mould seam, dark runs below whatever is fixed to it, green near the ground."""
    i = c.on("shaft", "shaft foot")
    clad(c, i, "plastered_wall_04", 1.3, 0.0003, "grain", tone="#a3a29c", keep=1.6)
    c.rgb[i] *= (1 + 0.10 * (speck(c.at[i], 0.004, 3) - 0.5))[:, None]
    turnabout = np.arctan2(c.at[i, 1], c.at[i, 0])
    for a in (0.62, 0.62 - np.pi):
        c.groove(i, (turnabout - a) * 0.13, 0.0050, 0.0010, 0.18)
    age.runs(c, i, "#4f4e4a", 0.045, 2.2, 0.34, 0.30)
    age.runs(c, i, "#6d5a48", 0.012, 0.9, 0.08, 0.35, seed=15)
    z = c.at[i, 2]
    age.stain(c, i, "#54524b", 0.45 * np.clip((z - 9.0) / 0.6, 0, 1))
    age.spatter(c, i, 0.75, "#6d6353", 0.65)
    age.moss(c, i[z < 1.2], 0.22, up=0.0)
    for at in (9.02, 8.42, 7.72, 7.28, 7.50, 7.80, 7.38, 5.94, 5.66, 5.30, 5.01, 3.02, 2.78):
        near = np.abs(z - at) < 0.030
        band = i[near]
        c.coat(band, "galvanised")
        c.groove(band, np.abs(c.at[band, 2] - at) - 0.0150, 0.0060, 0.0020, 0.6)
        c.high[band] += 0.0012 * (np.abs(c.at[band, 2] - at) < 0.0150)


def sleeve(c):
    """Black diagonals on yellow; the sheet above is covered in small pyramids."""
    i = c.on("sleeve")
    u, v = c.grain[i, 0], c.at[i, 2]
    stripe = np.abs(((u + v) / 0.267) % 1 - 0.5) * 0.267 - 0.0667
    m = c._step(stripe)
    c.coat(i[m > 0], "black", m[m > 0])
    age.runs(c, i, age.SOOT, 0.03, 0.4, 0.40, 0.45)
    age.spatter(c, i, 1.0, "#746958", 0.55)
    seam = np.abs(np.arctan2(c.at[i, 1], c.at[i, 0]) - 2.2) * 0.17 - 0.012
    c.groove(i, seam, 0.0022, 0.0015, 0.6)
    i = c.on("bill guard")
    u, v = c.grain[i, 0] / 0.022, c.at[i, 2] / 0.022
    peak = np.maximum(np.abs(u - np.round(u)), np.abs(v - np.round(v))) * 2
    c.high[i] += 0.0022 * (1 - peak)
    c.dim[i] *= 0.75 + 0.25 * (1 - peak)
    age.runs(c, i, age.SOOT, 0.03, 0.5, 0.35, 0.4)


def number(c):
    p = art.sheet(0.150, 0.300, art.WHITE, 0.006, "#3a5fa0", 0.002)
    d = ImageDraw.Draw(p.image)
    k = art.PPM
    d.rectangle((0.004 * k, 0.004 * k, 0.146 * k, 0.062 * k), "#1d4f9c")
    art.write(p, "水無瀬", 0.075, 0.046, 0.030, art.WHITE, "bd", "ms", track=0.06)
    art.write(p, "浜", 0.075, 0.122, 0.044, art.CHARCOAL, "bd", "ms")
    art.write(p, "12", 0.075, 0.190, 0.050, art.CHARCOAL, "la", "ms")
    art.write(p, "右 3", 0.075, 0.242, 0.034, art.CHARCOAL, "bd", "ms")
    art.write(p, "HN-2009  12-350", 0.075, 0.282, 0.012, art.CHARCOAL, "la", "ms", track=0.05)
    c.print(p, face("+x", float(radius(2.90)) + 0.001, 0, 2.90), "number plate", worn=0.10)


def labels(c):
    k = art.PPM
    tank = art.sheet(0.20, 0.26)
    ImageDraw.Draw(tank.image).ellipse((0.035 * k, 0.005 * k, 0.165 * k, 0.135 * k), None, art.CHARCOAL, round(0.006 * k))
    art.write(tank, "30", 0.10, 0.098, 0.062, art.CHARCOAL, "la", "ms")
    art.write(tank, "kVA", 0.10, 0.176, 0.024, art.CHARCOAL, "la", "ms")
    art.write(tank, "09-4471", 0.10, 0.222, 0.026, art.CHARCOAL, "la", "ms", track=0.05)
    c.print(tank, Frame((0, -0.445 - 0.235, 7.50), (1, 0, 0), (0, 0, 1)), "tank", near=0.08, worn=0.2)
    c.print(art.caution(0.110, "高圧危険", ("さわるな", "登るな", "HIGH VOLTAGE"), "bolt"), face("-x", -float(radius(5.3)) - 0.08, 0, 4.86), "switch box", near=0.03)
