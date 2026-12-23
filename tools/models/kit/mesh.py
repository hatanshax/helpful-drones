"""Triangle meshes with normals, charts and grain per corner, and the shapes that are quicker drawn than cut from a field."""

import hashlib
from dataclasses import astuple, dataclass, replace
from pathlib import Path

import bmesh
import bpy
import numpy as np

from . import field as fields

TAU = 2 * np.pi

# Where cut surfaces are kept between runs while modelling; nowhere by default.
CACHE: Path | None = None


@dataclass
class Mesh:
    v: np.ndarray  # (n, 3) positions, m
    t: np.ndarray  # (m, 3) vertex indices
    n: np.ndarray  # (m, 3, 3) corner normals
    uv: np.ndarray  # (m, 3, 2) unrolled surface, m; picture coordinates once packed
    chart: np.ndarray  # (m,) which piece of the unrolled surface
    grain: np.ndarray  # (m, 3, 2) along and across the material, m

    def moved(self, m):
        """Under a 4x4 matrix without scale; mirrors are welcome."""
        r = m[:3, :3]
        out = replace(self, v=self.v @ r.T + m[:3, 3], n=self.n @ r.T)
        if np.linalg.det(r) < 0:
            out = Mesh(out.v, out.t[:, ::-1], out.n[:, ::-1], out.uv[:, ::-1], out.chart, out.grain[:, ::-1])
        return out

    def open(self, way):
        """Without the faces that look one way, for what lies on something else."""
        return self.only(flats(self.v, self.t)[0] @ np.array(way, float) < 0.9)

    def only(self, keep):
        """Some of the triangles."""
        return Mesh(self.v, *(a[keep] for a in (self.t, self.n, self.uv, self.chart, self.grain)))

    @property
    def area(self):
        a, b, c = (self.v[self.t[:, i]] for i in range(3))
        return np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2


def merge(meshes):
    v = c = 0
    out = []
    for m in meshes:
        out.append((m.v, m.t + v, m.n, m.uv, m.chart + c, m.grain))
        v, c = v + len(m.v), c + (m.chart.max() + 1 if len(m.chart) else 0)
    return Mesh(*(np.concatenate(x) for x in zip(*out)))


