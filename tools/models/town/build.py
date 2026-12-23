"""Builds what stands about in the town and what the rescuers bring: geometry, atlas, paint and glTF.

blender -b --factory-startup -P tools/models/town/build.py -- [names…] [--draft folder] [--out folder]

Things that share an atlas are built together, so naming one of them builds its whole set.
`--draft` paints at half size without oversampling and keeps cut surfaces in a folder between runs.
"""

import gc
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

# Module, and the files it makes.
SETS = {
    "poles": ("pole", "pole_lamp", "pole_transformer"),
    "kei_car": ("kei_car",),
    "van": ("van",),
    "sedan": ("sedan",),
    "kei_truck": ("kei_truck",),
    "cargo": ("relief", "medicine", "handset"),
    "helicopter": ("helicopter",),
    "tent": ("tent",),
    "post": ("crate", "desk", "flood_light"),
    "ambulance": ("ambulance",),
    "fire_engine": ("fire_engine",),
    "vending": ("vending",),
    "fishing_boat": ("fishing_boat",),
    "fish_crates": ("fish_crates",),
    "rubble": ("barrier", "block_wall_debris"),
    "step_field": ("step_field",),
    "fallen": ("tree_trunk", "fallen_pole"),
    "found": ("generator", "boulder", "tyre", "chair"),
    "yard": ("aircon", "gas_bottles", "bicycle", "bin", "plant_pots", "road_cone", "no_entry_tape"),
    "street": ("sign_shelter", "post_box", "road_mirror", "guard_rail"),
    "training": ("buoy", "placard", "windsock", "dummy"),
    "rooms": ("table_low", "futon", "sofa"),
    "cabinets": ("television", "fridge", "drawers"),
    "scraps": ("plank", "sheet_metal", "tile_pile"),
}
PICTURES = ("color", "normal", "arm")


class Sheet:
    """Models that are painted together."""

    def __init__(self, models):
        self.models = models

    @property
    def nodes(self):
        return [n for m in self.models for n in m.nodes]

    @property
    def parts(self):
        return [p for m in self.models for p in m.parts]


def build(name, folder, draft):
    start = time.time()

    def told(what):
        print(f"{name}: {what} ({time.time() - start:.1f} s)", flush=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    craft = importlib.import_module(name)
    models = craft.build()
    for m in models:
        told(f"{m.name}: {m.triangles()}")
    sheet, drawn = Sheet(models), []
    if any(p.painted for p in sheet.parts):
        atlas = Atlas(sheet, craft.SIZE // 2 if draft else craft.SIZE, 1 if draft else getattr(craft, "OVER", 2))
        told(f"{atlas.density:.0f} texels per metre")
        if atlas.density < 40:
            raise SystemExit(f"{name}: some chart must be broken, it leaves the others no room")
        canvas = Canvas(atlas)
        craft.paint(canvas)
        canvas.save(folder, name)
        drawn += [f"{name}_{k}.jpg" for k in PICTURES]
        told("painted")

    def material(key, texture):
        if key == "light_lamp":
            return gltf.LAMP
        if key == "disc":
            return gltf.sheer(key, texture(f"{name}_disc.png"))
        if key in getattr(craft, "MATERIALS", {}):
            return craft.MATERIALS[key](key, texture)
        pictures = [texture(f"{name}_{k}.jpg") for k in PICTURES]
        return gltf.painted(name if key == "atlas" else key, pictures, **(gltf.glowing(pictures[0]) if key.startswith("light_") else {}))

    for m in models:
        for file, draw in m.pictures.items():
            draw().save(f"{folder}/{file}")
            drawn.append(file)
        gltf.write(m, folder, material)
    for file in drawn:
        importing.tell(Path(folder) / file)
    told("written")
    for part in sorted(sheet.parts, key=lambda p: -len(p.mesh.t) * len(p.poses))[:12]:
        print(f"  {len(part.mesh.t) * len(part.poses):6d}  {part.name} x{len(part.poses)}")


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    places = {"--out": HERE.parents[2] / "game/assets/town", "--draft": None}
    for key in places:
        if key in args:
            k = args.index(key)
            places[key] = Path(args[k + 1])
            del args[k : k + 2]
    folder, mesh.CACHE = places["--out"], places["--draft"]
    for place in filter(None, places.values()):
        place.mkdir(parents=True, exist_ok=True)
    unknown = [a for a in args if not any(a == s or a in names for s, names in SETS.items())]
    if unknown:
        raise SystemExit(f"nobody makes {', '.join(unknown)}")
    for name, names in SETS.items():
        if not args or name in args or any(n in args for n in names):
            build(name, str(folder), mesh.CACHE is not None)
            gc.collect()


main()
