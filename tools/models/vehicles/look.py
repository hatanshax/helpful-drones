"""Photographs exported vehicles in a neutral studio, for judging them.

blender -b --factory-startup -P tools/models/vehicles/look.py -- <file.gltf> <picture.png> [view …] [--size 900x640] [--columns 2] [--samples 48]

A view is `azimuth,elevation,distance[,x,y,z[,lens]]`: degrees from the nose to the left, degrees up, metres, target, mm.
"""

import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector
from PIL import Image

sys.path[:0] = [str(p) for p in Path(__file__).resolve().parents[:2]]
sys.dont_write_bytecode = True

from kit.atlas import gpu  # noqa: E402


def option(args, name, default):
    if name not in args:
        return default
    k = args.index(name)
    value = args[k + 1]
    del args[k : k + 2]
    return value


def studio(low, size):
    """A seamless grey sweep under three soft boxes."""
    scene = bpy.context.scene
    world = bpy.data.worlds.new("studio")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.66, 0.67, 0.68, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.45
    paper = bpy.data.materials.new("paper")
    paper.use_nodes = True
    paper.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.42, 0.43, 0.44, 1)
    paper.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.7
    if low is not None:
        bpy.ops.mesh.primitive_plane_add(size=80 * size, location=(0, 0, low))
        bpy.context.object.data.materials.append(paper)
    for place, extent, power in (((1.6, 2.2, 2.6), 2.0, 150), ((1.2, -3.0, 1.2), 2.4, 60), ((-3.0, 0.4, 2.2), 1.6, 90)):
        lamp = bpy.data.lights.new("box", "AREA")
        lamp.shape, lamp.size, lamp.energy = "SQUARE", extent * size, power * size * size
        o = bpy.data.objects.new("box", lamp)
        o.location = Vector(place) * size
        o.rotation_euler = (-o.location).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(o)


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    size = tuple(map(int, option(args, "--size", "900x640").split("x")))
    columns, samples = int(option(args, "--columns", "2")), int(option(args, "--samples", "48"))
    hidden = option(args, "--hide", "disc").split(",")
    turns = option(args, "--turn", "")
    ground = option(args, "--ground", "")
    source, target, *views = args
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=source)
    for o in bpy.data.objects:
        if any(o.name.startswith(h) for h in hidden if h):
            o.hide_render = True
    for t in filter(None, turns.split(";")):
        # name:axis:degrees or name:shift:metres
        name, axis, amount = t.split(":")
        o = bpy.data.objects[name]
        if axis == "shift":
            o.location.z += float(amount)
        else:
            o.rotation_mode = "XYZ"
            setattr(o.rotation_euler, axis, math.radians(float(amount)))
    bpy.context.view_layer.update()
    corners = [o.matrix_world @ Vector(c) for o in bpy.data.objects if o.type == "MESH" and not o.hide_render for c in o.bound_box]
    low, high = (Vector([f(c[i] for c in corners) for i in range(3)]) for f in (min, max))
    studio(None if ground == "none" else float(ground) if ground else low.z, max((high - low).length / 2, 0.5))
    scene = bpy.context.scene
    gpu(scene)
    scene.cycles.samples, scene.cycles.use_denoising, scene.cycles.denoiser = samples, True, "OPENIMAGEDENOISE"
    scene.cycles.denoising_use_gpu = True
    scene.render.use_persistent_data = True
    scene.view_settings.view_transform = "Khronos PBR Neutral"
    scene.render.resolution_x, scene.render.resolution_y = size
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    shots = []
    for k, view in enumerate(views or ["35,22,2.6"]):
        v = [float(x) for x in view.split(",")]
        at = Vector(v[3:6]) if len(v) >= 6 else (low + high) / 2
        a, e = math.radians(v[0]), math.radians(v[1])
        camera.location = at + v[2] * Vector((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e)))
        camera.rotation_euler = (at - camera.location).to_track_quat("-Z", "Y").to_euler()
        camera.data.lens = v[6] if len(v) > 6 else 60
        camera.data.clip_start = 0.01
        scene.render.filepath = f"{target}.{k}.png"
        bpy.ops.render.render(write_still=True)
        shots.append(np.asarray(Image.open(scene.render.filepath).convert("RGB")))
        Path(scene.render.filepath).unlink()
    while len(shots) % columns:
        shots.append(np.zeros_like(shots[0]))
    rows = [np.concatenate(shots[i : i + columns], 1) for i in range(0, len(shots), columns)]
    Image.fromarray(np.concatenate(rows)).save(target)


main()
