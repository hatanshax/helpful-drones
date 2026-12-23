"""What all road vehicles share: how a body is cut and drawn, wheels, mirrors, wipers, plates, and how they are painted."""

from functools import cache

import numpy as np
from PIL import ImageDraw

import age
from kit import art
from kit import field as fields
from kit import mesh as meshes
from kit.field import Field, bar, half, lathe as revolved
from kit.field import box as block
from kit.mesh import aim, box, curve, fillet, flip, lathe, look, move, tube
from kit.model import HERE, turn
from kit.noise import cloud, speck
from kit.paint import Frame
from pictures import Picture
from sheetmetal import Hole, add, brink, drape, dressed, jamb, punch, sharpen, split, unfold, wells, whole

BOTH = (HERE, flip("y"))
LEFT = Frame((0.0, 0.0, 0.0), (-1.0, 0.0, 0.0), (0.0, 0.0, 1.0))  # seen from the left; its s runs aft
RIGHT = Frame((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0))


def side(*points, corner=0.0, near=2.0, frame=LEFT):
    """An outline on the left flank, given as (x, z)."""
    return Hole(frame, np.array(points, float) * [-1, 1], corner, near)


class Coach:
    """A body that is its own mirror image: the closed skin, room for the wheels, and openings for glass and lamps."""

    def __init__(self, shell, arches, inside, box):
        self.shell, self.arches, self.inside, self.box = shell, arches, inside, box
        self.room = wells(arches, inside) if arches else None
        self.skin = shell - self.room if arches else shell
        self.holes, self.deep = [], []  # flush, and with walls

    def body(self, node, faces, step=0.008, weight=1.0, floor=0.34, name="body", material="paint", kind="body", twin=True, depth=0.014):
        """The left half and its mirror image, painted once, or with `twin` off each side with paint of its own.

        What looks at the road is black and coarser."""
        poses = BOTH if twin else (HERE,)
        cut = meshes.cut(self.skin, faces, step, box=self.box, half=True)
        v = sharpen(cut.v, self.shell, self.room, step * 0.9) if self.arches else cut.v
        v[cut.v[:, 1] == 0, 1] = 0
        t = unfold(self.skin, v, cut.t)
        if not twin:
            v, t = whole(v, t)
        for h in [*self.holes, *(h for h, _ in self.deep)]:
            for g in (h,) if twin else h.pair:
                v, t = punch(v, t, self.skin, g)
        walls = [jamb(self.skin, brink(self.skin, v, t, h), depth) for h, _ in self.deep]
        cut = dressed(self.skin, v, t, step, half=twin)

        def under(p, n):
            out = (n[:, 2] < -0.70) & (p[:, 2] < floor)
            for x, z, r in self.arches:
                e = np.stack([p[:, 0] - x, p[:, 2] - z], 1)
                far = np.linalg.norm(e, axis=1)
                out |= (far < r + 0.002) & ((e * n[:, [0, 2]]).sum(1) < -0.72 * far)
                out |= (far < r) & (np.abs(np.abs(p[:, 1]) - self.inside) < 0.01)
            return out

        pan, skin = split(cut, under)
        add(node, name, kind, skin, *poses, field=self.skin, weight=weight, material=material)
        if len(pan.t):
            add(node, f"{name} pan", "under", pan, *poses, weight=0.30 * weight)
        for k, (wall, (_, both)) in enumerate(zip(walls, self.deep)):
            add(node, f"{name} jamb {k}", "plastic", wall, *(BOTH if both else (HERE,)), weight=0.7)

    def far(self, node, faces, panes, step=0.02, weight=0.30, cell=(0.50, 0.70)):
        """A coarse double for the distance: the closed skin with plain outlines cut out, and panes that fill them.

        `panes` are (name, kind, outline, on both sides); glass goes into the material of that name."""
        cut = meshes.cut(self.shell, faces, step, box=self.box, half=True)
        plain = [Hole(h.frame, h.points, 0, h.near) for _, _, h, _ in panes]
        v, t = cut.v, cut.t
        for h in plain:
            v, t = punch(v, t, self.shell, h)
        add(node, "body far", "body", dressed(self.shell, v, t, step, half=True), *BOTH, field=self.shell, weight=weight, material="paint")
        for (name, kind, _, both), h in zip(panes, plain):
            add(node, f"{name} far", kind, drape(self.shell, h, 0, cell), *(BOTH if both else (HERE,)), weight=weight, material="glass" if kind == "pane" else "atlas")

    def pane(self, node, name, kind, hole, lift=-0.006, cell=0.12, trim=0.004, both=True, weight=1.0, material="glass", field=None):
        add(node, name, kind, drape(field or self.skin, hole, lift, cell, trim), *(BOTH if both else (HERE,)), weight=weight, material=material)

    def strip(self, node, name, kind, frame, points, wide, lift=0.004, cell=0.12, both=False, weight=1.0, material="atlas", near=0.3):
        """A flat bar laid along the skin."""
        p = np.asarray(points, float)
        d = np.gradient(p, axis=0)
        n = np.stack([-d[:, 1], d[:, 0]], 1) / np.linalg.norm(d, axis=1)[:, None] * wide / 2
        self.pane(node, name, kind, Hole(frame, np.r_[p + n, (p - n)[::-1]], 0, near), lift, cell, 0, both, weight, material)


