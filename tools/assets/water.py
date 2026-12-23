#!/usr/bin/env python3
"""Computes the small-scale pictures of water: wind ripples as a tiling normal map, and foam.

    python3 tools/assets/water.py
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

OUT = Path(__file__).resolve().parents[2] / "game" / "assets" / "surfaces"
IMPORT = '''[remap]

importer="texture"
type="CompressedTexture2D"

[deps]

source_file="res://assets/surfaces/{file}"

[params]

compress/mode=2
compress/high_quality=true
compress/normal_map={normal}
mipmaps/generate=true
detect_3d/compress_to=0
'''


def ripples(n=1024, metres=4.0):
    """Waves of 4 to 60 cm with a wind spectrum, on a patch that repeats."""
    rng = np.random.default_rng(3)
    k1 = np.fft.fftfreq(n, metres / n) * 2 * np.pi
    kx, ky = np.meshgrid(k1, k1)
    k = np.hypot(kx, ky)
    k[0, 0] = 1
    spread = 0.25 + 0.75 * np.clip(kx / k, 0, 1) ** 2
    power = k**-3.6 * np.exp(-((10.0 / k) ** 2)) * np.exp(-((k / 160) ** 2)) * spread
    wave = np.sqrt(power) * np.exp(2j * np.pi * rng.random((n, n)))
    h = np.fft.ifft2(wave).real
    h /= h.std()
    dx, dy = np.gradient(h, axis=1), np.gradient(h, axis=0)
    s = 0.42 / np.hypot(dx, dy).std() / 1.6
    v = np.dstack([-dx * s, dy * s, np.ones_like(h)])
    v /= np.linalg.norm(v, axis=2, keepdims=True)
    return v * 0.5 + 0.5


def foam(n=1024):
    """Lacy cells with bubbles along their edges."""
    rng = np.random.default_rng(8)
    y, x = np.mgrid[0:n, 0:n] / n
    warp = [ndimage.gaussian_filter(rng.normal(size=(n, n)), n / 30, mode="wrap") for _ in range(2)]
    x, y = [(a + 0.035 * w / np.abs(w).max()) % 1 for a, w in zip((x, y), warp)]
    out = np.zeros((n, n))
    for cells, weight in [(9, 1.0), (23, 0.7), (61, 0.45)]:
        p = (np.mgrid[0:cells, 0:cells].reshape(2, -1).T + rng.random((cells * cells, 2))) / cells
        from scipy.spatial import cKDTree
        tree = cKDTree(p % 1, boxsize=1)
        d, _ = tree.query(np.c_[y.ravel(), x.ravel()], k=2, workers=-1)
        edge = ((d[:, 1] - d[:, 0]) * cells).reshape(n, n)
        out += weight * np.exp(-((edge / 0.13) ** 2))
    broad = ndimage.gaussian_filter(rng.normal(size=(n, n)), n / 18, mode="wrap")
    broad = broad / np.abs(broad).max() * 0.5 + 0.5
    out = out / out.max() * (0.35 + 0.65 * broad)
    return np.clip(out * 1.5, 0, 1)


if __name__ == "__main__":
    Image.fromarray((ripples() * 255).astype(np.uint8)).save(OUT / "ripples.png")
    Image.fromarray((foam() * 255).astype(np.uint8)).save(OUT / "foam.png")
    (OUT / "ripples.png.import").write_text(IMPORT.format(file="ripples.png", normal=1))
    (OUT / "foam.png.import").write_text(IMPORT.format(file="foam.png", normal=2))
