"""Finely modelled CC0 things (Poly Haven) brought down to a few hundred triangles.

A `Scan` keeps the fine surface as a cloud of points with colour, roughness and true normal. The coarse mesh cut from it
is painted, and gets its normal map, from whatever point lies nearest.
"""

import json
import os
from pathlib import Path

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from PIL import Image
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

from kit import mesh as meshes
from kit.art import light

RAW = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw/models"
KINDS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


class Scan:
    """`nodes`: only these (all, if none are named). `pose` turns metres with z up into the frame that is wanted."""

    def __init__(self, folder, nodes=(), pose=np.eye(4), points=500_000, seed=1):
        self.folder = RAW / folder
        self.about = json.loads((self.folder / f"{folder}.gltf").read_text())
        self.blob = np.memmap(self.folder / Path(self.about["buffers"][0]["uri"]).name, np.uint8, "r")
        pose = np.asarray(pose, float) @ np.array([[1, 0, 0, 0], [0, 0, -1, 0], [0, 1, 0, 0], [0, 0, 0, 1.0]])
        pieces = []
        for n in self.about["nodes"]:
            if "mesh" in n and (not nodes or n["name"] in nodes):
                here = pose @ _placed(n)
                pieces += [self._piece(p, here) for p in self.about["meshes"][n["mesh"]]["primitives"]]
        first = np.cumsum([0] + [len(p[0]) for p in pieces])
        self.v = np.concatenate([p[0] for p in pieces])
        t = np.concatenate([p[3] + k for p, k in zip(pieces, first)])
        # What is hidden inside would only bleed through at the seams.
        seen = _seen(self.v, t)
        self.t = t[seen]
        ends = np.cumsum([len(p[3]) for p in pieces])[:-1]
        self._scatter([(v, n, uv, k[s], looks) for (v, n, uv, k, looks), s in zip(pieces, np.split(seen, ends)) if s.any()], points, np.random.default_rng(seed))

    def _read(self, index):
        a = self.about["accessors"][index]
        view = self.about["bufferViews"][a["bufferView"]]
        kind, wide = np.dtype({5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]), KINDS[a["type"]]
        first, stride = view.get("byteOffset", 0) + a.get("byteOffset", 0), view.get("byteStride", kind.itemsize * wide)
        raw = np.lib.stride_tricks.as_strided(self.blob[first:], (a["count"], stride), (stride, 1))[:, : kind.itemsize * wide]
        return np.ascontiguousarray(raw).view(kind).reshape(a["count"], wide)

    def _piece(self, primitive, here):
        a = primitive["attributes"]
        v, n, uv = (self._read(a[k]).astype(float) for k in ("POSITION", "NORMAL", "TEXCOORD_0"))
        t = self._read(primitive["indices"]).astype(np.int64).reshape(-1, 3)
        n = n @ np.linalg.inv(here[:3, :3])
        return v @ here[:3, :3].T + here[:3, 3], n / np.linalg.norm(n, axis=1)[:, None], uv, t, self._pictures(primitive["material"])

    def _pictures(self, index):
        """Linear colour, occlusion-roughness-metal, normal."""
        m = self.about["materials"][index]
        p = m.get("pbrMetallicRoughness", {})
        file = lambda k: Image.open(self.folder / "textures" / Path(self.about["images"][self.about["textures"][k["index"]]["source"]]["uri"]).name).convert("RGB")
        read = lambda k, other: np.asarray(file(k), np.float32) / 255 if k else np.full((1, 1, 3), other, np.float32)
        colour = light(read(p.get("baseColorTexture"), 1.0)) * np.float32(p.get("baseColorFactor", [1, 1, 1, 1])[:3])
        return colour, read(p.get("metallicRoughnessTexture"), [1, p.get("roughnessFactor", 0.5), p.get("metallicFactor", 0.0)]), read(m.get("normalTexture"), [0.5, 0.5, 1]) * 2 - 1

    def _scatter(self, pieces, points, rng):
        areas = [meshes.flats(v, t)[1] for v, _, _, t, _ in pieces]
        total = sum(a.sum() for a in areas)
        out = []
        for (v, n, uv, t, pictures), a in zip(pieces, areas):
            k = rng.choice(len(t), round(points * a.sum() / total), p=a / a.sum())
            w = rng.random((len(k), 2))
            w = np.where(w.sum(1, keepdims=True) > 1, 1 - w, w)
            w = np.c_[1 - w.sum(1), w]
            mix = lambda x: np.einsum("ij,ijk->ik", w, x[t[k]])
            at, face, look = mix(v), mix(n), mix(uv)
            face /= np.maximum(np.linalg.norm(face, axis=1), 1e-9)[:, None]
            # Tangents from how the picture lies on each triangle.
            (e, f), (g, h) = [[x[t[k, j]] - x[t[k, 0]] for j in (1, 2)] for x in (v, uv)]
            det = g[:, 0] * h[:, 1] - h[:, 0] * g[:, 1]
            det = np.where(np.abs(det) < 1e-12, 1e-12, det)[:, None]
            right, down = (e * h[:, 1:] - f * g[:, 1:]) / det, (f * g[:, :1] - e * h[:, :1]) / det
            unit = lambda x: x / np.maximum(np.linalg.norm(x, axis=1), 1e-9)[:, None]
            right = unit(right - face * np.einsum("ij,ij->i", right, face)[:, None])
            down = unit(down - face * np.einsum("ij,ij->i", down, face)[:, None])
            colour, arm, bump = (p[(look[:, 1] % 1 * p.shape[0]).astype(int), (look[:, 0] % 1 * p.shape[1]).astype(int)] for p in pictures)
            true = unit(right * bump[:, :1] - down * bump[:, 1:2] + face * np.maximum(bump[:, 2:], 0.1))
            out.append([np.asarray(x, np.float32) for x in (at, face, colour, arm, true)])
        self.at, self.face, self.rgb, self.arm, self.true = (np.concatenate(x) for x in zip(*out))
        self.tree = cKDTree(np.c_[self.at, self.face * 0.02])

    def coarse(self, faces, limit=40.0, bend=55.0, least=0.0, skin=0.0):
        """A mesh of about that many triangles, without loose pieces shorter than `least`. Things made of hundreds of pieces need
        one closed `skin` around them first, which is as fine as this many metres."""
        v, t, _ = meshes.weld(self.v, self.t, 3e-4)
        if least:
            link = np.r_[t[:, [0, 1]], t[:, [1, 2]]]
            count, piece = connected_components(coo_matrix((np.ones(len(link)), link.T), (len(v),) * 2), directed=False)
            lo, hi = np.full((count, 3), np.inf), np.full((count, 3), -np.inf)
            np.minimum.at(lo, piece, v)
            np.maximum.at(hi, piece, v)
            t = t[np.linalg.norm(hi - lo, axis=1)[piece[t[:, 0]]] > least]
        used, t = np.unique(t, return_inverse=True)
        v, t = v[used], t.reshape(-1, 3)
        if skin:
            v, t = meshes.skin(v, t, skin)
        return meshes.finish(*meshes.thin(v, t, min(1.0, faces / len(t))), limit, bend)

    # What the kit asks of a part's field.
    def normals(self, p, n):
        self.near = self.tree.query(np.c_[p.T, n.T * 0.02], workers=4)[1]
        return self.true[self.near].T

    def paint(self, c, name):
        """Colours the part whose normals were asked for last."""
        i = c.on(name)
        c.rgb[i], c.rough[i], c.metal[i] = self.rgb[self.near], self.arm[self.near, 1], self.arm[self.near, 2]
        c.dim[i] *= 0.4 + 0.6 * self.arm[self.near, 0]
        c.high[i] = 0
        return i