# Wheels -------------------------------------------------------------------------------------------------------------


def stand(x, y, r, sink=0.008):
    """Frames of a pair of wheels, z outwards and x up."""
    m = move(x, y, r - sink) @ aim("y")
    return m, turn("z", 180) @ move(-x, y, r - sink) @ aim("y")


def tyre(r, w, rim, sides=26, sink=0.008):
    h = w / 2
    p = [(rim + 0.004, -0.72 * h), ((r + rim) / 2, -h), (r - 0.012, -0.86 * h), (r, -0.60 * h), (r, 0.60 * h), (r - 0.012, 0.86 * h), (r - 0.36 * (r - rim), h), (rim + 0.012, 0.93 * h), (rim - 0.004, 0.70 * h)]
    m = lathe(p, sides, sharp=60)
    # It stands flat on the road and bulges a little there.
    low = np.clip((-m.v[:, 0] - (r - 0.05)) / 0.05, 0, 1)
    m.v[:, 2] *= 1 + 0.07 * low
    m.v[:, 0] = np.maximum(m.v[:, 0], -(r - sink))
    return m


def through(field):
    """A flat shape drawn at z = 0, carried through all heights."""
    return Field(lambda p: field(p * np.array([[1], [1], [0]], np.float32)))


def wheels(node, pairs, r, w, rim, style="cover", sides=26, weight=1.25, faces=330):
    """`pairs` are (x, half track). Styles: `cover` with spokes, `alloy`, `steel` with round holes."""
    poses = [p for x, y in pairs for p in stand(x, y, r)]
    node.mesh("tyre", "tyre", tyre(r, w, rim, sides), *poses, weight=weight)
    h = w / 2
    if style == "steel":
        dish = [(rim - 0.002, 0.72 * h), (rim - 0.012, 0.70 * h), (rim - 0.030, 0.20 * h), (rim * 0.80, 0.02 * h), (rim * 0.62, 0.34 * h), (rim * 0.45, 0.36 * h), (rim * 0.36, 0.22 * h), (rim * 0.33, 0.50 * h), (0, 0.56 * h)]
        node.mesh("rim", "rim", lathe(dish, sides - 4, sharp=35), *poses, weight=weight)
        return
    if style == "cover":
        outline = [(0, 0.30 * h), (rim * 0.99, 0.30 * h), (rim * 0.99, 0.74 * h), (rim * 0.90, 0.80 * h), (rim * 0.60, 0.88 * h), (rim * 0.24, 0.98 * h), (0, 1.00 * h)]
        disc = revolved(outline, r=0.003)
        gap = through(bar((rim * 0.46, 0, 0), (rim * 0.80, 0, 0), rim * 0.045, rim * 0.105)).meet(half("z", 0.46 * h, -1), 0.004).ring(8)
        solid = disc.carve(gap, 0.007)
    else:
        outline = [(0, 0.20 * h), (rim * 0.99, 0.20 * h), (rim * 0.99, 0.80 * h), (rim * 0.93, 0.82 * h), (rim * 0.88, 0.50 * h), (rim * 0.30, 0.80 * h), (rim * 0.22, 0.72 * h), (0, 0.72 * h)]
        disc = revolved(outline, r=0.003)
        gap = through(bar((rim * 0.46, 0, 0), (rim * 0.72, 0, 0), rim * 0.070, rim * 0.200)).meet(half("z", 0.24 * h, -1), 0.004).ring(5, 36)
        solid = disc.carve(gap, 0.010)
    cut = meshes.cut(solid, faces, 0.0035, 0.35)
    # Only what is seen from outside.
    flat, middle = meshes.flats(cut.v, cut.t)[0], cut.v[cut.t].mean(1)
    keep = (flat[:, 2] > -0.3) & ~((np.hypot(*middle[:, :2].T) > rim * 0.97) & (middle[:, 2] < 0.70 * h))
    add(node, "rim", "rim", cut.only(keep), *poses, field=solid, weight=weight * 1.1)