def weld(v, t, tolerance=1e-6):
    """Joins vertices that lie together and drops triangles without area."""
    _, first, back = np.unique(np.round(v / tolerance).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    t = back.reshape(-1)[t]
    keep = flats(v[first], t)[1] > 1e-12
    return v[first], t[keep], keep


def flats(v, t):
    """Normals and areas of the triangles."""
    n = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    a = np.linalg.norm(n, axis=1)
    return n / np.maximum(a, 1e-20)[:, None], a / 2


def soften(v, t, limit=50.0):
    """Corner normals led by the largest faces, so flats stay flat and bevels carry the bend."""
    n, area = flats(v, t)
    corner = t.reshape(-1)
    order = np.argsort(corner, kind="stable")
    face = order // 3
    start = np.flatnonzero(np.r_[True, np.diff(corner[order]) > 0])
    count = np.diff(np.r_[start, len(order)])
    out = np.zeros((len(order), 3))
    cos = np.cos(np.radians(limit))
    for k in np.unique(count):
        rows = start[count == k][:, None] + np.arange(k)
        f = face[rows]
        near = np.einsum("aic,ajc->aij", n[f], n[f]) > cos
        w = near * area[f][:, None, :]
        s = np.einsum("aij,ajc->aic", w, n[f])
        out[order[rows]] = s / np.maximum(np.linalg.norm(s, axis=2), 1e-20)[..., None]
    return out.reshape(-1, 3, 3)


def unroll(v, t, limit=50.0):
    """Cuts a surface into charts that face roughly one way and lays each flat in its own plane."""
    n, area = flats(v, t)
    edges = np.sort(np.stack([t, np.roll(t, -1, 1)], 2).reshape(-1, 2), 1)
    _, ids = np.unique(edges, axis=0, return_inverse=True)
    ids = ids.reshape(-1)
    order = np.argsort(ids, kind="stable")
    same = np.flatnonzero(np.diff(ids[order]) == 0)
    a, b = order[same] // 3, order[same + 1] // 3
    near = [[] for _ in t]
    for i, j in zip(a.tolist(), b.tolist()):
        near[i].append(j)
        near[j].append(i)
    cos, chart, count = np.cos(np.radians(limit)), np.full(len(t), -1), 0
    normal = n.tolist()
    for seed in np.argsort(-area).tolist():
        if chart[seed] >= 0:
            continue
        chart[seed] = count
        x, y, z = normal[seed]
        stack = [seed]
        while stack:
            for j in near[stack.pop()]:
                m = normal[j]
                if chart[j] < 0 and m[0] * x + m[1] * y + m[2] * z > cos:
                    chart[j] = count
                    stack.append(j)
        count += 1
    uv = np.zeros((len(t), 3, 2))
    mean = np.zeros((count, 3))
    np.add.at(mean, chart, n * area[:, None])
    mean /= np.maximum(np.linalg.norm(mean, axis=1), 1e-20)[:, None]
    # The chart's upright follows z, or x where the surface lies flat.
    up = np.where(np.abs(mean[:, 2:]) > 0.8, [[1.0, 0, 0]], [[0, 0, 1.0]])
    right = np.cross(up, mean)
    right /= np.linalg.norm(right, axis=1)[:, None]
    up = np.cross(mean, right)
    p = v[t]
    uv[..., 0], uv[..., 1] = np.einsum("aij,aj->ai", p, right[chart]), np.einsum("aij,aj->ai", p, up[chart])
    return uv, chart


def finish(v, t, limit=50.0, bend=50.0, grain=None):
    """A mesh from bare triangles."""
    v, t, keep = weld(np.asarray(v, float), np.asarray(t))
    uv, chart = unroll(v, t, bend)
    return Mesh(v, t, soften(v, t, limit), uv, chart, uv if grain is None else grain[keep])


def _harvest(source):
    """Vertices and triangles of a Blender mesh."""
    source.calc_loop_triangles()
    v = np.empty(len(source.vertices) * 3, np.float32)
    t = np.empty(len(source.loop_triangles) * 3, np.int32)
    source.vertices.foreach_get("co", v)
    source.loop_triangles.foreach_get("vertices", t)
    return v.reshape(-1, 3).astype(float), t.reshape(-1, 3)


def bare(v, faces, name="bare"):
    """A Blender mesh from arrays; all faces have the same number of corners."""
    m, k = bpy.data.meshes.new(name), faces.shape[1]
    m.vertices.add(len(v))
    m.vertices.foreach_set("co", np.asarray(v, np.float32).ravel())
    m.loops.add(faces.size)
    m.loops.foreach_set("vertex_index", np.asarray(faces, np.int32).ravel())
    m.polygons.add(len(faces))
    m.polygons.foreach_set("loop_start", np.arange(0, faces.size, k, dtype=np.int32))
    m.update(calc_edges=True)
    return m


def _modified(v, faces, kind, **how):
    """What one of Blender's modifiers makes of a mesh."""
    source = bare(v, faces)
    o = bpy.data.objects.new(kind, source)
    bpy.context.collection.objects.link(o)
    m = o.modifiers.new(kind, kind)
    for key, value in how.items():
        setattr(m, key, value)
    v, t = _harvest(o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh())
    bpy.data.objects.remove(o)
    bpy.data.meshes.remove(source)
    return v, t


def thin(v, faces, share):
    """The same shape with a share of its triangles."""
    return _modified(v, faces, "DECIMATE", ratio=share, use_collapse_triangulate=True)


def skin(v, faces, size):
    """One closed surface around everything, as fine as `size`; it covers gaps that are narrower."""
    return _modified(v, faces, "REMESH", mode="VOXEL", voxel_size=size)


def cut(field, faces, step=0.0015, reach=0.4, box=None, bend=50.0, half=False):
    """The surface of a field in about `faces` triangles, lit as the field itself would be.

    `half` keeps what lies at y >= 0 of a solid that is its own mirror image, open along y = 0.
    """
    if CACHE is None:
        return _cut(field, faces, step, reach, box, bend, half)
    # Two fields that agree at this many points are the same for a draft.
    lo, hi = fields.bounds(field, reach) if box is None else box
    p = np.random.default_rng(1).uniform(np.array(lo)[:, None], np.array(hi)[:, None], (3, 60000)).astype(np.float32)
    mark = hashlib.sha1(fields.evaluate(field, p).tobytes() + repr((5, faces, step, reach, box, bend, *([half] if half else []))).encode()).hexdigest()
    file = CACHE / f"{mark}.npz"
    if file.exists():
        return Mesh(*np.load(file).values())
    m = _cut(field, faces, step, reach, box, bend, half)
    np.savez(file, *astuple(m))
    return m


def _cut(field, faces, step, reach, box, bend, half=False):
    v, q = fields.surface(field, step, reach, box)
    if half:
        q = q[v[q][..., 1].mean(1) > 0]
        rim = _rim(q)
        rim = rim[v[rim, 1] < step * 1.5]
        v[rim, 1] = 0
        used, q = np.unique(q, return_inverse=True)
        v, q = v[used], q.reshape(-1, 4)
    v, t = thin(v, q, min(1.0, faces / (len(q) * 2)))
    rim = _rim(t) if half else []
    rim = [k for k in rim if v[k, 1] < step * 1.5]
    v[rim, 1] = 0
    v = fields.settle(field, v.T.astype(np.float32), step * 1.5).T.astype(float)
    v[rim, 1] = 0
    v, t, _ = weld(v, t, 1e-5)
    uv, chart = unroll(v, t, bend)
    n = _agree(t, chart, _fit(field, v, t, step), flats(v, t)[1])
    if half:
        on = v[t][..., 1] == 0
        n[on, 1] = 0
        n[on] /= np.maximum(np.linalg.norm(n[on], axis=1), 1e-9)[:, None]
    return Mesh(v, t, n, uv, chart, uv)


def _rim(faces):
    """Vertices on open borders."""
    e = np.sort(np.stack([faces, np.roll(faces, -1, 1)], 2).reshape(-1, 2), 1)
    e, count = np.unique(e, axis=0, return_counts=True)
    return np.unique(e[count == 1])


def _fit(field, v, t, step, rows=5):
    """Corner normals that, blended across each triangle, come closest to the field's own all over it."""
    k = np.array([(i, j, rows - 1 - i - j) for i in range(rows) for j in range(rows - i)], float)
    w = (k + 1 / 3) / (rows - 1 + 1)
    p = np.einsum("sc,tcx->tsx", w, v[t]).reshape(-1, 3).T.astype(np.float32)
    n = fields.gradient(field, fields.settle(field, p, step * 2, 2)).T.reshape(len(t), len(w), 3).astype(float)
    flat, _ = flats(v, t)
    # Normals of another wall, met where the triangle cuts a corner, do not count.
    n = np.where(np.einsum("tsx,tx->ts", n, flat)[..., None] < 0.2, flat[:, None], n)
    c = np.einsum("cs,tsx->tcx", np.linalg.pinv(w), n)
    c /= np.maximum(np.linalg.norm(c, axis=2, keepdims=True), 1e-9)
    return np.where(np.einsum("tcx,tx->tc", c, flat)[..., None] < 0.35, flat[:, None], c)


def _agree(t, chart, n, area):
    """One normal per vertex and chart, led by the largest faces. Folds then lie on seams, never within a chart."""
    key = t.reshape(-1).astype(np.int64) * (chart.max() + 1) + np.repeat(chart, 3)
    _, back = np.unique(key, return_inverse=True)
    back = back.reshape(-1)
    total = np.zeros((back.max() + 1, 3))
    np.add.at(total, back, n.reshape(-1, 3) * np.repeat(area, 3)[:, None])
    total /= np.maximum(np.linalg.norm(total, axis=1), 1e-20)[:, None]
    return total[back].reshape(-1, 3, 3)


def lathe(profile, sides=32, axis="z", sharp=35.0, phase=0.0):
    """Revolves (radius, height) pairs, listed upwards along the outside."""
    p = np.array(profile, float)
    d = np.diff(p, axis=0)
    size = np.linalg.norm(d, axis=1)
    p, d, size = np.r_[p[:1], p[1:][size > 1e-9]], d[size > 1e-9], size[size > 1e-9]
    flat = np.stack([d[:, 1], -d[:, 0]], 1) / size[:, None]
    count = len(d)
    bent = np.r_[True, np.einsum("ij,ij->i", flat[1:], flat[:-1]) < np.cos(np.radians(sharp)), True]
    ends = np.zeros((count, 2, 2))
    for s in range(count):
        for e, other in ((0, s - 1), (1, s + 1)):
            m = flat[s] * size[s]
            if not bent[s + e]:
                m = m + flat[other] * size[other]
            ends[s, e] = m / np.linalg.norm(m)
    a = np.linspace(0, TAU, sides + 1) + phase
    cs = np.stack([np.cos(a), np.sin(a)], 1)
    v = np.concatenate([np.c_[r * cs[:-1], np.full(sides, z)] for r, z in p])
    t, n, uv, chart = [], [], [], []
    runs = np.cumsum(bent[:-1]) - 1
    for run in range(runs[-1] + 1):
        segs = np.flatnonzero(runs == run)
        along = np.r_[0, np.cumsum(size[segs])]
        radii = p[segs[0] : segs[-1] + 2, 0]
        polar = radii.min() < 0.62 * radii.max()
        mean = np.average((radii[1:] + radii[:-1]) / 2, weights=size[segs])
        for i, s in enumerate(segs):
            j = np.arange(sides)
            k = (j + 1) % sides
            quad = np.stack([s * sides + j, s * sides + k, (s + 1) * sides + k, (s + 1) * sides + j], 1)
            ring = np.stack([j, j + 1, j + 1, j], 1)
            end = np.array([0, 0, 1, 1])
            m = ends[s][end]
            normal = np.concatenate([cs[ring] * m[None, :, :1], np.broadcast_to(m[None, :, 1:], (sides, 4, 1))], 2)
            far = along[i + end]
            if polar:
                far = radii[0] + far if radii[0] <= radii[-1] else radii[-1] + along[-1] - far
                # Seen from outside, whichever way the disc faces.
                turn = 1 if m[:, 1].mean() >= 0 else -1
                flatuv = np.stack([cs[ring][..., 0] * far, turn * cs[ring][..., 1] * far], 2)
            else:
                flatuv = np.stack([a[ring] * mean, np.broadcast_to(far, (sides, 4))], 2)
            for tri in ([0, 1, 2], [0, 2, 3]):
                t.append(quad[:, tri])
                n.append(normal[:, tri])
                uv.append(flatuv[:, tri])
                chart.append(np.full(sides, run))
    t, n, uv, chart = (np.concatenate(x) for x in (t, n, uv, chart))
    v, t, keep = weld(v, t)
    m = Mesh(v, t, n[keep], uv[keep], chart[keep], uv[keep])
    return m if axis == "z" else m.moved(aim(axis))


def aim(axis):
    """Turns z to another axis."""
    m = np.eye(4)
    if axis == "x":
        m[:3, :3] = [[0, 0, 1], [1, 0, 0], [0, 1, 0]]
    elif axis == "y":
        m[:3, :3] = [[0, 1, 0], [0, 0, 1], [1, 0, 0]]
    return m


def look(at, along, up=(0, 0, 1)):
    """A frame at a point whose z runs along a direction."""
    z = np.array(along, float)
    z /= np.linalg.norm(z)
    u = np.array(up, float)
    if abs(z @ u) > 0.98:
        u = np.array([1.0, 0, 0])
    x = np.cross(u, z)
    x /= np.linalg.norm(x)
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = x, np.cross(z, x), z, at
    return m


def move(x=0.0, y=0.0, z=0.0):
    m = np.eye(4)
    m[:3, 3] = x, y, z
    return m


def flip(axis="y"):
    m = np.eye(4)
    m["xyz".index(axis)] *= -1
    return m


def curve(points, count):
    """A smooth line through points, evenly sampled."""
    p = np.array(points, float)
    p = np.r_[[2 * p[0] - p[1]], p, [2 * p[-1] - p[-2]]]
    t = np.linspace(0, 1, 24, endpoint=False)[:, None]
    out = []
    for a, b, c, d in zip(p[:-3], p[1:-2], p[2:-1], p[3:]):
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    fine = np.r_[np.concatenate(out), p[-2:-1]]
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))]
    return np.stack([np.interp(np.linspace(0, s[-1], count), s, fine[:, i]) for i in range(3)], 1)


