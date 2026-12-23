"""Triangles with a skin, how they pass to and from Blender, and simple forms: grids, tubes, turned parts, straps."""
from dataclasses import dataclass

import numpy as np

import rig


@dataclass
class Body:
    points: np.ndarray      # vertices, 3
    joints: np.ndarray      # vertices, 4: bones that move them
    weights: np.ndarray     # vertices, 4
    triangles: np.ndarray   # triangles, 3
    normals: np.ndarray     # triangles, 3 corners, 3
    uvs: np.ndarray         # triangles, 3 corners, 2; v grows downwards
    matter: np.ndarray      # triangles: index into `materials`
    materials: list

    def only(self, keep):
        """A body of some of the triangles, without the vertices nobody uses any more."""
        used, index = np.unique(self.triangles[keep], return_inverse=True)
        return Body(self.points[used], self.joints[used], self.weights[used], index.reshape(-1, 3), self.normals[keep], self.uvs[keep],
                    self.matter[keep], self.materials)

    def joined(self, *others):
        """All bodies as one; materials of the same name become one."""
        bodies = (self, *others)
        materials = list(dict.fromkeys(m for b in bodies for m in b.materials))
        first = np.cumsum([0] + [len(b.points) for b in bodies])
        matter = [np.array([materials.index(m) for m in b.materials])[b.matter] for b in bodies]
        return Body(*(np.concatenate([getattr(b, n) for b in bodies]) for n in ('points', 'joints', 'weights')),
                    np.concatenate([b.triangles + i for b, i in zip(bodies, first)]),
                    *(np.concatenate([getattr(b, n) for b in bodies]) for n in ('normals', 'uvs')), np.concatenate(matter), materials)

    def moved(self, points):
        """The vertices elsewhere; the normals turn with the surface but keep their hard edges."""
        before, after = smooth(self.points, self.triangles), smooth(points, self.triangles)
        normals = rig.unit(self.normals + (after - before)[self.triangles])
        return Body(points, self.joints, self.weights, self.triangles, normals, self.uvs, self.matter, self.materials)


def smooth(points, triangles):
    """A normal for every vertex; vertices at the same place share it."""
    corner = points[triangles]
    face = np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0])
    _, place = np.unique(np.round(points * 1e5).astype(int), axis=0, return_inverse=True)
    total = np.zeros((place.max() + 1, 3))
    for k in range(3):
        np.add.at(total, place.ravel()[triangles[:, k]], face)
    return rig.unit(total)[place.ravel()]


# --- Blender --------------------------------------------------------------------------------------------------------

def read(mesh, bones, materials):
    """A Blender mesh of triangles; `bones` says which bone every vertex group stands for."""
    n, corners = len(mesh.vertices), len(mesh.loops)
    points, normals, uvs = np.empty(n * 3), np.empty(corners * 3), np.empty(corners * 2)
    index, matter = np.empty(corners, int), np.empty(len(mesh.polygons), int)
    mesh.vertices.foreach_get('co', points)
    mesh.corner_normals.foreach_get('vector', normals)
    mesh.uv_layers[0].data.foreach_get('uv', uvs)
    mesh.loops.foreach_get('vertex_index', index)
    mesh.polygons.foreach_get('material_index', matter)
    joints, weights = np.zeros((n, 4), int), np.zeros((n, 4))
    for i, vertex in enumerate(mesh.vertices):
        strongest = sorted(((g.weight, int(bones[g.group])) for g in vertex.groups if g.weight > 0), reverse=True)[:4]
        for k, (w, j) in enumerate(strongest):
            joints[i, k], weights[i, k] = j, w
    weights /= np.maximum(weights.sum(1, keepdims=True), 1e-9)
    return Body(points.reshape(-1, 3), joints, weights, index.reshape(-1, 3), normals.reshape(-1, 3, 3), uvs.reshape(-1, 3, 2), matter, list(materials))


def lighter(body, count):
    """About `count` triangles instead of all, with the same skin. Needs Blender."""
    import bpy
    mesh = bpy.data.meshes.new('light')
    mesh.from_pydata(body.points.tolist(), [], body.triangles.tolist())
    mesh.uv_layers.new().data.foreach_set('uv', body.uvs.ravel())
    mesh.polygons.foreach_set('use_smooth', np.ones(len(body.triangles), bool))
    thing = bpy.data.objects.new('light', mesh)
    bpy.context.scene.collection.objects.link(thing)
    used = np.unique(body.joints)
    groups = {int(j): thing.vertex_groups.new(name=str(j)) for j in used}
    for i, (joints, weights) in enumerate(zip(body.joints.tolist(), body.weights.tolist())):
        for j, w in zip(joints, weights):
            if w > 0:
                groups[j].add([i], w, 'ADD')
    for _ in body.materials:
        mesh.materials.append(bpy.data.materials.new('light'))
    mesh.polygons.foreach_set('material_index', body.matter)
    fewer = thing.modifiers.new('fewer', 'DECIMATE')
    fewer.ratio = min(1.0, count / len(body.triangles))
    fewer.use_collapse_triangulate = True
    thing.data = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    result = read(thing.data, used, body.materials)
    bpy.data.objects.remove(thing)
    return result


