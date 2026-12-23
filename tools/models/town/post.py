"""What stands in and around the command post: a transport case, a desk with chairs, laptops and radio, a flood light."""

import numpy as np

import age
from kit import art
from kit.field import box as block
from kit.mesh import box, curve, lathe, look, merge, move, plate, tube
from kit.model import Model, around, turn
from kit.paint import Frame, face, rect
from pictures import Picture

SIZE = 1024
INK = "#1f2123"


def build():
    out = []
    for name, make in (("crate", crate), ("desk", desk), ("flood_light", flood_light)):
        m = Model(name)
        make(m.node(name))
        out.append(m)
    return out


# The case ------------------------------------------------------------------------------------------------------------


def crate(n):
    """Aluminium, 1 x 1 x 1 with everything: sheet between extruded edges, cast corners that stack, grips folded flat."""
    n.mesh("case", "alu", box(0.964, 0.964, 0.940, 0.004), move(0, 0, 0.505), weight=0.75)
    for name, z, h in (("rim foot", 0.055, 0.050), ("rim gap low", 0.7905, 0.026), ("rim gap high", 0.8205, 0.030), ("rim top", 0.962, 0.046)):
        n.mesh(name, "alu", box(0.988, 0.988, h, 0.007), move(0, 0, z), weight=0.6)
    post = box(0.044, 0.044, 0.90, 0.007)
    corners = [(x, y) for x in (-0.472, 0.472) for y in (-0.472, 0.472)]
    n.mesh("post", "alu", post.open((0, 0, 1)).open((0, 0, -1)), *(move(x, y, 0.50) for x, y in corners), weight=0.6)
    n.solid("corner", "charcoal", block(0.045, 0.045, 0.034, 0.014), 60, *(move(np.sign(x) * 0.455, np.sign(y) * 0.455, z) for x, y in corners for z in (0.034, 0.966)), step=0.004, reach=0.2)
    n.mesh("rib", "alu", box(0.90, 0.012, 0.022, 0.004).open((0, -1, 0)), *(turn("z", 90 * k) @ move(0, 0.4865, z) for k in range(4) for z in (0.27, 0.51)), weight=0.5)
    n.mesh("label", "white", box(0.002, 0.420, 0.200, 0).open((-1, 0, 0)), *(turn("z", 90 * k) @ move(0.4830, 0, 0.390) for k in range(4)), weight=3.0)
    latch = [turn("z", 90 * k) @ move(x, 0.490, 0.800) for k in (1, 3) for x in (-0.27, 0.27)]
    n.mesh("latch", "steel", box(0.080, 0.012, 0.130, 0.004), *latch)
    n.mesh("latch lever", "steel", box(0.050, 0.012, 0.085, 0.004), *(q @ move(0, 0.003, -0.010) for q in latch))
    grips = [turn("z", 90 * k) @ move(0, 0.484, 0.655) for k in (0, 2)]
    n.mesh("grip plate", "steel", box(0.180, 0.008, 0.095, 0.002), *grips, weight=0.8)
    n.mesh("grip", "charcoal", tube([(-0.066, 0.002, 0.030), (-0.066, 0.007, -0.020), (0.066, 0.007, -0.020), (0.066, 0.002, 0.030)], 0.0085, 7), *grips)


# The desk ------------------------------------------------------------------------------------------------------------


