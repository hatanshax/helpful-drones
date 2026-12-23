"""Solids as signed distance fields: metres, negative inside.

Moulded and cast parts are unions and cuts with a blend radius. A field keeps that shape exactly: the mesh is taken
from it at the wanted detail, and the normal map later follows its gradient, however coarse the mesh is.
"""

from concurrent.futures import ThreadPoolExecutor
from threading import local

import numpy as np

POOL = ThreadPoolExecutor(8)
CHUNK = 1 << 17
BLOCK = 8
_here = local()


def spread(f, parts):
    """`f` of each part, spread over the cores; one after the other within work that is spread already."""
    if len(parts) == 1 or getattr(_here, "busy", False):
        return [f(p) for p in parts]

    def task(part):
        _here.busy = True
        try:
            return f(part)
        finally:
            _here.busy = False

    return list(POOL.map(task, parts))


class Field:
    """A function of points `p` (3, n) to distances (n,)."""

    __slots__ = ("f",)

    def __init__(self, f):
        self.f = f

    def __call__(self, p):
        return self.f(p)

    def __or__(self, other):
        a, b = self.f, other.f
        return Field(lambda p: np.minimum(a(p), b(p)))

    def __and__(self, other):
        a, b = self.f, other.f
        return Field(lambda p: np.maximum(a(p), b(p)))

    def __sub__(self, other):
        a, b = self.f, other.f
        return Field(lambda p: np.maximum(a(p), -b(p)))

    def __neg__(self):
        a = self.f
        return Field(lambda p: -a(p))

    def join(self, other, k):
        """Union with a fillet of about `k`."""
        a, b = self.f, other.f

        def f(p):
            x, y = a(p), b(p)
            h = np.maximum(k - np.abs(x - y), 0)
            return np.minimum(x, y) - h * h / (4 * k)

        return Field(f)

    def meet(self, other, k):
        """Intersection with a rounded edge."""
        return -((-self).join(-other, k))

    def carve(self, other, k):
        """Cut with a rounded edge."""
        return self.meet(-other, k)

    def grow(self, r):
        a = self.f
        return Field(lambda p: a(p) - r)

    def hollow(self, t):
        """A skin of thickness `t` inwards."""
        a = self.f
        return Field(lambda p: np.abs(a(p) + t / 2) - t / 2)

    def at(self, x=0.0, y=0.0, z=0.0):
        a, o = self.f, np.array([[x], [y], [z]], np.float32)
        return Field(lambda p: a(p - o))

    def turn(self, axis, degrees):
        a, m = self.f, turn(axis, degrees)[:3, :3].T.astype(np.float32)
        return Field(lambda p: a(m @ p))

    def both(self, axis="y"):
        """What lies on the positive side, mirrored to the negative."""
        a, i = self.f, "xyz".index(axis)

        def f(p):
            q = p.copy()
            q[i] = np.abs(q[i])
            return a(q)

        return Field(f)

    def ring(self, count, first=0.0):
        """The part at angle `first` (degrees), repeated evenly about z."""
        a, step, start = self.f, 2 * np.pi / count, np.radians(first)

        def f(p):
            r, t = np.hypot(p[0], p[1]), np.arctan2(p[1], p[0]) - start
            t = t - step * np.round(t / step) + start
            return a(np.stack([r * np.cos(t), r * np.sin(t), p[2]]))

        return Field(f)


def turn(axis, degrees):
    """4x4 rotation about a coordinate axis."""
    c, s, m = np.cos(np.radians(degrees)), np.sin(np.radians(degrees)), np.eye(4)
    i, j = {"x": (1, 2), "y": (2, 0), "z": (0, 1)}[axis]
    m[i, i], m[i, j], m[j, i], m[j, j] = c, -s, s, c
    return m


def _split(axis):
    k = "xyz".index(axis)
    return k, (k + 1) % 3, (k + 2) % 3


