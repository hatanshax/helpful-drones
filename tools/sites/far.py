"""The land around a site, for the eye only: square rings of heights that start at the site's edge and thin out with
distance, a picture of what covers it, and a few houses and trees where it is still near.
"""

import math
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage
from scipy.spatial import cKDTree

from ground import mix, smooth

SIDE = 160
PICTURE = 1024
# Metres on either side of a shore that the picture can tell apart.
SHORE = 128.0


class Noise:
    """Smooth noise in [-1, 1] at any place, always the same for the same place and size."""

    def __init__(self, seed):
        self.seed = seed

    def __call__(self, x, y, size, octaves=5, gain=0.5, ridged=False):
        x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
        shape = x.shape
        x, y = np.atleast_1d(x), np.atleast_1d(y)
        out, amp, total = np.zeros(x.shape), 1.0, 0.0
        for k in range(octaves):
            g = np.random.default_rng([self.seed, int(size * 16), k]).uniform(-1, 1, (128, 128))
            n = ndimage.map_coordinates(g, [(y / size) % 128, (x / size) % 128], order=3, mode="grid-wrap")
            out += amp * (1 - 2.2 * np.abs(n) if ridged else n)
            total += amp
            size, amp = size / 2.03, amp * gain
        return (out / total).reshape(shape)


def loop(half, side=SIDE):
    """Points around a square, counter-clockwise from its south-west corner."""
    t = np.arange(side) / side * 2 - 1
    one = np.ones(side)
    return half * np.concatenate([np.c_[t, -one], np.c_[one, t], np.c_[-t, one], np.c_[-one, -t]])


def rings(half, reach, growth=1.13, first=5.0):
    out, step = [half], first
    while out[-1] < reach:
        out.append(out[-1] + step)
        step *= growth
    return out


def around(land, landform, water, cover, reach=3600.0, ease=140.0):
    """`landform(x, y)` gives heights, `water(x, y)` the distance to a shore (negative in water), `cover(x, y, z, slope)`
    the shares of woodland and of settlement. Returns the description, the heights and the picture."""
    half = land.half
    sizes = rings(half, reach)
    edge = loop(half)
    miss = land.at(edge[:, 0], edge[:, 1]) - landform(edge[:, 0], edge[:, 1])
    heights = []
    for s in sizes:
        p = loop(s)
        heights.append(landform(p[:, 0], p[:, 1]) + miss * np.exp(-(s - half) / ease))
    axis = (np.arange(PICTURE) + 0.5) / PICTURE * 2 * reach - reach
    x, y = np.meshgrid(axis, axis)
    z = landform(x, y)
    gy, gx = np.gradient(z, 2 * reach / PICTURE)
    wood, town = cover(x, y, z, np.hypot(gx, gy))
    shore = np.clip(water(x, y) / (2 * SHORE) + 0.5, 0, 1)
    picture = np.dstack([shore, wood, town])
    return dict(rings=[float(s) for s in sizes], side=SIDE, reach=float(reach)), np.array(heights), (np.clip(picture[::-1], 0, 1) * 255).astype(np.uint8)


def height_at(spec, heights, x, y):
    """Of the drawn surface, between its rings."""
    s = max(abs(x), abs(y))
    r = np.array(spec["rings"])
    k = int(np.clip(np.searchsorted(r, s) - 1, 0, len(r) - 2))
    n = spec["side"]
    u, v = x / s, y / s
    if v == -1:
        t = (u + 1) / 2
    elif u == 1:
        t = 1 + (v + 1) / 2
    elif v == 1:
        t = 2 + (1 - u) / 2
    else:
        t = 3 + (1 - v) / 2
    t *= n
    i, f = int(t), t - int(t)
    ring = lambda q: mix(heights[q][i % (4 * n)], heights[q][(i + 1) % (4 * n)], f)  # noqa: E731
    return float(mix(ring(k), ring(k + 1), (s - r[k]) / (r[k + 1] - r[k])))


def near(line):
    tree = cKDTree(line)

    def distance(x, y):
        shape = np.broadcast(x, y).shape
        d, i = tree.query(np.c_[np.ravel(np.broadcast_to(x, shape)), np.ravel(np.broadcast_to(y, shape))], workers=-1)
        return d.reshape(shape), i.reshape(shape)
    return distance


def save(folder, heights, picture):
    heights.astype("<f4").tofile(Path(folder) / "far.f32")
    Image.fromarray(picture).save(Path(folder) / "far.png", optimize=True)


__all__ = ["Noise", "around", "height_at", "loop", "math", "mix", "near", "save", "smooth"]
