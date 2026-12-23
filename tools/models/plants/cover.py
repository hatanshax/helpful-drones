"""Tufts for the ground right in front of a camera: few triangles, one image for all."""
from __future__ import annotations

import numpy as np

from crown import UP, Crown, bow
from geometry import GOLDEN, Mesh, join, polar, unit


def _finish(crown: Crown, height: float, spread: float, own: float = 0.18) -> dict[str, Mesh]:
    """Grass takes light like the ground it stands on, a little rounded, and is dark at its foot. `own` is what each blade adds."""
    mesh = join(crown.parts)
    mesh.n = unit(UP * 0.9 + mesh.p * [1, 1, 0] / spread * 0.45 + unit(mesh.n) * np.sign(mesh.n[:, 2:] + 1e-6) * own)
    up = np.clip(mesh.p[:, 2] / height, 0, 1)
    mesh.data[:, 0] = 0.45 + 0.55 * up**0.7
    mesh.data[:, 1] = up
    return {"blade": mesh}


def _strips(cards, name: str, count: int, spread: float, tall: float, lean: tuple[float, float], arch: float, segments: int, seed: int) -> Crown:
    """Upright strips of grass on a disc, turned every way and leaning outwards, so that they cover the ground from above as well."""
    rng, crown = np.random.default_rng(seed), Crown(cards)
    for i in range(count):
        a, d = i * GOLDEN + rng.normal(0, 0.3), spread * np.sqrt((i + 0.4) / count)
        foot = np.append(polar(a, 0)[:2] * d, -0.015)
        tilt = np.radians(np.interp(d / spread, [0, 1], lean) + rng.normal(0, 4))
        facing = polar(a + rng.normal(0, 0.7), 0)
        head = UP * np.cos(tilt) + facing * np.sin(tilt)
        size = rng.uniform(0.82, 1.15)
        path = foot + np.linspace(0, 1, 5)[:, None] * head * tall * size + facing * (np.linspace(0, 1, 5)[:, None] ** 2) * arch * tall
        crown.ribbon(crown.pick(name, i), path, facing, segments, size, phase=rng.random(), tint=rng.random(), mirror=rng.random() < 0.5)
    return crown


def lawn(cards) -> dict[str, Mesh]:
    crown = _strips(cards, "lawn", 22, 0.25, 0.10, (15, 55), 0.15, 1, 1)
    # Seen from above, strips alone would leave the ground bare.
    crown.patch(crown.cards["mat0"], [0, 0, 0.022], UP, [1, 0, 0], 1.12, 6, tint=0.5)
    return _finish(crown, 0.10, 0.25)


def meadow(cards) -> dict[str, Mesh]:
    return _finish(_strips(cards, "meadow", 12, 0.24, 0.56, (4, 30), 0.12, 2, 2), 0.56, 0.24)


def weed(cards) -> dict[str, Mesh]:
    """Dock: a rosette of broad leaves."""
    rng, crown = np.random.default_rng(3), Crown(cards)
    for i in range(10):
        t = i / 9
        way = polar(i * GOLDEN + rng.normal(0, 0.15), np.radians(np.interp(t, [0, 1], [18, 66])))
        size = np.interp(t, [0, 1], [1.12, 0.62]) * rng.uniform(0.9, 1.1)
        path = bow(way * 0.01, way, 0.17 * size, sag=-0.10, rise=-0.12, knots=5)
        crown.ribbon(crown.pick("dock", int(rng.integers(8))), path, UP, 3, size, phase=rng.random(), tint=rng.random())
    return _finish(crown, 0.12, 0.17)


def fern(cards) -> dict[str, Mesh]:
    rng, crown = np.random.default_rng(4), Crown(cards)
    for i in range(11):
        t = i / 10
        way = polar(i * GOLDEN + rng.normal(0, 0.2), np.radians(np.interp(t, [0, 1], [34, 72])))
        size = np.interp(t, [0, 1], [1.05, 0.80]) * rng.uniform(0.85, 1.12)
        path = bow(way * 0.02 - UP * 0.01, way, 0.50 * size, sag=-0.13, rise=-0.42, knots=9)
        crown.ribbon(crown.pick("frond", i), path, UP, 4, size, phase=rng.random(), tint=rng.random(), mirror=rng.random() < 0.5)
    return _finish(crown, 0.40, 0.45, 0.7)
