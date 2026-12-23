"""Photographs what a surface is made of, not how it is lit: colour, normal and occlusion seen through a level lens (Cycles)."""
from __future__ import annotations

import os
import tempfile
from pathlib import Path

import bpy
import numpy as np
import OpenImageIO as oiio

from atlas import Picture

SCRATCH = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "work/plants"


class Studio:
    """The camera looks down the z axis at the xy plane, x to the right and y up in the picture."""

    def __init__(self, samples: int = 64):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.scene = scene = bpy.context.scene
        scene.render.engine = "CYCLES"
        cycles = scene.cycles
        try:
            prefs = bpy.context.preferences.addons["cycles"].preferences
            prefs.compute_device_type = "OPTIX"
            prefs.get_devices()
            for d in prefs.devices:
                d.use = d.type == "OPTIX"
            cycles.device = "GPU" if any(d.use for d in prefs.devices) else "CPU"
        except TypeError:
            cycles.device = "CPU"
        cycles.samples = samples
        cycles.use_adaptive_sampling = False
        cycles.use_denoising = False
        cycles.pixel_filter_type = "BOX"
        cycles.max_bounces = 0
        cycles.transparent_max_bounces = 256
        scene.render.film_transparent = True
        scene.render.use_persistent_data = False
        scene.view_settings.view_transform = "Raw"
        scene.render.resolution_percentage = 100
        out = scene.render.image_settings
        out.media_type = "MULTI_LAYER_IMAGE"
        out.file_format = "OPEN_EXR_MULTILAYER"
        out.color_depth = "32"
        out.exr_codec = "NONE"
        layer = bpy.context.view_layer
        for name in ("shape", "extra"):
            layer.aovs.add().name = name
        camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
        camera.data.type = "ORTHO"
        camera.data.clip_end = 1000
        scene.collection.objects.link(camera)
        scene.camera = self.camera = camera
        self.images: dict[tuple, bpy.types.Image] = {}

    # Things to photograph

    def image(self, path: Path, colour: bool = True):
        key = (str(path), colour)
        if key not in self.images:
            image = bpy.data.images.load(str(path))
            image.colorspace_settings.name = "sRGB" if colour else "Non-Color"
            self.images[key] = image
        return self.images[key]

    def mesh(self, name: str, points, faces, material, uv=None, attributes: dict | None = None, smooth=False, normals=None):
        """`uv` and `attributes` are given per point, `uv` with v upwards as Blender wants it."""
        data = bpy.data.meshes.new(name)
        faces = np.asarray(faces, np.int32)
        data.vertices.add(len(points))
        data.vertices.foreach_set("co", np.asarray(points, np.float32).ravel())
        data.loops.add(faces.size)
        data.loops.foreach_set("vertex_index", faces.ravel())
        data.polygons.add(len(faces))
        data.polygons.foreach_set("loop_start", np.arange(0, faces.size, 3, dtype=np.int32))
        data.update(calc_edges=True)
        data.polygons.foreach_set("use_smooth", np.full(len(faces), smooth))
        if uv is not None:
            layer = data.attributes.new("UVMap", "FLOAT2", "CORNER")
            layer.data.foreach_set("vector", np.asarray(uv, np.float32)[faces.ravel()].ravel())
        for key, value in (attributes or {}).items():
            value = np.asarray(value, np.float32)
            if value.ndim == 1:
                value = np.repeat(value[:, None], 3, 1)
            layer = data.attributes.new(key, "FLOAT_VECTOR", "POINT")
            layer.data.foreach_set("vector", value.ravel())
        data.materials.append(material)
        thing = bpy.data.objects.new(name, data)
        self.scene.collection.objects.link(thing)
        return thing

    def matter(self, build) -> bpy.types.Material:
        """A material that shows plain colour. `build(nodes)` returns colour, normal in its own axes, data and an optional mask."""
        material = bpy.data.materials.new("matter")
        material.use_nodes = True
        tree = material.node_tree
        tree.nodes.clear()
        n = Nodes(tree)
        colour, normal, data, mask = build(n)
        end = n.new("ShaderNodeOutputMaterial")
        glow = n.new("ShaderNodeEmission", Color=colour)
        shape = n.math3("MULTIPLY_ADD", normal, (0.5, 0.5, 0.5), (0.5, 0.5, 0.5))
        surface = glow.outputs[0]
        if mask is not None:
            clear = n.new("ShaderNodeBsdfTransparent")
            surface = n.new("ShaderNodeMixShader", 0, mask, 1, clear.outputs[0], 2, surface).outputs[0]
            shape = n.math3("MULTIPLY", shape, n.join(mask, mask, mask))
            data = n.math3("MULTIPLY", data, n.join(mask, mask, mask))
        tree.links.new(surface, end.inputs["Surface"])
        for name, value in (("shape", shape), ("extra", data)):
            aov = n.new("ShaderNodeOutputAOV", Color=value)
            aov.aov_name = name
        return material

    def clear(self):
        for thing in [o for o in self.scene.objects if o.type == "MESH"]:
            data = thing.data
            bpy.data.objects.remove(thing)
            if not data.users:
                bpy.data.meshes.remove(data)

    # Taking the picture

    def shoot(self, centre, width: float, height: float, wide: int) -> Picture:
        """A window of `width` by `height` metres around the point `centre`, `wide` square pixels across."""
        render = self.scene.render
        render.resolution_x, render.resolution_y = wide, max(round(wide * height / width), 1)
        self.camera.data.sensor_fit = "HORIZONTAL"
        self.camera.data.ortho_scale = width
        self.camera.location = (centre[0], centre[1], 500.0)
        self.camera.rotation_euler = (0, 0, 0)
        with tempfile.TemporaryDirectory(dir=SCRATCH) as folder:
            render.filepath = f"{folder}/picture"
            render.use_file_extension = True
            bpy.ops.render.render(write_still=True)
            return self._develop(next(Path(folder).glob("picture*")))

    @staticmethod
    def _develop(path: Path) -> Picture:
        source, layers = oiio.ImageInput.open(str(path)), {}
        while source.seek_subimage(len(layers), 0):
            spec = source.spec()
            name = spec.getattribute("name") or spec.channelnames[0]
            layers[name.split(".")[1]] = np.asarray(source.read_image(len(layers), 0, 0, spec.nchannels, oiio.FLOAT)).reshape(spec.height, spec.width, -1)
        source.close()
        alpha = layers["Combined"][..., 3]
        cover = np.maximum(alpha, 1e-6)[..., None]
        seen = (alpha > 1e-4)[..., None]
        value = lambda layer: np.where(seen, layers[layer][..., :3] / cover, 0.0)
        return Picture(value("Combined"), alpha, value("shape") * 2 - 1, value("extra"))


