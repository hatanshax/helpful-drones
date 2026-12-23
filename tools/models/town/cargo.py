"""What the drones let down: a parcel of relief goods, a box of medicine, a two-way radio. Their origin is the middle of the box."""

import numpy as np

import age
from kit import art
from kit import mesh as meshes
from kit.field import Field, half
from kit.field import box as block
from kit.mesh import box, curve, flip, lathe, move, tube
from kit.model import HERE, Model, turn
from kit.paint import Frame, face, rect
from pictures import Picture
from sheetmetal import add

SIZE = 1024
GREEN, INK, ORANGE = "#12804b", "#1f2123", "#d9480a"
BOTH = (HERE, flip("y"))
ENDS = (HERE, turn("z", 180))


def plump(hx, hy, hz, r, bulge):
    """A box whose faces swell, as a full bag does."""
    base = block(hx, hy, hz, r)

    def f(p):
        a, b, c = (np.clip(1 - (q / h) ** 2, 0, 1) for q, h in zip(p, (hx, hy, hz)))
        return base(p) - bulge * (b * c * (1 - a) + a * c * (1 - b) + a * b * (1 - c))

    return Field(f)


def band(shell, keep, thick=0.0026, faces=220, step=0.0016):
    """Webbing pulled tight around a shell, where `keep` is solid; only its outside."""
    solid = shell.grow(thick) & keep
    cut = meshes.cut(solid, faces, step, 0.3)
    out = np.abs(shell(cut.v[cut.t].mean(1).T.astype(np.float32))) < thick * 1.6
    return cut.only(out), solid


def cross(size, fill=GREEN, back=None):
    """The green cross of first aid."""
    p, k = Picture(size, size, 4000, back), size / 2
    a, b = 0.72 * k, 0.24 * k
    return p.area([(-a, -b), (-b, -b), (-b, -a), (b, -a), (b, -b), (a, -b), (a, b), (b, b), (b, a), (-b, a), (-b, b), (-a, b)], fill)


def upright(height, fill=INK):
    """Two arrows on a line: this way up."""
    p, h = Picture(height, height, 4000), height / 2
    for x in (-0.45 * h, 0.45 * h):
        p.area([(x - 0.34 * h, 0.30 * h), (x, 0.95 * h), (x + 0.34 * h, 0.30 * h)], fill)
        p.area([(x - 0.13 * h, -0.55 * h), (x + 0.13 * h, -0.55 * h), (x + 0.13 * h, 0.35 * h), (x - 0.13 * h, 0.35 * h)], fill)
    return p.area([(-0.92 * h, -0.92 * h), (0.92 * h, -0.92 * h), (0.92 * h, -0.72 * h), (-0.92 * h, -0.72 * h)], fill)


def parcel(m):
    n = m.node("relief")
    shell = plump(0.1715, 0.1215, 0.1070, 0.022, 0.0055).at(0, 0, -0.0075)
    n.solid("bag", "tarpaulin", shell, 620, step=0.003, reach=0.3, weight=1.2)
    slab = lambda x: half("x", x + 0.019) & half("x", x - 0.019, -1)
    web, solid = band(shell, slab(0.122))
    add(n, "strap", "web", web, *ENDS, field=solid, weight=0.9)
    top = 0.1055
    n.mesh("buckle", "charcoal", box(0.050, 0.066, 0.011, 0.003), *(q @ move(0.122, 0.052, top + 0.002) for q in ENDS))
    # A handle between the straps, a steel ring for the hook.
    path = curve([(-0.118, 0, top), (-0.085, 0, top + 0.004), (-0.045, 0, top + 0.0095), (0.045, 0, top + 0.0095), (0.085, 0, top + 0.004), (0.118, 0, top)], 13)
    strip = np.stack([path + [0, 0.0125, 0], path + [0, -0.0125, 0]])
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    n.mesh("handle", "web", meshes.sheet(strip[::-1], s[None], np.array([[0.0], [0.025]])))
    n.mesh("handle below", "web", meshes.sheet(strip - [0, 0, 0.0022], s[None], np.array([[0.0], [0.025]])), weight=0.4)
    a = np.linspace(0, 2 * np.pi, 15)[:-1]
    n.mesh("ring", "steel", tube(np.stack([0.017 * np.cos(a), 0.017 * np.sin(a), 0 * a], 1), 0.0024, 6, closed=True), move(0, 0, top + 0.0122))
    n.mesh("ring keeper", "web", box(0.012, 0.030, 0.0035, 0.001), move(0, 0, top + 0.0128))