def far_wheels(node, pairs, r, w, out):
    """Plain drums whose faces show at `out` from the middle."""
    poses = [p for x, _ in pairs for p in stand(x, out - w, r)]
    drum = lathe([(r, 0), (r, w), (0, w)], 10, sharp=40)
    node.mesh("wheel far", "tyre", drum, *poses, weight=0.35)


def rubber(c, r, w, rim, name="tyre", maker="MINASE", size="155/65R14 75S"):
    """Tread, sidewall lettering, dried mud."""
    i = c.on(name)
    p = _local(c, i, name)
    a, d, y = np.arctan2(p[:, 1], p[:, 0]), np.hypot(p[:, 0], p[:, 1]), p[:, 2]
    tread = d > r - 0.010
    k = i[tread]
    for at in (-0.21 * w, 0.21 * w, 0.0):
        c.groove(k, y[tread] - at, 0.0080, 0.0060, 0.45)
    n = 62
    turns = a[tread] * n / (2 * np.pi) + np.abs(y[tread]) / w * 1.6
    block_ = np.abs(turns - np.round(turns)) * 2 * np.pi * r / n
    c.groove(k, np.where(np.abs(y[tread]) > 0.10 * w, block_, 1.0), 0.0045, 0.0040, 0.35)
    wall = i[~tread]
    dw, aw = d[~tread], a[~tread]
    for at in (rim + 0.016, r - 0.020):
        c.groove(wall, dw - at, 0.0020, 0.0008, 0.2)
    mid = (rim + r) / 2 + 0.004
    text = art.beside(art.words(maker, 0.018, "#3b3b3b", track=0.15), art.words(size, 0.010, "#383838", track=0.08), gap=0.06, align="m")
    for q in range(3):
        s = ((aw - q * 2.0944 + np.pi) % (2 * np.pi) - np.pi) * mid
        near = np.flatnonzero((np.abs(s) < text.size[0] / 2) & (np.abs(dw - mid) < text.size[1] / 2) & (y[~tread] > 0))
        c._ink(text, wall[near], -s[near], (dw - mid)[near], rough=0.75, film=0.0009, worn=0.0)


def _local(c, i, name):
    back = np.linalg.inv(c.pose(name)).astype(np.float32)
    return c.at[i] @ back[:3, :3].T + back[:3, 3]


def rims(c, rim, h, style, name="rim", holes=10, nuts=4):
    """Bolts, holes and brake dust."""
    f = Frame((0, 0, 0), (1, 0, 0), (0, 1, 0)).under(c.pose(name))
    i = c.on(name)
    p = _local(c, i, name)
    d = np.hypot(p[:, 0], p[:, 1])
    if style == "steel":
        c.holes(f, [(0.705 * rim * np.cos(t), 0.705 * rim * np.sin(t)) for t in np.arange(holes) * 2 * np.pi / holes], 0.085 * rim, name, depth=0.02, near=0.2)
        bolts = [(0.46 * rim * np.cos(t), 0.46 * rim * np.sin(t)) for t in np.arange(nuts) * 2 * np.pi / nuts + 0.4]
        for x, y in bolts:
            e = np.hypot(p[:, 0] - x, p[:, 1] - y)
            nut = i[e < 0.011]
            c.coat(nut, "steel")
            c.high[nut] += 0.006
        c.outline(f, lambda s, t: np.hypot(s, t) - 0.35 * rim, (rim, rim), name, width=0.003, near=0.2)
    else:
        low = p[:, 2] < (0.52 if style == "cover" else 0.30) * h
        c.coat(i[low], "under")
        c.outline(f, lambda s, t: np.hypot(s, t) - 0.21 * rim, (rim, rim), name, width=0.0022, near=0.2)
    dirt = 0.16 + 0.5 * np.clip((d / rim - 0.55) / 0.5, 0, 1) * cloud(c.at[i], 0.06, 4)
    age.stain(c, i, "#4b443b", dirt * 0.8, 0.85)


