"""Low table, bedding and sofa, as they show when a house has lost its walls. The sofa faces +x."""

import numpy as np

import age
from kit.field import box as block
from kit.mesh import box, fillet, lathe, loft, move, plate
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame
from photo import clad

SIZE = 1024


def build():
    return [table(), futon(), sofa()]


def paint(c):
    table_paint(c)
    futon_paint(c)
    sofa_paint(c)
    c.weather(0.6)
    dust(c, "bed", "quilt", "pillow", "sofa")
    dust(c, "table*", amount=0.22)


def dust(c, *names, amount=0.40):
    """Plaster from the ceiling lies on everything."""
    age.film(c, c.on(*names), "#b7b0a2", amount, up=0.85)


# Low table, 1.05 x 0.70 x 0.36 ------------------------------------------------------------------------------------------


def table():
    m = Model("table_low")
    n = m.node("table_low")
    top = fillet([(-0.350, -0.525), (0.350, -0.525), (0.350, 0.525), (-0.350, 0.525)], 0.055, 3)
    n.mesh("table top", "wood", plate(top, 0.328, 0.360, bevel=0.006), weight=1.2)
    n.mesh("table apron", "wood", box(0.560, 0.900, 0.060, 0.003).open((0, 0, 1)), move(0, 0, 0.300))
    leg = loft([[(-a, -a, z), (a, -a, z), (a, a, z), (-a, a, z)] for a, z in ((0.018, 0.0), (0.027, 0.328))], limit=30)
    n.mesh("table leg", "wood", leg, *[move(x, y, 0) for x in (-0.285, 0.285) for y in (-0.455, 0.455)])
    return m


def table_paint(c):
    i = c.on("table *")
    clad(c, i, "hinoki_planks", 1.3, 0.0002, "box", quarters=1, tone="#5a331d", keep=0.8, rough=-0.25)
    ring = c.on("table top")
    for x, y in ((0.12, 0.22), (-0.10, -0.05)):
        c.tint(Frame((x, y, 0.360), (1, 0, 0), (0, 1, 0)), lambda s, t: np.abs(np.hypot(s, t) - 0.036) - 0.0022, (0.05, 0.05), "#8a6a50", "table top", near=0.01)
    c.rough[ring] = np.clip(c.rough[ring], 0.25, 0.6)


# Bedding, 2.05 x 1.35 ----------------------------------------------------------------------------------------------------


def futon():
    m = Model("futon")
    n = m.node("futon")
    a = np.linspace(-1, 1, 9)
    rng = np.random.default_rng(2)
    rings = []
    for x in np.r_[-1.000, -0.975, np.linspace(-0.85, 0.85, 6), 0.975, 1.000]:
        low = 0.35 if abs(x) > 0.99 else 1.0
        h = 0.095 * low * (1 + rng.normal(0, 0.06, 9)) * np.clip(1.25 - a**6, 0, 1)
        top = [(x, 0.490 * s, max(z, 0.02)) for s, z in zip(a, h)]
        rings.append([(x, -0.500, 0.004), *[(x, 0.500, 0.004)], *top[::-1]])
    n.mesh("bed", "cloth", loft(rings, limit=60))
    # The quilt has been thrown back and hangs over one side.
    x, y = np.linspace(-0.55, 0.92, 12), np.linspace(-0.82, 0.40, 13)
    rows = []
    for u in x:
        q = np.stack([np.full(13, u), y, 0 * y], 1).astype(np.float32)
        fold = 0.085 * cloud(q * np.float32([1, 0.45, 1]), 0.42, 5) + 0.045 * cloud(q, 0.16, 6)
        under = 0.095 * np.clip((y + 0.56) / 0.12, 0, 1)
        side = np.clip(np.minimum(y - y[0], y[-1] - y) / 0.05, 0, 1) ** 0.5 * np.clip(min(u - x[0], x[-1] - u) / 0.05 + 0.35, 0, 1)
        z = under + 0.012 + side * (0.030 + fold)
        shift = 0.05 * np.sin(u * 4.0) + 0.03 * np.sin(u * 11)
        rows.append([(u + 0.04 * np.sin(v * 5), v + shift, h) for v, h in zip(y, z)] + [(u, y[-1] + shift, 0.090), (u, y[0] + shift, 0.004)])
    n.mesh("quilt", "cloth", loft([r[::-1] for r in rows], limit=70), weight=1.1)
    ring = lambda f, z: [(0.155 * f * sx, 0.255 * f * sy, z) for sx, sy in ((-1, -0.7), (-0.75, -1), (0, -1.03), (0.75, -1), (1, -0.7), (1.02, 0), (1, 0.7), (0.75, 1), (0, 1.03), (-0.75, 1), (-1, 0.7), (-1.02, 0))]
    n.mesh("pillow", "cloth", loft([ring(0.86, 0.0), ring(1.0, 0.040), ring(0.82, 0.085), ring(0.40, 0.102)], limit=70), move(-0.78, 0.06, 0.088) @ turn("z", 11))
    return m


