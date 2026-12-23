"""Tileable clouds for mottling, dirt and wear: values spread evenly over 0 to 1."""

from functools import cache

import numpy as np
from scipy.ndimage import map_coordinates

from .field import CHUNK, spread

SIZE = 128


@cache
def _volume(low, high, slope):
    rng = np.random.default_rng(7)
    f = np.fft.fftfreq(SIZE) * SIZE
    r = np.sqrt(f[:, None, None] ** 2 + f[None, :, None] ** 2 + f[None, None, : SIZE // 2 + 1] ** 2)
    gain = np.where((r >= low) & (r <= high), np.maximum(r, 1) ** -slope, 0)
    v = np.fft.irfftn(np.fft.rfftn(rng.normal(size=(SIZE,) * 3)) * gain, s=(SIZE,) * 3)
    rank = np.empty(v.size, np.float32)
    rank[np.argsort(v, axis=None)] = np.linspace(0, 1, v.size, dtype=np.float32)
    return rank.reshape(v.shape)


def _sample(volume, p, scale, seed):
    if not len(p):
        return np.zeros(0, np.float32)
    shift = np.random.default_rng(seed).uniform(0, SIZE, 3).astype(np.float32)

    def f(q):
        return map_coordinates(volume, (q * scale + shift).T, np.float32, order=1, mode="grid-wrap", prefilter=False)

    return np.concatenate(spread(f, [p[i : i + CHUNK] for i in range(0, len(p), CHUNK)]))


def cloud(p, size, seed=0):
    """Fractal blobs, the largest about `size` metres across. `p` is (n, 3)."""
    return _sample(_volume(3, 50, 2.0), p, SIZE / (6 * size), seed)


def speck(p, size, seed=0):
    """Blobs of one size."""
    return _sample(_volume(16, 32, 0.0), p, SIZE / (48 * size), seed)
