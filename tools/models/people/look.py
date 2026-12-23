"""Contact sheets of the people as Godot imports them: everybody, every clip on two of them, faces and the meshes for the distance.

    python3 tools/models/people/look.py [sheets…]

Writes to $HD_CACHE/shots/people. The project it imports into lies in the scratch folder, so the game's stays untouched.
"""
import os
import json
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

sys.dont_write_bytecode = True

import cast  # noqa: E402
from clips import BUOY, DECK, POST, SIDE  # noqa: E402

HERE = Path(__file__).resolve().parent
PEOPLE = HERE.parents[2] / 'game/assets/people'
DATA = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones"))
SHOTS, PROJECT, SKY = DATA / 'shots/people', DATA / 'work/people/look', DATA / 'raw/skies/kloofendal_48d_partly_cloudy_puresky.hdr'
SETTINGS = '''config_version=5

[application]

config/name="people"
config/features=PackedStringArray("4.8", "Forward Plus")

[display]

window/vsync/vsync_mode=0

[rendering]

textures/default_filters/anisotropic_filtering_level=4
lights_and_shadows/directional_shadow/size=4096
lights_and_shadows/directional_shadow/soft_shadow_filter_quality=3
'''


def view(who, clip, at=0.3, side=35, look=(0, 0, 0.9), distance=4.2, **more):
    """One picture; `side` is where the camera stands, degrees to the left of the nose."""
    return {**actor(who, clip, at), 'from': side, 'look': look, 'distance': distance, 'label': f'{who} · {clip}', **more}


def actor(who, clip, at=0.3, place=(0, 0, 0), **more):
    return {'who': who, 'library': f'clips_{cast.CAST[who].build}', 'clip': clip, 'at': at, 'place': place, **more}


def everybody():
    return dict(cell=(300, 500), columns=10, cells=[view(who, 'stand', 0.1, side, (0, 0, 0.86), 4.0, label=who if side > 0 else '')
                                                    for side in (28, -152) for who in cast.CAST])


def _placed(clip, who, side, at):
    """A clip in the surroundings it is made for."""
    low = {'look': (0.1, 0, 0.42), 'distance': 3.2}
    flat = {'look': (0, 0, 0.1), 'distance': 3.6, 'above': 32}
    wet = {'water': True, 'look': (0.15, 0, 0.02), 'distance': 2.7, 'above': 14}
    size = json.loads((PEOPLE / 'people.json').read_text())['people'][who]['size']
    boat = {'size': (2.6, 1.3, 0.28), 'place': (-0.35, 0, 0.09), 'color': '#c9562a'}
    side_ = {'size': (1.3, 2.4, 0.28), 'place': (SIDE * size + 0.65, 0, DECK * size - 0.14), 'color': '#c9562a'}
    mate = 'rescuer_b' if who != 'rescuer_b' else 'rescuer_a'
    about = {
        'sit': low, 'crouch': low, 'kneel': low, 'lie': flat, 'lie_still': flat,
        'wave': {'look': (0, 0, 1.05), 'distance': 4.8}, 'float': wet, 'float_buoy': {**wet, 'props': [{'who': 'buoy', 'place': (BUOY, 0, 0)}]},
        'cling': {**wet, 'look': (0.1, 0, 0.15), 'distance': 3.2, 'boxes': [{'size': (0.17, 0.17, 3), 'place': (POST * size, 0, 0.3)}]},
        'sit_boat': {'look': (0.1, 0, 0.62), 'distance': 3.4, 'place': (-0.2, 0, 0.23), 'boxes': [boat]},
        'climb': {**wet, 'look': (0.45, 0, 0.35), 'distance': 3.6, 'boxes': [side_]},
        'carry': {'look': (-0.9, 0, 0.8), 'distance': 5.6, 'props': [{'who': 'stretcher', 'place': (-1.01, 0, 0.603)}],
                  'people': [actor(who, clip, at), actor(mate, clip, (at + 0.4) % 1, (-2.09, 0, 0)),
                             actor('woman_b', 'lie_still', at, (-1.01, 0, 0.743))]},
    }.get(clip, {})
    return view(who, clip, at, side, **about)