# --- forms ----------------------------------------------------------------------------------------------------------

def grid(points, box, out, matter='', closed=False):
    """A surface through rows of points that faces `out`; `box` is its place on the sheet: u0, v0, u1, v1, along columns and rows."""
    points = np.asarray(points, float)
    rows, columns = points.shape[:2]
    around = np.concatenate([points[:, -2:-1], points, points[:, 1:2]], 1) if closed else points
    across = np.gradient(around, axis=1)[:, 1:-1] if closed else np.gradient(points, axis=1)
    normals = rig.unit(np.cross(across, np.gradient(points, axis=0)))
    flip = np.sum(normals * out) < 0
    v, u = np.meshgrid(np.linspace(box[1], box[3], rows), np.linspace(box[0], box[2], columns), indexing='ij')
    i = np.arange(rows * columns).reshape(rows, columns)
    a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, 1:].ravel(), i[1:, :-1].ravel()
    triangles = np.concatenate([np.stack([a, b, c], -1), np.stack([a, c, d], -1)])
    if flip:
        normals, triangles = -normals, triangles[:, ::-1]
    n = rows * columns
    return Body(points.reshape(-1, 3), np.zeros((n, 4), int), np.tile([1.0, 0, 0, 0], (n, 1)), triangles, normals.reshape(-1, 3)[triangles],
                np.stack([u, v], -1).reshape(-1, 2)[triangles], np.zeros(len(triangles), int), [matter])


def turned(profile, origin, axis, box, matter='', sides=16):
    """Something round: (radius, distance along the axis) from end to end, with a hard edge at every point."""
    axis = rig.unit(axis)
    side = rig.unit(np.cross(axis, (0, 1, 0) if abs(axis[1]) < 0.9 else (1, 0, 0)))
    angle = np.linspace(0, 2 * np.pi, sides + 1)
    ring = np.cos(angle)[:, None] * side + np.sin(angle)[:, None] * np.cross(axis, side)
    reach = np.array([d for _, d in profile], float)
    share = box[1] + (box[3] - box[1]) * (reach - reach.min()) / max(np.ptp(reach), 1e-9)
    parts = []
    for (r0, d0), (r1, d1), v0, v1 in zip(profile[:-1], profile[1:], share[:-1], share[1:]):
        rows = np.stack([np.asarray(origin) + axis * d + ring * max(r, 1e-4) for r, d in ((r0, d0), (r1, d1))])
        slope = rig.unit(np.array([d1 - d0, r0 - r1]))
        normals = np.stack([ring * slope[0] + axis * slope[1]] * 2)
        part = grid(rows, (box[0], v0, box[2], v1), normals, matter, True)
        part.normals = normals.reshape(-1, 3)[part.triangles]
        parts.append(part)
    return parts[0].joined(*parts[1:])


def tube(path, radius, box, matter='', sides=8):
    """A round line through points; its rows follow the path."""
    path = np.asarray(path, float)
    way = rig.unit(np.gradient(path, axis=0))
    side = [rig.unit(np.cross(way[0], (0, 0, 1) if abs(way[0][2]) < 0.9 else (1, 0, 0)))]
    for w in way[1:]:
        side.append(rig.unit(side[-1] - w * (side[-1] @ w)))
    side = np.array(side)
    angle = np.linspace(0, 2 * np.pi, sides + 1)
    ring = np.cos(angle)[None, :, None] * side[:, None] + np.sin(angle)[None, :, None] * np.cross(way, side)[:, None]
    return grid(path[:, None] + ring * radius, box, ring, matter, True)


def band(path, out, width, thick, box, matter=''):
    """A strap: outer face and both edges. On the sheet it runs along u."""
    path, out = np.asarray(path, float), rig.unit(out)
    side = rig.unit(np.cross(rig.unit(np.gradient(path, axis=0)), out)) * width / 2
    lift = path + out * thick
    edge = (box[0], box[1], box[2], box[1] + 0.1 * (box[3] - box[1]))
    return grid(np.stack([lift + side, lift - side]), box, out, matter).joined(
        grid(np.stack([path + side, lift + side]), edge, side, matter), grid(np.stack([path - side, lift - side]), edge, -side, matter))