# Fittings -----------------------------------------------------------------------------------------------------------


def mirrors(node, at, kind="body", material="paint", size=(0.050, 0.105, 0.078), arm=(-0.02, -0.12, -0.045), faces=150):
    """Door mirrors: a shell about `at`, an arm that reaches from it to the door."""
    a, b, h = size
    shell = block(a, b, h, min(a, h) * 0.92)
    solid = shell.join(bar((0, 0, -0.2 * h), arm, 0.020, 0.030), 0.02) - half("x", -0.55 * a)
    here = [q @ move(*at) for q in BOTH]
    node.solid("mirror", kind, solid, faces, *here, step=0.004, reach=0.30, material=material, weight=1.1)
    glass = fillet([(-b * 0.86, -h * 0.80), (b * 0.86, -h * 0.80), (b * 0.86, h * 0.80), (-b * 0.86, h * 0.80)], 0.6 * h, 3)
    pane = meshes.plate(glass, 0, 0.004, axis="z").moved(look((-0.55 * a, 0, 0), (-1, 0, 0)))
    node.mesh("mirror glass", "mirror", pane.open((1, 0, 0)), *here)


def wipers(node, field, sweeps, lift=0.018):
    """`sweeps`: (pivot, tip) pairs, points near the glass; blades lie on it."""
    for k, (a, b) in enumerate(sweeps):
        a, b = np.array(a, float), np.array(b, float)
        s = np.linspace(0, 1, 5)[:, None]
        p = (a + (b - a) * s).T.astype(np.float32)
        p = fields.settle(field, p, 0.3, 6)
        n = fields.gradient(field, p)
        arm = (p + n * np.array([0.010, 0.030, 0.034, 0.030, 0.022])).T
        node.mesh(f"wiper arm {k}", "plastic", tube(arm[:4], [0.012, 0.009, 0.007, 0.006], 4, squash=0.6))
        far = (b - a) / np.linalg.norm(b - a)
        ends = np.stack([b - far * 0.30 * np.linalg.norm(b - a) * 1.5, b + far * 0.05]).T.astype(np.float32)
        ends = fields.settle(field, np.linspace(ends[:, 0], ends[:, 1], 4).T.astype(np.float32), 0.3, 6)
        blade = (ends + fields.gradient(field, ends) * 0.010).T
        node.mesh(f"wiper blade {k}", "plastic", tube(blade, 0.0085, 4, squash=1.0))


@cache
def licence(yellow=False, office="水無瀬", number="21", kana="ん", kind="580"):
    """A plate of an office that does not exist, with a kana that is never given out."""
    back, ink = ("#e6b81c", "#1b1b1b") if yellow else ("#e8e9e6", "#1c5a35")
    p = art.sheet(0.330, 0.165, back, 0.010, ink, 0.0018)
    art.write(p, f"{office}", 0.126, 0.050, 0.030, ink, "bd", "ms", track=0.1)
    art.write(p, kind, 0.232, 0.050, 0.030, ink, "la", "ms", track=0.1)
    art.write(p, kana, 0.034, 0.116, 0.030, ink, "bd", "ms")
    d = ImageDraw.Draw(p.image)
    k = art.PPM
    for x in (0.086, 0.137):
        d.ellipse(((x - 0.008) * k, 0.099 * k, (x + 0.008) * k, 0.115 * k), ink)
    d.rectangle((0.166 * k, 0.103 * k, 0.186 * k, 0.110 * k), ink)
    for q, x in zip(number, (0.222, 0.277)):
        art.write(p, q, x, 0.145, 0.078, ink, "la", "ms")
    for x in (0.080, 0.250):
        d.ellipse(((x - 0.005) * k, 0.011 * k, (x + 0.005) * k, 0.021 * k), "#8d8f90")
    return p


