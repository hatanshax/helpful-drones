"""A drinks machine, 1.00 wide, 0.74 deep, 1.84 high. Its lit front looks to the right (-y), as the site script sets it before a wall."""

import numpy as np

import age
from coach import large
from kit import art
from kit import gltf
from kit.mesh import box, lathe, look, move, plate
from kit.model import Model
from kit.paint import Frame, rect
from pictures import Picture

SIZE = 1024
FRONT = look((0, -0.300, 0), (0, -1, 0))  # x to the right, y up, z towards the customer
WINDOW, FLAP = (0.0, 1.325, 0.910, 0.720), (-0.070, 0.378, 0.640, 0.185)  # middle and size
BLUE, INK, WHITE = "#0f4c8f", "#1c1e20", "#f2f3f1"
MATERIALS = {"light_front": lambda key, texture: gltf.painted(key, [texture(f"vending_{k}.jpg") for k in ("color", "normal", "arm")], **gltf.glowing(texture("vending_color.jpg"), 0.9))}

# Name, colours of body and label, shape, warm or cold, price.
DRINKS = (
    ("みなせ茶", "#3f7a35", "#d9e6b8", "pet", 0, 150), ("みなせ茶", "#3f7a35", "#d9e6b8", "pet", 0, 150), ("瀬の水", "#bcd9ea", "#1f6fb4", "pet", 0, 110), ("ゆず", "#e8b92d", "#fff3c0", "pet", 0, 150),
    ("麦のお茶", "#8a4f22", "#f0d9a8", "pet", 0, 150), ("COLA", "#5a1512", "#d9211b", "pet", 0, 160), ("SODA", "#a9dce6", "#1a93b8", "pet", 0, 150), ("りんご", "#c73a2a", "#f7e2d0", "pet", 0, 150), ("ION", "#dfe6ea", "#1b56a8", "pet", 0, 160), ("SODA", "#c9e3a0", "#4e9a2d", "pet", 0, 150),
    ("朝汐", "#1a1c1f", "#c9a24a", "can", 0, 130), ("朝汐", "#7a4a26", "#ead9bb", "can", 0, 130), ("HAMA", "#12305e", "#e8e8e4", "can", 0, 130), ("COLA", "#c21d18", "#f4f1ea", "can", 0, 130), ("ぶどう", "#5a2f78", "#e6d5ef", "can", 0, 130), ("みかん", "#e88a1c", "#fff0d2", "can", 0, 130), ("SODA", "#2b8f5a", "#e6f3e6", "can", 0, 130), ("HAMA", "#a88b5a", "#24201a", "can", 0, 130), ("朝汐", "#b9bcbd", "#1a1c1f", "can", 0, 130), ("GINGER", "#c9a02c", "#2e4a2a", "can", 0, 130),
    ("朝汐", "#1a1c1f", "#c9a24a", "can", 1, 130), ("朝汐", "#7a4a26", "#ead9bb", "can", 1, 130), ("カフェオレ", "#c79a62", "#4a2a14", "can", 1, 130), ("ココア", "#5b2f1c", "#efd7b5", "can", 1, 130), ("コーン", "#e6b92e", "#3f7a35", "can", 1, 130), ("みなせ茶", "#4c7d2c", "#e6efc6", "can", 1, 130), ("紅茶", "#a33a1e", "#f3dcb0", "can", 1, 130), ("HAMA", "#12305e", "#e8e8e4", "can", 1, 130), ("しるこ", "#6b1f2a", "#f0d0c0", "can", 1, 130), ("ゆず", "#e8b92d", "#fff3c0", "can", 1, 130),
)


