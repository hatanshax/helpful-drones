"""Builds the trees, shrubs and grasses in game/assets/plants.

    blender -b --factory-startup -P tools/models/plants/build.py -- [names…] [--keep]

`--keep` takes the photographed twigs of the last run, for work on the shape of a plant alone. Pictures of twigs are made first
(`twigs`), then grown into two meshes per plant (`trees`), and the finer of the two is photographed for the far stand-in
(`impostor`). Grass has one mesh per tuft (`cover`). All numbers that differ from plant to plant stand in `species`.
"""
import json
import pickle
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402

import atlas  # noqa: E402
import gltf  # noqa: E402
import impostor  # noqa: E402
import species  # noqa: E402
from studio import SCRATCH, Studio  # noqa: E402

OUT = HERE.parents[2] / "game/assets/plants"
TABLE = OUT / "plants.json"
MIPS = 12
SCENE = {"meshes/ensure_tangents": False, "meshes/generate_lods": False, "meshes/create_shadow_meshes": False, "animation/import": False}


def tell(path: Path, **settings) -> None:
    """How Godot shall import a file; it fills in the rest by itself."""
    kind = "scene" if path.suffix == ".gltf" else "texture"
    values = "\n".join(f"{key}={json.dumps(value)}" for key, value in settings.items())
    note = path.with_name(path.name + ".import")
    if not note.exists():
        note.write_text(f'[remap]\n\nimporter="{kind}"\ntype="{"PackedScene" if kind == "scene" else "CompressedTexture2D"}"\n\n[params]\n\n{values}\n')


def picture(path: Path) -> str:
    small = path.suffix == ".png"
    tell(path, **{"compress/mode": 0 if small else 2, "compress/high_quality": True, "compress/normal_map": 2, "mipmaps/generate": not small, "detect_3d/compress_to": 0})
    return path.name


def save(name: str, sheet: atlas.Picture, quality: int) -> dict:
    """Colour with alpha, and normal with the shading channel; returns what the shader has to know."""
    colour, relief = OUT / f"{name}.webp", OUT / f"{name}_normal.jpg"
    atlas.save_colour(colour, sheet.colour, sheet.alpha, quality)
    atlas.save_data(relief, np.dstack([sheet.normal[..., :2] * 0.5 + 0.5, sheet.data[..., 0]]), quality)
    keep = [round(k, 3) for k in atlas.coverage(sheet.alpha, MIPS)]
    return {"colour": picture(colour), "relief": picture(relief), "keep": (keep + keep[-1:] * MIPS)[:MIPS]}


def twigs(plant: species.Species, name: str, studio: Studio, keep: bool) -> tuple[list[atlas.Card], dict]:
    """The cards and what the shaders have to know of their pictures."""
    store = SCRATCH / f"{name}.pkl"
    if keep and store.exists():
        return pickle.loads(store.read_bytes())
    cards = plant.cards(studio)
    atlas.pack(cards, *plant.sheet)
    about = {"leaf": save(f"{name}_leaf", atlas.sheet(cards, *plant.sheet), plant.quality)}
    if plant.bark:
        colour, relief = plant.bark()
        files = OUT / f"{name}_bark.jpg", OUT / f"{name}_bark_normal.jpg"
        atlas.save_data(files[0], atlas.display(colour), plant.quality)
        atlas.save_data(files[1], relief, plant.quality)
        about["bark"] = {"colour": picture(files[0]), "relief": picture(files[1])}
    store.write_bytes(pickle.dumps((cards, about)))
    return cards, about


def photograph(plant: species.Species, studio: Studio, parts: dict, about: dict) -> impostor.Views:
    """The plant from all around, as the game shows it from where the stand-in takes over."""
    studio.scene.cycles.samples = 24
    skins = []
    for key, mesh in parts.items():
        files, cut = (OUT / about[key]["colour"], OUT / about[key]["relief"]), None
        if key == "leaf":
            *files, cut = impostor.afar(mesh, *files, about[key]["keep"], plant.levels["near"]["leaf"]["dense"], plant.levels["mid"]["end"], SCRATCH)
        skins.append(impostor.skin(studio, mesh, *files, cut))
    return impostor.shoot(studio, skins, *plant.far)


def build(name: str, studio: Studio, keep: bool) -> dict:
    start = time.time()
    told = lambda what: print(f"PLANT {name}: {what} ({time.time() - start:.1f} s)", flush=True)
    plant = species.ALL[name]
    cards, about = twigs(plant, name, studio, keep)
    about = {"tall": plant.tall, "levels": plant.levels} | {key: about[key] | plant.look.get(key, {}) for key in about}
    told(f"{len(cards)} cards")
    meshes = {"near": plant.grow(cards, True), "mid": plant.grow(cards, False)}
    for level, parts in meshes.items():
        told(level + " " + ", ".join(f"{key} {m.triangles}" for key, m in parts.items()) + f" = {sum(m.triangles for m in parts.values())}")
        leaf = parts["leaf"]
        wide = np.linalg.norm(leaf.p[:, :2], axis=1)
        told(f"  radius {np.percentile(wide, 95):.2f}, at most {wide.max():.2f}; height {leaf.p[:, 2].min():.2f} to {leaf.p[:, 2].max():.2f}; sky {np.percentile(leaf.data[:, 0], [5, 50, 95]).round(2)}")
    if plant.far:
        views = photograph(plant, studio, meshes["near"], about)
        depth = OUT / f"{name}_far_depth.png"
        Image.fromarray(atlas.bytes_of(impostor.depth_map(views)), "L").save(depth)
        sky = views.sheet.data[..., 0][views.sheet.alpha > 0.5]
        about["far"] = save(f"{name}_far", views.sheet, plant.quality) | plant.look.get("far", {}) | {
            "depth": picture(depth), "typical": round(float(sky.mean()), 3), "body": [views.middle, *views.half], "rows": views.rows}
        meshes["far"] = {"far": impostor.strip(views)}
        told("photographed")
    path = OUT / f"{name}.gltf"
    gltf.write(path, meshes)
    tell(path, **SCENE)
    told("done")
    return about


def build_grass(studio: Studio) -> dict:
    """All ground cover in one file with one image; every tuft gets an entry of its own in the table."""
    start = time.time()
    cards = species.grass_cards(studio)
    size = (2048, 1024)
    atlas.pack(cards, *size)
    look = save("grass", atlas.sheet(cards, *size), 88) | {"roughness": 0.6, "aloof": 0.05}
    meshes, table = {}, {}
    for name, tuft in species.GRASS.items():
        meshes[name] = tuft.grow(cards)
        table[name] = {"file": "grass", "tall": tuft.tall, "levels": {name: {"end": tuft.end, "melt": tuft.end * 0.25}}, "blade": look | tuft.look}
        print(f"PLANT {name}: {meshes[name]['blade'].triangles} triangles, {meshes[name]['blade'].p[:, 2].max():.2f} m high ({time.time() - start:.1f} s)", flush=True)
    path = OUT / "grass.gltf"
    gltf.write(path, meshes)
    tell(path, **SCENE)
    return table


def main(words: list[str]) -> None:
    keep = "--keep" in words
    names = [w for w in words if not w.startswith("--")] or [*species.ALL, "grass"]
    SCRATCH.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    for name in names:
        entries = build_grass(Studio(48)) if name == "grass" else {name: build(name, Studio(32), keep)}
        table = (json.loads(TABLE.read_text()) if TABLE.exists() else {}) | entries
        TABLE.write_text(json.dumps({key: table[key] for key in [*species.ALL, *species.GRASS] if key in table}, indent=1))


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else [])