def plates(node, front, rear):
    """Frames whose z faces the viewer."""
    for name, at in (("plate front", front), ("plate rear", rear)):
        if at is not None:
            node.mesh(name, "white", box(0.330, 0.165, 0.006, 0.0015).open((0, 0, -1)), at, weight=1.3)


def lettered(c, **how):
    for name in ("plate front", "plate rear"):
        if any(p.name == name for p in c.parts):
            c.print(licence(**how), Frame((0, 0, 0.003), (1, 0, 0), (0, 1, 0)).under(c.pose(name)), name, worn=0.05)


# Paint --------------------------------------------------------------------------------------------------------------


def large(s, height, code, style="tx", track=0.0):
    """Words too big to be drawn at the kit's 4000 dots per metre."""
    k = 8 if height > 0.12 else 3
    p = Picture(1, 1, art.PPM / k)
    p.image = art.words(s, height / k, code, style, track=track).image
    return p


def lenses(c, *names):
    """Prisms behind the red covers of beacons, brighter where the lamps are."""
    i = c.on(*names)
    p = c.at[i]
    line_, row = 0.5 + 0.5 * np.sin(p[:, 1] * 260 + p[:, 0] * 260), 0.5 + 0.5 * np.sin(p[:, 2] * 230)
    c.rgb[i] = np.array([0.40, 0.006, 0.006], np.float32) * (0.45 + 0.75 * line_ * row)[:, None]
    c.high[i] = 0


def line(points):
    """Distance to an open line, for gaps between panels."""
    p = np.asarray(points, np.float32)

    def f(s, t):
        d = np.full(np.shape(s), 1e9, np.float32)
        for a, b in zip(p[:-1], p[1:]):
            e = b - a
            k = np.clip(((s - a[0]) * e[0] + (t - a[1]) * e[1]) / max(float(e @ e), 1e-12), 0, 1)
            d = np.minimum(d, np.hypot(s - a[0] - k * e[0], t - a[1] - k * e[1]))
        return d

    return f


def gap(c, frame, points, *names, width=0.0050, depth=0.0045, near=2.0, smooth=0, dark=0.86):
    """A panel gap along a line in a frame."""
    p = np.asarray(points, float)
    if smooth:
        p = curve(np.c_[p, np.zeros(len(p))], smooth)[:, :2]
    i, s, t = c._near(frame, names, np.abs(p).max(0) + 0.05, near)
    c.groove(i, line(p)(s, t), width, depth, dark)


def gaps(c, points, *names, **how):
    """The same on either flank, given as (x, z)."""
    for frame, s in ((LEFT, -1), (RIGHT, 1)):
        gap(c, frame, np.asarray(points, float) * [s, 1], *(names or ("body*",)), **how)


def seals(c, holes, *names, wide=0.016, kind="plastic"):
    """Black rubber around openings."""
    for h in holes:
        for g in h.grown(wide).pair:
            c.fill(g.frame, g.flat, g.reach, kind, *(names or ("body*",)), near=h.near)


def frit(c, hole, name, wide=0.030, kind="black"):
    """The printed border of bonded glass."""
    i, s, t = c._near(hole.frame, (name,), hole.reach, hole.near, -1)
    m = c._step(-(hole.flat(s, t) + wide))
    c.coat(i[m > 0], kind, m[m > 0])
    c.rough[i] = 0.05


def glazed(c, *names):
    """Glass stays smooth: no grain, no wear, and dust only as a thin film."""
    i = c.on(*names)
    c.high[i] = 0
    c.map.edge[i] = 0


