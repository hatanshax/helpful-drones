"""Builds the unmanned vehicles: geometry, atlas, paint and glTF.

blender -b --factory-startup -P tools/models/vehicles/build.py -- [hexa quad crawler boat] [--draft folder] [--out folder]

`--draft` skips oversampling and keeps cut surfaces in a folder between runs.
"""

import importlib
import sys
import time
from pathlib import Path

import bpy

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
sys.dont_write_bytecode = True

from kit import gltf, importing, mesh  # noqa: E402
from kit.atlas import Atlas  # noqa: E402
from kit.paint import Canvas  # noqa: E402

NAMES = ("hexa", "quad", "crawler", "boat")


def build(name, folder, draft):
    start = time.time()

    def told(what):
        print(f"{name}: {what} ({time.time() - start:.1f} s)", flush=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    craft = importlib.import_module(name)
    model = craft.build()
    tally = model.triangles()
    told(f"{sum(tally.values())} triangles")
    atlas = Atlas(model, 2048, 1 if draft else 2)
    told(f"{atlas.density:.0f} texels per metre")
    canvas = Canvas(atlas)
    told("surveyed")
    craft.paint(canvas)
    canvas.save(folder, name)
    told("painted")

    for file, draw in model.pictures.items():
        draw().save(f"{folder}/{file}")
    for key in ("color", "normal", "arm"):
        importing.tell(Path(folder) / f"{name}_{key}.jpg")
    for file in model.pictures:
        importing.tell(Path(folder) / file)

    def material(key, texture):
        if key == "light_lamp":
            return gltf.LAMP
        if key == "disc":
            return gltf.sheer(key, texture("disc.png"))
        if key == "belt":
            return gltf.painted(key, [texture(f"belt_{k}") for k in ("color.png", "normal.jpg", "arm.jpg")], alphaMode="MASK", alphaCutoff=0.5)
        pictures = [texture(f"{name}_{k}.jpg") for k in ("color", "normal", "arm")]
        return gltf.painted(name if key == "atlas" else key, pictures, **(gltf.glowing(pictures[0]) if key == "light_nav" else {}))

    gltf.write(model, folder, material)
    told("written")
    for part in sorted(model.parts, key=lambda p: -len(p.mesh.t) * len(p.poses))[:24]:
        print(f"  {len(part.mesh.t) * len(part.poses):6d}  {part.name} x{len(part.poses)}")


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    places = {"--out": HERE.parents[2] / "game/assets/vehicles", "--draft": None}
    for key in places:
        if key in args:
            k = args.index(key)
            places[key] = Path(args[k + 1])
            del args[k : k + 2]
    folder, mesh.CACHE = places["--out"], places["--draft"]
    for place in filter(None, places.values()):
        place.mkdir(parents=True, exist_ok=True)
    for name in args or NAMES:
        build(name, str(folder), mesh.CACHE is not None)


main()
