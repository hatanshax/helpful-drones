"""Terrain shaping shared by the site authoring scripts. Arrays are indexed [row y, column x]."""

import json
import math
from pathlib import Path

import numpy as np
from scipy import ndimage

SURFACE = {name: i for i, name in enumerate(
    "asphalt concrete soil grass mud gravel sand rubble wood plaster tile metal glass cloth plastic foliage skin".split())}


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a + (b - a) * t


def curve(points, step=1.0):
    """Catmull-Rom through the points, resampled evenly."""
    p = np.asarray(points, float)
    if len(p) == 2:
        n = max(int(np.hypot(*(p[1] - p[0])) / step), 1)
        return p[0] + (p[1] - p[0]) * np.linspace(0, 1, n + 1)[:, None]
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for i in range(1, len(q) - 2):
        t = np.linspace(0, 1, 40, endpoint=False)[:, None]
        a, b, c, d = q[i - 1:i + 3]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    line = np.vstack(out + [q[-2][None]])
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
    want = np.linspace(0, s[-1], max(int(s[-1] / step), 1) + 1)
    return np.c_[np.interp(want, s, line[:, 0]), np.interp(want, s, line[:, 1])]


class Land:
    def __init__(self, half, cell, seed):
        self.half, self.cell = half, cell
        self.n = int(round(2 * half / cell)) + 1
        axis = np.linspace(-half, half, self.n)
        self.x, self.y = np.meshgrid(axis, axis)
        self.z = np.zeros((self.n, self.n))
        self.kind = np.full((self.n, self.n), SURFACE["grass"], np.uint8)
        self.rng = np.random.default_rng(seed)

    def noise(self, size, octaves=4, gain=0.5):
        """Smooth noise in [-1, 1] whose largest features measure `size` metres."""
        out, amp, total = np.zeros_like(self.z), 1.0, 0.0
        for _ in range(octaves):
            k = max(int(2 * self.half / size) + 3, 4)
            coarse = self.rng.uniform(-1, 1, (k, k))
            g = (self.x + self.half) / size, (self.y + self.half) / size
            out += amp * ndimage.map_coordinates(coarse, [g[1] % (k - 1), g[0] % (k - 1)], order=3, mode="wrap")
            total += amp
            size, amp = size / 2, amp * gain
        return out / total

    def near(self, line):
        """Distance to a polyline and the index of its closest vertex."""
        from scipy.spatial import cKDTree
        d, i = cKDTree(line).query(np.c_[self.x.ravel(), self.y.ravel()], workers=-1)
        return d.reshape(self.z.shape), i.reshape(self.z.shape)

    def at(self, x, y, z=None):
        z = self.z if z is None else z
        x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
        return ndimage.map_coordinates(z, [(y.ravel() + self.half) / self.cell, (x.ravel() + self.half) / self.cell], order=1, mode="nearest").reshape(x.shape)

    def pave(self, line, width, surface, level=None, skirt=4.0, soften=14):
        """Cuts a road: level across, gently graded along."""
        d, i = self.near(line)
        if level is None:
            level = ndimage.gaussian_filter1d(self.at(line[:, 0], line[:, 1]), soften, mode="nearest")
        w = 1 - smooth(width / 2 + 0.6, width / 2 + 0.6 + skirt, d)
        self.z = mix(self.z, np.asarray(level)[i], w)
        self.kind[d < width / 2 + 0.3] = SURFACE[surface]
        return level

    def pad(self, at, size, yaw, level=None, margin=1.2, skirt=2.5, surface=None):
        """Levels a rectangle for a building or a yard."""
        a = math.radians(yaw)
        dx, dy = self.x - at[0], self.y - at[1]
        u, v = dx * math.cos(a) + dy * math.sin(a), -dx * math.sin(a) + dy * math.cos(a)
        out = np.maximum(np.abs(u) - size[0] / 2 - margin, np.abs(v) - size[1] / 2 - margin)
        inside = out < 0
        if level is None:
            level = float(self.z[inside].mean()) + 0.12
        self.z = mix(self.z, level, 1 - smooth(0, skirt, out))
        if surface:
            self.kind[inside] = SURFACE[surface]
        return level


def scatter(rng, land, count, spacing, allowed, bounds=None):
    """Random points kept apart, where `allowed(x, y)` holds."""
    h = land.half - 2 if bounds is None else None
    placed, grid = [], {}
    for _ in range(count * 30):
        if len(placed) >= count:
            break
        x, y = (rng.uniform(-h, h), rng.uniform(-h, h)) if bounds is None else (rng.uniform(*bounds[0]), rng.uniform(*bounds[1]))
        if not allowed(x, y):
            continue
        c = (int(x // spacing), int(y // spacing))
        near = [q for i in (-1, 0, 1) for j in (-1, 0, 1) for q in grid.get((c[0] + i, c[1] + j), [])]
        if all((q[0] - x) ** 2 + (q[1] - y) ** 2 > spacing**2 for q in near):
            grid.setdefault(c, []).append((x, y))
            placed.append((x, y))
    return placed


def rounded(value):
    if isinstance(value, float):
        return round(value, 3)
    if isinstance(value, np.generic):
        return rounded(value.item())
    if isinstance(value, dict):
        return {k: rounded(v) for k, v in value.items()}
    if isinstance(value, (list, tuple, np.ndarray)):
        return [rounded(v) for v in value]
    return value


def write(folder, name, data):
    """One entry per line inside top-level lists: compact, and diffs stay readable."""
    Path(folder).mkdir(parents=True, exist_ok=True)
    rows = []
    for key, value in rounded(data).items():
        if isinstance(value, list) and value and not isinstance(value[0], (int, float)):
            body = ",\n".join("    " + json.dumps(v, ensure_ascii=False) for v in value)
            rows.append(f"  {json.dumps(key)}: [\n{body}\n  ]")
        else:
            rows.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)}")
    (Path(folder) / name).write_text("{\n" + ",\n".join(rows) + "\n}\n")


def save(folder, stem, land):
    names = ("heights", "surface") if stem is None else (stem, stem)
    land.z.astype("<f4").tofile(Path(folder) / f"{names[0]}.f32")
    land.kind.tofile(Path(folder) / f"{names[1]}.u8")