def tube(path, radius, sides=10, caps=True, closed=False, squash=1.0):
    """A round bar along a line. `radius` may be one number or one per point."""
    p = np.array(path, float)
    count = len(p)
    r = np.broadcast_to(np.asarray(radius, float), count)
    d = np.gradient(p, axis=0) if not closed else np.roll(p, -1, 0) - np.roll(p, 1, 0)
    d /= np.linalg.norm(d, axis=1)[:, None]
    side = np.cross([0, 0, 1.0], d[0])
    if np.linalg.norm(side) < 0.1:
        side = np.cross([1.0, 0, 0], d[0])
    frames = []
    for k in d:
        side = side - k * (side @ k)
        side /= np.linalg.norm(side)
        frames.append((side, np.cross(k, side)))
    a = np.linspace(0, TAU, sides + 1)
    ring = np.stack([np.cos(a), np.sin(a) * squash], 1)
    out = np.stack([np.cos(a) * squash, np.sin(a)], 1)
    out /= np.linalg.norm(out, axis=1)[:, None]
    f = np.array(frames)
    at = p[:, None] + r[:, None, None] * np.einsum("sa,kac->ksc", ring, f)
    normal = np.einsum("sa,kac->ksc", out, f)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    mean = r.mean()
    rows = count if closed else count - 1
    i, j = np.meshgrid(np.arange(rows), np.arange(sides), indexing="ij")
    i, j = i.ravel(), j.ravel()
    k = (i + 1) % count
    if closed:
        s = np.r_[s, s[-1] + np.linalg.norm(p[0] - p[-1])]
    quad = np.stack([i * (sides + 1) + j, i * (sides + 1) + j + 1, k * (sides + 1) + j + 1, k * (sides + 1) + j], 1)
    uv = np.stack([np.stack([a[j], a[j + 1], a[j + 1], a[j]], 1) * mean, np.stack([s[i], s[i], s[i + 1], s[i + 1]], 1)], 2)
    v, m = at.reshape(-1, 3), normal.reshape(-1, 3)
    tris = np.concatenate([quad[:, [0, 1, 2]], quad[:, [0, 2, 3]]])
    n, uvs, chart = m[tris], np.concatenate([uv[:, [0, 1, 2]], uv[:, [0, 2, 3]]]), np.zeros(len(tris), int)
    if caps and not closed:
        for end, way in ((0, -1), (count - 1, 1)):
            o = end * (sides + 1)
            fan = np.array([[0, x, x + 1] if way > 0 else [0, x + 1, x] for x in range(1, sides - 1)])
            tris = np.r_[tris, fan + o]
            n = np.r_[n, np.broadcast_to(d[end] * way, (len(fan), 3, 3))]
            uvs = np.r_[uvs, ring[fan] * r[end] * [1, way]]
            chart = np.r_[chart, np.full(len(fan), chart.max() + 1)]
    v, t, keep = weld(v, tris)
    return Mesh(v, t, n[keep], uvs[keep], chart[keep], uvs[keep])