def box(hx, hy, hz, r=0.0):
    h = np.array([[hx - r], [hy - r], [hz - r]], np.float32)

    def f(p):
        q = np.abs(p) - h
        return np.sqrt((np.maximum(q, 0) ** 2).sum(0)) + np.minimum(q.max(0), 0) - r

    return Field(f)


def rod(radius, half, axis="z", r=0.0):
    k, i, j = _split(axis)

    def f(p):
        a, b = np.hypot(p[i], p[j]) - (radius - r), np.abs(p[k]) - (half - r)
        return np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - r

    return Field(f)


def bar(a, b, ra, rb=None):
    """From point to point with round ends, tapering if `rb` differs."""
    a, b = np.array(a, np.float32)[:, None], np.array(b, np.float32)[:, None]
    e = b - a
    rb = ra if rb is None else rb

    def f(p):
        w = p - a
        t = np.clip((w * e).sum(0) / float((e * e).sum()), 0, 1)
        return np.sqrt(((w - e * t) ** 2).sum(0)) - (ra + (rb - ra) * t)

    return Field(f)


def ball(r):
    return Field(lambda p: np.sqrt((p * p).sum(0)) - r)


def ring(major, minor, axis="z"):
    k, i, j = _split(axis)
    return Field(lambda p: np.hypot(np.hypot(p[i], p[j]) - major, p[k]) - minor)


def half(axis, offset, sign=1):
    """Everything below `offset` along an axis, or above it for a negative sign."""
    i = "xyz".index(axis)
    return Field(lambda p: sign * (p[i] - offset))


def plane(normal, offset):
    """Everything behind the plane."""
    n = np.array(normal, np.float32)
    n /= np.linalg.norm(n)
    return Field(lambda p: n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - offset)


def _polygon(points):
    pts = np.asarray(points, np.float32)

    def f(x, y):
        d, inside = np.full(x.shape, 1e9, np.float32), np.zeros(x.shape, bool)
        for a, b in zip(pts, np.roll(pts, -1, 0)):
            ex, ey = b - a
            wx, wy = x - a[0], y - a[1]
            t = np.clip((wx * ex + wy * ey) / max(ex * ex + ey * ey, 1e-12), 0, 1)
            d = np.minimum(d, (wx - ex * t) ** 2 + (wy - ey * t) ** 2)
            if ey != 0:
                inside ^= ((a[1] <= y) != (b[1] <= y)) & (wx < ex * wy / ey)
        return np.where(inside, -1, 1).astype(np.float32) * np.sqrt(d)

    return f


def inset(points, r):
    """The outline moved inwards, corners mitred."""
    p = np.asarray(points, float)
    if np.sum(p[:, 0] * np.roll(p[:, 1], -1) - np.roll(p[:, 0], -1) * p[:, 1]) < 0:
        p = p[::-1]
    d = np.roll(p, -1, 0) - p
    n = np.stack([-d[:, 1], d[:, 0]], 1) / np.linalg.norm(d, axis=1)[:, None]
    m = np.roll(n, 1, 0)
    return p + r * (n + m) / (1 + (n * m).sum(1))[:, None]


def prism(points, lo, hi, axis="z", corner=0.0, r=0.0, draft=0.0):
    """An outline between two heights: corners rounded by `corner`, rims by `r`, walls leaning in by `draft` degrees.

    The outline lies in the two axes that follow `axis`: x, y for z; y, z for x; z, x for y.
    """
    k, i, j = _split(axis)
    corner = max(corner, r)
    shape = _polygon(inset(points, corner) if corner > 0 else points)
    c, s = np.cos(np.radians(draft)), np.sin(np.radians(draft))
    mid, h = (lo + hi) / 2, (hi - lo) / 2

    def f(p):
        a = (shape(p[i], p[j]) - (corner - r)) * c + (p[k] - lo) * s
        b = np.abs(p[k] - mid) - (h - r)
        return np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - r

    return Field(f)


def lathe(points, axis="z", r=0.0):
    """An outline of (radius, height) pairs, revolved."""
    k, i, j = _split(axis)
    shape = _polygon(inset(points, r) if r > 0 else points)
    return Field(lambda p: shape(np.hypot(p[i], p[j]), p[k]) - r)


