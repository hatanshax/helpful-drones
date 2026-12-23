"""Bodywork as fields: panels that follow drawn lines, openings cut into them, and glass or lamps that follow the skin."""

import numpy as np
from mathutils.geometry import delaunay_2d_cdt
from scipy.interpolate import CubicSpline, PchipInterpolator

from kit import field as fields
from kit import mesh as meshes
from kit.field import Field, _polygon, inset
from kit.mesh import Mesh, weld
from kit.model import Part
from kit.paint import Frame

TABLE = 1024


class Line:
    """A smooth curve through points (a, b), quick to look up together with its slope; straight beyond its ends."""

    def __init__(self, *points, firm=False):
        a, b = np.array(sorted(points), float).T
        f = PchipInterpolator(a, b) if firm else CubicSpline(a, b, bc_type="natural")
        t = np.linspace(a[0], a[-1], TABLE)
        self.lo, self.hi, self.step = a[0], a[-1], (a[-1] - a[0]) / (TABLE - 1)
        self.v, self.d = f(t).astype(np.float32), (f(t, 1) * self.step).astype(np.float32)

    def __call__(self, x):
        u = np.clip((x - self.lo) / self.step, 0, TABLE - 1.001).astype(np.float32)
        k = u.astype(np.int32)
        w = u - k
        a, b, c, d = self.v[k], self.v[k + 1], self.d[k], self.d[k + 1]
        e, f = 3 * (b - a) - 2 * c - d, 2 * (a - b) + c + d
        v, s = a + w * (c + w * (e + w * f)), (c + w * (2 * e + w * 3 * f)) / self.step
        return v + s * (x - np.clip(x, self.lo, self.hi)), s

    def at(self, x):
        return float(self(np.array([x], np.float32))[0][0])


def lid(line, crown=0.0, wide=0.6, power=2.0):
    """Everything below z = line(x), falling by `crown` at y = `wide`."""

    def f(p):
        z, s = line(p[0])
        y = np.abs(p[1]) / wide
        return (p[2] - z + crown * y**power) / np.sqrt(1 + s * s + (crown * power / wide * y ** (power - 1)) ** 2)

    return Field(f)


def prow(line, bow=0.0, wide=0.6, power=2.0, way=1):
    """Everything behind x = line(z), swept back by `bow` at y = `wide`; ahead of it for `way` -1."""

    def f(p):
        x, s = line(p[2])
        y = np.abs(p[1]) / wide
        return (way * (p[0] - x) + bow * y**power) / np.sqrt(1 + s * s + (bow * power / wide * y ** (power - 1)) ** 2)

    return Field(f)


def flanks(section, plan=None, arches=(), flare=0.0, reach=0.07):
    """|y| up to section(z) + plan(x), swelling towards the wheel arches (x, z, radius)."""

    def f(p):
        y, s = section(p[2])
        d, k = np.abs(p[1]) - y, 1 + s * s
        if plan:
            q, s = plan(p[0])
            d, k = d - q, k + s * s
        for x, z, r in arches:
            e = np.clip(1 - (np.hypot(p[0] - x, p[2] - z) - r) / reach, 0, 1)
            d = d - flare * e * e * (3 - 2 * e)
        return d / np.sqrt(k)

    return Field(f)


def rake(a, b, bow=0.0, wide=0.6, power=2.0, belly=0.0, way=1):
    """Everything behind the line that climbs from a to b in (x, z), swept back at the sides, bulging by `belly`; ahead of it for `way` -1."""
    a, b = np.array(a, float), np.array(b, float)
    size = np.linalg.norm(b - a)
    d = (b - a) / size
    n = np.array([d[1], -d[0]]) * way

    def f(p):
        x, z = p[0] - a[0], p[2] - a[1]
        t = np.clip((x * d[0] + z * d[1]) / size, 0, 1)
        y = np.abs(p[1]) / wide
        off = x * n[0] + z * n[1] - belly * 4 * t * (1 - t) + bow * y**power
        return (off / np.sqrt(1 + (bow * power / wide * y ** (power - 1)) ** 2)).astype(np.float32)

    return Field(f)


def hull(top, bottom, wide, power, nose=None):
    """A body drawn by three lines along x: its top, its bottom and half its width; sections are superellipses.

    With `nose` the lines run along the root of the distance behind it, which rounds the tip."""

    def raw(p):
        x = np.sqrt(np.maximum(nose - p[0], 0)) if nose else p[0]
        hi, lo, w, n = (f(x)[0] for f in (top, bottom, wide, power))
        w, h = np.maximum(w, 0.01), np.maximum((hi - lo) / 2, 0.01)
        y, z = np.abs(p[1]) + 1e-5, np.abs(p[2] - (hi + lo) / 2) + 1e-5
        return np.hypot(y, z) * (1 - ((y / w) ** n + (z / h) ** n) ** (-1 / n))

    def f(p):
        e = np.array([[4e-3], [0], [0]], np.float32)
        d, s = raw(p), (raw(p + e) - raw(p - e)) / 8e-3
        d = d / np.sqrt(1 + np.minimum(s * s, 25))
        return np.maximum(d, p[0] - nose) if nose else d

    return Field(f)