class Nodes:
    """Shorthand for wiring shader nodes."""

    def __init__(self, tree):
        self.tree = tree

    def new(self, kind: str, *pairs, **inputs):
        node = self.tree.nodes.new(kind)
        for key, value in list(zip(pairs[::2], pairs[1::2])) + list(inputs.items()):
            self.put(node.inputs[key], value)
        return node

    def put(self, socket, value):
        if isinstance(value, bpy.types.NodeSocket):
            self.tree.links.new(value, socket)
        elif isinstance(value, tuple) and len(value) == 3 and socket.type == "RGBA":
            socket.default_value = (*value, 1.0)
        else:
            socket.default_value = value

    def attribute(self, name: str):
        node = self.new("ShaderNodeAttribute")
        node.attribute_name = name
        return node.outputs["Vector"]

    def split(self, vector):
        return self.new("ShaderNodeSeparateXYZ", Vector=vector).outputs[:3]

    def join(self, x, y, z):
        return self.new("ShaderNodeCombineXYZ", X=x, Y=y, Z=z).outputs[0]

    def math(self, operation: str, *values):
        node = self.new("ShaderNodeMath", *[v for pair in enumerate(values) for v in pair])
        node.operation = operation
        return node.outputs[0]

    def math3(self, operation: str, *values):
        node = self.new("ShaderNodeVectorMath")
        node.operation = operation
        for socket, value in zip(node.inputs, values):
            self.put(socket, value)
        return node.outputs["Vector"]

    def picture(self, image, uv=None, colour="Color"):
        node = self.new("ShaderNodeTexImage")
        node.image = image
        node.interpolation = "Linear"
        if uv is not None:
            self.put(node.inputs[0], uv)
        return node.outputs[colour]

    def normal(self):
        return self.new("ShaderNodeNewGeometry").outputs["Normal"]

    def occlusion(self, distance: float, samples: int = 8):
        node = self.new("ShaderNodeAmbientOcclusion", Distance=distance)
        node.samples = samples
        return node.outputs["AO"]
