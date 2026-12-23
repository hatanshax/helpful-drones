"""Bakes the flames of burning goods into game/assets/effects/flames.png: a fluid simulation of a fire, looked at from the side.

    blender -b --factory-startup -P tools/effects/flames.py -- [resolution] [frames] [picture]

Red is how much light comes from there, green how much of what lies behind the soot hides. The frames run on into each other
at the end, so that the fire can be played as a loop.
"""
import json
import sys
import tempfile
import time
from pathlib import Path

import bpy
import numpy as np
import openvdb
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "game/assets/effects"
## The box the fire is simulated in, m, and how it is played.
WIDE, HIGH = 1.7, 3.4
FPS = 24
## Until the fire has built up, and how long the end runs on into the beginning, frames.
WARM, BLEND = 34, 14
SHEET = (8, 8)
CELL = (192, 384)


def fire(cells: int, frames: int, cache: str) -> None:
    """Goods burning on their top and flanks."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    scene.frame_end = WARM + frames + BLEND
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, HIGH / 2))
    box = bpy.context.object
    box.scale = (WIDE, WIDE, HIGH)
    bpy.ops.object.transform_apply(scale=True)
    gas = box.modifiers.new("gas", "FLUID")
    gas.fluid_type = "DOMAIN"
    d = gas.domain_settings
    d.domain_type = "GAS"
    d.resolution_max = cells
    d.cache_directory = cache
    d.cache_type = "ALL"
    d.cache_frame_start, d.cache_frame_end = 1, scene.frame_end
    d.use_adaptive_domain = False
    d.vorticity = 0.22
    d.alpha, d.beta = 1.0, 3.2
    d.burning_rate = 0.33
    d.flame_smoke = 0.7
    d.flame_vorticity = 1.0
    d.flame_ignition, d.flame_max_temp = 1.6, 3.0
    d.cfl_condition = 3.0
    d.use_collision_border_bottom = True
    bed = bpy.data.textures.new("bed", "CLOUDS")
    bed.noise_scale = 0.28
    bed.contrast = 2.6
    for i, (x, y, r) in enumerate([(-0.24, 0.05, 0.20), (0.05, -0.18, 0.24), (0.27, 0.12, 0.17), (0.0, 0.26, 0.16)]):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=(x, y, 0.05))
        s = bpy.context.object
        s.scale.z = 0.35
        s.modifiers.new("flow", "FLUID").fluid_type = "FLOW"
        f = s.modifiers["flow"].flow_settings
        f.flow_type, f.flow_behavior = "FIRE", "INFLOW"
        f.fuel_amount = 1.6
        f.temperature = 1.4
        f.use_texture = True
        f.noise_texture = bed
        f.texture_size = 1.0
        f.texture_offset = i
        for t in range(1, scene.frame_end + 1, 6):
            f.texture_offset = i * 1.7 + t * 0.05
            f.keyframe_insert("texture_offset", frame=t)
    bpy.context.view_layer.objects.active = box
    box.select_set(True)
    bpy.ops.fluid.bake_all()


def side_view(path: Path, cells: int) -> np.ndarray:
    """Light and soot of one frame, summed along the line of sight; the top row is the highest."""
    n = (round(cells * WIDE / HIGH), round(cells * WIDE / HIGH), cells)
    fields = []
    for name in ("flame", "density", "temperature"):
        field = np.zeros(n, np.float32)
        openvdb.read(str(path), name).copyToArray(field)
        fields.append(field)
    flame, soot, _heat = fields
    step = HIGH / cells
    glow = np.clip(flame, 0, None) ** 1.35 * step
    veil = np.clip(soot, 0, None) * step
    # The near half of the soot dims the light behind it.
    clear = np.exp(-1.1 * np.cumsum(veil, axis=1))
    light = (glow * clear).sum(axis=1)
    return np.stack([light, veil.sum(axis=1)], axis=-1).transpose(1, 0, 2)[::-1]


def loop(views: np.ndarray, frames: int) -> np.ndarray:
    """The frames after the last one fade into the first ones."""
    out = views[:frames].copy()
    for i in range(BLEND):
        t = (i + 1) / (BLEND + 1)
        t = t * t * (3 - 2 * t)
        out[i] = views[frames + i] * (1 - t) + out[i] * t
    return out


def main() -> None:
    args = sys.argv[sys.argv.index("--") + 1:]
    cells = int(args[0]) if args else 192
    frames = int(args[1]) if len(args) > 1 else SHEET[0] * SHEET[1]
    out = Path(args[2]) if len(args) > 2 else OUT / "flames.png"
    with tempfile.TemporaryDirectory(prefix="flames-") as cache:
        clock = time.time()
        fire(cells, frames, cache)
        print(f"simulated in {time.time() - clock:.0f} s")
        found = sorted(Path(cache).glob("data/fluid_data_*.vdb"))[WARM:]
        views = np.stack([side_view(p, cells) for p in found])
    views = loop(views, frames)
    # Where it leaves the goods there is no edge.
    rise = np.linspace(HIGH, 0, views.shape[1])
    views *= np.clip(rise / 0.22, 0, 1)[None, :, None, None] ** 0.8
    top = np.percentile(views[..., 0], 99.7), np.percentile(views[..., 1], 99.5)
    print("brightest", top, "height of the light", [round(float((views[..., 0].mean(axis=(0, 2)) > 0.02 * top[0]).mean()), 2)])
    rows = -(-frames // SHEET[0])
    sheet = np.zeros((rows * CELL[1], SHEET[0] * CELL[0], 3), np.uint8)
    for i, view in enumerate(views):
        parts = []
        for k in range(2):
            v = np.clip(view[..., k] / top[k], 0, 1) ** 0.7
            v = np.asarray(Image.fromarray((v * 255).astype(np.uint8)).resize(CELL, Image.LANCZOS))
            parts.append(v)
        y, x = divmod(i, SHEET[0])
        sheet[y * CELL[1]:(y + 1) * CELL[1], x * CELL[0]:(x + 1) * CELL[0], :2] = np.dstack(parts)
    out.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(sheet).save(out)
    (out.with_suffix(".json")).write_text(json.dumps({"columns": SHEET[0], "rows": rows, "frames": frames, "fps": FPS, "wide": WIDE, "high": HIGH}))
    print(f"{out} {sheet.shape[1]}x{sheet.shape[0]}")


main()