def medicine(m):
    n = m.node("medicine")
    lower = block(0.1135, 0.0835, 0.0580, 0.012).at(0, 0, -0.022) - block(0.090, 0.060, 0.010, 0.004).at(0, 0, -0.084)
    n.solid("case", "white", lower, 420, step=0.0022, reach=0.2, weight=1.2)
    lid = block(0.1180, 0.0880, 0.0165, 0.009).at(0, 0, 0.0505)
    lid = lid.carve(block(0.080, 0.030, 0.012, 0.004).at(0, 0, 0.071), 0.003)
    n.solid("lid", "green", lid, 420, step=0.0022, reach=0.2, weight=1.1)
    latch = block(0.021, 0.0045, 0.019, 0.003) | block(0.021, 0.0065, 0.004, 0.002).at(0, 0.001, -0.015)
    n.solid("latch", "white", latch, 120, *(q @ move(x, 0.0865, 0.034) for q in BOTH for x in (-0.062, 0.062)), step=0.0012, reach=0.05)
    path = [(-0.074, 0, 0.060), (-0.070, 0, 0.071), (-0.058, 0, 0.0745), (0.058, 0, 0.0745), (0.070, 0, 0.071), (0.074, 0, 0.060)]
    n.mesh("grip", "charcoal", tube(path, 0.0052, 7))
    n.mesh("logger", "charcoal", box(0.046, 0.006, 0.026, 0.002), move(0.072, 0.0855, -0.052))
    foot = lathe([(0.009, 0), (0.008, 0.003), (0, 0.003)], 8)
    n.mesh("foot", "rubber", foot, *(turn("x", 180) @ move(x, y, 0.0772) for x in (-0.095, 0.095) for y in (-0.068, 0.068)))


def handset(m):
    n = m.node("handset")
    radio = block(0.0290, 0.0175, 0.0600, 0.0065).at(0, 0, 0.006)
    radio = radio.carve(block(0.0245, 0.004, 0.0290, 0.003).at(0, 0.0195, 0.030), 0.0012)
    radio = radio.carve(block(0.020, 0.010, 0.006, 0.003).at(-0.002, 0.018, 0.0665), 0.002)
    n.solid("radio", "yellow", radio, 420, step=0.0013, reach=0.2, weight=1.6)
    n.mesh("panel", "charcoal", box(0.0465, 0.0022, 0.0560, 0.0010), move(0, 0.0160, 0.030), weight=2.0)
    n.mesh("aerial", "rubber", lathe([(0.0075, 0), (0.0075, 0.007), (0.0056, 0.011), (0.0048, 0.030), (0.0036, 0.034), (0, 0.0345)], 9), move(0.0165, -0.002, 0.0650))
    n.mesh("knob", "charcoal", lathe([(0.0078, 0), (0.0074, 0.012), (0.006, 0.0135), (0, 0.0135)], 10), move(-0.0125, -0.002, 0.0650))
    n.mesh("key", "charcoal", box(0.004, 0.015, 0.034, 0.0012), move(0.0300, 0, 0.032))
    n.mesh("clip", "charcoal", box(0.016, 0.005, 0.052, 0.0015), move(0, -0.0205, 0.026))
    cup = plump(0.0475, 0.0325, 0.0405, 0.011, 0.0022).at(0, 0, -0.0582)
    room = block(0.0300, 0.0185, 0.05, 0.006).at(0, 0, 0.0)
    n.solid("pouch", "orange", cup.carve(room, 0.003), 460, step=0.0018, reach=0.2, weight=1.2)
    n.mesh("padding", "foam", box(0.076, 0.047, 0.004, 0.0015), move(0, 0, -0.0165), weight=0.6)
    # Two straps from the pouch over the shoulders of the radio, and a loop to let it down by.
    path = curve([(0.0490, 0, -0.050), (0.0485, 0, -0.018), (0.0370, 0, 0.022), (0.0310, 0, 0.055), (0.0245, 0, 0.0680), (0.010, 0, 0.0685)], 12)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    belt = meshes.sheet(np.stack([path - [0, 0.006, 0], path + [0, 0.006, 0]]), s[None], np.array([[0.0], [0.012]]), limit=70)
    n.mesh("belt", "web", belt, *ENDS)
    a = np.linspace(-0.35, np.pi + 0.35, 11)
    loop = np.stack([0.016 * np.cos(a), 0 * a - 0.0125, 0.0790 + 0.0165 * np.sin(a)], 1)
    n.mesh("loop", "cord", tube(loop, 0.0026, 6))