def box(sx, sy, sz, bevel=0.002, segments=1, at=(0, 0, 0)):
    """A block of full size `sx`, `sy`, `sz` with rounded edges."""
    b = bmesh.new()
    bmesh.ops.create_cube(b, size=1)
    bmesh.ops.scale(b, vec=(sx, sy, sz), verts=b.verts)
    if bevel > 0:
        bmesh.ops.bevel(b, geom=b.edges[:], offset=bevel, segments=segments, profile=0.5, affect="EDGES", clamp_overlap=True)
    m = bpy.data.meshes.new("box")
    b.to_mesh(m)
    b.free()
    v, t = _harvest(m)
    bpy.data.meshes.remove(m)
    return finish(v + np.array(at), t)


def fillet(points, r, steps=4):
    """An outline with its corners rounded; `r` is one radius or one per corner."""
    p = np.array(points, float)
    radii = np.broadcast_to(np.asarray(r, float), len(p))
    out = []
    for a, b, c, q in zip(np.roll(p, 1, 0), p, np.roll(p, -1, 0), radii):
        u, w = (a - b) / np.linalg.norm(a - b), (c - b) / np.linalg.norm(c - b)
        angle = np.arccos(np.clip(u @ w, -1, 1))
        if q <= 0 or angle > np.pi - 0.02:
            out.append(b[None])
            continue
        back = min(q / np.tan(angle / 2), 0.49 * np.linalg.norm(a - b), 0.49 * np.linalg.norm(c - b))
        rr = back * np.tan(angle / 2)
        o = b + (u + w) / np.linalg.norm(u + w) * rr / np.sin(angle / 2)
        s, e = b + u * back - o, b + w * back - o
        a0 = np.arctan2(s[1], s[0])
        da = (np.arctan2(e[1], e[0]) - a0 + np.pi) % TAU - np.pi
        k = a0 + da * np.linspace(0, 1, steps + 1)
        out.append(o + rr * np.stack([np.cos(k), np.sin(k)], 1))
    return np.concatenate(out)