def futon_paint(c):
    i = c.on("bed", "pillow")
    clad(c, i, "rough_linen", 0.5, 0.0006, "box", tone="#d5d0c4", keep=0.6)
    age.stain(c, i, "#a9997a", np.clip(cloud(c.at[i], 0.25, 12) * 2.2 - 1.3, 0, 1) * 0.5, 0.95)
    k = c.on("pillow")
    stripe = np.abs((c.at[k, 1] / 0.030) % 1 - 0.5) * 0.030 - 0.0035
    age.stain(c, k, "#5b7391", c._step(stripe) * 0.8, 0.95)
    # Quilt: indigo with flowers.
    i = c.on("quilt")
    clad(c, i, "rough_linen", 0.5, 0.0006, "box", tone="#2c3f63", keep=0.6)
    u, v = c.at[i, 0] + 0.02 * np.sin(c.at[i, 1] * 9), c.at[i, 1]
    row = np.round(v / 0.105)
    s, t = u / 0.121 + 0.5 * (row % 2), v / 0.105
    dx, dy = (s - np.round(s)) * 0.121, (t - np.round(t)) * 0.105
    r, a = np.hypot(dx, dy), np.arctan2(dy, dx)
    petal = c._step(r - 0.034 * (0.72 + 0.28 * np.cos(5 * a + np.round(s) * 1.7)))
    tone = (np.round(s) + row) % 3
    for k, code in enumerate(("#c98b93", "#dcd6c6", "#c9a657")):
        age.stain(c, i, code, petal * (tone == k) * 0.92, 0.95)
    age.stain(c, i, "#7a3b38", c._step(r - 0.009) * 0.9, 0.95)
    seam = np.minimum(np.abs(u / 0.36 - np.round(u / 0.36)) * 0.36, np.abs(v / 0.40 - np.round(v / 0.40)) * 0.40)
    c.high[i] -= (0.010 * np.exp(-((seam / 0.018) ** 2))).astype(np.float32)


# Sofa, 0.82 x 1.60 x 0.78 ---------------------------------------------------------------------------------------------------


def sofa():
    m = Model("sofa")
    n = m.node("sofa")
    body = block(0.385, 0.780, 0.105, 0.030).at(0, 0, 0.215)
    back = block(0.095, 0.780, 0.300, 0.055).turn("y", 9).at(-0.300, 0, 0.460)
    arm = block(0.385, 0.080, 0.230, 0.050).at(0.005, 0.715, 0.340).both("y")
    seat = block(0.300, 0.309, 0.075, 0.050).at(0.085, 0.314, 0.385).both("y")
    rest = block(0.075, 0.305, 0.185, 0.060).turn("y", 13).at(-0.165, 0.314, 0.585).both("y")
    n.solid("sofa", "cloth", body.join(back, 0.02).join(arm, 0.015).join(seat, 0.008).join(rest, 0.008), 900, step=0.009, reach=1.2, bend=60)
    n.mesh("sofa leg", "wood", lathe([(0.018, 0), (0.026, 0.115)], 7, sharp=40), *[move(x, y, 0) for x in (-0.31, 0.31) for y in (-0.69, 0.69)])
    return m


def sofa_paint(c):
    i = c.on("sofa")
    clad(c, i, "rough_linen", 0.45, 0.0008, "box", tone="#5f6a63", keep=0.9)
    c.rgb[i] *= (0.78 + 0.4 * cloud(c.at[i], 0.30, 5))[:, None]
    age.stain(c, i, "#4a3a2a", np.clip(cloud(c.at[i], 0.22, 14) * 2.4 - 1.6, 0, 1) * 0.6, 0.95)
    age.stain(c, i, "#9a9a88", c.map.edge[i] * 0.35, 0.95)
