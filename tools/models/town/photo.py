"""Photographed matter (Poly Haven surfaces, CC0) laid onto a canvas by the metre."""

import os
from functools import cache
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates

from kit.art import colour, light
from kit.field import CHUNK, POOL

RAW = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw"


def _files(name):
    """Colour, occlusion-roughness-metal, and height of a surface; a scanned model's material, `model/material`, has normals instead."""
    if "/" in name:
        folder, material = name.split("/")
        return [RAW / "models" / folder / "textures" / f"{material}_{kind}_1k.jpg" for kind in ("diff", "arm", "nor_gl")]
    return [RAW / "surfaces" / name / f"{kind}.jpg" for kind in ("diff", "arm", "disp")]


def _raise(n):
    """The heights whose slopes a normal map (y up) shows."""
    p, q = -n[..., 0] / np.maximum(n[..., 2], 0.2), n[..., 1] / np.maximum(n[..., 2], 0.2)
    v, u = np.meshgrid(np.fft.fftfreq(n.shape[0]), np.fft.fftfreq(n.shape[1]), indexing="ij")
    k = u * u + v * v
    k[0, 0] = 1
    return np.real(np.fft.ifft2(-1j * (u * np.fft.fft2(p) + v * np.fft.fft2(q)) / (2 * np.pi * k))).astype(np.float32)[..., None]


@cache
def _plate(name, shrink):
    """Linear colour, occlusion, roughness, metal and height, one picture each."""
    out = []
    for kind, file in enumerate(_files(name)):
        a = np.asarray(Image.open(file).convert("L" if file.stem == "disp" else "RGB"), np.float32) / 255
        a = light(a) if kind == 0 else _raise(a * 2 - 1) if "nor" in file.stem else a
        a = a.reshape(*a.shape[:2], -1)
        n = a.shape[0] // shrink * shrink
        out.append(a[:n, :n].reshape(n // shrink, shrink, n // shrink, shrink, -1).mean((1, 3)))
    out = np.concatenate(out, 2)
    h = out[..., 6]
    lo, hi = np.percentile(h, (2, 98))
    out[..., 6] = np.clip((h - lo) / max(hi - lo, 1e-6), 0, 1)
    return [out[..., k] for k in range(7)]


def _look(plates, u, v):
    n = plates[0].shape[0]
    at = np.stack([(-v % 1) * n - 0.5, (u % 1) * n - 0.5]).astype(np.float32)

    def part(k):
        s = slice(k, k + CHUNK)
        return np.stack([map_coordinates(p, at[:, s], np.float32, order=1, mode="grid-wrap", prefilter=False) for p in plates], 1)

    return np.concatenate(list(POOL.map(part, range(0, at.shape[1], CHUNK)))) if at.shape[1] else np.zeros((0, 7), np.float32)


def clad(c, i, name, tile, relief=0.0, by="box", quarters=0, shift=(0.0, 0.0), tone=None, keep=1.0, share=1.0, rough=0.0, frame=None):
    """Lays a photograph `tile` metres wide onto the texels `i`.

    `by` is `grain` for the unrolled surface or `box` for the nearest of the three axes; `frame` turns the model first (3x3).
    `tone` recolours it to a middling colour, `keep` is how much of its contrast stays, `share` how much of it covers.
    """
    if not len(i):
        return
    weight = np.mean([c.parts[z].weight for z in np.unique(c.map.zone[i])])
    dots = Image.open(_files(name)[0]).width / tile
    plates = _plate(name, 2 ** int(np.clip(np.round(np.log2(max(dots / (c.atlas.density * c.atlas.over * weight), 1))), 0, 5)))

    def turned(u, v):
        for _ in range(quarters % 4):
            u, v = v, -u
        return u / tile + shift[0], v / tile + shift[1]

    if by == "grain":
        got = _look(plates, *turned(*c.grain[i].T))
    else:
        p, n = c.at[i], c.normal[i]
        if frame is not None:
            m = np.asarray(frame, np.float32)[:3, :3]
            p, n = p @ m, n @ m
        w = np.abs(n) ** 6
        w /= w.sum(1, keepdims=True)
        got = np.zeros((len(i), 7), np.float32)
        for k, (a, b) in enumerate(((1, 2), (0, 2), (0, 1))):
            on = np.flatnonzero(w[:, k] > 0.03)
            got[on] += w[on, k : k + 1] * _look(plates, *turned(p[on, a] + 0.37 * k, p[on, b]))
        got /= np.sum(np.where(w > 0.03, w, 0), 1, keepdims=True)
    rgb = got[:, :3]
    if tone is not None or keep != 1.0:
        mean = np.array([p.mean() for p in plates[:3]], np.float32)
        rgb = np.maximum(rgb / mean, 1e-4) ** keep * (colour(tone).astype(np.float32) if tone is not None else mean)
    m = np.broadcast_to(np.asarray(share, np.float32), len(i))
    c.rgb[i] += (rgb - c.rgb[i]) * m[:, None]
    c.rough[i] += (np.clip(got[:, 4] + rough, 0.05, 1) - c.rough[i]) * m
    c.metal[i] += (got[:, 5] - c.metal[i]) * m
    c.dim[i] *= 1 + (got[:, 3] - 1) * m
    c.high[i] += relief * (got[:, 6] - 0.5) * m