def above(x, y, z):
    """A drawing plane on top, read from the right-hand side."""
    return Frame((x, y, z), (1, 0, 0), (0, 1, 0))


def build():
    out = []
    for name, make in (("relief", parcel), ("medicine", medicine), ("handset", handset)):
        m = Model(name)
        make(m)
        out.append(m)
    return out


def paint(c):
    relief_paint(c)
    medicine_paint(c)
    handset_paint(c)
    c.weather(0.55)


def relief_paint(c):
    i = c.on("bag")
    p = c.at[i]
    # Orange below and at the ends, white lid; the stuff creases a little towards the straps.
    c.coat(i[p[:, 2] < 0.066], "orange")
    c.rough[i] = np.where(p[:, 2] < 0.066, 0.52, 0.50)
    c.groove(i, np.abs(p[:, 2] - 0.066), 0.0022, 0.0010, 0.5)
    c.groove(i, np.abs(p[:, 2] - 0.0715), 0.0012, 0.0004, 0.25)
    pull = np.exp(-np.abs(np.abs(p[:, 0]) - 0.122) / 0.03)
    c.high[i] += (0.0012 * pull * np.sin(p[:, 2] * 190 + 2.5 * np.sin(p[:, 1] * 60))).astype(np.float32)
    label = Picture(0.196, 0.118, 4000, "#eceae3")
    label.area([(-0.0965, -0.0575), (0.0965, -0.0575), (0.0965, 0.0575), (-0.0965, 0.0575)], None, INK, 0.0009)
    label.put(art.words("救援物資", 0.0245, INK, "tx"), -0.0255, 0.0270)
    label.put(art.words("RELIEF", 0.0205, ORANGE, "la", track=0.18), -0.0370, -0.0130)
    label.put(cross(0.036), 0.0680, 0.0275)
    label.put(upright(0.030), 0.0680, -0.0160)
    label.put(art.words("水無瀬町 災害対策本部", 0.0080, INK, "ja"), -0.0365, -0.0420)
    label.put(art.words("10 kg", 0.0095, INK, "la"), 0.0670, -0.0430)
    for side in ("+y", "-y"):
        y = 0.13 if side == "+y" else -0.13
        c.print(label, face(side, 0, y, -0.030), "bag", near=0.03, worn=0.10, rough=0.45, film=0.0002)
    for side, x in (("+x", 0.18), ("-x", -0.18)):
        f = face(side, x, 0, -0.030)
        c.print(art.stack(art.words("救援物資", 0.0230, "#f2efe8", "tx"), art.words("RELIEF", 0.0150, "#f2efe8", track=0.2), gap=0.010, align="m"), f, "bag", near=0.03, worn=0.12)
        c.fill(face(side, x, 0, -0.092), rect(0.19, 0.016, 0), (0.12, 0.02), "reflector", "bag", near=0.03)
    for what, x, y in ((art.words("救援物資", 0.0300, INK, "tx"), 0, 0.062), (art.words("RELIEF", 0.0250, ORANGE, track=0.15), 0.018, -0.062), (cross(0.044), -0.074, -0.062)):
        c.print(what, above(x, y, 0.11), "bag", near=0.03, worn=0.1)
    k = c.on("buckle")
    c.groove(k, np.abs(np.abs(c.at[k, 1]) - 0.052), 0.0022, 0.0020, 0.7)
    for x in (0.109, 0.135):
        c.groove(k, np.abs(np.abs(c.at[k, 0]) - x), 0.0016, 0.0014, 0.5)
    age.stain(c, i, "#6f6657", np.clip((-0.07 - p[:, 2]) / 0.05, 0, 1) * 0.35 * c.mid[i], 0.8)