ACTS = {'stand': ('woman_a', 'medic'), 'stand_nervous': ('woman_b', 'man_a'), 'wave': ('elder_f', 'man_b'), 'talk': ('medic', 'rescuer_a'),
        'walk': ('woman_a', 'child'), 'walk_hurt': ('elder_f', 'man_a'), 'run': ('medic', 'rescuer_b'), 'crouch': ('woman_b', 'child'), 'kneel': ('medic', 'masked'),
        'sit': ('elder_f', 'child'), 'lie': ('woman_a', 'man_a'), 'lie_still': ('woman_b', 'man_b'), 'float': ('woman_a', 'man_b'),
        'float_buoy': ('woman_b', 'child'), 'cling': ('elder_f', 'man_a'), 'sit_boat': ('woman_a', 'man_b'),
        'climb': ('woman_b', 'rescuer_a'), 'carry': ('rescuer_a', 'masked')}


def acts():
    return dict(cell=(360, 340), columns=9, cells=[_placed(clip, pair[i], (35, -50)[i], (0.3, 0.62)[i]) for clips in (list(ACTS)[:9], list(ACTS)[9:]) for i in (0, 1)
                                                   for clip in clips for pair in [ACTS[clip]]])


def faces():
    near = [view(who, 'stand', 0.2, 24, (0.03, 0, cast.CAST[who].height - 0.10), 1.5, lens=17, above=2, label=who) for who in cast.CAST]
    far = [view(who, 'walk', 0.2, 35, (0, 0, 0.86), 4.0, far=True, label=f'{who}_far') for who in cast.CAST]
    return dict(cell=(340, 400), columns=10, cells=near + far)


SHEETS = {'everybody': everybody, 'clips': acts, 'faces': faces}


def shoot(sheets, project=PROJECT):
    """Imports what has changed and renders; `sheets` maps files to what `look.gd` shall draw."""
    kept = project / 'assets/people'
    kept.mkdir(parents=True, exist_ok=True)
    (project / 'project.godot').write_text(SETTINGS)
    shutil.copy(HERE / 'look.gd', project)
    for path in PEOPLE.iterdir():
        there = kept / path.name
        if path.suffix != '.import' and (not there.exists() or there.read_bytes() != path.read_bytes()) or not there.exists():
            shutil.copy(path, there)
    subprocess.run(['godot', '--headless', '--path', project, '--import'], capture_output=True, check=True)
    plan = project / 'plan.json'
    plan.write_text(json.dumps({'sky': str(SKY), 'sheets': [{**sheet, 'file': str(file)} for file, sheet in sheets.items()]}))
    done = subprocess.run([DATA / 'bin/xgodot.sh', '1280x720', '--path', project, '-s', 'look.gd', '--', plan], capture_output=True, text=True)
    trouble = [line for line in (done.stdout + done.stderr).splitlines() if any(word in line for word in ('SCRIPT ERROR', 'Parse Error', 'Failed loading'))]
    if trouble:
        raise SystemExit('\n'.join(trouble))
    for file, sheet in sheets.items():
        _label(Path(file), sheet)


def _label(file, sheet):
    picture = Image.open(file).convert('RGB')
    draw, font = ImageDraw.Draw(picture), ImageFont.truetype('/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc', 17)
    for i, cell in enumerate(sheet['cells']):
        x, y = i % sheet['columns'] * sheet['cell'][0], i // sheet['columns'] * sheet['cell'][1]
        draw.text((x + 8, y + 4), cell.get('label', ''), 'white', font, stroke_width=2, stroke_fill='#202020')
    picture.save(file.with_suffix('.jpg'), quality=88)
    if file.suffix != '.jpg':
        file.unlink()


def main(names):
    SHOTS.mkdir(parents=True, exist_ok=True)
    shoot({SHOTS / f'{name}.png': SHEETS[name]() for name in names or SHEETS})
    for name in names or SHEETS:
        print(SHOTS / f'{name}.jpg')


if __name__ == '__main__':
    main(sys.argv[1:])