def circle(r, count=24, x=0.0, y=0.0):
    a = np.arange(count) * TAU / count
    return np.stack([x + r * np.cos(a), y + r * np.sin(a)], 1)


def slot(length, r, x=0.0, y=0.0, degrees=0.0, count=8):
    """An oblong opening."""
    a = np.linspace(-np.pi / 2, np.pi / 2, count)
    end = np.stack([length / 2 + r * np.cos(a), r * np.sin(a)], 1)
    p = np.r_[end, -end]
    c, s = np.cos(np.radians(degrees)), np.sin(np.radians(degrees))
    return p @ np.array([[c, s], [-s, c]]) + [x, y]


def plate(outline, lo, hi, holes=(), bevel=0.0, rounds=0, axis="z"):
    """A flat sheet with openings between two heights."""
    c = bpy.data.curves.new("plate", "CURVE")
    c.dimensions, c.fill_mode = "2D", "BOTH"
    c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = (hi - lo) / 2 - bevel, bevel, rounds, -bevel
    for ring in (outline, *holes):
        s = c.splines.new("POLY")
        s.points.add(len(ring) - 1)
        s.points.foreach_set("co", np.c_[ring, np.zeros(len(ring)), np.ones(len(ring))].astype(np.float32).ravel())
        s.use_cyclic_u = True
    o = bpy.data.objects.new("plate", c)
    bpy.context.collection.objects.link(o)
    v, t = _harvest(o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh())
    bpy.data.objects.remove(o)
    bpy.data.curves.remove(c)
    m = finish(v + [0, 0, (lo + hi) / 2], t)
    return m if axis == "z" else m.moved(aim(axis))