def wells(arches, inside):
    """Room for the wheels from `inside` outwards."""

    def f(p):
        d = np.min([np.hypot(p[0] - x, p[2] - z) - r for x, z, r in arches], 0)
        return np.maximum(d, inside - np.abs(p[1]))

    return Field(f)


class Hole:
    """An outline (m) in a frame, cut or drawn on whatever lies near it."""

    def __init__(self, frame, outline, corner=0.0, near=0.35):
        self.frame, self.near, self.corner = frame, near, corner
        p = np.asarray(outline, float)
        if np.sum(p[:, 0] * np.roll(p[:, 1], -1) - np.roll(p[:, 0], -1) * p[:, 1]) < 0:
            p = p[::-1]
        self.points = p
        self.shape = _polygon(inset(p, corner) if corner else p)

    def flat(self, s, t):
        """Distance to the outline in its plane."""
        return self.shape(np.asarray(s, np.float32), np.asarray(t, np.float32)) - self.corner

    def grown(self, by):
        return Hole(self.frame, inset(self.points, -by) if by else self.points, max(self.corner + by, 0), self.near)

    @property
    def pair(self):
        """Itself, and its counterpart unless it lies across the middle."""
        across = abs(self.frame.at[1]) < 1e-9 and abs(self.frame.right[0]) < 1e-9
        return (self,) if across else (self, self.other)

    @property
    def reach(self):
        return tuple(np.abs(self.points).max(0) + 0.06)

    def __call__(self, p):
        s, t, h = self.frame.local(p.T)
        return np.maximum(self.flat(s, t), np.abs(h) - self.near)

    @classmethod
    def around(cls, frame, *points, corner=0.0, near=0.35):
        """The outline whose corners appear at some points in space."""
        s, t, _ = frame.local(np.array(points, float))
        return cls(frame, np.stack([s, t], 1), corner, near)

    @property
    def other(self):
        """The same on the other side of the vehicle."""
        (a, b, c), (x, y, z), (u, v, w) = self.frame.at, self.frame.right, self.frame.up
        return Hole(Frame((a, -b, c), (-x, y, -z), (u, -v, w)), self.points * [-1, 1], self.corner, self.near)

    @property
    def rim(self):
        """The outline with its corners rounded."""
        return meshes.fillet(self.points, self.corner, 3) if self.corner else self.points


def sharpen(v, a, b, near):
    """Moves points that lie close to two surfaces onto the edge where they meet."""
    p = np.asarray(v, np.float32).T
    k = np.flatnonzero((np.abs(a(p)) < near) & (np.abs(b(p)) < near))
    if len(k):
        q = p[:, k]
        for _ in range(12):
            for f in (a, b):
                q -= fields.gradient(f, q) * f(q)
        ok = np.linalg.norm(q - p[:, k], axis=0) < near * 2.5
        p = p.copy()
        p[:, k[ok]] = q[:, ok]
    return p.T.astype(float)


def unfold(field, v, t, rounds=6):
    """Turns the longest side of triangles that lie folded over a neighbour, or are so thin that they face anywhere."""
    t = t.copy()

    def fit(a):
        n, area = meshes.flats(v, a)
        return np.where(area > 1e-9, (n * fields.gradient(field, v[a].mean(1).T.astype(np.float32)).T).sum(1), -1)

    for _ in range(rounds):
        good = fit(t)
        owner = {(x, y): k for k, c in enumerate(t.tolist()) for x, y in zip(c, c[1:] + c[:1])}
        done, turned = set(), 0
        for k in np.flatnonzero(good < 0.75):
            c = t[k]
            i = int(np.argmax(np.linalg.norm(v[c] - v[np.roll(c, -1)], axis=1)))
            x, y, o = (int(q) for q in np.roll(c, -i))
            m = owner.get((y, x))
            if m is None or m in done or k in done:
                continue
            d = int(next(q for q in t[m] if q not in (x, y)))
            new = np.array([[x, d, o], [d, y, o]])
            if (o, d) not in owner and (d, o) not in owner and fit(new).min() > min(good[k], good[m]) + 0.02:
                t[k], t[m] = new
                done |= {k, m}
                turned += 1
        if not turned:
            break
    return t


