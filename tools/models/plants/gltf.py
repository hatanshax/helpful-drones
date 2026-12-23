"""Writes plant meshes as glTF. The third and fourth set of texture coordinates carry `Mesh.data` (Godot reads them as CUSTOM0)."""
from __future__ import annotations

import json
from pathlib import Path

import numpy as np

from geometry import Mesh, across

FLOAT, UINT, USHORT = 5126, 5125, 5123


def upright(v: np.ndarray) -> np.ndarray:
    """From Blender's axes (z up) to glTF's (y up)."""
    return np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1)


def write(path: Path, levels: dict[str, dict[str, Mesh]]) -> None:
    """One node per level, one surface per material; materials carry names only."""
    names = list(dict.fromkeys(name for parts in levels.values() for name in parts))
    chunks, views, accessors, meshes, nodes = [], [], [], [], []

    def store(array: np.ndarray, kind: str, component: int, target: int, bounds: bool = False) -> int:
        raw = array.tobytes()
        offset = sum(map(len, chunks))
        chunks.append(raw + b"\0" * (-len(raw) % 4))
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(raw), "target": target})
        accessor = {"bufferView": len(views) - 1, "componentType": component, "count": len(array), "type": kind}
        if bounds:
            accessor |= {"min": array.min(0).tolist(), "max": array.max(0).tolist()}
        accessors.append(accessor)
        return len(accessors) - 1

    vertex = lambda a, kind, bounds=False: store(np.ascontiguousarray(a, np.float32), kind, FLOAT, 34962, bounds)
    for level, parts in levels.items():
        surfaces = []
        for name, m in parts.items():
            along = across(m.n, m.t)
            # The picture's y axis has to come out as cross(normal, tangent) * w, also where the light normal looks away from the card's face.
            hand = np.sign(np.einsum("ij,ij->i", np.cross(m.n, along), m.up))
            tangent = np.concatenate([upright(along), np.where(hand == 0, 1, hand)[:, None]], 1)
            index = m.f.astype(np.uint16 if len(m.p) < 65536 else np.uint32).ravel()
            surfaces.append({
                "attributes": {
                    "POSITION": vertex(upright(m.p), "VEC3", True), "NORMAL": vertex(upright(m.n), "VEC3"), "TANGENT": vertex(tangent, "VEC4"),
                    "TEXCOORD_0": vertex(m.uv, "VEC2"), "TEXCOORD_2": vertex(m.data[:, :2], "VEC2"), "TEXCOORD_3": vertex(m.data[:, 2:], "VEC2"),
                },
                "indices": store(index, "SCALAR", USHORT if index.dtype == np.uint16 else UINT, 34963), "material": names.index(name),
            })
        meshes.append({"name": level, "primitives": surfaces})
        nodes.append({"name": level, "mesh": len(meshes) - 1})
    blob = b"".join(chunks)
    path.with_suffix(".bin").write_bytes(blob)
    path.write_text(json.dumps({
        "asset": {"version": "2.0", "generator": "helpful-drones plants"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes, "meshes": meshes, "materials": [{"name": n} for n in names], "accessors": accessors, "bufferViews": views,
        "buffers": [{"uri": path.with_suffix(".bin").name, "byteLength": len(blob)}],
    }, separators=(",", ":")))

