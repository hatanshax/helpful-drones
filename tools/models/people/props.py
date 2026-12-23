"""Things that go with the people: a pole stretcher and a ring buoy."""
import json
import os
from pathlib import Path

import numpy as np
from PIL import Image

import pigment as p
from mesh import Body, band, grid, lighter, tube, turned

BUOY = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw/models/lifebuoy"

# --- stretcher ------------------------------------------------------------------------------------------------------

POLE, HALF, LENGTH = 0.287, 0.94, 2.24      # half the distance between the poles, half the sheet, length of the poles
HEIGHT, SAG = 0.145, 0.030                  # axis of the poles above the ground when it stands; how far the sheet hangs through
SIZE = 512
CLOTH, STEEL, GRIP, STRAP = (.01, .01, .99, .60), (.02, .63, .47, .77), (.53, .63, .98, .77), (.01, .81, .99, .89)


def stretcher(carried=0.748):
    """Two poles, a sheet, feet and straps. `carried` is the height at which bearers hold the poles. Returns the body and the
    places of its attachments: the casualty, and where the bearers' feet belong while they carry it.
    """
    y = np.linspace(-1, 1, 9)
    across = np.stack([y * (POLE - 0.004), HEIGHT + 0.019 - SAG * (1 - np.abs(y) ** 2.4)], -1)
    x = np.linspace(-HALF, HALF, 9)
    top = np.array([[(a, b, c - 0.004 * np.cos(np.pi * a / HALF * 2.5) * (1 - abs(b) / POLE)) for b, c in across] for a in x])
    under = top - [0, 0, 0.006]
    parts = [grid(top, CLOTH, (0, 0, 1), 'stretcher'), grid(under, CLOTH, (0, 0, -1), 'stretcher')]
    for side in (1, -1):
        line = np.array([[-LENGTH / 2, side * POLE, HEIGHT], [LENGTH / 2, side * POLE, HEIGHT]])
        parts.append(tube(line, 0.0165, STEEL, 'stretcher', 10))
        # the hem of the sheet goes round the pole
        turn = np.radians(np.linspace(100, -190, 8)) if side > 0 else np.radians(np.linspace(80, 370, 8))
        hem = np.stack([np.zeros(8), side * POLE + 0.0200 * np.cos(turn), HEIGHT + 0.0200 * np.sin(turn)], -1)
        parts.append(grid(np.stack([hem + [-HALF, 0, 0], hem + [HALF, 0, 0]]), (.01, .02, .10, .59), np.stack([hem - [0, side * POLE, HEIGHT]] * 2), 'stretcher'))
        for end in (1, -1):
            sleeve = [(0.0165, 0), (0.0205, 0.002), (0.0205, 0.140), (0.0, 0.143)]
            parts.append(turned(sleeve, (end * (LENGTH / 2 - 0.138), side * POLE, HEIGHT), (end, 0, 0), GRIP, 'stretcher', 10))
            foot = np.array([[end * 0.74, side * POLE, HEIGHT], [end * 0.76, side * (POLE - 0.004), 0.018]])
            parts += [tube(foot, 0.010, STEEL, 'stretcher', 6),
                      turned([(0.0, 0.0), (0.017, 0.0), (0.017, 0.026), (0.010, 0.030)], foot[1] * [1, 1, 0], (0, 0, 1), GRIP, 'stretcher', 8)]
    for end in (1, -1):         # cross bars hold the poles apart
        bow = np.array([[end * 0.76, k * (POLE - 0.004), 0.048 - 0.012 * (1 - k * k)] for k in np.linspace(-1, 1, 5)])
        parts.append(tube(bow, 0.0085, STEEL, 'stretcher', 6))
    for place in (-0.38, 0.12, 0.58):       # open straps hang over the poles
        for side in (1, -1):
            path = np.array([[place, side * (POLE - 0.075), HEIGHT + 0.004], [place, side * (POLE - 0.03), HEIGHT + 0.019], [place, side * POLE, HEIGHT + 0.0235],
                             [place, side * (POLE + 0.0235), HEIGHT], [place + 0.006, side * (POLE + 0.021), HEIGHT - 0.055],
                             [place + 0.010, side * (POLE + 0.018), HEIGHT - 0.112]])
            out = np.array([[0, -0.3 * side, 1], [0, -0.2 * side, 1], [0, 0.1 * side, 1], [0, side, 0.1], [0, side, 0], [0, side, 0]], float)
            parts.append(band(path, out, 0.042, 0.003, STRAP, 'stretcher'))
    step = LENGTH / 2 - 0.075
    return parts[0].joined(*parts[1:]), {'patient': (0, 0, HEIGHT + 0.019 - SAG + 0.006), 'bearer_front': (step - 0.035, 0, HEIGHT - carried),
                                         'bearer_back': (-step - 0.035, 0, HEIGHT - carried)}