def road(c, low=0.75, wheels_=(), strength=0.45, names=("body*",), code="#77705f"):
    """Film of the road on the lower body, thicker behind the wheels; thin dust on top."""
    i = c.on(*names)
    p = c.at[i]
    z = p[:, 2]
    h = np.clip(1 - (z - 0.15) / (low - 0.15), 0, 1)
    noise = 0.6 * cloud(p, 0.30, 61) + 0.4 * cloud(p, 0.06, 62)
    m = h**2.2 * (0.25 + 1.0 * noise)
    for x, r in wheels_:
        d = np.hypot((p[:, 0] - (x - 0.70 * r)) / (1.30 * r), (z - 0.26) / (1.15 * r))
        m += 0.55 * np.clip(1.2 - d, 0, 1) * (0.3 + noise)
    m += np.clip(speck(p, 0.008, 63) - 0.88, 0, 1) * 5 * h
    age.stain(c, i, code, np.clip(m, 0, 1) * strength, 0.80)
    up = np.clip(c.normal[i, 2], 0, 1)
    age.stain(c, i, "#8f897c", 0.055 * up * (0.5 + 0.7 * noise) + 0.015 * noise, 0.60)


def reflector(shape, bulbs, dark="#22262a", amber=None):
    """What one sees through a clear lamp cover: bright, softly fluted mirrors in a dark housing, and small bulbs."""
    (w, h), rim = np.abs(shape.points).max(0) * 2 + 0.03, 0.007
    a = Picture(w, h, 2000)
    a.area(shape.grown(0.004).points, dark)
    a.area(shape.grown(-rim).rim, "#8f979c")
    a.shade(lambda x, y: 0.92 + 0.05 * np.sin(x * 330) + 0.38 * np.sin(y * 26 + 1.1) + 0.12 * np.sin(x * 47 + y * 60))
    for x, y, r in bulbs:
        a.oval(x, y, r * 1.10, r * 1.02, "#3c4246").soft(0.0016)
        a.oval(x, y, r, r * 0.93, "#aab2b6")
        a.shade(lambda s, t: np.where(np.hypot(s - x, t - y) < r, 0.72 + 0.65 * np.clip((t - y) / r * 0.8 + 0.25 * np.sin(np.arctan2(t - y, s - x) * 9), -0.55, 0.75), 1))
        a.oval(x, y, r * 0.27, r * 0.27, "#4a4f52").oval(x, y, r * 0.17, r * 0.17, "#dfe3e2")
    if amber:
        a.area(amber, (178, 112, 52, 210))
    return a.soft(0.0011)


def red_lamp(width, height, bands=(), glow=()):
    """A tail lamp cover: `bands` are (low, high, colour), `glow` (x, y, size) where bulbs stand behind it."""
    b = Picture(width, height, 2000, (104, 9, 11, 255))
    for lo, hi, tone in bands:
        b.area([(-width, lo), (width, lo), (width, hi), (-width, hi)], tone)
    b.shade(lambda x, y: 0.86 + 0.07 * np.sin(x * 520) * np.sin(y * 520) + 0.10 * np.sin(y * 70) + sum(0.55 * np.exp(-(((x - s) / r) ** 2) - ((y - t) / r) ** 2) for s, t, r in glow))
    for lo, hi, _ in bands:
        for y in (lo, hi):
            b.line([(-width, y), (width, y)], (52, 7, 8, 255), 0.0035)
    return b.soft(0.0008)


def bars(c, name, pitch=0.030, uprights=()):
    """A black mesh of bars in an opening, with uprights at |y|."""
    i = c.on(name)
    z, y = c.at[i, 2], np.abs(c.at[i, 1])
    c.groove(i, np.abs(z / pitch - np.round(z / pitch)) * pitch, pitch * 0.53, 0.010, 0.75)
    for at in uprights:
        c.groove(i, np.abs(y - at), 0.006, 0.006, 0.6)


def indoors(c, names, at, daylight, seats=(), wheel=None, dash=None, size=(3.6, 0.80)):
    """What shows through the side windows, drawn as (x, z) about `at`: the windows opposite, seats, a steering wheel."""
    a = Picture(*size, 600, (17, 20, 21, 255))
    w = lambda points: [(at[0] - x, z - at[1]) for x, z in points]
    for outline, tone in daylight:
        a.area(w(outline), tone)
    a.soft(0.012)
    for x, z, tone in seats:
        a.area(w([(x + 0.16, z - 0.50), (x + 0.01, z - 0.08), (x - 0.04, z - 0.045), (x - 0.12, z - 0.045), (x - 0.16, z - 0.08), (x - 0.10, z - 0.50)]), tone)
        a.area(w([(x - 0.030, z - 0.03), (x - 0.055, z + 0.085), (x - 0.080, z + 0.110), (x - 0.135, z + 0.100), (x - 0.140, z - 0.03)]), tone)
    if wheel:
        a.oval(at[0] - wheel[0], wheel[1] - at[1], 0.035, 0.12, None, (14, 15, 16, 255), 0.018)
    if dash:
        a.area(w(dash), (22, 23, 24, 255))
    c.print(a.soft(0.007), Frame((at[0], 0.70, at[1]), LEFT.right, LEFT.up), *names, near=0.6, facing=-1, worn=0, film=0, rough=0.045)