def desk(n):
    """Whoever sits here looks ahead (+x)."""
    n.mesh("top", "white", box(0.600, 1.800, 0.028, 0.006), move(0.300, 0, 0.700), weight=0.9)
    leg = lambda y: [tube(curve([(0.045, y, 0.012), (0.050, y, 0.05), (0.060, y, 0.640), (0.075, y, 0.678), (0.525, y, 0.678), (0.540, y, 0.640), (0.550, y, 0.05), (0.555, y, 0.012)], 15), 0.013, 6), tube([(0.052, y, 0.17), (0.548, y, 0.17)], 0.010, 6, caps=False)]
    n.mesh("legs", "grey", merge([x for y in (-0.74, 0.74) for x in leg(y)]), weight=0.7)
    n.mesh("stay", "grey", merge([tube([(0.30, s * 0.74, 0.40), (0.30, s * 0.40, 0.680)], 0.009, 5) for s in (1, -1)]), weight=0.6)
    chairs(n)
    for k, y in enumerate((0.42, -0.36)):
        laptop(n, k, move(0.27, y, 0.7145) @ turn("z", (-6, 5)[k]))
    # Radio with its microphone, a map held down by a torch, a mug.
    radio = move(0.440, 0.02, 0.7145)
    n.mesh("radio", "charcoal", box(0.200, 0.230, 0.090, 0.006), radio @ move(0, 0, 0.047), weight=1.6)
    n.mesh("knob", "grey", lathe([(0.016, 0), (0.015, 0.016), (0, 0.017)], 10), radio @ move(-0.100, -0.085, 0.040) @ turn("y", -90), radio @ move(-0.100, 0.090, 0.064) @ turn("y", -90))
    n.mesh("mike", "charcoal", box(0.034, 0.062, 0.105, 0.012, 2), move(0.185, 0.045, 0.7300) @ turn("z", 24) @ turn("y", 90))
    s = np.linspace(0, 1, 27)[:, None]
    lead = np.array([0.335, -0.030, 0.745]) * (1 - s) + np.array([0.215, 0.020, 0.726]) * s
    lead = lead + 0.009 * np.c_[np.cos(s * 50), 0 * s, np.sin(s * 50)] + np.c_[0 * s, -0.05 * np.sin(np.pi * s), 0 * s]
    n.mesh("lead", "cable", tube(lead, 0.0024, 4))
    n.mesh("map", "white", box(0.420, 0.300, 0.0015, 0).open((0, 0, -1)), move(0.320, -0.735, 0.7150) @ turn("z", 3), weight=2.0)
    n.mesh("torch", "yellow", lathe([(0, 0), (0.014, 0.002), (0.014, 0.105), (0.021, 0.125), (0.021, 0.150), (0, 0.148)], 10), move(0.46, -0.80, 0.736) @ turn("z", 50) @ turn("y", 90))
    n.mesh("mug", "steel", lathe([(0, 0.004), (0.036, 0.004), (0.038, 0.092), (0.034, 0.092), (0.033, 0.030), (0, 0.028)], 12), move(0.475, 0.775, 0.7142))
    n.mesh("clipboard", "wood", box(0.310, 0.225, 0.004, 0).open((0, 0, -1)), move(0.300, 0.735, 0.7165) @ turn("z", -8), weight=1.4)


def chairs(n):
    here = [move(-0.300, 0.42, 0) @ turn("z", 7), move(-0.270, -0.38, 0) @ turn("z", -10)]
    c = n.many(*here)
    r = 0.0105
    front = curve([(0.235, 0.205, 0.012), (0.090, 0.205, 0.350), (-0.130, 0.205, 0.800), (-0.150, 0.180, 0.830), (-0.155, 0.0, 0.838), (-0.150, -0.180, 0.830), (-0.130, -0.205, 0.800), (0.090, -0.205, 0.350), (0.235, -0.205, 0.012)], 21)
    rear = curve([(-0.245, 0.185, 0.012), (-0.060, 0.185, 0.330), (0.045, 0.185, 0.430), (0.060, 0.150, 0.435), (0.060, -0.150, 0.435), (0.045, -0.185, 0.430), (-0.060, -0.185, 0.330), (-0.245, -0.185, 0.012)], 17)
    bars = [tube([(0.205, -0.205, 0.085), (0.205, 0.205, 0.085)], 0.008, 5, caps=False), tube([(-0.205, -0.185, 0.082), (-0.205, 0.185, 0.082)], 0.008, 5, caps=False)]
    c.mesh("chair frame", "steel", merge([tube(front, r, 6), tube(rear, r, 6), *bars]), weight=0.7)
    c.mesh("chair seat", "charcoal", box(0.360, 0.390, 0.036, 0.013, 2), move(0.030, 0, 0.452) @ turn("y", -2), weight=0.7)
    c.mesh("chair back", "charcoal", box(0.024, 0.400, 0.180, 0.010, 2), move(-0.098, 0, 0.715) @ turn("y", -26), weight=0.7)


