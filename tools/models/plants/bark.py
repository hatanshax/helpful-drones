"""Tiling bark: colour, and normal with relief in the blue channel."""
from __future__ import annotations

import os
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

from atlas import linear

RAW = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw/models"


def fibre(size: tuple[int, int], across: tuple[float, float], along: float, seed: int, slope: float = 0.8) -> np.ndarray:
    """Tiling noise drawn out along the trunk. `across` is the band of cycles per tile over the width, `along` the most over the height."""
    h, w = size
    fy, fx = np.abs(np.fft.fftfreq(h) * h)[:, None], np.abs(np.fft.fftfreq(w) * w)[None]
    band = np.exp(-((fy / along) ** 2)) * (fx >= across[0]) * np.exp(-((fx / across[1]) ** 2)) / np.maximum(fx, 1) ** slope
    out = np.fft.ifft2(np.fft.fft2(np.random.default_rng(seed).normal(size=size)) * band).real
    return out / out.std()


def slopes(height: np.ndarray, metres: tuple[float, float]) -> np.ndarray:
    """Normal map (y up) of a tiling relief in metres; `metres` is the size of the tile."""
    h, w = height.shape
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * metres[0] / w)
    dy = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2 * metres[1] / h)
    n = np.stack([-dx, -dy, np.ones_like(dx)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def cedar() -> tuple[np.ndarray, np.ndarray]:
    """Long flat strips that split, fray and weather from red-brown to grey."""
    size = (2048, 1024)
    strips = fibre(size, (3, 16), 2.2, 1, 0.5)
    drift = fibre(size, (0, 5), 2.5, 2, 0.5) * 9
    rows, cols = np.mgrid[: size[0], : size[1]].astype(float)
    bend = lambda a: ndimage.map_coordinates(a, [rows, cols + drift], order=1, mode="wrap")
    crack = bend(np.exp(-((np.abs(strips) / 0.22) ** 1.4)) * np.clip(0.55 + 0.5 * fibre(size, (0, 8), 4, 3, 0.4), 0, 1))
    fine = bend(fibre(size, (24, 170), 9, 4, 0.35))
    fray = bend(fibre(size, (40, 260), 40, 5, 0.2))
    broad = bend(fibre(size, (2, 26), 5, 6, 0.6))
    height = 0.0021 * np.tanh(broad * 0.8) + 0.0006 * fine + 0.00022 * fray - 0.0055 * crack
    height = ndimage.gaussian_filter(height, (1.0, 0.6), mode="wrap")
    relief = np.clip((height - np.percentile(height, 1)) / np.ptp(np.percentile(height, [1, 99])), 0, 1)
    red, grey, deep = np.array([0.230, 0.112, 0.066]), np.array([0.300, 0.225, 0.180]), np.array([0.040, 0.022, 0.015])
    worn = np.clip(0.42 + 0.30 * bend(fibre(size, (0, 14), 3, 7, 0.6)) + 0.10 * fine, 0, 1)[..., None]
    colour = red * (1 - worn) + grey * worn
    colour = colour * (0.72 + 0.42 * relief[..., None]) * (1 + 0.10 * fray[..., None])
    colour = colour * (1 - crack[..., None]) + deep * crack[..., None]
    normal = slopes(height, (0.63, 1.6))
    return np.clip(colour, 0.004, 1), np.dstack([normal[..., :2] * 0.5 + 0.5, relief])


def photographed(folder: str, name: str, tint, contrast: float = 1.0, lift: float = 1.0) -> tuple[np.ndarray, np.ndarray]:
    """Bark from a scanned branch; its occlusion stands in for the relief."""
    read = lambda kind: np.asarray(Image.open(RAW / folder / "textures" / f"{name}_{kind}_1k.jpg").convert("RGB"), np.float32) / 255
    colour, normal, arm = linear(read("diff")), read("nor_gl"), read("arm")
    mean = colour.mean((0, 1))
    colour = np.clip(mean * (np.maximum(colour, 1e-4) / mean) ** contrast, 0, 1) * np.asarray(tint) * lift
    return colour, np.dstack([normal[..., :2], arm[..., 0]])
