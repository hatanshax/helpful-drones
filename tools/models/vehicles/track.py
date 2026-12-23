"""Rubber belts that run by shifting their picture along v.

A belt is a smooth loop. Its lugs are cut out of a stack of skins by the picture's alpha, and combs close them at the edges,
so tread, sides and outline all move together. The skins below the uppermost are only ever seen from the side, and are
painted as the flanks of the lugs. v grows rearwards on the upper run: adding to v drives the vehicle forward.
"""

from functools import cache

import numpy as np
from PIL import Image

from kit.art import shown
from kit.mesh import TAU, Mesh, merge
from kit.noise import cloud, speck

PERIOD = 0.1  # length of belt that one picture covers
WIDE = 0.09  # width of belt it covers
THICK = 0.0045  # of the belt without lugs
SKINS = 12
SIZE = (2048, 512)
LUGS, FLANKS, FLOOR, INSIDE, EDGE = (8, 520), (536, 1048), (1064, 1476), (1492, 1904), (1920, 2040)  # columns of the picture

PITCH, LONG, SLANT, GAP = 0.05, 0.0245, 0.20, 0.0060  # lugs: spacing, length, how they rake back, slot down the middle


def loop(front, rear, arc=18):
    """Outward normals, the pulley each belongs to, and v at stations round two pulleys given as (x, outer radius)."""
    (xf, rf), (xb, rb) = front, rear
    lean = np.arcsin((rb - rf) / (xf - xb))
    a = np.r_[np.linspace(-lean, np.pi + lean, arc + 1), np.linspace(np.pi + lean, TAU - lean, arc + 1), -lean]
    back = np.r_[np.ones(arc + 1), np.zeros(arc + 1), 1] > 0
    normal = np.stack([-np.sin(a), np.cos(a)], 1)
    middle, radius = np.where(back, xb, xf), np.where(back, rb, rf)
    p = normal * radius[:, None] + np.stack([middle, 0 * a], 1)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    return normal, middle, radius, s / s[-1] * round(s[-1] / PERIOD)


def outline(front, rear, arc=10):
    """The line round two pulleys as (x, z) pairs."""
    normal, middle, radius, _ = loop(front, rear, arc)
    return (normal * radius[:, None] + np.stack([middle, 0 * middle], 1))[:-1]


def belt(y, width, front, rear, lug):
    """A belt around the line y = const; `lug` is the height of its lugs, which end at the outer radii."""
    normal, middle, radius, v = loop(front, rear)

    def at(depth, side):
        p = normal * (radius - depth)[:, None]
        return np.stack([p[:, 0] + middle, np.full(len(p), side), p[:, 1]], 1)

    def strip(a, b, n, ua, ub, shift=0.0):
        """Between two lines round the loop, seen from where `n` points."""
        k, m = len(v), np.arange(len(v) - 1)
        t = np.concatenate([np.stack([m, m + 1, m + k + 1], 1), np.stack([m, m + k + 1, m + k], 1)])
        p = np.r_[a, b]
        if np.einsum("ij,ij->", np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]), np.r_[n, n][t[:, 0]]) < 0:
            t = t[:, ::-1]
        uv = np.stack([np.repeat([ua, ub], k) / SIZE[0], np.tile(v - shift / PERIOD, 2)], 1)[t]
        return Mesh(p, t, np.r_[n, n][t], uv, np.zeros(len(t), int), uv)

    out = np.stack([normal[:, 0], 0 * v, normal[:, 1]], 1)
    lo, hi = y - width / 2, y + width / 2
    # The picture's left is the belt's right (y grows to the left).
    share = (1 - width / WIDE) / 2
    span = lambda region: (region[0] + (region[1] - region[0]) * share, region[1] - (region[1] - region[0]) * share)
    parts = [strip(at(k / SKINS * lug, lo), at(k / SKINS * lug, hi), out, *span(FLANKS if k else LUGS)) for k in range(SKINS)]
    parts.append(strip(at(lug, lo), at(lug, hi), out, *span(FLOOR)))
    parts.append(strip(at(lug + THICK, lo), at(lug + THICK, hi), -out, *span(INSIDE)))
    rake = SLANT * share * WIDE
    for side, way, shift in ((lo, -1, rake), (hi, 1, rake + PITCH / 2)):
        parts.append(strip(at(lug + THICK, side), at(0, side), np.tile([0, way, 0.0], (len(v), 1)), *EDGE, shift))
    return merge(parts)