def ahead(c, hole, name, seats=0.33, scale=1.0, light=(62, 68, 70, 255)):
    """The same behind the windscreen: the rear window's light, two seats, dashboard, wheel on the right, mirror, sticker."""
    k = scale
    a = Picture(1.46 * k, 1.04 * k, 700, (30, 34, 35, 255))
    put = lambda points, tone: a.area([(x * k, y * k) for x, y in points], tone)
    put([(-0.62, 0.42), (0.62, 0.42), (0.56, 0.10), (-0.56, 0.10)], light)
    a.soft(0.03)
    for y in (-seats / k, seats / k):
        put([(y - 0.19, -0.30), (y - 0.18, 0.02), (y - 0.10, 0.06), (y + 0.10, 0.06), (y + 0.18, 0.02), (y + 0.19, -0.30)], (26, 27, 28, 255))
        put([(y - 0.11, 0.08), (y - 0.09, 0.20), (y + 0.09, 0.20), (y + 0.11, 0.08)], (24, 25, 26, 255))
    a.oval(-seats, -0.16 * k, 0.17, 0.10, None, (15, 16, 17, 255), 0.022)
    put([(-0.72, -0.51), (0.72, -0.51), (0.66, -0.24), (0.20, -0.20), (-0.20, -0.20), (-0.66, -0.24)], (46, 47, 47, 255))
    a.soft(0.008)
    put([(-0.10, 0.315), (0.10, 0.315), (0.10, 0.375), (-0.10, 0.375)], (18, 19, 20, 255))
    put([(0.42, 0.33), (0.455, 0.33), (0.455, 0.37), (0.42, 0.37)], (170, 196, 206, 255))
    put([(-0.70, 0.36), (0.70, 0.36), (0.70, 0.50), (-0.70, 0.50)], (16, 30, 32, 150))
    c.print(a, hole.frame, name, near=0.6, facing=-1, worn=0, film=0, rough=0.045)


def heater(c, hole, name, wide, pitch=0.032):
    """Fine wires in the rear window."""
    i, s, t = c._near(hole.frame, (name,), hole.reach, 0.4, -1)
    c.groove(i, np.where(np.abs(s) < wide, np.abs(t / pitch - np.round(t / pitch)) * pitch, 1), 0.0016, 0, -0.5)


def finish(c, wheel, arches, style, low=0.75, **tyres):
    """Wheels, the far body's arches, glass that stays clean, weather and road."""
    r, w, rim = wheel
    rubber(c, r, w, rim, **tyres)
    rims(c, rim, w / 2, style)
    if any(p.name == "body far" for p in c.parts):
        _finish_far(c, w, rim, arches)
    glazed(c, "glass*", "headlamp*", "tail lamp*")
    c.weather(0.7)
    road(c, low, [(x, a) for x, _, a in arches])
    # The ledges around the glass are dull rubber; anything brighter flickers as a hairline from afar.
    i = c.on("* jamb *")
    c.rgb[i], c.rough[i] = 0.010, 0.94


def _finish_far(c, w, rim, arches):
    i = c.on("body far")
    p = c.at[i]
    for x, z, a in arches:
        c.coat(i[(np.hypot(p[:, 0] - x, p[:, 2] - z) < a) & (np.abs(p[:, 1]) > 0.5)], "under")
    c.coat(i[c.normal[i, 2] < -0.6], "under")
    i = c.on("wheel far")
    p = _local(c, i, "wheel far")
    d = np.hypot(p[:, 0], p[:, 1])
    c.coat(i[(d < rim) & (p[:, 2] > w - 0.01)], "rim")
    c.rgb[i[(d < rim * 0.72) & (d > rim * 0.55)]] *= 0.35
