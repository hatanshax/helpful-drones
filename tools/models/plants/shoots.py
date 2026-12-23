"""Dense twigs as they grow, needle by needle and leaf by leaf. They are only ever photographed for the cards.

Every shoot is a curve of `KNOTS` points; a set of shoots is an array of shape (count, KNOTS, 3).
"""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from geometry import GOLDEN, across, rotate, unit

KNOTS = 9
UP = np.array([0, 0, 1.0])


@dataclass
class Solid:
    """Triangles with a colour (linear) per point. Where there is a `photo`, it is multiplied with that; `uv` counts from its top left."""

    p: np.ndarray
    f: np.ndarray
    colour: np.ndarray
    uv: np.ndarray | None = None
    photo: Path | None = None

    def turned(self, matrix) -> "Solid":
        return Solid(self.p @ np.asarray(matrix, float).T, self.f, self.colour, self.uv, self.photo)


def fuse(parts: list[Solid]) -> Solid:
    first = np.cumsum([0] + [len(s.p) for s in parts[:-1]])
    uv = None if any(s.uv is None for s in parts) else np.concatenate([s.uv for s in parts])
    return Solid(np.concatenate([s.p for s in parts]), np.concatenate([s.f + o for s, o in zip(parts, first)]), np.concatenate([s.colour for s in parts]), uv, parts[0].photo)


def tilt(x: float = 0, y: float = 0, z: float = 0) -> np.ndarray:
    """Turns about the axes in degrees, x first."""
    m = np.eye(3)
    for axis, angle in ((np.array([1.0, 0, 0]), x), (np.array([0, 1.0, 0]), y), (np.array([0, 0, 1.0]), z)):
        m = _turn(axis, np.radians(angle)) @ m
    return m


def _turn(axis: np.ndarray, angle: float) -> np.ndarray:
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


# Shoots


def curve(start, heading, length, pull=(0, 0, 0), sway: float = 0.0, rng=None) -> np.ndarray:
    """Shoots leaving `start` along `heading` and drawn towards `pull` as they go; `pull` is a share of the length."""
    start, heading = np.atleast_2d(start).astype(float), unit(np.atleast_2d(heading))
    length = np.broadcast_to(np.asarray(length, float), len(start))
    s = np.linspace(0, 1, KNOTS)[None, :, None]
    lead = heading[:, None] * s + np.broadcast_to(np.atleast_2d(pull), start.shape)[:, None] * s**2
    if sway:
        wave = rng.normal(0, sway, (len(start), 3))[:, None] * np.sin(s * np.pi * 2 + rng.uniform(0, 6, (len(start), 1, 1))) * s
        lead = lead + wave
    return start[:, None] + lead * length[:, None, None]


def at(shoots: np.ndarray, which: np.ndarray, s: np.ndarray):
    """Point and direction on shoot `which` at the share `s` of its way."""
    x = np.clip(s, 0, 1) * (KNOTS - 1)
    i = np.minimum(x.astype(int), KNOTS - 2)
    a, b = shoots[which, i], shoots[which, i + 1]
    return a + (b - a) * (x - i)[:, None], unit(b - a)


def lengths(shoots: np.ndarray) -> np.ndarray:
    return np.linalg.norm(np.diff(shoots, axis=1), axis=2).sum(1)


def side_shoots(parents: np.ndarray, rng, spacing: float, span: tuple[float, float], length, angle, spread: float, plane=(0, 0, 1.0),
                forward: float = 0.35, lift: float = 0.0, sway: float = 0.03):
    """Shoots growing out of `parents`.

    `length(s, rng)` gives metres and `angle(s)` degrees from the parent's direction, for places `s` along the parent.
    `spread` is how far (0..1) they leave the plane whose normal is `plane`: 0 is a flat fan, 1 a bottle brush.
    Returns the shoots, their place on the parent and the parent's index.
    """
    total = lengths(parents)
    count = np.maximum((total * (span[1] - span[0]) / spacing).astype(int), 1)
    which = np.repeat(np.arange(len(parents)), count)
    order = np.concatenate([np.arange(c) for c in count])
    s = span[0] + (span[1] - span[0]) * np.clip((order + rng.uniform(0.1, 0.9, len(order))) / count[which], 0, 1)
    p, d = at(parents, which, s)
    flat = across(d, np.cross(np.broadcast_to(plane, d.shape), d))
    up = np.cross(d, flat)
    roll = np.where(order % 2, np.pi, 0.0) + rng.normal(0, 1, len(order)) * spread * 1.1 + (rng.uniform(-np.pi, np.pi, len(order)) if spread >= 1 else 0)
    out = flat * np.cos(roll)[:, None] + up * np.sin(roll)[:, None]
    a = np.radians(angle(s) + rng.normal(0, 7, len(s)))[:, None]
    size = np.maximum(length(s, rng), 0.004)
    shoots = curve(p, d * np.cos(a) + out * np.sin(a), size, d * forward + np.array([0, 0, lift]), sway, rng)
    return shoots, s, which