def loft(rings, start=True, end=True, limit=50.0, bend=50.0, closed=True):
    """A skin over cross-sections with equal numbers of points, counter-clockwise seen from the end."""
    p = np.array(rings, float)
    rows, count, _ = p.shape
    v = p.reshape(-1, 3)
    i, j = np.meshgrid(np.arange(rows - 1), np.arange(count if closed else count - 1), indexing="ij")
    i, j = i.ravel(), j.ravel()
    k = (j + 1) % count
    quad = np.stack([i * count + j, i * count + k, (i + 1) * count + k, (i + 1) * count + j], 1)
    t = [quad[:, [0, 1, 2]], quad[:, [0, 2, 3]]]
    if closed:
        for on, row, way in ((start, 0, -1), (end, rows - 1, 1)):
            if on:
                c = len(v)
                v = np.r_[v, p[row].mean(0)[None]]
                a = np.arange(count)
                fan = np.stack([np.full(count, c), row * count + a, row * count + (a + 1) % count], 1)
                t.append(fan if way > 0 else fan[:, ::-1])
    return finish(v, np.concatenate(t), limit, bend)


def sheet(p, u, v, normal=None, limit=50.0):
    """A skin over rows of points. `u` runs along the rows and `v` from row to row (m); from outside they turn like x and y."""
    p = np.asarray(p, float)
    rows, count, _ = p.shape
    i, j = (k.ravel() for k in np.meshgrid(np.arange(rows - 1), np.arange(count - 1), indexing="ij"))
    quad = np.stack([i * count + j, i * count + j + 1, (i + 1) * count + j + 1, (i + 1) * count + j], 1)
    t = np.concatenate([quad[:, [0, 1, 2]], quad[:, [0, 2, 3]]])
    uv = np.stack([np.broadcast_to(np.asarray(a, float), (rows, count)) for a in (u, v)], 2).reshape(-1, 2)[t]
    n = None if normal is None else np.asarray(normal, float).reshape(-1, 3)[t]
    v, t, keep = weld(p.reshape(-1, 3), t)
    return Mesh(v, t, soften(v, t, limit) if n is None else n[keep], uv[keep], np.zeros(len(t), int), uv[keep])


def behind(mesh, gap=0.002):
    """The other side of a thin skin. It has the same triangles, so the two never touch, however much the skin is twisted."""
    way = np.zeros_like(mesh.v)
    np.add.at(way, mesh.t.ravel(), (mesh.n * mesh.area[:, None, None]).reshape(-1, 3))
    way /= np.maximum(np.linalg.norm(way, axis=1), 1e-20)[:, None]
    over = lambda uv: uv[:, ::-1] * [-1, 1]
    return Mesh(mesh.v - way * gap, mesh.t[:, ::-1], -mesh.n[:, ::-1], over(mesh.uv), mesh.chart, over(mesh.grain))


def screw(r=0.0028, h=0.0022, sides=8):
    """A cap head standing on z = 0; its socket is painted."""
    return lathe([(r, 0), (r, h * 0.8), (r - h * 0.2, h), (0, h)], sides, sharp=50)