def union(*fields):
    fs = [x.f for x in fields]

    def f(p):
        d = fs[0](p)
        for g in fs[1:]:
            d = np.minimum(d, g(p))
        return d

    return Field(f)


def evaluate(field, p):
    """Distances at many points, spread over the cores."""
    if p.shape[1] <= CHUNK:
        return field(p)
    return np.concatenate(spread(field, [p[:, i : i + CHUNK] for i in range(0, p.shape[1], CHUNK)]))


def gradient(field, p, eps=2e-4):
    """Outward unit normals (3, n)."""
    corners = np.array([[1, -1, -1], [-1, -1, 1], [-1, 1, -1], [1, 1, 1]], np.float32)
    g = np.zeros_like(p)
    for c in corners:
        g += c[:, None] * evaluate(field, p + eps * c[:, None])
    return g / np.maximum(np.sqrt((g * g).sum(0)), 1e-12)


def bend(field, p, h=1.2e-3):
    """Sum of the curvatures at surface points, positive where the solid bulges."""
    total = -6 * evaluate(field, p)
    for i in range(3):
        for s in (h, -h):
            q = p.copy()
            q[i] += s
            total += evaluate(field, q)
    return total / (h * h)


def settle(field, p, reach, steps=3):
    """Moves points onto the surface, at most `reach` away."""
    q = p.copy()
    for _ in range(steps):
        q -= gradient(field, q) * evaluate(field, q)
    d = q - p
    n = np.sqrt((d * d).sum(0))
    return p + d * np.minimum(1, reach / np.maximum(n, 1e-9))


def bounds(field, reach):
    """A box around the solid, found by looking ever closer within +-`reach`."""
    lo, hi = np.full(3, -reach, np.float32), np.full(3, reach, np.float32)
    for _ in range(3):
        n = 48
        axes = [np.linspace(lo[i], hi[i], n, dtype=np.float32) for i in range(3)]
        p = np.stack(np.meshgrid(*axes, indexing="ij")).reshape(3, -1)
        cell = float(np.linalg.norm((hi - lo) / (n - 1)))
        near = p[:, evaluate(field, p) < cell * 0.6]
        if near.shape[1] == 0:
            raise ValueError("nothing found within reach")
        lo, hi = near.min(1) - cell * 0.6, near.max(1) + cell * 0.6
    return lo, hi


def surface(field, step, reach=0.4, box=None):
    """Vertices (n, 3) and quads (m, 4) of the zero surface, sampled every `step`."""
    import openvdb

    lo, hi = bounds(field, reach) if box is None else (np.array(box[0], np.float32), np.array(box[1], np.float32))
    lo = lo - 2 * step
    count = np.ceil((hi + 2 * step - lo) / (step * BLOCK)).astype(int)
    size = step * BLOCK
    ids = np.stack(np.meshgrid(*[np.arange(c) for c in count], indexing="ij")).reshape(3, -1)
    middle = (lo[:, None] + (ids + 0.5) * size - step / 2).astype(np.float32)
    d = evaluate(field, middle)
    near = np.abs(d) < size * 0.95
    grid = np.where(d < 0, -1.0, 1.0).astype(np.float32).reshape(count) * size
    grid = grid.repeat(BLOCK, 0).repeat(BLOCK, 1).repeat(BLOCK, 2)
    inner = np.stack(np.meshgrid(*[np.arange(BLOCK)] * 3, indexing="ij")).reshape(3, -1)
    cells = (ids[:, near] * BLOCK)[:, :, None] + inner[:, None, :]
    p = (lo[:, None, None] + cells * step).astype(np.float32).reshape(3, -1)
    grid[tuple(cells.reshape(3, -1))] = evaluate(field, p)
    vdb = openvdb.FloatGrid()
    vdb.copyFromArray(grid)
    points, _, quads = vdb.convertToPolygons(isovalue=0.0, adaptivity=0.0)
    return points * step + lo, quads
