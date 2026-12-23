"""Reads the Rocketbox downloads: bodies with their skeleton, and motion clips. Runs inside Blender, but whatever is in the
cache can be read without it.
"""
import os
from pathlib import Path

import numpy as np

import rig
from mesh import Body, read

RAW = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw/people"

# the files hang thighs on the spine and collar bones on the neck and move them there; these parents keep them still
PARENT = {'L Thigh': 'Pelvis', 'R Thigh': 'Pelvis', 'L Clavicle': 'Spine2', 'R Clavicle': 'Spine2'}


def _open(path):
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(path))
    return next(o for o in bpy.data.objects if o.type == 'ARMATURE')


def _forward(m):
    """The files look along -y; ours look along x."""
    turned = np.array(m, float)
    turned[..., 0, :], turned[..., 1, :] = -m[..., 1, :], m[..., 0, :]
    return turned


def _plain(name):
    return name.split(' ', 1)[1]


def _skeleton(armature):
    bones = [b for b in armature.data.bones if not b.name.endswith('Nub')]
    names = [_plain(b.name) for b in bones]
    parents = [PARENT.get(n) or (_plain(b.parent.name) if b.parent else None) for n, b in zip(names, bones)]
    order, todo = [], list(range(len(names)))
    while todo:
        ready = [i for i in todo if parents[i] is None or parents[i] in {names[j] for j in order}]
        order += ready
        todo = [i for i in todo if i not in ready]
    names, parents = [names[i] for i in order], [parents[i] for i in order]
    rest = _forward(np.array([armature.matrix_world @ bones[i].matrix_local for i in order]))
    turns, places = rig.from_matrix(rest[:, :3, :3] / np.linalg.norm(rest[:, :3, 0], axis=1)[:, None, None]), rest[:, :3, 3]
    parent = np.array([-1] + [names.index(p) + 1 if p else 0 for p in parents])
    turns, places = np.concatenate([[[0, 0, 0, 1.0]], turns]), np.concatenate([[[0, 0, 0.0]], places])
    above = np.maximum(parent, 0)
    offset = rig.turn(rig.inv(turns[above]), places - places[above])
    return rig.Skeleton(('Bip01',) + tuple('Bip01 ' + n for n in names), parent, offset, rig.mul(rig.inv(turns[above]), turns))


def body(folder, cache=None):
    """The body in the pose it was modelled in, and its skeleton."""
    kept = cache and Path(cache) / f'{folder}.npz'
    if kept and kept.exists():
        d = np.load(kept)
        return (Body(*(d[n] for n in ('points', 'joints', 'weights', 'triangles', 'normals', 'uvs', 'matter')), d['materials'].tolist()),
                rig.Skeleton(tuple(d['names'].tolist()), d['parent'], d['offset'], d['rest']))
    armature = _open(RAW / folder / f'{folder}.fbx')
    skeleton = _skeleton(armature)
    thing = next(o for o in armature.children if o.type == 'MESH')
    found = read(thing.data, [skeleton[_plain(g.name)] for g in thing.vertex_groups], [m.name.split('_', 1)[1] for m in thing.data.materials])
    world = np.array(thing.matrix_world)
    found.points = _ahead(found.points @ world[:3, :3].T + world[:3, 3])
    found.normals = _ahead(rig.unit(found.normals @ world[:3, :3].T))
    found.uvs[..., 1] = 1 - found.uvs[..., 1]
    if kept:
        kept.parent.mkdir(parents=True, exist_ok=True)
        np.savez_compressed(kept, **{n: getattr(found, n) for n in ('points', 'joints', 'weights', 'triangles', 'normals', 'uvs', 'matter')},
                            materials=np.array(found.materials), names=np.array(skeleton.names), parent=skeleton.parent,
                            offset=skeleton.offset, rest=skeleton.rest)
    return found, skeleton


def _ahead(v):
    return np.stack([-v[..., 1], v[..., 0], v[..., 2]], -1)


def clip(name, skeleton, cache=None):
    """A recorded clip on the given skeleton, 30 frames a second, with its journey still in it."""
    kept = cache and Path(cache) / f'{name}.npz'
    if kept and kept.exists():
        data = np.load(kept)
        turns, places = data['turns'], data['places']
    else:
        import bpy
        armature = _open(RAW / 'clips' / f'{name}.fbx')
        bones = {_plain(b.name): b for b in armature.pose.bones if not b.name.endswith('Nub')}
        first, last = (int(round(f)) for f in armature.animation_data.action.frame_range)
        order = [n[6:] for n in skeleton.names[1:]]
        world = np.empty((last - first + 1, len(order), 4, 4))
        for f in range(first, last + 1):
            bpy.context.scene.frame_set(f)
            for j, n in enumerate(order):
                world[f - first, j] = armature.matrix_world @ bones[n].matrix
        world = _forward(world)
        turns = rig.from_matrix(world[..., :3, :3] / np.linalg.norm(world[..., :3, 0], axis=-1)[..., None, None])
        places = world[..., :3, 3]
        if kept:
            kept.parent.mkdir(parents=True, exist_ok=True)
            np.savez_compressed(kept, turns=turns, places=places)
    motion = rig.Motion.rest(skeleton, len(turns))
    root = np.tile([0.0, 0, 0, 1], (len(turns), 1))
    for i, p in enumerate(skeleton.parent[1:], 1):
        above = turns[:, p - 1] if p > 0 else root
        motion.turn[:, i] = rig.continuous(rig.mul(rig.inv(above), turns[:, i - 1]))
        if 'Bip01 Head' in _ancestors(skeleton, i):
            motion.place[:, i] = rig.turn(rig.inv(above), places[:, i - 1] - places[:, p - 1])
    motion.hips = places[:, 0]
    return motion


def _ancestors(skeleton, i):
    names = []
    while skeleton.parent[i] >= 0:
        i = skeleton.parent[i]
        names.append(skeleton.names[i])
    return names
