"""Triangle meshes as plain arrays, in Blender's axes: x forward, y left, z up, metres."""
from __future__ import annotations

from dataclasses import dataclass

import numpy as np


GOLDEN = np.pi * (3 - 5**0.5)


@dataclass
class Mesh:
    """What a plant's surface needs at run time. `uv` counts from the image's top left corner, `v` downwards."""

    p: np.ndarray  # n×3 position
    n: np.ndarray  # n×3 normal used for light, not the triangle's own
    t: np.ndarray  # n×3 direction of growing u
    uv: np.ndarray  # n×2
    data: np.ndarray  # n×4: sky visibility, flexibility, phase, tint
    f: np.ndarray  # m×3

    @property
    def triangles(self) -> int:
        return len(self.f)

    @property
    def up(self) -> np.ndarray:
        """Per point, the direction in which the picture's y axis runs (v falls), averaged over its triangles."""
        a, b, c = (self.p[self.f[:, i]] for i in range(3))
        ua, ub, uc = (self.uv[self.f[:, i]] for i in range(3))
        d1, d2 = ub - ua, uc - ua
        det = d1[:, 0] * d2[:, 1] - d2[:, 0] * d1[:, 1]
        det = np.where(np.abs(det) < 1e-12, 1e-12, det)[:, None]
        down = ((c - a) * d1[:, :1] - (b - a) * d2[:, :1]) / det
        out = np.zeros((len(self.p), 3))
        for i in range(3):
            np.add.at(out, self.f[:, i], -unit(down))
        return out


def join(parts: list[Mesh]) -> Mesh:
    parts = [m for m in parts if len(m.f)]
    first = np.cumsum([0] + [len(m.p) for m in parts[:-1]])
    stack = lambda key: np.concatenate([getattr(m, key) for m in parts]).astype(np.float32)
    faces = np.concatenate([m.f + o for m, o in zip(parts, first)]).astype(np.int64)
    return Mesh(stack("p"), stack("n"), stack("t"), stack("uv"), stack("data"), faces)


def unit(v: np.ndarray) -> np.ndarray:
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def dot(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return (np.asarray(a) * np.asarray(b)).sum(-1, keepdims=True)


def across(a: np.ndarray, hint: np.ndarray) -> np.ndarray:
    """The part of `hint` at right angles to the unit vectors `a`, as a unit vector."""
    return unit(hint - dot(a, hint) * a)


def rotate(v: np.ndarray, axis: np.ndarray, angle: np.ndarray) -> np.ndarray:
    """Rodrigues' rotation, row by row."""
    axis, angle = unit(axis), np.asarray(angle, float)[..., None]
    return v * np.cos(angle) + np.cross(axis, v) * np.sin(angle) + axis * dot(axis, v) * (1 - np.cos(angle))


def polar(azimuth, elevation) -> np.ndarray:
    azimuth, elevation = np.broadcast_arrays(np.asarray(azimuth, float), np.asarray(elevation, float))
    flat = np.cos(elevation)
    return np.stack([flat * np.cos(azimuth), flat * np.sin(azimuth), np.sin(elevation)], -1)


def tangents(points: np.ndarray) -> np.ndarray:
    return unit(np.gradient(points, axis=0))


def tube(points: np.ndarray, radii: np.ndarray, sides, repeat: float, flex: np.ndarray, phase: float = 0.0,
         u_tiles: int = 1, tint: float = 0.5, wobble: np.ndarray | None = None) -> Mesh:
    """A tapered tube along `points`. Bark runs once every `repeat` metres; `sides` may be a list with one count per ring pair."""
    axis = tangents(points)
    frame = across(axis[0], np.array([1.0, 0, 0]) if abs(axis[0][0]) < 0.9 else np.array([0, 1.0, 0]))
    length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    turn = np.linspace(0, 2 * np.pi, sides + 1)
    rings = len(points)
    p, n, t = [], [], []
    for i in range(rings):
        frame = across(axis[i], frame)
        other = np.cross(axis[i], frame)
        out = np.cos(turn)[:, None] * frame + np.sin(turn)[:, None] * other
        r = radii[i] * (1 if wobble is None else wobble[i][:, None])
        p.append(points[i] + out * r)
        n.append(out)
        t.append(np.cos(turn)[:, None] * other - np.sin(turn)[:, None] * frame)
    uv = np.stack(np.broadcast_arrays(turn[None] / (2 * np.pi) * u_tiles, -length[:, None] / repeat), -1)
    at = np.arange(rings * (sides + 1)).reshape(rings, sides + 1)
    a, b, c, d = at[:-1, :-1], at[:-1, 1:], at[1:, 1:], at[1:, :-1]
    faces = np.concatenate([np.stack([a, b, c], -1).reshape(-1, 3), np.stack([a, c, d], -1).reshape(-1, 3)])
    count = rings * (sides + 1)
    data = np.empty((count, 4))
    data[:] = [1, 0, phase, tint]
    data[:, 1] = np.repeat(np.broadcast_to(flex, rings), sides + 1)
    return Mesh(np.concatenate(p), np.concatenate(n), np.concatenate(t), uv.reshape(-1, 2), data, faces)
