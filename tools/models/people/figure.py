"""How a person and a clip library are laid out in a glTF file.

The root bone stands on the ground between the feet and carries the person's size, so clips made for one build fit
everybody of that build. Clips turn bones; only the hips and the bones of the face also move.
"""
import numpy as np

import rig
from gltf import Gltf, y_up

UPRIGHT = rig.about((1, 0, 0), -90)
MAKER = 'helpful-drones tools/models/people'


def _joints(file, skeleton, size=1.0, twist=0.0):
    """Adds the bones as nodes; `twist` turns each a little away from rest."""
    first = len(file.tree['nodes'])
    away = rig.about((1, 1, 1), twist)
    for i, name in enumerate(skeleton.names):
        q, p = rig.mul(skeleton.rest[i], away) if i else skeleton.rest[i], skeleton.offset[i]
        if skeleton.parent[i] == 0:
            q, p = rig.mul(UPRIGHT, q), y_up(p)
        fields = {'translation': _short(p), 'rotation': _short(q)}
        if i == 0:
            fields = {'scale': [size] * 3}
        file.node(name, None if i == 0 else first + int(skeleton.parent[i]), **fields)
    return first


def _short(values, digits=7):
    return [round(float(v), digits) for v in values]


def _binds(skeleton, size):
    turns, places = rig.Motion.rest(skeleton).world()
    back = rig.to_matrix(rig.inv(rig.mul(UPRIGHT, turns[0])))
    binds = np.zeros((len(back), 4, 4))
    binds[:, :3, :3] = back / size
    binds[:, :3, 3] = -np.einsum('bij,bj->bi', back, y_up(places[0]))
    binds[:, 3, 3] = 1
    return binds.transpose(0, 2, 1)     # columns first


def _split(body):
    """Vertices as the graphics card wants them: one for every different place, normal and uv."""
    for m, name in enumerate(body.materials):
        mine = np.flatnonzero(body.matter == m)
        if not len(mine):
            continue
        corner = body.triangles[mine].ravel()
        normals, uvs = body.normals[mine].reshape(-1, 3), body.uvs[mine].reshape(-1, 2)
        key = np.column_stack([corner, np.round(normals * 200), np.round(uvs * 8192)]).astype(int)
        _, first, index = np.unique(key, axis=0, return_index=True, return_inverse=True)
        yield name, corner[first], normals[first], uvs[first], index.reshape(-1, 3)


def person(path, name, meshes, skeleton, size, materials, hidden=None):
    """`meshes` maps node names to bodies in their true size, `materials` material names to `Gltf.material` arguments; the node called
    `hidden` is not shown until the game asks for it.
    """
    file = Gltf(MAKER)
    known = {}
    bones = _joints(file, skeleton, size)
    skin = file.add('skins', {'name': name, 'joints': list(range(bones, bones + len(skeleton.names))), 'skeleton': bones,
                              'inverseBindMatrices': file.data(_binds(skeleton, size), 'f4')})
    for node, body in meshes.items():
        surfaces = []
        for matter, vertex, normals, uvs, triangles in _split(body):
            if matter not in known:
                known[matter] = file.material(matter, **materials[matter])
            surfaces.append(file.surface(known[matter], body.points[vertex], normals, uvs, triangles, body.joints[vertex], body.weights[vertex]))
        index = file.node(node, mesh=file.add('meshes', {'name': node, 'primitives': surfaces}), skin=skin)
        if node == hidden:
            file.hide(index)
    file.save(path)


def thing(path, name, body, materials, places=None):
    """A prop without bones; `places` maps names of empty nodes to points."""
    file = Gltf(MAKER)
    file.single_root()
    surfaces = [file.surface(file.material(matter, **materials[matter]), body.points[vertex], normals, uvs, triangles)
                for matter, vertex, normals, uvs, triangles in _split(body)]
    root = file.node(name, mesh=file.add('meshes', {'name': name, 'primitives': surfaces}))
    for empty, place in (places or {}).items():
        file.node(empty, root, translation=_short(y_up(place), 4))
    file.save(path)


def library(path, skeleton, clips):
    """`clips` maps names to (motion, frames per second, whether it loops). Every clip writes the same tracks, also those that
    stand still, so that nothing of the clip before remains when a player changes from one to the next.
    """
    file = Gltf(MAKER)
    # Godot drops tracks that equal the resting pose, hence bones resting a little askew
    bones = _joints(file, skeleton, twist=3.0)
    file.add('skins', {'name': 'people', 'joints': list(range(bones, bones + len(skeleton.names))), 'skeleton': bones})
    moved = {i for m, _, _ in clips.values() for i in np.flatnonzero(np.abs(m.place - skeleton.offset).max((0, 2)) > 2e-4) if i}
    for name, (motion, rate, loops) in clips.items():
        times = {}

        def key(count):
            if count not in times:
                times[count] = file.data(np.linspace(0, (len(motion) - 1) / rate, count)[:, None], 'f4', bounds=True)
            return times[count]

        channels, samplers = [], []

        def track(bone, path_, values, code, still):
            if np.abs(values - values[:1]).max() < still:
                values = values[[0, -1]]
            samplers.append({'input': key(len(values)), 'output': file.data(values, code, normalized=code == 'i2'), 'interpolation': 'LINEAR'})
            channels.append({'sampler': len(samplers) - 1, 'target': {'node': bones + bone, 'path': path_}})

        for i in range(1, len(skeleton.names)):
            q = rig.continuous(motion.turn[:, i])
            if i == 1:
                q = rig.mul(UPRIGHT, q)
            track(i, 'rotation', np.round(q * 32767), 'i2', 8)
            if i in moved:
                p = motion.place[:, i]
                track(i, 'translation', y_up(p) if i == 1 else p, 'f4', 2e-4)
        file.add('animations', {'name': f'{name}-loop' if loops else name, 'channels': channels, 'samplers': samplers})
    file.save(path)