def _placed(node):
    m = np.eye(4)
    x, y, z, w = node.get("rotation", (0, 0, 0, 1))
    m[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) * node.get("scale", (1, 1, 1))
    m[:3, 3] = node.get("translation", (0, 0, 0))
    return m


def _seen(v, t, rays=24):
    """Triangles that some ray leaves without hitting anything, from their middle or from near a corner."""
    tree = BVHTree.FromPolygons(v.tolist(), t.tolist())
    n, _ = meshes.flats(v, t)
    k = np.arange(rays) + 0.5
    lift, turn = 1 - 2 * k / rays, k * np.pi * (1 + 5**0.5)
    ways = np.stack([np.sqrt(1 - lift**2) * np.cos(turn), np.sqrt(1 - lift**2) * np.sin(turn), lift], 1)
    out = np.zeros(len(t), bool)
    for spot in ([1 / 3] * 3, [0.86, 0.07, 0.07], [0.07, 0.86, 0.07], [0.07, 0.07, 0.86]):
        for i in np.flatnonzero(~out):
            at = np.dot(spot, v[t[i]]) + n[i] * 1e-4
            out[i] = any(tree.ray_cast(Vector(at + w * 1e-4), Vector(w))[0] is None for w in ways[ways @ n[i] > 0.12])
    return out
