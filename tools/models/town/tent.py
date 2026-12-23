"""The command post's frame tent, 5.40 x 3.60, eaves at 2.40: open in front (+x) and on the left, walls behind and on the right."""

import numpy as np

import age
from coach import large
from kit.mesh import behind, box, lathe, merge, move, sheet, tube
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame, face
from sheetmetal import add

SIZE = 1024
LONG, WIDE, EAVES, RIDGE, SKIRT = 2.70, 1.80, 2.40, 3.22, 0.30
BLUE, WHITE = "#1c4f9c", "#e9ebea"
FRAMES = (-2.62, 0.0, 2.62)


def roof_at(x, y):
    """The canvas hangs a little between the frames."""
    b = np.abs(y) / WIDE
    sag = 0.045 * np.sin(np.pi * np.clip(b, 0, 1)) ** 0.8 * np.sin(np.pi * np.clip(np.abs(x) / 2.62, 0, 1)) ** 2
    return RIDGE + (EAVES - RIDGE) * b - sag


def cloth(n, name, p, u, v, weight=1.0, back=0.25):
    """Canvas with two sides; `p` is a grid of points whose u x v faces outwards."""
    m = sheet(p, u, v, limit=60)
    add(n, name, "tarpaulin", m, weight=weight)
    add(n, f"{name} inside", "tarpaulin", behind(m, 0.004), weight=back)


def build():
    m = Model("tent")
    n = m.node("tent")
    canvas(n)
    frame(n)
    n.mesh("lamp", "white light", box(1.20, 0.055, 0.030, 0), move(0.0, 0, 2.335), material="light_lamp")
    n.mesh("lamp case", "grey", box(1.24, 0.075, 0.030, 0.004), move(0.0, 0, 2.363))
    bag = box(0.36, 0.22, 0.13, 0.045, 2)
    n.mesh("sandbag", "cloth", bag, *(move(x + a, y, z) @ turn("z", r) for x, y in ((-2.62, 1.74), (2.62, 1.74), (-2.62, -1.66), (2.62, -1.74)) for a, z, r in ((0.10, 0.075, 8), (-0.08, 0.185, 80))))
    return [m]


def canvas(n):
    # The roof reaches a little beyond the skirts, or the sun would draw its edge on the walls.
    x, b = np.linspace(-LONG - 0.02, LONG + 0.02, 13), np.linspace(0, 1.012, 6)
    slope = np.hypot(WIDE, RIDGE - EAVES)
    for name, s in (("left", 1), ("right", -1)):
        gx, gb = np.meshgrid(x[::s], b[::-1])
        y = s * WIDE * gb
        # Drawn as someone sees it who stands beside the tent: u to the right, v up the slope.
        p = np.stack([gx, y, roof_at(gx, y)], 2)[:, ::-1]
        u = (np.arange(13) * 2 * LONG / 12)[None]
        cloth(n, f"roof {name}", p, u, ((1 - gb) * slope)[:, ::-1], 0.62, 0.16)
        wave = lambda q: 0.012 * np.sin(q * 5.1 + s) + 0.006 * np.sin(q * 13.0)
        q = np.linspace(-LONG, LONG, 17)[:: -s]
        edge = lambda z, k: np.stack([q, s * (WIDE + 0.004 + k * (0.012 + wave(q))), np.full(17, z)], 1)
        cloth(n, f"skirt {name}", np.stack([edge(EAVES - SKIRT, 1), edge(EAVES - 0.003, 0)]), np.linspace(0, 2 * LONG, 17)[None], np.array([[0], [SKIRT]]), 1.7, 0.3)
    for name, s in (("front", 1), ("back", -1)):
        q = np.linspace(-WIDE, WIDE, 11) * s
        low = np.stack([np.full(11, s * LONG), q, np.full(11, EAVES)], 1)
        high = np.stack([np.full(11, s * LONG), q, roof_at(np.full(11, LONG), q) - 0.002], 1)
        u = np.linspace(0, 2 * WIDE, 11)[None]
        cloth(n, f"gable {name}", np.stack([low, high]), u, np.stack([0 * q, high[:, 2] - EAVES]), 0.8, 0.2)
        swing = np.stack([s * (LONG + 0.012 + 0.012 * np.sin(q * 5.7)), q, np.full(11, EAVES - SKIRT)], 1)
        cloth(n, f"skirt {name}", np.stack([swing, low]), u, np.array([[0], [SKIRT]]), 1.7, 0.3)
    # Walls, hung from the eaves and pegged down in folds.
    z = np.array([0.02, 0.45, 1.2, EAVES - 0.04])
    for name, span, place in (("wall back", 1.76, lambda q, k: np.stack([-2.665 + k, -q], 1)), ("wall right", 2.64, lambda q, k: np.stack([q, -1.785 - k], 1))):
        q = np.linspace(-span, span, 31)
        fold = 0.030 * np.sin(q * 6.3) + 0.014 * np.sin(q * 15.1 + 1)
        loose = np.array([1.0, 0.8, 0.55, 0.1])
        p = np.stack([np.c_[place(q, fold * f), np.full(31, h)] for h, f in zip(z, loose)])
        cloth(n, name, p, np.linspace(0, 2 * span, 31)[None], z[:, None], 0.45, 0.28)