# Matter


def needles(shoots: np.ndarray, rng, per_metre: float, length, width: float, angle: tuple[float, float], curl: float, colour, span=(0.0, 1.0)) -> Solid:
    """Awls all around the shoots. `length(s)` is in metres, `angle` runs from the foot to the tip in degrees,
    `curl` bends them back to the shoot, `colour(s, which, rng)` is per needle."""
    total = lengths(shoots)
    count = np.maximum((total * (span[1] - span[0]) * per_metre).astype(int), 3)
    which = np.repeat(np.arange(len(shoots)), count)
    order = np.concatenate([np.arange(c) for c in count])
    s = span[0] + (span[1] - span[0]) * (order + rng.random(len(order))) / count[which]
    p, d = at(shoots, which, s)
    side = across(d, np.broadcast_to([0.31, 0.77, 0.55], d.shape))
    out = rotate(side, d, order * GOLDEN + rng.normal(0, 0.25, len(order)))
    a = np.radians(angle[0] + (angle[1] - angle[0]) * s + rng.normal(0, 6, len(s)))[:, None]
    head = d * np.cos(a) + out * np.sin(a)
    size = (length(s) * rng.uniform(0.8, 1.2, len(s)))[:, None]
    thick = np.cross(head, np.cross(d, out))
    flank = np.cross(d, out)
    w = width * 0.5
    foot = p + out * 0.0008
    knee = foot + head * size * 0.5
    tip = foot + unit(head + (d - out * 0.6) * curl) * size
    ring = [flank, unit(-flank * 0.5 + thick * 0.87), unit(-flank * 0.5 - thick * 0.87)]
    points = np.stack([foot + r * w for r in ring] + [knee + r * w * 0.9 for r in ring] + [tip], 1)
    face = np.array([[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4], [2, 0, 3], [2, 3, 5], [3, 4, 6], [4, 5, 6], [5, 3, 6]])
    faces = (np.arange(len(s))[:, None, None] * 7 + face[None]).reshape(-1, 3)
    c = colour(s, which, rng)
    return Solid(points.reshape(-1, 3), faces, np.repeat(c, 7, 0))


def leaves(shoots: np.ndarray, rng, shapes: list[Solid], spacing: float, size, colour, angle: tuple[float, float] = (60, 25), span=(0.1, 1.0), rows: bool = False,
           rise: float = 1.0, loose: float = 0.35, droop: float = 0.25, fold: float = 0.25) -> Solid:
    """Leaves of the given flat shapes, one every `spacing` metres. `size(s, rng)` is their length, `colour(s, which, rng)` tints them,
    `angle` runs from the shoot's foot to its tip in degrees. With `rows` they stand to the left and right instead of all around.
    They turn their upper side to the sky, more so with `rise`, each a little differently with `loose`; `droop` bends the tip down."""
    total = lengths(shoots)
    count = np.maximum((total * (span[1] - span[0]) / spacing).astype(int), 1)
    which = np.repeat(np.arange(len(shoots)), count)
    order = np.concatenate([np.arange(c) for c in count])
    s = np.clip(span[0] + (span[1] - span[0]) * (order + rng.uniform(0.2, 1.0, len(order))) / count[which], 0, 1)
    p, d = at(shoots, which, s)
    flat = across(d, np.cross(UP + rng.normal(0, 0.05, (len(shoots), 3))[which], d))
    turn = (order % 2) * np.pi + rng.normal(0, 0.35, len(order)) if rows else order * GOLDEN + rng.normal(0, 0.4, len(order))
    out = rotate(flat, d, turn)
    a = np.radians(np.interp(s, span, angle) + rng.normal(0, 10, len(s)))[:, None]
    x = unit(d * np.cos(a) + out * np.sin(a) + UP * 0.12 + rng.normal(0, 0.10, (len(s), 3)))
    z = across(x, UP * rise + d * 0.35 + rng.normal(0, loose, (len(s), 3)))
    y = np.cross(z, x)
    long, tint = size(s, rng), colour(s, which, rng)
    bend, crease = droop * rng.uniform(0.2, 1.8, len(s)), fold * rng.uniform(0.3, 1.6, len(s))
    kind = rng.integers(len(shapes), size=len(s))
    parts = []
    for k, shape in enumerate(shapes):
        i = np.flatnonzero(kind == k)
        if not len(i):
            continue
        q = shape.p[None] * long[i, None, None]
        lift = (np.abs(shape.p[None, :, 1]) * crease[i, None] - shape.p[None, :, 0] ** 2 * bend[i, None]) * long[i, None]
        points = p[i, None] + x[i, None] * q[..., :1] + y[i, None] * q[..., 1:2] + z[i, None] * lift[..., None]
        faces = (np.arange(len(i))[:, None, None] * len(shape.p) + shape.f[None]).reshape(-1, 3)
        parts.append(Solid(points.reshape(-1, 3), faces, np.repeat(tint[i], len(shape.p), 0) * np.tile(shape.colour, (len(i), 1)), None if shape.uv is None else np.tile(shape.uv, (len(i), 1)), shape.photo))
    return fuse(parts)


