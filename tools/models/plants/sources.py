"""Leaves and tufts cut out of scanned plants (Poly Haven, CC0). Only the pieces needed are read from the files."""
from __future__ import annotations

import json
import os
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image

from atlas import linear
from shoots import Solid

RAW = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw/models"


def photograph(folder: str, name: str | None = None, kind: str = "diff") -> Path:
    return RAW / folder / "textures" / f"{name or folder}_{kind}_1k.jpg"


def scan(folder: str, node: str | None = None, part: int = 0, most: int | None = None) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Points (z up, metres), texture coordinates (v downwards) and triangles of one part of a scan, or of its first `most` triangles."""
    about = json.loads((RAW / folder / f"{folder}.gltf").read_text())
    blob = np.memmap(RAW / folder / about["buffers"][0]["uri"], np.uint8, "r")
    mesh = next(n["mesh"] for n in about["nodes"] if "mesh" in n and (node is None or n["name"].startswith(node)))
    surface = about["meshes"][mesh]["primitives"][part]

    def read(index: int, count: int | None = None) -> np.ndarray:
        a = about["accessors"][index]
        view = about["bufferViews"][a["bufferView"]]
        kind = np.dtype({5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]])
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
        first = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        stride = view.get("byteStride", kind.itemsize * wide)
        count = min(count or a["count"], a["count"])
        raw = np.lib.stride_tricks.as_strided(blob[first:], (count, stride), (stride, 1))[:, : kind.itemsize * wide]
        return np.ascontiguousarray(raw).view(kind).reshape(count, wide)

    f = read(surface["indices"], most * 3 if most else None).astype(np.int64).reshape(-1, 3)
    used, f = np.unique(f, return_inverse=True)
    f = f.reshape(-1, 3)
    p = read(surface["attributes"]["POSITION"])[used].astype(float)
    uv = read(surface["attributes"]["TEXCOORD_0"])[used].astype(float)
    return np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1), uv, f


def islands(count: int, f: np.ndarray) -> np.ndarray:
    """For each point the number of the connected piece it belongs to."""
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import connected_components

    a, b = f[:, [0, 1]].ravel(), f[:, [1, 2]].ravel()
    return connected_components(coo_matrix((np.ones(len(a)), (a, b)), (count, count)), directed=False)[1]


@lru_cache(maxsize=4)
def _read(photo: Path) -> np.ndarray:
    return linear(np.asarray(Image.open(photo).convert("RGB"), np.float32) / 255)


def tone(uv: np.ndarray, f: np.ndarray, photo: Path) -> np.ndarray:
    """The middling colour (linear) of what the triangles cut out of a photograph."""
    picture = _read(photo)
    size = np.array(picture.shape[1::-1])
    at = np.clip((uv[f].mean(1) % 1 * size).astype(int), 0, size - 1)
    c = picture[at[:, 1], at[:, 0]]
    return np.median(c[c[:, 1] > 0.012], 0) if (c[:, 1] > 0.012).any() else np.ones(3)


def leaves(folder: str, part: int = 0, name: str | None = None, tip: tuple[int, int] | None = (0, -1), green: float = 1.0, most: int = 60000) -> list[Solid]:
    """Every different leaf of a scan, laid flat: from its foot at the origin to its tip at x = 1, upper side towards z.

    Scans repeat a few photographed leaves many times; one of each is kept. `tip` is where the tips point to in the photograph
    (None: away from the stalk, the light end), `green` how much more green than red a leaf has to be."""
    p, uv, f = scan(folder, None, part, most)
    piece = islands(len(p), f)
    order = np.argsort(piece, kind="stable")
    groups = np.split(order, np.flatnonzero(np.diff(piece[order])) + 1)
    face = piece[f[:, 0]]
    found: dict[tuple, Solid] = {}
    for g in groups:
        q = uv[g] % 1.0
        middle = q.mean(0)
        key = tuple(np.round(middle * 12))
        if len(g) < 10 or key in found:
            continue
        q = q * [1, -1]  # y up
        axis = np.linalg.svd(q - q.mean(0), full_matrices=False)[2][0]
        number = np.zeros(len(p), np.int64)
        number[g] = np.arange(len(g))
        faces = number[f[face == piece[g[0]]]]
        if tip:
            axis = axis * np.sign(axis @ np.array([tip[0], -tip[1]]))
        else:
            a, b, c = (q[faces[:, i]] for i in range(3))
            area = np.abs((b - a)[:, 0] * (c - a)[:, 1] - (b - a)[:, 1] * (c - a)[:, 0])
            heavy = (area[:, None] * (a + b + c) / 3).sum(0) / area.sum()
            axis = axis * np.sign(heavy @ axis - (np.min(q @ axis) + np.max(q @ axis)) / 2)
        x = q @ axis
        size = np.ptp(x)
        foot = q[x <= x.min() + 0.04 * size].mean(0)
        side = np.array([-axis[1], axis[0]])
        flat = np.stack([(q - foot) @ axis, (q - foot) @ side, np.zeros(len(q))], 1) / size
        a, b, c = (flat[faces[:, i]] for i in range(3))
        faces = np.where((np.cross(b - a, c - a)[:, 2] < 0)[:, None], faces[:, ::-1], faces)
        # Twigs and stalks are slender or full of gaps, pieces of bark fill their rectangle, flowers are not green.
        area, wide = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1).sum(), np.ptp(flat[:, 1])
        if not (0.28 < wide < 0.85 and 0.5 < area / wide < 0.76):
            continue
        shade = tone(uv[g], faces, photograph(folder, name))
        if shade[1] < green * shade[0]:
            continue
        found[key] = Solid(flat, faces, np.ones((len(g), 3)), uv[g], photograph(folder, name))
    return list(found.values())


def tuft(folder: str, node: str, part: int = 0) -> Solid:
    """A whole scanned plant, standing at the origin."""
    p, uv, f = scan(folder, node, part)
    foot = p[p[:, 2] < p[:, 2].min() + 0.15 * np.ptp(p[:, 2])].mean(0)
    return Solid(p - [foot[0], foot[1], 0], f, np.ones((len(p), 3)), uv, photograph(folder))
