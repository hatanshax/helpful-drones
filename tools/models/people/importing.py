"""How Godot shall import the files. A note beside each says it, so nothing has to be set by hand; Godot fills in the rest."""
import json

import skins

SHARP = {'compress/mode': 2, 'compress/high_quality': True, 'compress/normal_map': 2, 'mipmaps/generate': True, 'roughness/mode': 1, 'detect_3d/compress_to': 0}
PLAIN = {**SHARP, 'compress/high_quality': False}
RELIEF = {**PLAIN, 'compress/normal_map': 1}
CUT_OUT = {**SHARP, 'mipmaps/preserve_alpha_test_coverage': True, 'mipmaps/alpha_test_threshold': skins.CLEAR['hair']['cutoff']}      # or hair thins out from afar


def _wishes(path):
    """Importer, type of the resource and settings for a file, or nothing."""
    if path.suffix == '.gltf':
        if path.stem.startswith('clips_'):
            return 'animation_library', 'AnimationLibrary', {'animation/fps': 30}
        return 'scene', 'PackedScene', {'animation/import': False}
    if path.suffix in ('.jpg', '.webp'):
        kind = CUT_OUT if path.suffix == '.webp' else RELIEF if path.stem.endswith('_normal') else PLAIN if path.stem.endswith('_arm') else SHARP
        return 'texture', 'CompressedTexture2D', kind
    return None


def tell(folder):
    """Writes the notes that are missing or say something else; a file keeps the identity Godot has given it."""
    for path in sorted(folder.iterdir()):
        wishes = _wishes(path)
        if not wishes:
            continue
        importer, kind, settings = wishes
        note = path.with_name(path.name + '.import')
        known = note.read_text().splitlines() if note.exists() else []
        lines = [f'{key}={json.dumps(value)}' for key, value in settings.items()]
        head = [f'importer="{importer}"', f'type="{kind}"']
        if not set(head + lines) <= set(known):
            identity = [line for line in known if line.startswith('uid=')]
            note.write_text('\n'.join(['[remap]', '', *head, *identity, '', '[params]', '', *lines, '']))
