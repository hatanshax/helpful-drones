"""How Godot shall import a model's pictures. A note beside each says it, so nothing has to be set by hand; Godot fills in the rest."""

import json

# Mipmaps and block compression from the start: by itself Godot turns them on only once its editor has shown the picture on a solid.
PLAIN = {"compress/mode": 2, "compress/high_quality": False, "compress/normal_map": 2, "mipmaps/generate": True, "roughness/mode": 1, "detect_3d/compress_to": 0}
RELIEF = {**PLAIN, "compress/normal_map": 1}
SHARP = {**PLAIN, "compress/high_quality": True}
BLANK = ["[remap]", "", 'importer="texture"', 'type="CompressedTexture2D"', "", "[params]", ""]


def tell(path):
    """Writes the note beside a picture, or corrects one that Godot has made; the rest of it stays, so the game finds the picture until it is imported again."""
    kind = RELIEF if path.stem.endswith("_normal") else PLAIN if path.stem.endswith("_arm") else SHARP
    wishes = {key: json.dumps(value) for key, value in kind.items()}
    note = path.with_name(path.name + ".import")
    old = note.read_text() if note.exists() else ""
    lines = old.splitlines() or list(BLANK)
    for n, line in enumerate(lines):
        key = line.partition("=")[0]
        if key in wishes:
            lines[n] = f"{key}={wishes.pop(key)}"
    new = "\n".join([*lines, *(f"{key}={value}" for key, value in wishes.items())]) + "\n"
    if new != old:
        note.write_text(new)