def stems(shoots: np.ndarray, radius, colour, sides: int = 4) -> Solid:
    """Tapered twigs. `radius` holds the thickness at foot and tip per shoot (n×2), `colour` one colour per shoot or for all."""
    n = len(shoots)
    radius = np.broadcast_to(np.asarray(radius, float), (n, 2))
    s = np.linspace(0, 1, KNOTS)
    r = radius[:, :1] * (1 - s) + radius[:, 1:] * s
    d = unit(np.gradient(shoots, axis=1))
    a = across(d.reshape(-1, 3), np.broadcast_to([0.31, 0.77, 0.55], (n * KNOTS, 3))).reshape(d.shape)
    b = np.cross(d, a)
    turn = np.arange(sides) * 2 * np.pi / sides
    p = shoots[:, :, None] + (a[:, :, None] * np.cos(turn)[None, None, :, None] + b[:, :, None] * np.sin(turn)[None, None, :, None]) * r[:, :, None, None]
    i = np.arange(KNOTS - 1)[:, None]
    j = np.arange(sides)[None]
    q = lambda i, j: (i * sides + j % sides).ravel()
    face = np.concatenate([np.stack([q(i, j), q(i, j + 1), q(i + 1, j + 1)], 1), np.stack([q(i, j), q(i + 1, j + 1), q(i + 1, j)], 1)])
    faces = (np.arange(n)[:, None, None] * KNOTS * sides + face[None]).reshape(-1, 3)
    c = np.broadcast_to(np.atleast_2d(colour), (n, 3))
    return Solid(p.reshape(-1, 3), faces, np.repeat(c, KNOTS * sides, 0))


def blades(foot, head, length, width, droop, colours, curl: float = 0.0, knots: int = 7) -> Solid:
    """Blades of grass: ribbons that rise from `foot` along `head`, taper and bend over by `droop` (share of the length) at the end.
    `colours` are given per blade at its foot, middle and tip (n×3×3)."""
    foot, head = np.asarray(foot, float), unit(head)
    n, s = len(foot), np.linspace(0, 1, knots)
    level = across(UP, head + 1e-3)
    length, width, droop = (np.broadcast_to(np.asarray(v, float), n)[:, None, None] for v in (length, width, droop))
    t = s[None, :, None]
    line = foot[:, None] + (head[:, None] * t + (level[:, None] * 0.7 - UP * 0.8) * droop * t**2.4) * length
    side = unit(np.cross(level, UP) + np.asarray(curl)[..., None] * level)[:, None]
    taper = width / 2 * np.interp(s, [0, 0.25, 0.7, 1], [0.7, 1.0, 0.75, 0.04])[None, :, None]
    # A crease along the middle catches the light.
    ridge = line - unit(np.cross(np.gradient(line, axis=1), np.broadcast_to(side, line.shape))) * taper * 0.35
    p = np.stack([line - side * taper, ridge, line + side * taper], 2)
    tone = colours[:, 0, None] * np.clip(1 - 2 * t, 0, 1) + colours[:, 1, None] * (1 - np.abs(2 * t - 1)) + colours[:, 2, None] * np.clip(2 * t - 1, 0, 1)
    tone = tone[:, :, None] * np.array([1.0, 0.86, 0.96])[None, None, :, None]
    i, j = np.meshgrid(np.arange(knots - 1), np.arange(2), indexing="ij")
    a = (i * 3 + j).ravel()
    face = np.concatenate([np.stack([a, a + 1, a + 4], 1), np.stack([a, a + 4, a + 3], 1)])
    return Solid(p.reshape(-1, 3), (np.arange(n)[:, None, None] * knots * 3 + face[None]).reshape(-1, 3), tone.reshape(-1, 3))


def oval(wide: float, points: int = 10) -> Solid:
    """A plain leaf without a photograph, laid flat from the origin to x = 1."""
    x = (1 - np.cos(np.linspace(0, np.pi, points // 2 + 1))) / 2
    y = wide / 2 * np.sin(np.pi * x**0.8) ** 0.8
    edge = np.concatenate([np.stack([x, -y], 1), np.stack([x, y], 1)[-2:0:-1]])
    p = np.concatenate([[[0.45, 0, 0]], np.column_stack([edge, np.zeros(len(edge))])])
    ring = np.arange(len(edge))
    return Solid(p, np.stack([np.zeros_like(ring), ring + 1, (ring + 1) % len(edge) + 1], 1), np.ones((len(p), 3)))


def blend(a, b, t) -> np.ndarray:
    t = np.asarray(t, float)[..., None]
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t