def onto(field, p, way, steps=14):
    """Slides points (n, 3) along a direction until they lie on the field."""
    q, w = np.asarray(p, np.float32).T.copy(), np.asarray(way, np.float32)
    for _ in range(steps):
        lean = np.clip(np.abs(w @ fields.gradient(field, q)), 0.3, 1)
        q -= w[:, None] * np.clip(field(q) / lean, -0.05, 0.05)
    return q.T.astype(float)


def punch(v, t, field, hole):
    """Cuts an outline out of a skin, exactly."""
    a = hole.frame
    right, up, out = (np.array(x, float) for x in (a.right, a.up, a.out))
    d = v - np.array(a.at)
    flat, h = np.stack([d @ right, d @ up], 1), d @ out
    rim = hole.rim
    lo, hi = rim.min(0) - 1e-4, rim.max(0) + 1e-4
    q = flat[t]
    near = (np.abs(h[t]) < hole.near).all(1) & (meshes.flats(v, t)[0] @ out > 0.08) & (q.max(1) > lo).all(1) & (q.min(1) < hi).all(1)
    if not near.any():
        return v, t
    ids, local = np.unique(t[near], return_inverse=True)
    local = local.reshape(-1, 3)
    points = np.r_[flat[ids], rim]
    faces = [*map(list, local.tolist()), list(range(len(ids), len(ids) + len(rim)))]
    v2, _, t2, old, _, whose = delaunay_2d_cdt([tuple(x) for x in points], [], faces, 1, 1e-7)
    v2, t2 = np.array([tuple(x) for x in v2]), np.array(t2)
    outside = np.array([len(local) not in w for w in whose])
    base = np.array([w[0] if w else 0 for w in whose])
    t2, base = t2[outside], base[outside]
    index = np.full(len(v2), -1)
    for k, o in enumerate(old):
        o = [x for x in o if x < len(ids)]
        if o:
            index[k] = ids[o[0]]
    used = np.unique(t2)
    fresh = used[index[used] < 0]
    home = np.zeros(len(v2), int)
    home[t2.ravel()] = np.repeat(base, 3)
    c = flat[ids][local[home[fresh]]]
    e, f, g = c[:, 1] - c[:, 0], c[:, 2] - c[:, 0], v2[fresh] - c[:, 0]
    det = e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0]
    w1, w2 = (g[:, 0] * f[:, 1] - g[:, 1] * f[:, 0]) / det, (e[:, 0] * g[:, 1] - e[:, 1] * g[:, 0]) / det
    z = (np.stack([1 - w1 - w2, w1, w2], 1) * h[ids][local[home[fresh]]]).sum(1)
    p = np.array(a.at) + v2[fresh, :1] * right + v2[fresh, 1:] * up + z[:, None] * out
    index[fresh] = len(v) + np.arange(len(fresh))
    e, f = v2[t2[:, 1]] - v2[t2[:, 0]], v2[t2[:, 2]] - v2[t2[:, 0]]
    back = e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0] < 0
    t2 = np.where(back[:, None], t2[:, ::-1], t2)
    return np.r_[v, onto(field, p, out)], np.r_[t[~near], index[t2]]


def dressed(field, v, t, step, bend=50.0, half=False):
    """Normals from the field, and charts, for a skin made of bare triangles."""
    v, t, _ = weld(v, t, 1e-6)
    uv, chart = meshes.unroll(v, t, bend)
    n = meshes._agree(t, chart, meshes._fit(field, v, t, step), meshes.flats(v, t)[1])
    if half:
        on = np.abs(v[t][..., 1]) < 1e-6
        n[on, 1] = 0
        n[on] /= np.maximum(np.linalg.norm(n[on], axis=1), 1e-9)[:, None]
    return Mesh(v, t, n, uv, chart, uv)


def brink(field, v, t, hole):
    """The points around an opening that was punched into a skin, in order. An outline that lies across the middle of a half
    skin is completed with their mirror images."""
    edge, count = np.unique(np.sort(np.r_[t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]], 1), axis=0, return_counts=True)
    p = v[np.unique(edge[count == 1])]
    if len(hole.pair) == 1 and v[:, 1].min() > -1e-6:
        p = np.r_[p, p[p[:, 1] > 1e-6] * [1, -1, 1]]
    s, u, h = hole.frame.local(p)
    a = hole.rim
    b, q = np.roll(a, -1, 0) - a, np.stack([s, u], 1)[:, None] - a
    along = np.clip((q * b).sum(2) / (b * b).sum(1), 0, 1)
    off = np.linalg.norm(q - along[..., None] * b, axis=2)
    k = off.argmin(1)
    each = np.arange(len(p))
    faces = fields.gradient(field, p.T.astype(np.float32)).T @ np.array(hole.frame.out, float) > 0.05  # not the far side of the body
    on = np.flatnonzero((off[each, k] < 2e-4) & (np.abs(h) < hole.near) & faces)
    return p[on[np.argsort((k + along[each, k])[on])]]