@cache
def pictures():
    """Colour with alpha, relief and occlusion/roughness/metal."""
    (w, h), px = SIZE, SIZE[1] / PERIOD
    t = (np.arange(h) + 0.5) / px
    rgb, alpha = np.zeros((h, w, 3)), np.ones((h, w))
    rough, dim, tall, scale = np.full((h, w), 0.88), np.ones((h, w)), np.zeros((h, w)), np.full(w, 1 / px)

    def grain(size, seed, f=cloud):
        """Noise without a seam along v: taken from a ring."""
        a = TAU * t / PERIOD
        r = PERIOD / TAU
        x = np.arange(w) / px
        p = np.stack([np.repeat(r * np.cos(a), w), np.repeat(r * np.sin(a), w), np.tile(x, h)], 1).astype(np.float32)
        return f(p, size, seed).reshape(h, w)

    big, fine, pore = grain(0.02, 1), grain(0.004, 2), grain(0.0011, 3, speck)
    rubber, dust = np.array([0.0100, 0.0102, 0.0108]), np.array([0.150, 0.138, 0.118])

    def lug(u):
        """Depth within the nearest lug at places `u` (m) across, for all t."""
        left = u < WIDE / 2
        edge = np.where(left, u, WIDE - u)
        s = t[:, None] - SLANT * edge - np.where(left, 0, PITCH / 2) - LONG / 2
        s = np.abs((s + PITCH / 2) % PITCH - PITCH / 2)
        a, b, r = s - LONG / 2 + 0.002, edge - (WIDE / 2 - GAP / 2) + 0.002, 0.002
        return r - np.hypot(np.maximum(a, 0), np.maximum(b, 0)) - np.minimum(np.maximum(a, b), 0)

    def lay(region, metres):
        i = slice(*region)
        scale[i] = metres / (region[1] - region[0])
        return i, (np.arange(region[1] - region[0]) + 0.5) * scale[region[0]]

    # Nothing beside the lugs and above the comb, or a line would show there.
    alpha[:, : (FLANKS[1] + FLOOR[0]) // 2] = alpha[:, EDGE[1] :] = 0.26

    # Lugs: rounded rims, rubbed smooth in the middle.
    i, u = lay(LUGS, WIDE)
    d = lug(u)
    rim, crown = np.clip(d / 0.0018, 0, 1), np.clip(d / 0.008, 0, 1)
    alpha[:, i] = np.clip(0.5 + d / 0.0006, 0.26, 1)
    tall[:, i] = -0.0013 * (1 - rim) ** 2 + 0.00008 * pore[:, i]
    film = np.clip(0.15 + 0.35 * big[:, i] + 0.25 * (1 - crown), 0, 1) * (0.5 + 0.5 * fine[:, i])
    rgb[:, i] = rubber * (1.4 + 0.4 * crown[..., None]) + film[..., None] * dust * 0.07
    rough[:, i] = 0.84 - 0.16 * crown + 0.08 * fine[:, i]

    # Flanks: steep all over, a hair wider than the crown.
    i, u = lay(FLANKS, WIDE)
    d = lug(u) + 0.0003
    alpha[:, i] = np.clip(0.5 + d / 0.0006, 0.26, 1)
    tall[:, i] = 2.2 * np.minimum(d, 0.006)
    rgb[:, i] = rubber * 1.3 + (np.clip(0.2 + 0.4 * big[:, i], 0, 1) * (0.5 + 0.5 * fine[:, i]))[..., None] * dust * 0.10
    dim[:, i] = 0.60

    # The floor between them: dirt gathers at their feet.
    i, u = lay(FLOOR, WIDE)
    foot = np.clip(1 + lug(u) / 0.010, 0, 1)
    tall[:, i] = 0.00012 * pore[:, i]
    film = np.clip(0.15 + 0.65 * foot * big[:, i] + 0.2 * fine[:, i], 0, 1)
    rgb[:, i] = rubber * 1.1 + film[..., None] * dust * 0.10
    dim[:, i] = 0.75 - 0.50 * foot
    rough[:, i] = 0.92

    # Inside: teeth for the sprocket.
    i, u = lay(INSIDE, WIDE)
    tooth = np.clip(np.cos(TAU * t / 0.0125) * 2.2 + 0.4, 0, 1)[:, None] * (np.abs(u - WIDE / 2) > 0.004)
    tall[:, i] = 0.0022 * tooth
    rgb[:, i] = rubber * 1.2 + (0.05 * big[:, i])[..., None] * dust
    dim[:, i] = 0.45 + 0.4 * tooth

    # The edge: plies of the belt below, a comb of lugs above.
    high = THICK + 0.010
    i, u = lay(EDGE, high)
    s = np.abs((t[:, None] - LONG / 2 + PITCH / 2) % PITCH - PITCH / 2)
    up = u - THICK
    d = np.minimum(np.maximum(LONG / 2 + 0.0024 * np.clip(1 - up / 0.004, 0, 1) - s, -up), high - u + 0.0004)
    alpha[:, i] = np.clip(0.5 + d / 0.0006, 0.26, 1)
    ply = np.clip(1 - np.abs(np.abs(u - THICK * 0.5) - 0.0009) / 0.0003, 0, 1)
    tall[:, i] = -0.0010 * np.clip(1 - d / 0.0016, 0, 1) - 0.0002 * ply + 0.0001 * pore[:, i]
    rgb[:, i] = rubber * (1.4 - 0.5 * ply[None, :, None]) + (0.20 * big[:, i] * (0.5 + 0.5 * fine[:, i]))[..., None] * dust * 0.25
    dim[:, i] = np.clip(0.55 + 0.45 * u / high, 0, 1)

    x = -np.gradient(tall, axis=1) / scale
    y = (np.roll(tall, -1, 0) - np.roll(tall, 1, 0)) / 2 * px
    n = np.stack([x, y, np.ones_like(x)], 2)
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    byte = lambda a: (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)
    return {
        "belt_color.png": Image.fromarray(np.dstack([byte(shown(rgb)), byte(alpha)]), "RGBA"),
        "belt_normal.jpg": Image.fromarray(byte(n * 0.5 + 0.5)),
        "belt_arm.jpg": Image.fromarray(byte(np.dstack([dim, rough, 0 * rough]))),
    }
