#!/usr/bin/env python3
"""Turns photographed and computed materials into the two texture arrays the game draws ground and buildings with.

    python3 tools/assets/surfaces.py [--cache /mnt/data/helpful-drones] [--preview sheet.jpg]

The order of `SKINS` is that of `Skin` in crates/sim/src/site/parts.rs, followed by the finishes of crates/godot/src/detail.rs.
Each array becomes three pictures cut into tiles: colour, normal, and occlusion-roughness-metal (`arm`; for the ground the
third channel holds relief instead of metal).
"""
import argparse
import os
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

OUT = Path(__file__).resolve().parents[2] / "game" / "assets" / "surfaces"

# name: source, then changes: grey (take the colour out, 0..1), even (take broad stains out, 0..1), level (mean brightness), gain, tint
GROUND = [
    ("asphalt", dict(photo="asphalt_04", grey=0.75, even=0.5, level=0.105)),
    ("asphalt_cracked", dict(photo="asphalt_02", grey=0.7, even=0.6, level=0.092)),
    ("concrete", dict(photo="concrete_floor_worn_001", grey=0.8, gain=1.9)),
    ("soil", dict(photo="park_dirt", gain=0.85)),
    ("grass", dict(photo="leafy_grass", gain=0.66, tint=(0.74, 1.0, 0.72))),
    ("grass_dry", dict(photo="withered_grass", gain=0.62, tint=(0.95, 1.0, 0.85))),
    ("mud", dict(photo="brown_mud", gain=0.9)),
    ("gravel", dict(photo="gravel_floor_02", gain=0.8)),
    ("sand", dict(photo="coast_sand_01", gain=0.95)),
    ("rubble", dict(photo="concrete_debris", gain=0.9)),
    ("forest", dict(photo="forest_leaves_02", grey=0.25, gain=0.62)),
    ("rock", dict(photo="marble_cliff_05", gain=0.75)),
]
SKINS = [
    ("plaster_white", dict(photo="white_plaster_02", grey=0.6, even=0.6, level=0.70)),
    ("plaster_beige", dict(photo="beige_wall_001", grey=0.45, even=0.7, level=0.56, tint=(1.0, 0.97, 0.88))),
    ("plaster_yellow", dict(photo="yellow_plaster", grey=0.55, even=0.7, level=0.60)),
    ("plaster_grey", dict(photo="grey_plaster_02", grey=0.4, even=0.85, level=0.50)),
    ("cedar_wall", dict(photo="japanese_wooden_wall", gain=2.6, tint=(1.12, 0.96, 0.84))),
    ("cladding", dict(photo="exterior_wall_cladding_03", grey=0.7, gain=1.1)),
    ("timber", dict(photo="rough_wood", grey=0.2, gain=1.1, tint=(1.1, 0.95, 0.78))),
    ("planks", dict(photo="old_planks_02", gain=1.1)),
    ("plywood", dict(photo="plywood", grey=0.15, gain=1.2)),
    ("board", dict(photo="plastered_wall_04", gain=1.25)),
    ("tatami", dict(photo="tatami_mat")),
    ("floor_wood", dict(photo="wood_floor")),
    ("tile_grey", dict(made="kawara", colour=(0.205, 0.215, 0.225), gloss=0.50)),
    ("tile_clay", dict(made="kawara", colour=(0.235, 0.085, 0.045), gloss=0.34)),
    ("tile_dark", dict(made="kawara", colour=(0.060, 0.064, 0.072), gloss=0.30)),
    ("sheet_metal", dict(photo="box_profile_metal_sheet", grey=1.0, level=0.62, metal=0.0)),
    ("rusty_metal", dict(photo="rusty_corrugated_iron", grey=0.2)),
    ("concrete", dict(photo="concrete_wall_008", grey=0.65, gain=1.1)),
    ("concrete_block", dict(photo="concrete_block_wall", grey=0.6, gain=2.2)),
    ("facade_tile", dict(photo="rectangular_facade_tiles", grey=1.0, level=0.60)),
    ("bitumen", dict(photo="bitumen", grey=0.4, gain=1.5)),
    ("aluminium", dict(made="satin", colour=(0.74, 0.75, 0.76), gloss=0.38, metal=1.0)),
    ("steel", dict(made="painted_steel")),
    ("fabric", dict(photo="rough_linen", grey=0.8, level=0.55)),
    ("goods", dict(made="cardboard")),
    ("glass", dict(made="satin", colour=(0.05, 0.06, 0.06), gloss=0.06, metal=0.0)),
    ("paint", dict(made="satin", colour=(0.80, 0.80, 0.80), gloss=0.42, metal=0.0)),
    ("shutter", dict(photo="painted_metal_shutter", grey=1.0, level=0.62, metal=0.0)),
]


def linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def display(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def noise(n, cells, seed, octaves=4):
    """Tiling smooth noise in [-1, 1]."""
    rng = np.random.default_rng(seed)
    out, amp = np.zeros((n, n)), 1.0
    for _ in range(octaves):
        g = rng.uniform(-1, 1, (cells, cells))
        at = np.arange(n) * cells / n
        out += amp * ndimage.map_coordinates(g, np.meshgrid(at, at, indexing="ij"), order=3, mode="grid-wrap")
        cells, amp = min(cells * 2, n // 2), amp * 0.5
    return out / np.abs(out).max()


def relief(height, metres):
    """Normal map from a height in metres; green points up the picture."""
    n = height.shape[0]
    step = 2 * metres / n
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / step
    dy = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / step
    v = np.dstack([-dx, -dy, np.ones_like(height)])
    return v / np.linalg.norm(v, axis=2, keepdims=True) * 0.5 + 0.5


def cavity(height, metres, reach=0.02, strength=30.0):
    blur = ndimage.gaussian_filter(height, reach * height.shape[0] / metres, mode="wrap")
    return np.clip(1 - np.maximum(blur - height, 0) * strength, 0.25, 1)


def kawara(n, colour, gloss, seed):
    """Interlocking pantiles, 265 mm by 235 mm showing, eight by eight. Rows overlap downwards."""
    k, wide, long = 8, 0.265, 0.235
    rng = np.random.default_rng(seed)
    v, u = np.mgrid[0:n, 0:n] / n * k
    v = k - v
    row = np.floor(v).astype(int) % k
    col = np.floor(u).astype(int) % k
    x, y = u % 1, v % 1
    cut = 0.70
    trough = -0.017 * np.sin(np.pi * np.clip(x / cut, 0, 1)) ** 0.8
    roll = 0.026 * np.sin(np.pi * np.clip((x - cut) / (1 - cut), 0, 1)) ** 0.75
    lift = rng.uniform(-0.0016, 0.0016, (k, k))[row, col]
    skew = rng.uniform(-0.004, 0.004, (k, k))[row, col] * (y - 0.5)
    height = trough + roll + 0.020 * (1 - y) + lift + skew
    # A rounded nose at the lower edge.
    height -= 0.006 * np.clip(1 - y / 0.045, 0, 1) ** 2
    # Joint beside each roll.
    height -= 0.006 * np.exp(-(((x - 0.012) / 0.010) ** 2))
    height = ndimage.gaussian_filter(height, 0.9 * n / 1024, mode="wrap") + noise(n, 64, seed + 1, 3) * 0.00025
    shade = rng.normal(1.0, 0.045, (k, k))[row, col] * (1 + 0.07 * noise(n, 6, seed + 2) + 0.05 * noise(n, 90, seed + 3, 3))
    hue = rng.normal(0, 0.015, (k, k))[row, col]
    ao = cavity(height, k * wide, 0.018, 55)
    dirt = np.clip((1 - ao) * 1.6 + 0.35 * np.clip(noise(n, 5, seed + 4), 0, 1), 0, 1)
    rgb = np.dstack([c * shade * (1 + hue * s) for c, s in zip(colour, (1, 0, -1))]) * (0.35 + 0.65 * ao)[..., None]
    rgb = rgb * (1 - 0.45 * dirt[..., None]) + np.array([0.050, 0.048, 0.036]) * 0.45 * dirt[..., None]
    lichen = np.clip(noise(n, 22, seed + 5, 4) - 0.52, 0, 1)[..., None] * 1.6
    rgb = rgb * (1 - lichen) + np.array([0.19, 0.195, 0.165]) * lichen
    rough = np.clip(gloss + 0.10 * noise(n, 40, seed + 6) + 0.35 * dirt + 0.3 * lichen[..., 0], 0.12, 1)
    return rgb, relief(height, k * wide), ao, rough, np.zeros((n, n)), height


def satin(n, colour, gloss, metal, seed):
    streak = ndimage.gaussian_filter(np.random.default_rng(seed).normal(size=(n, n)), (n / 40, 1.5), mode="wrap")
    streak /= np.abs(streak).max()
    grain = noise(n, 128, seed, 2)
    rgb = np.dstack([np.full((n, n), c) for c in colour]) * (1 + 0.03 * streak + 0.02 * grain)[..., None]
    height = grain * 0.00006 + noise(n, 24, seed + 1, 2) * 0.0002
    rough = np.clip(gloss + 0.06 * streak + 0.05 * noise(n, 9, seed + 2), 0.03, 1)
    return rgb, relief(height, 1.0), np.ones((n, n)), rough, np.full((n, n), metal), height


def painted_steel(n, seed):
    rgb, nor, ao, rough, metal, height = satin(n, (0.30, 0.335, 0.33), 0.5, 0.0, seed)
    rust = np.clip((noise(n, 12, seed + 7, 5) - 0.42) * 7, 0, 1)[..., None]
    bare = np.array([0.20, 0.085, 0.035]) * (1 + 0.4 * noise(n, 60, seed + 8, 3))[..., None]
    return rgb * (1 - rust) + bare * rust, nor, ao, np.clip(rough + 0.4 * rust[..., 0], 0, 1), metal, height


def cardboard(n, seed):
    v, u = np.mgrid[0:n, 0:n] / n
    flute = np.sin(u * 2 * np.pi * 150) * 0.00008
    base = np.array([0.42, 0.285, 0.165]) * (1 + 0.06 * noise(n, 10, seed) + 0.03 * noise(n, 200, seed + 1, 2))[..., None]
    tape = (np.abs(v - 0.5) < 0.045)[..., None]
    rgb = np.where(tape, np.array([0.50, 0.37, 0.21]), base)
    height = flute + noise(n, 12, seed + 2) * 0.0006 + tape[..., 0] * 0.0002
    rough = np.where(tape[..., 0], 0.32, 0.82) + 0.05 * noise(n, 30, seed + 3)
    return rgb, relief(height, 0.8), np.ones((n, n)), rough, np.zeros((n, n)), height


def photo(folder, n, spec):
    def read(name, mode="RGB"):
        im = Image.open(folder / f"{name}.jpg").convert(mode)
        return np.asarray(im.resize((n, n), Image.LANCZOS) if im.size != (n, n) else im, np.float32) / 255

    rgb = linear(read("diff"))
    lum = rgb @ np.array([0.2126, 0.7152, 0.0722])
    if g := spec.get("grey", 0):
        rgb = rgb * (1 - g) + lum[..., None] * g
    if e := spec.get("even", 0):
        broad = ndimage.gaussian_filter(lum, n / 40, mode="wrap")
        rgb = rgb * (1 - e + e * lum.mean() / broad)[..., None]
    if level := spec.get("level"):
        rgb = rgb * level / lum.mean()
    rgb = rgb * spec.get("gain", 1.0) * np.array(spec.get("tint", (1, 1, 1)))
    arm = read("arm")
    metal = np.full((n, n), spec["metal"]) if "metal" in spec else arm[..., 2]
    height = read("disp", "L")
    return rgb, read("nor"), arm[..., 0], arm[..., 1], metal, height


def make(job):
    index, name, spec, n, raw, ground = job
    kind = spec.get("made")
    seed = 100 + index
    if kind == "kawara":
        got = kawara(n, spec["colour"], spec["gloss"], 7)
    elif kind == "satin":
        got = satin(n, spec["colour"], spec["gloss"], spec["metal"], seed)
    elif kind == "painted_steel":
        got = painted_steel(n, seed)
    elif kind == "cardboard":
        got = cardboard(n, seed)
    else:
        got = photo(raw / "surfaces" / spec["photo"], n, spec)
    rgb, nor, ao, rough, metal, height = got
    third = metal
    if ground:
        low, high = np.percentile(height, [0.5, 99.5])
        third = np.clip((height - low) / max(high - low, 1e-6), 0, 1)
    to8 = lambda a: (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)  # noqa: E731
    print(f"{name:16} mean {np.round(rgb.reshape(-1, 3).mean(0), 3)} rough {rough.mean():.2f}")
    return index, to8(display(rgb)), to8(nor), to8(np.dstack([ao, rough, third]))


IMPORT = """[remap]

importer="2d_array_texture"
type="CompressedTexture2DArray"

[params]

compress/mode=2
compress/high_quality={quality}
compress/lossy_quality=0.7
compress/uastc_level=0
compress/rdo_quality_loss=0.0
compress/hdr_compression=1
compress/channel_pack=0
mipmaps/generate=true
mipmaps/limit=-1
slices/horizontal={across}
slices/vertical={down}
"""


def array(title, layers, n, across, raw, ground):
    down = -(-len(layers) // across)
    sheets = [np.zeros((down * n, across * n, 3), np.uint8) for _ in range(3)]
    sheets[1][:] = (128, 128, 255)
    with ProcessPoolExecutor(6) as pool:
        for i, *parts in pool.map(make, [(i, name, spec, n, raw, ground) for i, (name, spec) in enumerate(layers)]):
            y, x = i // across * n, i % across * n
            for sheet, part in zip(sheets, parts):
                sheet[y : y + n, x : x + n] = part
    OUT.mkdir(parents=True, exist_ok=True)
    for sheet, (name, options) in zip(sheets, [("colour.webp", dict(quality=88, method=5)), ("normal.jpg", dict(quality=88, subsampling=0)), ("arm.webp", dict(quality=84, method=5))]):
        path = OUT / f"{title}_{name}"
        Image.fromarray(sheet).save(path, **options)
        # Blocks of colour survive plain compression; normals need the better kind.
        path.with_name(path.name + ".import").write_text(IMPORT.format(across=across, down=down, quality="true" if "normal" in name else "false"))
        print(path.name, sheet.shape[1], "x", sheet.shape[0], path.stat().st_size // 1024, "KiB")
    return sheets


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", default=os.environ.get("HD_CACHE", str(Path.home() / ".cache/helpful-drones")))
    parser.add_argument("--preview")
    args = parser.parse_args()
    raw = Path(args.cache) / "raw"
    a = array("ground", GROUND, 2048, 4, raw, True)
    b = array("skins", SKINS, 1024, 7, raw, False)
    if args.preview:
        small = [Image.fromarray(s).resize((1400, 1400 * s.shape[0] // s.shape[1])) for s in (a[0], b[0], b[1])]
        sheet = Image.new("RGB", (1400, sum(s.height for s in small)))
        y = 0
        for s in small:
            sheet.paste(s, (0, y))
            y += s.height
        sheet.save(args.preview, quality=88)
