"""Builds the people, their clips and what goes with them in game/assets/people.

    blender -b --factory-startup -P tools/models/people/build.py -- [names…]

Names are those of the cast (`cast.py`), `clips`, `stretcher` and `buoy`; without any, everything is made. What was read from the
downloads stays in the scratch folder and makes the next run quicker; the folder may be deleted at any time.

`people.json` tells the game what it has to know of them: build, size and height of the people, length and pace of the clips.
"""
import json
import os
import shutil
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

os.environ.setdefault('OMP_NUM_THREADS', '2')
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import cast  # noqa: E402
import clips  # noqa: E402
import figure  # noqa: E402
import importing  # noqa: E402
import props  # noqa: E402
import shape  # noqa: E402
import skins  # noqa: E402
import source  # noqa: E402

OUT = HERE.parents[2] / 'game/assets/people'
TABLE = OUT / 'people.json'
SCRATCH = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "work/people/cache"
PAINTERS = 4


def load(folder):
    return source.body(folder, SCRATCH)


def person(name):
    """Reads and shapes at once, which needs Blender, and returns the rest of the work, which does not. That tells what the table shall say."""
    who = cast.CAST[name]
    body, skeleton, size = cast.assemble(who, load)
    far, parts = shape.distant(body)
    body = shape.backed(body)

    def finish():
        maps = skins.WARDROBE[name]()
        uvs = {part: body.uvs[body.matter == i] for i, part in enumerate(body.materials) if part in maps}
        looks = {**{part: skins.CLEAR[part] for part in body.materials if part not in maps}, **skins.publish(name, maps, uvs, OUT),
                 'far': skins.distant(name, maps, uvs, parts, OUT)}
        figure.person(OUT / f'{name}.gltf', name, {name: body, f'{name}_far': far}, skeleton, size, looks, hidden=f'{name}_far')
        return {'people': {name: {'build': who.build, 'size': round(size, 4), 'height': round(float(body.points[:, 2].max()), 2),
                                  'triangles': [len(body.triangles), len(far.triangles)]}}}
    return finish


def library():
    """Makes the clips at once as well: it opens the recordings, and Blender bears that only in its main thread."""
    skeletons = {build: load(folder)[1] for build, folder in cast.REFERENCE.items()}
    made = {build: clips.make(build, skeletons, SCRATCH) for build in skeletons}

    def finish():
        for build, all_ in made.items():
            figure.library(OUT / f'clips_{build}.gltf', skeletons[build], {name: clip.stored() for name, clip in all_.items()})
        about = {}
        for name in clips.CLIPS:
            both = {build: made[build][name] for build in made}
            about[name] = {'loops': both['f'].loops, 'seconds': {build: round(clip.seconds, 2) for build, clip in both.items()}}
            if both['f'].speed:
                about[name]['speed'] = {build: round(clip.speed, 3) for build, clip in both.items()}
        return {'clips': about, 'around': clips.AROUND}
    return finish


def stretcher():
    body, places = props.stretcher()

    def finish():
        maps = {'stretcher': props.paint_stretcher(skins.Maps(size=props.SIZE))}
        figure.thing(OUT / 'stretcher.gltf', 'stretcher', body, skins.publish('stretcher', maps, {'stretcher': body.uvs}, OUT), places)
        return {'props': {'stretcher': {'triangles': len(body.triangles)}}}
    return finish


def buoy():
    body = props.buoy()

    def finish():
        figure.thing(OUT / 'buoy.gltf', 'buoy', body, {'buoy': props.publish_buoy(OUT)})
        return {'props': {'buoy': {'triangles': len(body.triangles)}}}
    return finish


def note(told):
    """Adds to the table what was made; the rest of it stays."""
    table = json.loads(TABLE.read_text()) if TABLE.exists() else {}
    for section, entries in told.items():
        table.setdefault(section, {}).update(entries)
    order = {'people': cast.CAST, 'clips': clips.CLIPS}
    parts = []
    for section in sorted(table):
        rows = table[section]
        names = [n for n in order.get(section, rows) if n in rows]
        parts.append(f'"{section}": {{\n' + ',\n'.join(f'  {json.dumps(n)}: {json.dumps(rows[n])}' for n in names) + '\n}')
    TABLE.write_text('{' + ', '.join(parts) + '}\n')


def main(names):
    makers = {'clips': library, 'stretcher': stretcher, 'buoy': buoy, **{name: lambda name=name: person(name) for name in cast.CAST}}
    unknown = set(names) - set(makers)
    if unknown:
        raise SystemExit(f'unknown: {", ".join(sorted(unknown))}; there are {", ".join(makers)}')
    OUT.mkdir(parents=True, exist_ok=True)
    start = time.time()
    names = names or list(makers)
    work = [makers[name]() for name in names]
    print(f'shaped ({time.time() - start:.0f} s)', flush=True)
    with ThreadPoolExecutor(PAINTERS) as pool:
        for name, told in zip(names, pool.map(lambda finish: finish(), work)):
            note(told)
            print(f'{name} ({time.time() - start:.0f} s)', flush=True)
    shutil.copy(HERE / 'LICENSE.txt', OUT)
    importing.tell(OUT)
    print(TABLE.read_text())


if __name__ == '__main__':
    main(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