def build():
    m = Model("vending")
    n = m.node("vending")
    n.mesh("cabinet", "white", box(0.984, 0.660, 1.745, 0.008), move(0, 0.040, 0.9625), weight=0.8)
    n.mesh("plinth", "under", box(0.940, 0.640, 0.075, 0), move(0, 0.040, 0.0525), weight=0.5)
    foot = lathe([(0.028, 0), (0.028, 0.012), (0.012, 0.016), (0.012, 0.03)], 8)
    n.mesh("foot", "steel", foot, *(move(x, y, 0) for x in (-0.42, 0.42) for y in (-0.24, 0.32)), weight=0.6)
    hole = lambda at: [(at[0] + s * at[2] / 2, at[1] + t * at[3] / 2) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    door = plate([(-0.495, 0.085), (0.495, 0.085), (0.495, 1.838), (-0.495, 1.838)], 0, 0.062, holes=[hole(WINDOW), hole(FLAP)], bevel=0.006)
    n.mesh("door", "white", door, FRONT, weight=1.3)
    x, y, w, h = WINDOW
    n.mesh("display", "white light", box(w + 0.02, h + 0.02, 0.004, 0).open((0, 0, -1)), FRONT @ move(x, y, 0.018), weight=3.0, material="light_front")
    n.mesh("header", "white light", box(0.930, 0.105, 0.006, 0.002).open((0, 0, -1)), FRONT @ move(0, 1.765, 0.0645), weight=2.0, material="light_front")
    x, y, w, h = FLAP
    n.mesh("chute", "black", box(w + 0.02, h + 0.02, 0.004, 0).open((0, 0, -1)), FRONT @ move(x, y, 0.004), weight=0.6)
    tilt = np.eye(4)
    tilt[1:3, 1:3] = [[np.cos(0.16), -np.sin(0.16)], [np.sin(0.16), np.cos(0.16)]]
    n.mesh("flap", "charcoal", box(w - 0.012, h - 0.014, 0.008, 0.002), FRONT @ move(x, y, 0.030) @ tilt, weight=1.2)
    n.mesh("till", "steel", box(0.225, 0.330, 0.016, 0.005), FRONT @ move(0.352, 0.755, 0.068), weight=2.0)
    n.mesh("lock", "steel", lathe([(0.016, 0), (0.016, 0.010), (0.010, 0.012), (0, 0.012)], 10), FRONT @ move(0.455, 0.520, 0.062))
    n.mesh("lead", "cable", box(0.012, 0.012, 0.9, 0), move(0.30, 0.376, 0.50), weight=0.5)
    return [m]


def paint(c):
    at = lambda x, y, z=0.062: Frame((x, y, z), (1, 0, 0), (0, 1, 0)).under(FRONT)
    i = c.on("door", "cabinet")
    age.stain(c, i, "#e4e6e6", np.ones(len(i), np.float32), 0.30)
    age.stain(c, i, BLUE, c._step(c.at[i, 2] - 0.245), 0.30)
    c.fill(at(0, 1.325), rect(0.955, 0.765, 0.012), (0.5, 0.4), "charcoal", "door", near=0.008)
    x, y, *_ = WINDOW
    c.print(display(), at(x, y, 0.020), "display", near=0.01, worn=0, film=0, rough=0.12)
    head = Picture(0.930, 0.105, 2600, BLUE)
    head.area([(-0.465, -0.0525), (0.465, -0.0525), (0.465, -0.036), (-0.465, -0.036)], "#38a3dc")
    head.put(art.words("MINASE DRINKS", 0.044, WHITE, "bd", 0.10), -0.115, 0.010).put(art.words("つめた〜い  あったか〜い", 0.017, WHITE, "ja", 0.05), 0.305, 0.010)
    c.print(head, at(0, 1.765, 0.0675), "header", near=0.006, worn=0, film=0, rough=0.2)
    poster(c, at)
    till(c, at)
    c.print(art.words("取出口  押してください PUSH", 0.012, WHITE, "ja"), Frame((FLAP[0], FLAP[1] + 0.050, 0.034), (1, 0, 0), (0, 1, 0)).under(FRONT), "flap", near=0.02, facing=0.2)
    c.vents(at(-0.070, 0.180), 0.700, 0.080, 9, "door", near=0.01, depth=0.004)
    for side, s in (((1, 0, 0), 1), ((-1, 0, 0), -1)):
        f = Frame((s * 0.492, 0.04, 1.12), (0, s, 0), (0, 0, 1))
        c.print(large("MINASE", 0.084, BLUE, "bd", 0.12), f, "cabinet", near=0.01, worn=0.03)
        c.print(large("DRINKS", 0.042, "#38a3dc", "bd", 0.30), Frame((s * 0.492, 0.04, 1.040), f.right, f.up), "cabinet", near=0.01, worn=0.03)
    c.vents(Frame((0, 0.370, 0.42), (-1, 0, 0), (0, 0, 1)), 0.80, 0.46, 16, "cabinet", near=0.01, depth=0.004)
    c.weather(0.6)
    # Salt air: rust at the foot, runs from the edges, dust on top.
    age.rust(c, c.on("door", "cabinet"), 0.10, 0.05, edge=0.45)
    low = c.on("door", "cabinet", "plinth")
    age.spatter(c, low, 0.34, "#7a705e", 0.5)
    age.runs(c, i, age.SOOT, 0.03, 0.5, 0.25, 0.22)
    age.film(c, c.on("cabinet"), "#837c6d", 0.35, up=0.9)
    glow = c.on("display", "header")
    c.high[glow] = 0


def display():
    """Three shelves of dummies behind the window, each with its price and a button."""
    w, h = 0.910, 0.720
    p = Picture(w, h, 2000, "#e9edf0")
    row = h / 3
    for r in range(3):
        top = h / 2 - r * row
        p.area([(-w / 2, top), (w / 2, top), (w / 2, top - 0.010), (-w / 2, top - 0.010)], "#fbfcfc")
        p.area([(-w / 2, top - row + 0.052), (w / 2, top - row + 0.052), (w / 2, top - row), (-w / 2, top - row)], "#c9ced2")
    p.soft(0.004)
    for k, (name, body, label, shape, warm, price) in enumerate(DRINKS):
        r, q = divmod(k, 10)
        x, foot = -w / 2 + 0.051 + 0.0898 * q, h / 2 - (r + 1) * row + 0.052
        _bottle(p, x, foot, body, label, shape, name)
        p.area([(x - 0.036, foot - 0.004), (x + 0.036, foot - 0.004), (x + 0.036, foot - 0.020), (x - 0.036, foot - 0.020)], "#c4231c" if warm else "#1b6fc0")
        p.put(art.words("あったか" if warm else "つめたい", 0.0085, WHITE, "ja"), x, foot - 0.012)
        p.area([(x - 0.036, foot - 0.023), (x + 0.036, foot - 0.023), (x + 0.036, foot - 0.047), (x - 0.036, foot - 0.047)], "#f7f8f7")
        p.put(art.words(str(price), 0.0115, INK, "bd"), x - 0.014, foot - 0.035)
        p.oval(x + 0.021, foot - 0.035, 0.0105, 0.0085, "#3aa35c" if k not in (7, 23) else "#c4231c", "#7d868b", 0.0012)
    return p.shade(lambda x, y: 0.90 + 0.10 * np.cos(x * 6))


def _bottle(p, x, foot, body, label, shape, name):
    """A can or a bottle with light from both sides."""
    if shape == "can":
        w, h = 0.0255, 0.118
        p.area([(x - w, foot + 0.004), (x + w, foot + 0.004), (x + w, foot + h - 0.008), (x + w * 0.86, foot + h), (x - w * 0.86, foot + h), (x - w, foot + h - 0.008)], body)
        p.area([(x - w * 0.86, foot + h - 0.003), (x + w * 0.86, foot + h - 0.003), (x + w * 0.84, foot + h + 0.002), (x - w * 0.84, foot + h + 0.002)], "#b9bec1")
        p.area([(x - w, foot + 0.030), (x + w, foot + 0.030), (x + w, foot + 0.086), (x - w, foot + 0.086)], label)
        lo, hi, mark = 0.030, 0.086, body
    else:
        w, h = 0.0300, 0.176
        p.area([(x - w, foot), (x + w, foot), (x + w, foot + 0.120), (x + w * 0.42, foot + 0.158), (x - w * 0.42, foot + 0.158), (x - w, foot + 0.120)], body)
        p.area([(x - w * 0.46, foot + 0.158), (x + w * 0.46, foot + 0.158), (x + w * 0.46, foot + h), (x - w * 0.46, foot + h)], "#eef0ee")
        p.area([(x - w, foot + 0.036), (x + w, foot + 0.036), (x + w, foot + 0.108), (x - w, foot + 0.108)], label)
        lo, hi, mark = 0.036, 0.108, body
    size = min(0.0125, 0.040 / max(len(name), 1) * (1.0 if name.isascii() is False else 1.25))
    text = art.words(name, size, mark, "bd" if name.isascii() else "ja")
    p.put(text, x, foot + (lo + hi) / 2 + 0.006)
    p.area([(x - 0.012, foot + lo + 0.010), (x + 0.012, foot + lo + 0.010), (x + 0.012, foot + lo + 0.013), (x - 0.012, foot + lo + 0.013)], mark)
    # Round: dark towards the edges, one bright line.
    p.shade(lambda s, t: np.where((np.abs(s - x) <= w * 1.02) & (t > foot) & (t < foot + h), 1.08 - 0.42 * (np.abs(s - x) / w) ** 2.4 + 0.30 * np.exp(-(((s - x + 0.45 * w) / (0.10 * w)) ** 2)), 1))


def poster(c, at):
    """This one gives its drinks away when disaster strikes."""
    p = Picture(0.560, 0.330, 2000, "#f0f1ee")
    p.area([(-0.28, 0.080), (0.28, 0.080), (0.28, 0.165), (-0.28, 0.165)], "#d9480a")
    p.put(art.words("災害対応自動販売機", 0.0400, WHITE, "tx"), 0, 0.122)
    p.put(art.words("非常時は 無料で 飲み物を提供します", 0.0170, INK, "ja"), 0, 0.046).put(art.words("FREE DRINKS IN AN EMERGENCY", 0.0125, INK, "bd", 0.06), 0, 0.016)
    p.area([(-0.25, -0.145), (0.25, -0.145), (0.25, -0.020), (-0.25, -0.020)], "#cfe0ea")
    p.put(art.words("住所  水無瀬町 浜町 2 丁目", 0.0150, INK, "ja"), -0.055, -0.052).put(art.words("津波のときは 高台へ", 0.0240, "#0f4c8f", "tx"), 0, -0.105)
    c.print(p, at(-0.145, 0.715), "door", near=0.01, worn=0.06, rough=0.4)


def till(c, at):
    """Display, slots for notes and coins, the return lever."""
    f = lambda x, y: at(0.352 + x, 0.755 + y, 0.076)
    view = Picture(0.120, 0.036, 3000, "#1a0d0b")
    c.print(view.put(art.words("- - -", 0.016, "#ff5a2a", "bd"), 0.0, 0.0), f(0, 0.125), "till", near=0.01, worn=0, film=0, rough=0.1)
    c.fill(f(-0.020, 0.062), rect(0.112, 0.030, 0.004), (0.08, 0.03), "charcoal", "till", near=0.01)
    c.fill(f(-0.020, 0.062), rect(0.080, 0.006, 0.002), (0.08, 0.03), "black", "till", near=0.01)
    c.press(f(-0.020, 0.062), rect(0.080, 0.006, 0.002), (0.08, 0.03), "till", near=0.01, depth=0.006)
    c.fill(f(0.064, 0.058), rect(0.036, 0.050, 0.010), (0.03, 0.04), "charcoal", "till", near=0.01)
    c.fill(f(0.064, 0.058), rect(0.005, 0.030, 0.002), (0.03, 0.04), "black", "till", near=0.01)
    c.fill(f(0.064, -0.010), rect(0.030, 0.030, 0.015), (0.03, 0.03), "red", "till", near=0.01)
    c.fill(f(-0.010, -0.100), rect(0.090, 0.070, 0.010), (0.06, 0.05), "black", "till", near=0.01)
    c.press(f(-0.010, -0.100), rect(0.090, 0.070, 0.010), (0.06, 0.05), "till", near=0.01, depth=0.010, soft=0.004)
    for s, x, y in (("紙幣", -0.020, 0.088), ("硬貨", 0.064, 0.092), ("返却", 0.064, 0.012), ("つり銭", -0.010, -0.052)):
        c.print(art.words(s, 0.0095, INK, "ja"), f(x, y), "till", near=0.01)
