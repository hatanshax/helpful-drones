"""One picture for a whole vehicle: where each part lies in it, and what the surface is like at every texel."""

from dataclasses import dataclass

import bpy
import numpy as np

from . import field as fields
from .mesh import bare, flats, merge, move

FAR = 20.0


@dataclass
class Maps:
    """Facts per covered texel, in the vehicle's frame. `where` counts texels row by row from the upper left."""

    size: int
    where: np.ndarray
    zone: np.ndarray
    at: np.ndarray
    normal: np.ndarray
    slope: np.ndarray  # how the true surface leans against the drawn one, along u and up the picture
    grain: np.ndarray
    edge: np.ndarray  # 1 on sharp outer edges
    nook: np.ndarray  # 1 deep in crevices
    open: np.ndarray  # share of the sky that is seen


class Atlas:
    """Packing turns the charts' metres into picture coordinates, v downwards, right in the parts' meshes."""

    def __init__(self, model, size, over=2, margin=5):
        self.model, self.size, self.over = model, size, over
        self.parts = [p for p in model.parts if p.painted]
        area = sum((p.mesh.area * p.weight**2).sum() for p in self.parts)
        # The gap between charts in metres, from the density to be expected.
        self._pack(margin / size * np.sqrt(area / 0.62))
        self.density = size * np.sqrt(sum(np.abs(_twice(p.mesh.uv)).sum() / 2 for p in self.parts) / area)

    def _pack(self, margin):
        v, t, uv, count = [], [], [], 0
        for k, p in enumerate(self.parts):
            v.append(p.mesh.v)
            t.append(p.mesh.t + count)
            count += len(p.mesh.v)
            # Charts are set apart, so that no two of them pass for one.
            uv.append(p.mesh.uv * p.weight + np.stack([p.mesh.chart * 7.0, np.full(len(p.mesh.t), k * 7.0)], 1)[:, None])
        o = _object("pack", np.concatenate(v), np.concatenate(t), np.concatenate(uv))
        bpy.context.view_layer.objects.active = o
        o.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="ADD", margin=margin, shape_method="CONCAVE")
        bpy.ops.object.mode_set(mode="OBJECT")
        flat = np.empty(len(o.data.loops) * 2, np.float32)
        o.data.uv_layers[0].uv.foreach_get("vector", flat)
        _drop(o)
        flat = flat.reshape(-1, 3, 2).astype(float)
        flat[..., 1] = 1 - flat[..., 1]
        ends = np.cumsum([len(p.mesh.t) for p in self.parts])
        for p, uv in zip(self.parts, np.split(flat, ends[:-1])):
            p.mesh.uv = uv

    def maps(self):
        firsts = [p.first for p in self.parts]
        uv = np.concatenate([m.uv for m in firsts])
        zone = np.concatenate([np.full(len(m.t), k) for k, m in enumerate(firsts)])
        n = self.size * self.over
        where, tri, w = rasterise(uv * n, n)

        def mix(values):
            return np.einsum("ij,ijk->ik", w, values[tri]).astype(np.float32)

        corner = np.concatenate([m.v[m.t] for m in firsts])
        normal = np.concatenate([m.n for m in firsts])
        at, face = mix(corner), mix(normal)
        face /= np.linalg.norm(face, axis=1)[:, None]
        tangent, hand = tangents(corner, normal, uv)
        along = mix(tangent[..., :3])
        along /= np.linalg.norm(along, axis=1)[:, None]
        up = np.cross(face, along) * hand[tri][:, None]
        z = zone[tri]
        sharp, high = (np.concatenate(x).astype(np.float32) for x in zip(*(ridges(m) for m in firsts)))
        edge = (sharp[tri] * np.exp(-((w * high[tri] / 0.0011) ** 2))).max(1)
        slope = np.zeros((len(tri), 2), np.float32)
        for k, p in enumerate(self.parts):
            if p.field is None:
                continue
            i = np.flatnonzero(z == k)
            back = np.linalg.inv(p.poses[0]).astype(np.float32)
            own = back[:3, :3] @ at[i].T + back[:3, 3:]
            if hasattr(p.field, "normals"):  # not a field but a scan that knows its own
                true = back[:3, :3].T @ p.field.normals(own, back[:3, :3] @ face[i].T)
            else:
                own = fields.settle(p.field, own, 0.003, 2)
                edge[i] = np.clip(fields.bend(p.field, own) * 0.0022 - 0.15, 0, 1)
                true = back[:3, :3].T @ fields.gradient(p.field, own, 1.5e-4)
            lean = np.maximum(np.einsum("ij,ji->i", face[i], true), 0.2)
            slope[i, 0] = np.einsum("ij,ji->i", along[i], true) / lean
            slope[i, 1] = np.einsum("ij,ji->i", up[i], true) / lean
        light = self._light()
        y, x = np.divmod(where, n)
        k = n // len(light)
        nook, wide = light[y // k, x // k].T
        return Maps(n, where, z, at, face, slope, mix(np.concatenate([m.grain for m in firsts])), edge, nook, wide)

    def _light(self):
        """Traces how enclosed each texel is. Parts of different nodes stand apart, since they move."""
        seen, others = [], []
        rank = {id(n): i for i, n in enumerate(self.model.nodes)}
        for node in self.model.nodes:
            away = move(FAR * rank[id(node.ground)])
            for k, p in enumerate(node.parts):
                poses = [away @ q for q in p.poses]
                if p.painted:
                    seen.append(p.mesh.moved(move(0, 0, FAR * (k + 1) if p.alone else 0) @ poses.pop(0)))
                others += [p.mesh.moved(q) for q in poses]
        m = merge(seen)
        objects = [_object("bake", m.v, m.t, m.uv * [1, -1] + [0, 1], m.n)]
        if others:
            m = merge(others)
            objects.append(_object("others", m.v, m.t))
        out = _trace(objects[0], *((self.size, 24) if self.over > 1 else (self.size // 2, 12)))
        for o in objects:
            _drop(o)
        return out


def ridges(mesh, least=20.0, full=45.0):
    """For each side of each triangle, opposite its corners: how sharp an outer edge it is, and the triangle's height over it.
    Open borders are none, since another part takes over there."""
    v, t = mesh.v, mesh.t
    n, area = flats(v, t)
    side = np.stack([t[:, [1, 2]], t[:, [2, 0]], t[:, [0, 1]]], 1)
    _, ids = np.unique(np.sort(side.reshape(-1, 2), 1), axis=0, return_inverse=True)
    ids = ids.reshape(-1)
    order = np.argsort(ids, kind="stable")
    same = np.flatnonzero(np.diff(ids[order]) == 0)
    a, b = order[same], order[same + 1]
    angle = np.zeros(len(ids))
    fa, fb = a // 3, b // 3
    turn = np.degrees(np.arccos(np.clip((n[fa] * n[fb]).sum(1), -1, 1)))
    middle = v[t].mean(1)
    outer = ((middle[fb] - middle[fa]) * n[fa]).sum(1) < 0
    angle[a] = angle[b] = np.where(outer, turn, 0)
    length = np.linalg.norm(v[side[..., 1]] - v[side[..., 0]], axis=2)
    return np.clip((angle.reshape(-1, 3) - least) / (full - least), 0, 1), 2 * area[:, None] / np.maximum(length, 1e-12)


def _twice(uv):
    a, b = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    return a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]


def tangents(corner, normal, uv):
    """Per corner: the direction of growing u, and whether 'up the picture' is N x T or its opposite."""
    e, f = corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]
    a, b = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    det = a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
    u = (e * b[:, 1:] - f * a[:, 1:]) * np.sign(det)[:, None]
    size = np.linalg.norm(u, axis=1)
    u = np.where(size[:, None] > 1e-14, u / np.maximum(size, 1e-14)[:, None], [1.0, 0, 0])
    # v runs down the picture, so a face seen from outside has a negative determinant.
    hand = np.where(det < 0, 1.0, -1.0)
    # Neighbours in a chart share their tangents.
    key = np.concatenate([corner, normal, uv], 2).reshape(-1, 8)
    _, back = np.unique(np.round(key * 2e4).astype(np.int64), axis=0, return_inverse=True)
    back, total = back.reshape(-1), np.zeros((len(key), 3))
    np.add.at(total, back, np.repeat(u * np.sqrt(np.abs(det))[:, None], 3, 0))
    t = total[back].reshape(-1, 3, 3)
    t -= normal * np.einsum("aij,aij->ai", t, normal)[..., None]
    size = np.linalg.norm(t, axis=2, keepdims=True)
    side = np.cross(normal, np.where(np.abs(normal[..., :1]) < 0.9, [[[1.0, 0, 0]]], [[[0, 1.0, 0]]]))
    t = np.where(size > 1e-12, t / np.maximum(size, 1e-12), side)
    return np.concatenate([t, np.repeat(hand[:, None, None], 3, 1)], 2), hand


def rasterise(uv, n, reach=0.75):
    """Which triangle covers each texel, and the weights of its corners. Rims reach a little outwards."""
    lo = np.clip(np.floor(uv.min(1) - reach).astype(int), 0, n - 1)
    hi = np.clip(np.ceil(uv.max(1) + reach).astype(int), 1, n)
    wide, high = (hi - lo).T
    count = wide * high
    det = _twice(uv)
    count[np.abs(det) < 1e-9] = 0
    owner, weight = np.full(n * n, -1, np.int32), np.zeros((n * n, 3), np.float32)
    # Slack in units of each corner's weight: distance over height above the opposite edge.
    side = np.linalg.norm(np.roll(uv, -2, 1) - np.roll(uv, -1, 1), axis=2)
    slack = (reach * side / np.maximum(np.abs(det), 1e-9)[:, None]).astype(np.float32)
    ends = np.cumsum(count)
    a, b, d = (uv[:, 1] - uv[:, 0]).astype(np.float32), (uv[:, 2] - uv[:, 0]).astype(np.float32), det.astype(np.float32)

    def fill(start, stop):
        c = count[start:stop]
        ids = np.repeat(np.arange(start, stop), c)
        step = np.arange(len(ids)) - np.repeat(np.cumsum(c) - c, c)
        y, x = np.divmod(step, wide[ids])
        x, y = x + lo[ids, 0], y + lo[ids, 1]
        px, py = (x + 0.5 - uv[ids, 0, 0]).astype(np.float32), (y + 0.5 - uv[ids, 0, 1]).astype(np.float32)
        w1 = (px * b[ids, 1] - py * b[ids, 0]) / d[ids]
        w2 = (a[ids, 0] * py - a[ids, 1] * px) / d[ids]
        w = np.stack([1 - w1 - w2, w1, w2], 1)
        k, least = y * n + x, w.min(1)
        inside = least >= 0
        owner[k[inside]], weight[k[inside]] = ids[inside], w[inside]
        rim = np.flatnonzero(~inside & (least > -1))
        rim = rim[(w[rim] >= -slack[ids[rim]]).all(1)]
        return k[rim], ids[rim].astype(np.int32), w[rim]

    marks = np.unique(np.searchsorted(ends, np.arange(0, ends[-1], 700_000)))
    rims = list(fields.POOL.map(fill, marks, np.r_[marks[1:], len(uv)]))
    k, i, w = (np.concatenate(x) for x in zip(*rims))
    free = owner[k] < 0
    owner[k[free]], weight[k[free]] = i[free], w[free]
    where = np.flatnonzero(owner >= 0)
    return where, owner[where], weight[where]


def _object(name, v, t, uv=None, n=None):
    m = bare(v, t, name)
    if uv is not None:
        m.uv_layers.new(name="uv").uv.foreach_set("vector", np.asarray(uv, np.float32).ravel())
    if n is not None:
        m.normals_split_custom_set(np.asarray(n, np.float32).reshape(-1, 3))
    o = bpy.data.objects.new(name, m)
    bpy.context.collection.objects.link(o)
    return o


def _drop(o):
    m = o.data
    bpy.data.objects.remove(o)
    bpy.data.meshes.remove(m)


def gpu(scene):
    """Cycles on whatever is fast here."""
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "METAL", "ONEAPI"):
        try:
            prefs.compute_device_type = kind
            prefs.get_devices()
        except TypeError:
            continue
        if any(d.type == kind for d in prefs.devices):
            for d in prefs.devices:
                d.use = d.type == kind
            scene.cycles.device = "GPU"
            return
    scene.cycles.device = "CPU"


def _trace(o, size, samples):
    """Nook and openness, traced by Cycles; rows from the top."""
    scene = bpy.context.scene
    gpu(scene)
    scene.cycles.samples, scene.cycles.use_adaptive_sampling = samples, False
    image = bpy.data.images.new("light", size, size, float_buffer=True, is_data=True)
    material = bpy.data.materials.new("light")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    out, glow, mix = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeCombineColor")
    for slot, distance in (("Red", 0.012), ("Green", 0.30)):
        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 12
        ao.inputs["Distance"].default_value = distance
        links.new(ao.outputs["AO"], mix.inputs[slot])
    links.new(mix.outputs[0], glow.inputs[0])
    links.new(glow.outputs[0], out.inputs[0])
    target = nodes.new("ShaderNodeTexImage")
    target.image = image
    nodes.active = target
    o.data.materials.append(material)
    for x in bpy.context.selected_objects:
        x.select_set(False)
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    flat = np.empty(size * size * 4, np.float32)
    while True:
        # A graphics card that is short of memory refuses, or leaves whole areas black and says so only in the log.
        try:
            bpy.ops.object.bake(type="EMIT", margin=4, use_clear=True)
            image.pixels.foreach_get(flat)
            rgba = flat.reshape(-1, 4)
            lost = np.mean((rgba[:, :2] == 0).all(1)[rgba[:, 3] > 0])
        except RuntimeError:
            if scene.cycles.device == "CPU":
                raise
            lost = 1.0
        if scene.cycles.device == "CPU" or lost < 0.05:
            break
        print(f"light: {lost:.0%} lost on the graphics card, again on the processor", flush=True)
        scene.cycles.device = "CPU"
        bpy.context.preferences.addons["cycles"].preferences.compute_device_type = "NONE"
    bpy.data.images.remove(image)
    bpy.data.materials.remove(material)
    light = flat.reshape(size, size, 4)[::-1, :, :2].copy()
    light[..., 0] = 1 - light[..., 0]
    return light