def paint_stretcher(maps):
    n = SIZE
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n
    noise = np.random.default_rng(7)
    fine, broad = noise.random((n, n), np.float32) - 0.5, p.blur(noise.random((n, n), np.float32), 14) - 0.5
    broad /= np.abs(broad).max()

    def fill(mask, code, rough, metal=0.0, grain=0.10):
        mask = mask.astype(np.float32)
        maps.color = p.lay(maps.color, p.from_lab(p.tint(code)[None, None]) * (1 + grain * fine + 0.10 * broad)[..., None], mask)
        maps.rough, maps.metal = p.lay(maps.rough, np.float32(rough) + 0.08 * broad, mask), p.lay(maps.metal, np.float32(metal), mask)

    fill(y < .62, '#c4501f', .72)
    for v in (.055, .565):                                  # seams
        fill((np.abs(y - v) < .0022) & (x * 90 % 1 < .6), '#e9d9c4', .8)
    for u in (.045, .955):
        fill((np.abs(x - u) < .0022) & (y < .61) & (y * 60 % 1 < .6), '#e9d9c4', .8)
    for u in (.2, .5, .8):
        fill((np.abs(x - u) < .018) & (y < .62), '#2a2c30', .85)
    fill((y > .62) & (y < .78) & (x < .5), '#a9adb0', .38, 0.95)
    fill((y > .62) & (y < .78) & (x >= .5), '#1d1e20', .8)
    fill((y > .80) & (y < .90), '#24262b', .9)
    fill((y > .842) & (y < .852), '#b9bcb8', .5)
    weave = 0.5 + 0.25 * (np.sin(2 * np.pi * x * 128) + np.sin(2 * np.pi * y * 128))
    folds = p.blur(noise.random((n, n), np.float32), 9)
    folds = (folds - folds.mean()) / folds.std()
    maps.emboss((weave * 0.35 + folds * 1.6) * (y < .62), 0.5)
    return maps


# --- buoy -----------------------------------------------------------------------------------------------------------

def buoy(count=2000, rise=0.022):
    """The downloaded ring, laid flat around the origin; its middle floats `rise` above the water at z 0."""
    tree = json.loads((BUOY / 'lifebuoy.gltf').read_text())
    blob = (BUOY / tree['buffers'][0]['uri']).read_bytes()

    def data(index):
        a = tree['accessors'][index]
        view = tree['bufferViews'][a['bufferView']]
        wide = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
        kind = {5123: '<u2', 5125: '<u4', 5126: '<f4'}[a['componentType']]
        found = np.frombuffer(blob, kind, a['count'] * wide, view.get('byteOffset', 0) + a.get('byteOffset', 0))
        return found.reshape(-1, wide)

    surface = tree['meshes'][0]['primitives'][0]
    points, uvs = data(surface['attributes']['POSITION']).astype(float), data(surface['attributes']['TEXCOORD_0']).astype(float)
    triangles = data(surface['indices']).reshape(-1, 3).astype(int)
    middle = (points.min(0) + points.max(0)) / 2
    points = (points - middle)[:, [1, 0, 2]] * [1, -1, 1]       # it stood upright, facing z
    whole, index = np.unique(np.round(points, 5), axis=0, return_inverse=True)      # sew the seams, or thinning tears them open
    triangles_ = index.ravel()[triangles]
    solid = (triangles_[:, 0] != triangles_[:, 1]) & (triangles_[:, 1] != triangles_[:, 2]) & (triangles_[:, 0] != triangles_[:, 2])
    n = len(whole)
    ring = Body(whole, np.zeros((n, 4), int), np.tile([1.0, 0, 0, 0], (n, 1)), triangles_[solid], np.zeros((solid.sum(), 3, 3)), uvs[triangles][solid],
                np.zeros(solid.sum(), int), ['buoy'])
    ring = lighter(ring, count)
    ring.points = ring.points + [0, 0, rise]
    return ring


def publish_buoy(out):
    looks = {}
    for kind, source, name in (('color', 'diff', 'buoy.jpg'), ('normal', 'nor_gl', 'buoy_normal.jpg'), ('arm', 'arm', 'buoy_arm.jpg')):
        picture = Image.open(BUOY / 'textures' / f'lifebuoy_{source}_1k.jpg').convert('RGB')
        p.save(np.asarray(picture, np.float32) / 255, out / name, 92 if kind == 'normal' else 88)
        looks[kind] = name
    return looks