def frame(n):
    pipe = lambda a, b, r=0.024: tube([a, b], r, 7, caps=False)
    legs = [pipe((x, s * 1.74, 0.01), (x, s * 1.74, 2.375)) for x in FRAMES for s in (1, -1)]
    beams = [pipe((-2.64, s * 1.74, 2.37), (2.64, s * 1.74, 2.37)) for s in (1, -1)] + [pipe((-2.64, 0, 3.165), (2.64, 0, 3.165))]
    for x in FRAMES:
        beams += [pipe((x, -1.74, 2.37), (x, 1.74, 2.37)), pipe((x, 0, 2.37), (x, 0, 3.165)), *(pipe((x, s * 1.74, 2.37), (x, 0, 3.165)) for s in (1, -1))]
        beams += [pipe((x, s * 1.74, 1.95), (x, s * 1.30, 2.37), 0.015) for s in (1, -1)]
    for x, way in ((-2.62, 1), (2.62, -1)):
        beams += [pipe((x, s * 1.74, 1.95), (x + way * 0.42, s * 1.74, 2.37), 0.015) for s in (1, -1)]
    n.mesh("legs", "galvanised", merge(legs), weight=0.8)
    n.mesh("beams", "galvanised", merge(beams), weight=0.35)
    sock = lathe([(0.034, 0), (0.034, 0.10), (0.026, 0.10)], 8)
    n.mesh("socket", "yellow", sock, *(move(x, s * 1.74, 2.29) for x in FRAMES for s in (1, -1)), weight=0.6)
    n.mesh("foot", "galvanised", box(0.14, 0.14, 0.008, 0), *(move(x, s * 1.74, 0.004) for x in FRAMES for s in (1, -1)), weight=0.6)


def paint(c):
    cloths = c.on("roof*", "gable*", "wall*", "skirt*")
    age.stain(c, cloths, WHITE, np.ones(len(cloths), np.float32), 0.52)
    p = c.at[cloths]
    # Light comes through the canvas: what is seen from inside is a little warmer and duller.
    skirt = c.on("skirt*")
    age.stain(c, skirt, BLUE, np.ones(len(skirt), np.float32), 0.52)
    wall = c.on("wall*")
    age.stain(c, wall, BLUE, c._step(c.at[wall, 2] - 0.62), 0.52)
    age.stain(c, wall, BLUE, c._step(np.abs(c.at[wall, 2] - 0.72) - 0.030), 0.52)
    ridge = c.on("roof*")
    age.stain(c, ridge, BLUE, c._step(1.62 - np.abs(c.at[ridge, 1])), 0.52)
    # Seams, eyelets, creases.
    x, y, z = p.T
    for at in (-1.80, -0.90, 0.0, 0.90, 1.80):
        c.groove(cloths, np.where(np.abs(y) < 1.79, np.abs(x - at), 1), 0.010, 0.0012, 0.12)
    c.groove(skirt, np.abs(c.at[skirt, 2] - 2.125), 0.006, 0.0010, 0.25)
    fold = cloud(p * np.array([1.0, 1.0, 0.30], np.float32), 0.34, 41)
    c.high[cloths] += (0.011 * (fold - 0.5) + 0.0010 * (cloud(p, 0.06, 42) - 0.5)).astype(np.float32)
    lettering(c)
    age.film(c, cloths, "#8a8578", 0.16, 43, up=0.4)
    age.runs(c, cloths, "#6d695f", 0.05, 0.9, 0.25, 0.20, 44)
    foot = np.clip((0.40 - c.at[wall, 2]) / 0.40, 0, 1) ** 1.6
    age.stain(c, wall, "#76674f", foot * (0.25 + 0.6 * cloud(c.at[wall], 0.07, 45)), 0.9)
    bags = c.on("sandbag")
    age.stain(c, bags, "#5f6b45", np.ones(len(bags), np.float32) * 0.8, 0.95)
    c.weather(0.5)


def lettering(c):
    text = "#f0f2f1"
    title = lambda h: large("現地指揮所", h, text, track=0.18)
    for name, f in (("left", face("+y", 0, WIDE, 2.262)), ("right", face("-y", 0, -WIDE, 2.262)), ("front", face("+x", LONG, 0, 2.262)), ("back", face("-x", -LONG, 0, 2.262))):
        at = lambda s: Frame(tuple(np.array(f.at, float) + s * np.array(f.right, float)), f.right, f.up)
        wide = name in ("left", "right")
        c.print(title(0.165), at(-0.55 if wide else 0.0), f"skirt {name}", near=0.1, worn=0.03)
        if wide:
            c.print(large("水無瀬町 災害対策本部", 0.085, text, "ja", 0.05), at(1.15), f"skirt {name}", near=0.1, worn=0.03)
            c.print(large("ON-SCENE COMMAND", 0.060, text, "bd", 0.08), at(-1.95), f"skirt {name}", near=0.1, worn=0.03)
    # Large on the roof, for whoever looks down.
    for name, s in (("left", 1), ("right", -1)):
        up = np.array([0, -s * WIDE, RIDGE - EAVES]) / np.hypot(WIDE, RIDGE - EAVES)
        c.print(large("現地指揮所", 0.60, BLUE, track=0.12), Frame((0, s * 0.80, 2.84), (-s, 0, 0), tuple(up)), f"roof {name}", near=0.15, worn=0.03)
    c.print(large("水無瀬町", 0.26, BLUE, track=0.15), face("-y", 0.9, -1.80, 1.55), "wall right", near=0.1, worn=0.03)