def laptop(n, k, at):
    tag = ("", " b")[k]
    n.mesh(f"laptop{tag}", "charcoal", box(0.235, 0.330, 0.017, 0.003), at @ move(0, 0, 0.009), weight=1.8)
    lid = at @ move(0.118, 0, 0.014) @ turn("y", 16) @ move(0, 0, 0.108)
    n.mesh(f"lid{tag}", "charcoal", box(0.009, 0.330, 0.212, 0.002), lid, weight=0.9)
    n.mesh(f"screen{tag}", "white light", plate([(-0.152, -0.090), (0.152, -0.090), (0.152, 0.098), (-0.152, 0.098)], 0, 0.0008).open((0, 0, -1)), lid @ look((-0.0050, 0, 0), (-1, 0, 0)), weight=3.0, material="light_front")


# The light -----------------------------------------------------------------------------------------------------------


def flood_light(n):
    """Two lamps on a telescopic mast; they shine ahead (+x) and a little down."""
    n.mesh("mast", "yellow", merge([tube([(0, 0, 0.30), (0, 0, 1.25)], 0.027, 10), tube([(0, 0, 1.25), (0, 0, 1.95)], 0.0215, 9), tube([(0, 0, 1.95), (0, 0, 2.52)], 0.0165, 8)]))
    ring = lathe([(0.027, -0.035), (0.043, -0.035), (0.043, 0.035), (0.022, 0.035)], 10, sharp=30)
    n.mesh("collar", "charcoal", ring, *(move(0, 0, z) for z in (0.34, 1.10, 1.25, 1.95)))
    n.mesh("collar knob", "charcoal", lathe([(0.010, 0), (0.010, 0.018), (0.024, 0.022), (0.024, 0.040), (0, 0.042)], 8, "x"), *(move(0.040, 0, z) for z in (0.34, 1.25, 1.95)))
    legs = around(3, 60)
    n.mesh("leg", "yellow", tube([(0.040, 0, 1.08), (0.660, 0, 0.030)], 0.0145, 7), *legs)
    n.mesh("leg stay", "steel", tube([(0.040, 0, 0.345), (0.445, 0, 0.392)], 0.008, 5), *legs)
    n.mesh("shoe", "rubber", lathe([(0.020, 0), (0.024, 0.012), (0.016, 0.055), (0, 0.055)], 8), *(q @ move(0.667, 0, 0) for q in legs))
    n.mesh("bar", "charcoal", box(0.036, 0.780, 0.036, 0.004), move(0, 0, 2.530))
    heads = [move(0.012, y, 2.535) @ turn("z", -np.sign(y) * -8) @ turn("y", 18) for y in (-0.225, 0.225)]
    yoke = tube([(0, -0.178, 0.165), (0, -0.178, 0.010), (0, 0.178, 0.010), (0, 0.178, 0.165)], 0.010, 5)
    n.mesh("yoke", "steel", yoke, *heads)
    n.mesh("head", "charcoal", box(0.062, 0.330, 0.250, 0.010), *(q @ move(0.020, 0, 0.165) for q in heads))
    n.mesh("fin", "charcoal", box(0.030, 0.300, 0.006, 0).open((1, 0, 0)), *(q @ move(-0.026, 0, 0.165 + z) for q in heads for z in np.linspace(-0.105, 0.105, 7)), weight=0.5)
    n.mesh("rim", "grey", box(0.012, 0.318, 0.238, 0.003), *(q @ move(0.052, 0, 0.165) for q in heads))
    glass = plate([(-0.140, -0.100), (0.140, -0.100), (0.140, 0.100), (-0.140, 0.100)], 0, 0.0025).open((0, 0, -1))
    n.mesh("lamp", "white light", glass, *(q @ look((0.0580, 0, 0.165), (1, 0, 0)) for q in heads), material="light_lamp")
    # The lead comes down the mast and lies coiled beside it.
    a = np.linspace(0, 5.2 * np.pi, 46)
    coil = np.stack([-0.36 + 0.155 * np.cos(a), -0.05 + 0.150 * np.sin(a), 0.010 + 0.0021 * a], 1)[::-1]
    wind = np.linspace(0, 1, 13)[:, None]
    down = np.array([0, 0, 2.50]) * (1 - wind) + np.array([0, 0, 0.42]) * wind + 0.030 * np.c_[np.cos(wind * 19), np.sin(wind * 19), 0 * wind]
    n.mesh("cable", "cable", tube(np.r_[down, [(-0.06, -0.02, 0.22), (-0.15, 0.03, 0.07)], coil], 0.0058, 5))
    n.mesh("sandbag", "orange", box(0.30, 0.17, 0.10, 0.035, 2), move(-0.12, 0.42, 0.055) @ turn("z", 20))