def jamb(field, edge, depth):
    """The walls of an opening, from the points around it inwards."""
    p = edge.T.astype(np.float32)
    top, low = edge, (p - fields.gradient(field, p) * depth).T.astype(float)
    ring = np.r_[np.arange(len(edge)), 0]
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(top[ring], axis=0), axis=1))]
    return meshes.sheet(np.stack([top[ring], low[ring]]), s[None], np.array([[0.0], [depth]]), limit=40)


def trace(field, start, way, far=1.6, steps=70):
    """Walks from points (n, 3) along a direction until it meets the field."""
    p = np.asarray(start, np.float32).T.copy()
    w = np.asarray(way, np.float32)[:, None]
    gone = np.zeros(p.shape[1], np.float32)
    for _ in range(steps):
        d = field(p) * 0.92
        d = np.where(gone > far, 0, d)
        p += w * d
        gone += d
    return p


def drape(field, hole, lift=0.0, cell=0.1, trim=0.0):
    """A pane that follows the field inside a hole's outline, `lift` above it. `cell` is one spacing or two."""
    rim = hole.grown(trim).rim if trim else hole.rim
    cx, cy = np.broadcast_to(np.asarray(cell, float), 2)
    # Long sides have to follow the field too.
    after = np.roll(rim, -1, 0)
    parts = np.maximum(1, np.ceil(np.linalg.norm(after - rim, axis=1) / (1.3 * max(cx, cy)) - 1e-6)).astype(int)
    rim = np.concatenate([a + (b - a) * np.arange(k)[:, None] / k for a, b, k in zip(rim, after, parts)])
    lo, hi = rim.min(0), rim.max(0)
    nx, ny = max(1, round((hi[0] - lo[0]) / cx)), max(1, round((hi[1] - lo[1]) / cy))
    grid = np.stack(np.meshgrid(lo[0] + (np.arange(nx) + 0.5) * (hi[0] - lo[0]) / nx, lo[1] + (np.arange(ny) + 0.5) * (hi[1] - lo[1]) / ny), 2).reshape(-1, 2)
    grid = grid[_polygon(rim)(*grid.T.astype(np.float32)) < -0.3 * min(cx, cy)]
    points = np.r_[rim, grid]
    v, _, t, *_ = delaunay_2d_cdt([tuple(q) for q in points], [], [list(range(len(rim)))], 1, 1e-7)
    s, t = np.array([tuple(q) for q in v]), np.array(t)
    e, f = s[t[:, 1]] - s[t[:, 0]], s[t[:, 2]] - s[t[:, 0]]
    t = np.where((e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0] < 0)[:, None], t[:, ::-1], t)
    a = hole.frame
    right, up, out = (np.array(x, float) for x in (a.right, a.up, a.out))
    start = np.array(a.at) + s[:, :1] * right + s[:, 1:] * up + out * min(hole.near, 0.5)
    p = trace(field, start, -out)
    n = fields.gradient(field, p)
    p = (p + n * lift).T.astype(float)
    uv = s[t]
    m = Mesh(p, t, n.T[t].astype(float), uv, np.zeros(len(t), int), uv)
    v, t, keep = weld(p, t)
    return Mesh(v, t, m.n[keep], uv[keep], m.chart[keep], uv[keep])


def whole(v, t):
    """Points and triangles of a left half together with its mirror image."""
    v, t, _ = weld(np.r_[v, v * [1, -1, 1]], np.r_[t, t[:, ::-1] + len(v)], 1e-6)
    return v, t


def inside_out(m):
    return Mesh(m.v, m.t[:, ::-1], -m.n[:, ::-1], m.uv[:, ::-1], m.chart, m.grain[:, ::-1])


def add(node, name, kind, mesh, *poses, field=None, weight=1.0, material="atlas"):
    """A ready mesh as a part of a node, with the field it was cut from."""
    node.parts.append(Part(name, kind, mesh, list(poses) or [np.eye(4)], field, weight, material))


def split(mesh, *tests):
    """Shares a mesh out by tests on (middles, normals); what passes none comes last."""
    middle, normal = mesh.v[mesh.t].mean(1), meshes.flats(mesh.v, mesh.t)[0]
    left, out = np.ones(len(mesh.t), bool), []
    for test in tests:
        on = test(middle, normal) & left
        out.append(mesh.only(on))
        left &= ~on
    return [*out, mesh.only(left)]


def seen(azimuth, elevation, at):
    """A drawing plane for someone who looks from a direction: degrees from the nose to the left, and up."""
    a, e = np.radians(azimuth), np.radians(elevation)
    right = (-np.sin(a), np.cos(a), 0.0)
    out = np.array([np.cos(a) * np.cos(e), np.sin(a) * np.cos(e), np.sin(e)])
    return Frame(tuple(at), right, tuple(np.cross(out, right)))