def medicine_paint(c):
    i = c.on("case")
    c.groove(i, np.abs(c.at[i, 2] + 0.074), 0.0016, 0.0010, 0.4)
    for side, y in (("+y", 0.0835), ("-y", -0.0835)):
        at = face(side, 0, y, -0.026)
        label = Picture(0.150, 0.070, 4000)
        label.put(cross(0.046), -0.0480, 0.0080)
        label.put(art.words("医薬品", 0.0205, GREEN, "tx"), 0.0260, 0.0180)
        label.put(art.words("MEDICINE", 0.0112, GREEN, track=0.12), 0.0260, -0.0040)
        label.put(art.words("要冷蔵 2–8 ℃  取扱注意", 0.0052, INK, "ja"), -0.0150 if side == "+y" else 0.0050, -0.0260)
        c.print(label, at, "case", near=0.01, worn=0.08)
        c.fill(face(side, 0, y, 0.0275), rect(0.30, 0.0045, 0), (0.15, 0.004), "green", "case", near=0.01)
    for side, x in (("+x", 0.1135), ("-x", -0.1135)):
        c.print(cross(0.052), face(side, x, 0, -0.016), "case", near=0.01, worn=0.08)
        c.print(art.words("医薬品 MEDICINE", 0.0072, GREEN, "ja"), face(side, x, 0, -0.054), "case", near=0.01, worn=0.05)
        c.fill(face(side, x, 0, 0.0275), rect(0.30, 0.0045, 0), (0.15, 0.004), "green", "case", near=0.01)
    white = "#eef0ea"
    c.print(art.words("医薬品", 0.0215, white, "tx"), above(-0.055, 0.058, 0.067), "lid", near=0.01, worn=0.1)
    c.print(art.words("MEDICINE", 0.0125, white, track=0.1), above(0.050, 0.058, 0.067), "lid", near=0.01, worn=0.1)
    c.print(cross(0.036, white), above(-0.088, -0.057, 0.067), "lid", near=0.01, worn=0.1)
    c.print(upright(0.024, white), above(0.092, -0.057, 0.067), "lid", near=0.01, worn=0.1)
    f = face("+y", 0.072, 0.0885, -0.052)
    c.fill(f, rect(0.034, 0.016, 0.001), (0.03, 0.02), "germanium", "logger", near=0.004)
    screen = art.words("4.2 ℃", 0.0085, "#1b2416", "bd")
    c.print(screen, f, "logger", near=0.004, worn=0, film=0)


def handset_paint(c):
    f = face("+y", 0, 0.0175, 0.030)
    # Speaker, display, keys.
    c.holes(f, [(x, y) for x in np.arange(-0.0165, 0.0170, 0.0033) for y in np.arange(0.0025, 0.0250, 0.0033)], 0.0011, "panel", near=0.006, depth=0.0015)
    view = Picture(0.0400, 0.0125, 4000, "#93a07c")
    view.put(art.words("CH 01", 0.0062, "#20271a", "bd"), -0.0070, 0.0004).put(art.words("防災", 0.0046, "#20271a", "ja"), 0.0130, 0.0004)
    at = Frame((0, 0.0175, 0.0225), f.right, f.up)
    c.print(view, at, "panel", near=0.006, worn=0, film=0, rough=0.12)
    for x in (-0.0135, 0.0, 0.0135):
        g = Frame((-x, 0.0175, 0.0090), f.right, f.up)
        c.fill(g, rect(0.0100, 0.0060, 0.0015), (0.01, 0.01), "grey", "panel", near=0.006)
        c.outline(g, rect(0.0108, 0.0068, 0.0018), (0.01, 0.01), "panel", near=0.006, width=0.0006)
    c.print(art.words("MNS-21", 0.0034, "#cfd0cc"), Frame((0, 0.0175, 0.0140), f.right, f.up), "panel", near=0.006)
    k = c.on("key")
    c.coat(k[np.abs(c.at[k, 2] - 0.036) < 0.0115], "red")
    c.print(art.words("PTT", 0.0050, "#f3efe6"), face("+x", 0.032, 0, 0.036), "key", near=0.004)
    for side, y in (("+y", 0.0345), ("-y", -0.0345)):
        g = face(side, 0, y, -0.058)
        label = Picture(0.074, 0.046, 4000, "#eceae3")
        label.put(art.words("無線機", 0.0135, INK, "tx"), 0.0, 0.0125)
        label.put(art.words("TWO-WAY RADIO", 0.0050, INK, track=0.06), 0.0, -0.0025)
        label.put(art.words("赤いボタンを押して話す", 0.0044, "#b3150f", "ja"), 0.0, -0.0112)
        label.put(art.words("PRESS RED KEY TO TALK", 0.0027, "#b3150f", track=0.05), 0.0, -0.0178)
        c.print(label, g, "pouch", near=0.012, worn=0.08)
    i = c.on("pouch")
    c.groove(i, np.abs(c.at[i, 2] + 0.024), 0.0012, 0.0008, 0.4)
    c.groove(i, np.abs(c.at[i, 2] + 0.092), 0.0012, 0.0008, 0.4)