# Paint ---------------------------------------------------------------------------------------------------------------


def paint(c):
    crate_paint(c)
    desk_paint(c)
    light_paint(c)
    c.weather(0.6)


def crate_paint(c):
    i = c.on("case")
    # The sheet is brushed one way and has been knocked about.
    sheet = c.on("case", "rim*", "post", "rib")
    age.sheet(c, sheet)
    z = c.at[i, 2]
    c.high[i] += (0.0025 * np.sin(z / 0.060 * np.pi) * (c.normal[i, 2] < 0.5) * ((z > 0.31) & (z < 0.47))).astype(np.float32)
    k = c.on("latch")
    c.groove(k, np.abs(c.at[k, 2] - 0.8055), 0.004, 0.003, 0.8)
    ink = "#17191b"
    label = Picture(0.42, 0.20, 2000, "#e8e8e4")
    label.area([(-0.205, 0.060), (0.205, 0.060), (0.205, 0.095), (-0.205, 0.095)], "#d9480a")
    label.put(art.words("救助資機材", 0.040, ink, "tx"), -0.030, 0.012).put(art.words("RESCUE EQUIPMENT", 0.016, ink, track=0.1), -0.030, -0.034)
    label.put(art.words("水無瀬町  No. 07   48 kg", 0.012, ink, "ja"), -0.030, -0.070)
    c.print(label, face("+x", 0.4840, 0, 0.390), "label", near=0.004, worn=0.12)
    c.print(art.words("救助資機材 07", 0.075, ink, "tx"), Frame((0, 0, 0.975), (0, -1, 0), (1, 0, 0)), "case", "rim top", near=0.02, worn=0.15)


