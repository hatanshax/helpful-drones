"""Writes a model as glTF: y up, one mesh per node, one surface per material."""

import json

import numpy as np

from .atlas import tangents
from .field import turn
from .model import PAINTED

UP = turn("x", -90)[:3, :3]

LAMP = {
    "name": "light_lamp",
    "pbrMetallicRoughness": {"baseColorFactor": [0.80, 0.80, 0.76, 1], "metallicFactor": 0, "roughnessFactor": 0.18},
    "emissiveFactor": [1.0, 0.96, 0.88],
    "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 2.0}},
}


def glowing(picture, strength=1.8):
    """Makes a painted surface shine in its own colours."""
    return {"emissiveTexture": picture, "emissiveFactor": [1, 1, 1], "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": strength}}}


def sheer(name, picture):
    """A flat thing that is mostly not there."""
    return {"name": name, "pbrMetallicRoughness": {"baseColorTexture": picture, "metallicFactor": 0, "roughnessFactor": 0.6}, "alphaMode": "BLEND", "doubleSided": True}


def painted(name, files, **more):
    """A surface with the usual three pictures."""
    color, normal, arm = files
    return {
        "name": name,
        "pbrMetallicRoughness": {"baseColorTexture": color, "metallicRoughnessTexture": arm},
        "normalTexture": normal,
        "occlusionTexture": arm,
        **more,
    }


class _File:
    def __init__(self):
        self.data, self.views, self.accessors, self.images = bytearray(), [], [], []

    def store(self, a, target, kind, extent=False):
        self.data += b"\0" * (-len(self.data) % 4)
        self.views.append({"buffer": 0, "byteOffset": len(self.data), "byteLength": a.nbytes, "target": target})
        self.data += a.tobytes()
        entry = {"bufferView": len(self.views) - 1, "componentType": {"f": 5126, "H": 5123, "I": 5125}[a.dtype.char], "count": len(a), "type": kind}
        if extent:
            entry |= {"min": a.min(0).tolist(), "max": a.max(0).tolist()}
        self.accessors.append(entry)
        return len(self.accessors) - 1

    def texture(self, file):
        if file not in self.images:
            self.images.append(file)
        return {"index": self.images.index(file)}


def _surface(out, meshes, pivot, bent):
    """Joins meshes about a pivot into one indexed triangle list."""
    p = np.concatenate([m.v[m.t] for m in meshes])
    n = np.concatenate([m.n for m in meshes])
    uv = np.concatenate([m.uv for m in meshes])
    row = [(p - pivot) @ UP.T, n @ UP.T, uv]
    if bent:
        t, _ = tangents(p, n, uv)
        row.append(np.concatenate([t[..., :3] @ UP.T, t[..., 3:]], 2))
    a = np.concatenate(row, 2).reshape(-1, sum(x.shape[2] for x in row))
    scale = np.r_[np.full(3, 1e6), np.full(3, 1e3), np.full(2, 1e6), np.full(a.shape[1] - 8, 2e2)]
    _, first, back = np.unique(np.round(a * scale).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    # Vertices in the order the triangles meet them.
    order = np.argsort(first)
    rank = np.empty_like(order)
    rank[order] = np.arange(len(order))
    a, ids = a[first[order]].astype(np.float32), rank[back.reshape(-1)]
    names = {"POSITION": (0, 3, "VEC3"), "NORMAL": (3, 6, "VEC3"), "TEXCOORD_0": (6, 8, "VEC2")}
    if bent:
        names["TANGENT"] = (8, 12, "VEC4")
    attributes = {k: out.store(a[:, i:j].copy(), 34962, t, k == "POSITION") for k, (i, j, t) in names.items()}
    return {"attributes": attributes, "indices": out.store(ids.astype(np.uint16 if len(a) < 65536 else np.uint32), 34963, "SCALAR")}, len(a)


def write(model, folder, materials):
    """`materials` turns a name into its description, given a function that names a texture file. Returns vertices per node."""
    out, nodes, meshes, table, counts = _File(), [], [], [], {}
    index = {}

    def shape(node):
        source, under = node.like or node, node.under
        key = (source.name, tuple(under.ravel()))
        if key in index:
            return index[key]
        groups = {}
        for p in source.parts:
            for q in p.poses:
                groups.setdefault(p.material, []).append(p.mesh.moved(q))
        prims = []
        for name, parts in groups.items():
            parts = [m.moved(under @ _shift(-source.at)) for m in parts]
            if name not in table:
                table.append(name)
            entry, count = _surface(out, parts, np.zeros(3), name in (*PAINTED, "belt"))
            prims.append(entry | {"material": table.index(name)})
            counts[node.name] = counts.get(node.name, 0) + count
        meshes.append({"name": source.name if source is node else node.name, "primitives": prims})
        index[key] = len(meshes) - 1
        return index[key]

    ids = {}
    for node in model.nodes:
        at = UP @ (node.at - (node.parent.at if node.parent else 0))
        entry = {"name": node.name}
        if np.abs(at).max() > 0:
            entry["translation"] = at.round(6).tolist()
        if (node.like or node).parts:
            entry["mesh"] = shape(node)
        ids[node.name] = len(nodes)
        nodes.append(entry)
    for m in model.marks:
        at = UP @ (m.at - (m.parent.at if m.parent else 0))
        entry = {"name": m.name, "translation": at.round(6).tolist()}
        x = UP @ (np.array(m.x, float) / np.linalg.norm(m.x))
        if x[0] < 0.999999:
            entry["rotation"] = _swing(x).round(7).tolist()
        ids[m.name] = len(nodes)
        nodes.append(entry)
    roots = []
    for x in (*model.nodes, *model.marks):
        if x.parent:
            nodes[ids[x.parent.name]].setdefault("children", []).append(ids[x.name])
        else:
            roots.append(ids[x.name])
    described = [materials(name, out.texture) for name in table]
    doc = {
        "asset": {"version": "2.0", "generator": "helpful-drones tools/models"},
        "scene": 0,
        "scenes": [{"name": model.name, "nodes": roots}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": described,
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
        "textures": [{"source": i, "sampler": 0} for i in range(len(out.images))],
        "images": [{"uri": f, "mimeType": "image/png" if f.endswith("png") else "image/jpeg"} for f in out.images],
        "accessors": out.accessors,
        "bufferViews": out.views,
        "buffers": [{"uri": f"{model.name}.bin", "byteLength": len(out.data)}],
    }
    used = sorted({e for m in described for e in m.get("extensions", {})})
    if used:
        doc["extensionsUsed"] = used
    with open(f"{folder}/{model.name}.bin", "wb") as f:
        f.write(out.data)
    with open(f"{folder}/{model.name}.gltf", "w") as f:
        json.dump(doc, f, separators=(",", ":"))
    return counts


def _shift(at):
    m = np.eye(4)
    m[:3, 3] = at
    return m


def _swing(x):
    """The shortest turn (quaternion) that brings the x axis to `x`."""
    if x[0] < -0.999999:
        return np.array([0.0, 1.0, 0.0, 0.0])
    q = np.array([0.0, -x[2], x[1], 1 + x[0]])
    return q / np.linalg.norm(q)