def desk_paint(c):
    i = c.on("top")
    edge = np.abs(c.at[i, 0] - 0.300) > 0.296
    c.coat(i[edge | (np.abs(c.at[i, 1]) > 0.896)], "charcoal")
    for k, tag in enumerate(("", " b")):
        f = Frame((0, 0, 0.0008), (1, 0, 0), (0, 1, 0)).under(c.pose(f"screen{tag}"))
        c.print((_map if k == 0 else _panel)(), f, f"screen{tag}", near=0.01, worn=0, film=0, rough=0.2)
        keys = Frame((0, 0, 0.0085), (0, -1, 0), (1, 0, 0)).under(c.pose(f"laptop{tag}"))
        for row in range(5):
            for q in range(13):
                c.fill(Frame(tuple(np.array(keys.at) + np.array(keys.right) * (-0.132 + 0.022 * q) + np.array(keys.up) * (0.085 - 0.021 * row)), keys.right, keys.up), rect(0.0185, 0.0170, 0.002), (0.012, 0.012), "black", f"laptop{tag}", near=0.004)
        c.outline(Frame(tuple(np.array(keys.at) - np.array(keys.up) * 0.066), keys.right, keys.up), rect(0.085, 0.055, 0.004), (0.06, 0.05), f"laptop{tag}", near=0.004, width=0.0016)
    f = face("-x", 0.340, 0.020, 0.7615)
    at = lambda s, t: Frame((0.340, 0.020 - s, 0.7615 + t), f.right, f.up)
    screen = Picture(0.105, 0.038, 3000, "#d98a2c")
    screen.put(art.words("150.110", 0.0165, "#2a1505", "bd"), -0.012, 0.003).put(art.words("CH1", 0.007, "#2a1505", "bd"), 0.040, 0.008)
    c.print(screen, at(-0.010, 0.012), "radio", near=0.01, worn=0, film=0, rough=0.15)
    for k in range(6):
        c.fill(at(-0.055 + 0.018 * k, -0.026), rect(0.013, 0.009, 0.002), (0.01, 0.01), "grey", "radio", near=0.01)
    c.vents(Frame((0.440, 0.020, 0.807), (0, 1, 0), (1, 0, 0)), 0.13, 0.10, 8, "radio", near=0.01)
    c.print(_chart(), Frame((0, 0, 0.0008), (0, -1, 0), (1, 0, 0)).under(c.pose("map")), "map", near=0.01, worn=0, rough=0.7)
    page = Picture(0.200, 0.280, 2000, "#f1f0ea")
    page.put(art.words("活動記録", 0.012, INK, "ja"), -0.045, 0.118)
    for k in range(13):
        page.line([(-0.088, 0.095 - 0.0165 * k), (0.088, 0.095 - 0.0165 * k)], "#9aa0a4", 0.0008)
        if k < 7:
            page.line([(-0.080 + 0.01 * (k % 3), 0.100 - 0.0165 * k), (0.02 + 0.008 * (k * 5 % 7), 0.101 - 0.0165 * k)], "#2b4a86", 0.0022)
    c.print(page, Frame((0, 0, 0.002), (0, -1, 0), (1, 0, 0)).under(c.pose("clipboard")), "clipboard", near=0.01, worn=0, rough=0.75)
    k = c.on("mike")
    c.groove(k, np.abs((c.at[k, 0] - 0.185) / 0.010 - np.round((c.at[k, 0] - 0.185) / 0.010)) * 0.010, 0.003, 0.002, 0.6)


def _map():
    """The operator's map: coast, streets, the drone's track."""
    p = Picture(0.306, 0.190, 3000, "#22303a")
    p.area([(-0.153, -0.095), (-0.02, -0.095), (-0.05, -0.03), (-0.10, 0.02), (-0.09, 0.095), (-0.153, 0.095)], "#123a56")
    for a, b in (((-0.02, -0.095), (0.02, 0.095)), ((0.05, -0.095), (0.07, 0.095)), ((-0.05, -0.01), (0.153, 0.03)), ((-0.06, 0.05), (0.153, 0.075)), ((0.0, -0.06), (0.153, -0.045))):
        p.line([a, b], "#6f7f88", 0.0022)
    for k in range(26):
        x, y = -0.02 + 0.022 * (k % 8), -0.08 + 0.036 * (k // 8) + 0.01
        p.area([(x, y), (x + 0.013, y + 0.001), (x + 0.012, y + 0.013), (x - 0.001, y + 0.012)], "#46545c")
    p.line([(-0.07, -0.06), (0.0, -0.02), (0.05, -0.03), (0.09, 0.02), (0.03, 0.055), (-0.02, 0.045)], "#ff8a1e", 0.0022)
    p.oval(-0.02, 0.045, 0.0055, 0.0055, "#ffffff").oval(0.09, 0.02, 0.0045, 0.0045, "#ff3b2e")
    p.area([(0.105, -0.095), (0.153, -0.095), (0.153, 0.095), (0.105, 0.095)], "#15191c")
    for k in range(7):
        p.area([(0.111, 0.076 - 0.024 * k), (0.111 + 0.012 + 0.004 * (k * 3 % 7), 0.076 - 0.024 * k), (0.111 + 0.012 + 0.004 * (k * 3 % 7), 0.082 - 0.024 * k), (0.111, 0.082 - 0.024 * k)], "#cfd6da" if k % 3 else "#5fd08a")
    return p


def _panel():
    """A picture from the air and four gauges."""
    p = Picture(0.306, 0.190, 3000, "#14181b")
    p.area([(-0.146, -0.020), (0.060, -0.020), (0.060, 0.088), (-0.146, 0.088)], "#5d6a58")
    p.area([(-0.146, -0.020), (0.0, -0.020), (0.060, 0.050), (0.060, 0.070), (-0.146, 0.010)], "#8d8a80")
    p.area([(-0.110, 0.028), (-0.060, 0.020), (-0.050, 0.058), (-0.100, 0.068)], "#39424a").area([(-0.020, 0.035), (0.020, 0.040), (0.015, 0.075), (-0.025, 0.070)], "#7a3b2c")
    p.soft(0.0015)
    p.line([(-0.050, 0.034), (-0.036, 0.034)], "#ffffff", 0.0012).line([(-0.043, 0.027), (-0.043, 0.041)], "#ffffff", 0.0012)
    for k, (tone, h) in enumerate((("#5fd08a", 0.9), ("#5fd08a", 0.7), ("#e9b52c", 0.35), ("#5fb0e0", 0.6))):
        y = 0.074 - 0.028 * k
        p.area([(0.072, y - 0.006), (0.142, y - 0.006), (0.142, y + 0.006), (0.072, y + 0.006)], "#2b3237")
        p.area([(0.072, y - 0.006), (0.072 + 0.070 * h, y - 0.006), (0.072 + 0.070 * h, y + 0.006), (0.072, y + 0.006)], tone)
    x = np.linspace(-0.140, 0.140, 60)
    p.line(np.stack([x, -0.060 + 0.012 * np.sin(x * 90) + 0.007 * np.sin(x * 210 + 1)], 1), "#5fd08a", 0.0014)
    p.line([(-0.140, -0.086), (0.140, -0.086)], "#46525a", 0.001)
    return p


def _chart():
    """A paper map of the town."""
    p = Picture(0.300, 0.420, 2000, "#ece8d8")
    p.area([(-0.150, -0.210), (-0.02, -0.210), (-0.06, -0.05), (-0.03, 0.08), (-0.11, 0.21), (-0.150, 0.21)], "#a9cbe0")
    for k in range(6):
        p.line(np.stack([0.03 + 0.022 * k + 0.02 * np.sin(np.linspace(0, 4, 20) + k * 0.6), np.linspace(-0.21, 0.21, 20)], 1), "#b99b6a", 0.0009)
    for a, b in (((-0.03, -0.21), (0.0, 0.21)), ((-0.05, -0.08), (0.15, -0.05)), ((-0.04, 0.06), (0.15, 0.10)), ((0.05, -0.21), (0.07, 0.21))):
        p.line([a, b], "#d08a3a", 0.0030)
    p.oval(0.02, 0.02, 0.040, 0.034, None, "#c4231c", 0.0025).put(art.words("水無瀬町", 0.012, INK, "ja"), 0.09, 0.185)
    return p.oval(-0.01, -0.09, 0.006, 0.006, "#1c4f9c")


def light_paint(c):
    m = c.on("mast")
    z = c.at[m, 2]
    c.coat(m[z > 1.25], "alu")
    c.print(art.stack(art.words("照明 1", 0.012, INK, "ja"), art.words("水無瀬町", 0.007, INK, "ja"), gap=0.003, align="m"), Frame((0.027, 0, 0.80), (0, 1, 0), (0, 0, 1)), "mast", near=0.012)
    c.vents(Frame((0, 0, 0.125), (0, 1, 0), (1, 0, 0)).under(c.pose("head")), 0.20, 0.03, 9, "head", near=0.01)
    age.stain(c, c.on("sandbag"), "#c9501a", np.ones(len(c.on("sandbag")), np.float32) * 0.4, 0.9)
