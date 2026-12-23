"""How each species grows. A tree is made twice from the same branches: `near` with all of them, `mid` with fewer, larger cards."""
from __future__ import annotations

from dataclasses import dataclass

import numpy as np

from crown import UP, Crown, Shade, bow, follow
from geometry import GOLDEN, Mesh, across, join, polar, tube, unit

DEPTH = 0.45  # trunks go on below ground, for slopes


def trunk(points, radii, sides: int, flare: float, seed: int, repeat: float, tiles: int, reach: float = 0.32) -> Mesh:
    """`flare` widens the foot into roots over the height `reach`; the cross-section is slightly out of round."""
    points, radii = np.asarray(points, float), np.asarray(radii, float)
    rng = np.random.default_rng(seed)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    lobes = sum(np.cos(k * a + rng.uniform(0, 6)) * w for k, w in ((2, 0.03), (3, 0.03), (5, 0.02)))
    roots = np.cos(4 * a + rng.uniform(0, 6)) * 0.35 + np.cos(3 * a + rng.uniform(0, 6)) * 0.3
    foot = np.exp(-np.maximum(points[:, 2], 0) / reach)
    wobble = 1 + lobes + foot[:, None] * flare * (1 + 0.6 * roots)
    return tube(points, radii, sides, repeat, 0.0, 0.0, tiles, wobble=wobble)


def choose(count: int, keep: int) -> np.ndarray:
    """Which of `count` branches a poorer level keeps: every so-manieth, so that no side is left bare."""
    return ((np.arange(keep) + 0.5) * count / keep).astype(int)


# Japanese cedar


def cedar(cards, seed: int, near: bool) -> dict[str, Mesh]:
    height, foot, reach, count = 17.5, 4.5, 1.7, 270
    crown = Crown(cards)
    rng = np.random.default_rng(seed)
    lean = np.cumsum(rng.normal(0, 0.035, (9, 2)), 0) - 0.0
    lean -= lean[0]
    axis = lambda h: np.stack([np.interp(h, np.linspace(0, height, 9), lean[:, i]) for i in (0, 1)] + [np.asarray(h, float)], -1)
    thick = lambda h: 0.20 * np.clip(1 - np.asarray(h) / (height + 0.3), 0, 1) ** 0.85 + 0.004
    # Radius of the crown over its height: a cone that bulges a little and rounds off at the bottom.
    outline = lambda t: reach * np.clip(1 - t, 0, 1) ** 0.66 * np.interp(t, [0, 0.05, 0.16], [0.70, 0.92, 1.05])
    kept = np.arange(count) if near else choose(count, 232)
    grow = 1.0 if near else 1.1 * (count / len(kept)) ** 0.42
    sticks = []
    for i in kept:
        r = np.random.default_rng([seed, int(i)])
        # Branches stand a little closer towards the top, where they are short.
        t = ((i + r.uniform(0, 1)) / count) ** 0.92
        h = foot + 0.15 + t * (height - foot - 0.75)
        out = outline(t) * r.uniform(0.74, 1.08)
        azimuth = i * GOLDEN + r.normal(0, 0.25)
        climb = np.radians(np.interp(t, [0, 0.25, 0.7, 1], [-10, 2, 20, 48]) + r.normal(0, 7))
        away = polar(azimuth, climb)
        length = out / max(np.cos(climb), 0.6)
        start = axis(h)
        path = bow(start, away, length, sag=np.interp(t, [0, 1], [0.10, 0.02]), rise=np.interp(t, [0, 0.6, 1], [0.24, 0.16, 0.05]))
        size = np.clip(length * 0.97 / 1.42, 0.30, 1.05)
        phase, tint = r.random(), r.random()
        flat = unit(np.cross(np.cross(away, UP), away)) + r.normal(0, 0.16, 3)
        look = dict(phase=phase, tint=tint)
        crown.clump()
        flex = (0.1, 1.0)
        big = size * grow
        crown.ribbon(crown.pick("plume", i), path, flat, (3 if size > 0.55 else 2) if near else 1, size * (1 if near else 1.08), fold=0.42, flex=flex, wide=1.12 * grow, mirror=r.random() < 0.5, **look)
        crown.ribbon(crown.pick("side", i), path, np.cross(away, UP) + r.normal(0, 0.12, 3), 2 if near else 1, big * 1.22, flex=flex, foot=0.1, **look)
        # Bushy ends, as seen by somebody in front of the tree.
        for k in range(3 if near else 2 if size > 0.45 else 1):
            s = (0.84, 0.52, 0.62)[k] + r.uniform(-0.08, 0.08)
            turn = (0.0, 0.5, -0.5)[k] * r.uniform(0.5, 1.5)
            spot = follow(path, s)[0] + np.cross(away, UP) * -turn * 0.45 * size + r.normal(0, 0.06, 3)
            look_at = polar(azimuth + turn, climb) * 0.9 + UP * r.uniform(0.05, 0.75) + r.normal(0, 0.18, 3)
            crown.patch(crown.pick("brush", int(r.integers(9))), spot, look_at, UP, 1.32 * big**0.75 * r.uniform(0.85, 1.15), 6 if near and k == 0 else 5 if near else 4,
                        dome=0.10 if near and k == 0 else 0.0, flex=0.9 * s, spin=r.uniform(-0.7, 0.7), **look)
        for k in range((3 if size > 0.5 else 2) if near else 0):
            s = r.uniform(0.40, 0.92)
            turn = (1 if k % 2 else -1) * r.uniform(0.45, 1.15)
            head = polar(azimuth + turn, climb + r.normal(0.10, 0.35))
            twig = bow(follow(path, s)[0], head, 0.60, rise=0.25, knots=3)
            crown.ribbon(crown.pick("spray", int(r.integers(9))), twig, unit(UP + r.normal(0, 0.6, 3)), 1, 1.12 * size**0.5 * r.uniform(0.8, 1.15), flex=(0.25 + 0.6 * s, 1.0), **look)
        if near and t < 0.6:
            knots = follow(path, [0, 0.6])
            sticks.append(tube(knots, np.array([0.018, 0.007]) * (0.6 + 0.6 * size), 3, 1.2, np.array([0.05, 0.6]), phase, 1, tint))
    # The top shoot.
    crown.clump()
    top = np.stack([axis(height - 1.25 + 1.27 * s) for s in np.linspace(0, 1, 4)])
    for k in range(3 if near else 2):
        crown.ribbon(crown.cards["spire"], top, polar(k * np.pi / (3 if near else 2) + 0.3, 0), 2 if near else 1, 0.97, flex=(0.0, 0.25), wide=1.15)
    # Dead twigs under the crown.
    crown.clump()
    for k in range(14 if near else 0):
        h = rng.uniform(3.0, 6.2)
        path = bow(axis(h), polar(rng.uniform(0, 6.3), rng.normal(-0.1, 0.2)), rng.uniform(0.6, 1.1), sag=0.06, knots=4)
        crown.ribbon(crown.cards["bare"], path, UP + rng.normal(0, 0.8, 3), 1, 0.9, flex=(0.0, 0.4), tint=0.5)
    rings = [-DEPTH, 0.0, 0.12, 0.35, 0.9, 2.2, 4.6] if near else [-DEPTH, 0.05, 0.4, 5.0]
    upper = [4.6, 7.2, 10.0, 13.0, 16.4] if near else [5.0, 10.5, 16.2]
    bark = [trunk(axis(np.array(rings)), thick(np.maximum(rings, 0)), 14 if near else 7, 0.42, seed, 1.6, 2),
            trunk(axis(np.array(upper)), thick(upper), 7 if near else 4, 0.0, seed, 1.6, 2)]
    centre = lambda p: axis(np.clip(p[:, 2], 0, height))
    leaf = crown.finish(lambda p: p - centre(p) + UP * 0.34 * np.linalg.norm((p - centre(p))[:, :2], axis=1, keepdims=True) + UP * 0.05, (0.30, 0.75, 0.45))
    shade = Shade(leaf, 42.0, 0.16, stand=(0.05, height, foot))
    leaf.data[:, 0] *= shade.sky(leaf.p, leaf.n)
    wood = join(bark + sticks)
    # Bark is far lighter than the leaves around it, but hardly any light finds it in there.
    wood.data[:, 0] = shade.sky(wood.p + wood.n * 0.03, wood.n) * np.interp(wood.p[:, 2], [foot - 1, foot + 1.5], [1, 0.35])
    return {"bark": wood, "leaf": leaf}


# Broadleaves: a crown of round lobes, each covered with tufts


@dataclass(frozen=True)
class Form:
    height: float
    foot: float  # height of the crown's lower end
    reach: float  # radius of the crown
    stem: float  # radius of the trunk
    lobes: int
    lobe: tuple[float, float]  # smallest and largest radius
    gaps: tuple[float, float]  # between tufts, near and mid
    scale: tuple[float, float]  # of the cards, near and mid
    leaf_area: float  # square metres
    crooked: float = 0.05
    stems: int = 1  # more than one: a shrub whose boughs rise from the ground
    stand: tuple[float, float, float] | None = None


def broadleaf(cards, form: Form, seed: int, near: bool) -> dict[str, Mesh]:
    rng = np.random.default_rng(seed)
    half = np.array([form.reach, form.reach, (form.height - form.foot) / 2])
    middle = np.array([0, 0, form.foot + half[2]])
    n = form.lobes
    z = 1 - 1.5 * (np.arange(n) + 0.4) / n
    heads = polar(np.arange(n) * GOLDEN + rng.normal(0, 0.25, n), np.arcsin(z))
    radii = rng.uniform(*form.lobe, n) * np.interp(z, [-0.5, 0.2], [0.8, 1.0])
    centres = middle + heads * (half - radii[:, None]) * rng.uniform(0.93, 1.06, (n, 1))
    # One in the middle fills the gaps between the others.
    radii, centres = np.append(radii, 0.72 * half.min()), np.concatenate([centres, [middle]])

    gap, scale = (form.gaps[0], form.scale[0]) if near else (form.gaps[1], form.scale[1])
    spots, outs, owner = _tufts(centres, np.repeat(radii[:, None], 3, 1), gap, np.random.default_rng([seed, near]))
    crown = Crown(cards)
    sizes = scale * np.where(owner == n, 1.25, 1.0)
    _cover(crown, spots, outs + UP * 0.30, sizes, near, np.random.default_rng([seed, 2, near]))

    tile = max(form.stem, 0.05) * 3.2  # metres of bark in one picture
    turned = lambda path, radii, sides, flex: tube(path, radii, sides, tile, flex, rng.random(), 1)
    if form.stems > 1:
        bark = []
        for j in range(form.stems):
            target = centres[j % n] + rng.normal(0, 0.10, 3) * form.reach
            start = np.append(target[:2] * 0.18 + rng.normal(0, 0.06, 2) * form.reach, -0.12)
            way = target - start
            path = bow(start, way, np.linalg.norm(way), sag=-0.08, knots=4 if near else 3)
            bark.append(turned(path, form.stem * np.linspace(1, 0.45, len(path)), 4 if near else 3, np.linspace(0, 0.5, len(path))))
    else:
        # The stem forks into a bough for every lobe.
        sway = rng.normal(0, form.crooked, (6, 2)) * [[0], [0.5], [1], [1], [1.2], [1.5]]
        fork = form.foot + 0.55 * half[2]
        line = np.concatenate([np.cumsum(sway, 0), np.linspace(0, fork, 6)[:, None]], 1)
        stem = lambda h: np.stack([np.interp(h, line[:, 2], line[:, i]) for i in (0, 1)] + [np.asarray(h, float)], -1)
        foot = np.array([0.0, 0.6, 1.9]) * form.stem
        rings = np.array([-DEPTH, *foot, 0.37 * form.foot, 0.7 * form.foot, form.foot, fork] if near else [-DEPTH, 0.05, 0.4, form.foot, fork])
        thick = lambda h: form.stem * np.interp(h, [0, form.foot, fork], [1, 0.80, 0.42])
        bark = [trunk(stem(rings), thick(np.maximum(rings, 0)), 12 if near else 6, 0.5, seed, tile, 2, reach=1.9 * form.stem)]
        for j in range(n):
            start = stem(rng.uniform(0.80, 1.0) * form.foot + 0.25 * (centres[j, 2] - form.foot))
            way = centres[j] - start
            path = bow(start, way, np.linalg.norm(way), sag=0.10, knots=5 if near else 3)
            bark.append(turned(path, form.stem * np.linspace(0.46, 0.16, len(path)), 5 if near else 3, np.linspace(0, 0.3, len(path))))
            for i in np.flatnonzero(owner == j)[::4] if near else []:
                path = bow(centres[j], spots[i] - centres[j], 0.8 * np.linalg.norm(spots[i] - centres[j]), sag=0.08, knots=3)
                bark.append(turned(path, form.stem * np.array([0.15, 0.10, 0.05]), 3, np.linspace(0.3, 0.7, 3)))

    def outward(p):
        away = p[:, None] - centres[None]
        far = np.linalg.norm(away, axis=2)
        pull = np.exp(-7 * far / radii)
        lobe = (away / np.maximum(far, 1e-3)[..., None] * pull[..., None]).sum(1)
        return unit(lobe) * 0.7 + unit((p - middle) / half**2) * 0.6 + UP * 0.1

    leaf = crown.finish(outward, (0.28, 0.75, 0.55))
    shade = Shade(leaf, form.leaf_area, form.reach * 0.09, form.stand)
    leaf.data[:, 0] *= shade.sky(leaf.p, leaf.n)
    wood = join(bark)
    wood.data[:, 0] = shade.sky(wood.p + wood.n * 0.03, wood.n) * np.interp(wood.p[:, 2], form.foot + np.array([-0.15, 0.15]) * form.reach, [1, 0.5])
    return {"bark": wood, "leaf": leaf}


def _tufts(centres: np.ndarray, radii: np.ndarray, gap: float, rng, under: float = 0.45) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Points spread over the outside of a heap of ellipsoids, the way out there, and whose it is. `under` is the share kept below."""
    spots, outs, owner = [], [], []
    for j, (centre, radius) in enumerate(zip(centres, radii)):
        a, b, c = radius
        area = 4 * np.pi * (((a * b) ** 1.6 + (a * c) ** 1.6 + (b * c) ** 1.6) / 3) ** (1 / 1.6)
        n = max(int(area / gap**2), 4)
        z = 1 - 2 * (np.arange(n) + 0.5) / n
        out = unit(polar(np.arange(n) * GOLDEN + rng.uniform(0, 6.3), np.arcsin(z)) + rng.normal(0, 0.10, (n, 3)))
        p = centre + out * radius * rng.uniform(0.84, 1.08, (n, 1))
        others = np.arange(len(radii)) != j
        free = (np.linalg.norm((p[:, None] - centres[None, others]) / radii[None, others], axis=2) > 0.88).all(1)
        out = unit(out / radius)
        free &= (out[:, 2] > -0.45) | (rng.random(n) < under)
        spots.append(p[free]), outs.append(out[free]), owner.append(np.full(free.sum(), j))
    spots, outs, owner = np.concatenate(spots), np.concatenate(outs), np.concatenate(owner)
    kept: list[int] = []
    for i in rng.permutation(len(spots)):
        if all(np.linalg.norm(spots[kept] - spots[i], axis=1) > 0.60 * gap) if kept else True:
            kept.append(i)
    kept = np.sort(kept)
    return spots[kept], outs[kept], owner[kept]


def _cover(crown: Crown, spots: np.ndarray, heads: np.ndarray, sizes: np.ndarray, near: bool, r, stray: float = 1.0) -> None:
    """A tuft on every spot: a view from its outer end, views from the side that cross each other, and near ones also loose twigs."""
    for i, (spot, head, size) in enumerate(zip(spots, heads, sizes)):
        crown.clump()
        phase, tint = r.random(2)
        look = dict(phase=phase, tint=tint)
        head = unit(head + r.normal(0, 0.16, 3))
        size = size * r.uniform(0.80, 1.18)
        tall = crown.cards["side0"].y[1] * size
        root = spot - head * tall * 0.75
        first = across(head, r.normal(0, 1, 3))
        if near:
            crown.patch(crown.pick("top", i), spot - head * 0.10 * tall, head, r.normal(0, 1, 3), size, 6, dome=0.30 * tall / size, **look)
            for k in range(3):
                a = k * np.pi / 3
                face = first * np.cos(a) + np.cross(head, first) * np.sin(a)
                crown.patch(crown.pick("side", i + k), root, face, head + r.normal(0, 0.1, 3), size, 5, flex=0.9, **look)
            for k in range(3):
                turn = i * GOLDEN + k * 2.1 + r.normal(0, 0.4)
                away = unit(first * np.cos(turn) + np.cross(head, first) * np.sin(turn) + head * r.uniform(0.1, 0.9))
                long = stray * r.uniform(0.9, 1.1)
                twig = bow(root + head * 0.35 * tall, away, long * size * crown.cards["spray0"].x[1], rise=0.12, knots=3)
                crown.ribbon(crown.pick("spray", i + k), twig, unit(head + UP * 0.5 + r.normal(0, 0.4, 3)), 1, size * long, flex=(0.6, 1.0), **look)
        else:
            crown.patch(crown.pick("top", i), spot - head * 0.10 * tall, head, r.normal(0, 1, 3), size * 1.05, 4, **look)
            for k in range(2):
                face = first if k else np.cross(head, first)
                crown.patch(crown.pick("side", i + k), root, face, head, size, 4, flex=0.9, **look)


# Black pine: a crooked stem and flat pads at the ends of its boughs


def pine(cards, seed: int, near: bool) -> dict[str, Mesh]:
    height, foot, count = 11.0, 4.0, 14
    rng = np.random.default_rng(seed)
    turn, h = rng.uniform(0, 6.3), np.linspace(0, height - 0.45, 9)
    swing = 0.34 * np.sin(h / height * 4.4) + 0.05 * h / height
    bend = np.stack([swing * np.cos(turn), swing * np.sin(turn)], 1) + np.cumsum(rng.normal(0, 0.05, (9, 2)), 0) * (h[:, None] > 0)
    axis = lambda q: np.stack([np.interp(q, h, bend[:, i]) for i in (0, 1)] + [np.asarray(q, float)], -1)
    thick = lambda q: 0.18 * np.interp(q, [0, foot, height], [1, 0.72, 0.18])

    boughs, centres, radii = [], [], []
    for i in range(count):
        t = (i + rng.uniform(0.2, 0.8)) / count
        q = foot - 0.1 + t * (height - foot - 0.9)
        wide = np.interp(t, [0, 0.5, 1], [0.74, 0.70, 0.55]) * rng.uniform(0.85, 1.15)
        long = np.interp(t, [0, 0.3, 0.65, 1], [1.25, 1.45, 1.05, 0.30]) * rng.uniform(0.78, 1.08)
        way = polar(i * GOLDEN * 1.02 + rng.normal(0, 0.3), np.radians(rng.normal(np.interp(t, [0, 1], [2, 28]), 6)))
        path = bow(axis(q), way, long, sag=-0.05, rise=0.12, knots=6)
        path[1:-1] += rng.normal(0, 0.05, (4, 3)) * long
        boughs.append((path, q))
        centres.append(path[-1] + UP * 0.06), radii.append([wide, wide * rng.uniform(0.8, 1.0), wide * 0.36])
        if long > 0.85:
            aside = np.cross(way, UP) * rng.choice([-1, 1]) * wide * 0.75
            centres.append(follow(path, 0.62)[0] + aside + UP * rng.uniform(0.05, 0.25)), radii.append(np.array([0.78, 0.70, 0.30]) * wide)
    centres.append(axis(height - 0.55)), radii.append([0.62, 0.58, 0.40])
    centres, radii = np.array(centres), np.array(radii)
    # Kept within the reach.
    wide = np.linalg.norm(centres[:, :2], axis=1) + radii[:, 0]
    centres[:, :2] *= np.minimum(1, (2.3 - radii[:, 0]) / np.maximum(wide - radii[:, 0], 1e-3))[:, None]

    crown = Crown(cards)
    spots, outs, _ = _tufts(centres, radii, 0.37 if near else 0.43, np.random.default_rng([seed, near]), 0.12)
    _cover(crown, spots, outs * 0.8 + UP * 0.9, np.full(len(spots), 0.92 if near else 1.06), near, np.random.default_rng([seed, 2, near]))
    rings = np.array([-DEPTH, 0, 0.10, 0.32, 1.0, 2.0, 3.0, foot, 5.4, 7.0, 8.7, height - 0.5] if near else [-DEPTH, 0.05, 1.5, 3.0, foot + 0.8, 7.5, height - 0.6])
    bark = [trunk(axis(np.maximum(rings, 0)) + UP * np.minimum(rings, 0)[:, None], thick(np.maximum(rings, 0)), 11 if near else 6, 0.55, seed, 0.62, 2)]
    for path, q in boughs:
        path = path if near else path[[0, 2, 5]]
        bark.append(tube(path, thick(q) * np.linspace(0.50, 0.20, len(path)), 5 if near else 3, 0.62, np.linspace(0, 0.4, len(path)), rng.random(), 1))
    for centre, radius in zip(centres, radii) if near else []:
        # Limbs that carry the pad, seen from below.
        for a in rng.uniform(0, 1.2) + np.arange(5) * 2 * np.pi / 5:
            path = bow(centre - UP * 0.10, polar(a, 0.12), radius[0] * 0.75, sag=0.03, knots=3)
            bark.append(tube(path, np.array([0.022, 0.014, 0.007]), 3, 0.62, np.linspace(0.3, 0.8, 3), rng.random(), 1))

    middle = np.array([0, 0, (foot + height) / 2])

    def outward(p):
        away = (p[:, None] - centres[None]) / radii[None]
        far = np.linalg.norm(away, axis=2)
        pull = np.exp(-7 * far)
        pad = (away / radii[None] * 0.3 / np.maximum(far, 1e-3)[..., None] * pull[..., None]).sum(1)
        return unit(pad) * 0.8 + unit((p - middle) / [4.8, 4.8, 12]) * 0.35 + UP * 0.2

    leaf = crown.finish(outward, (0.28, 0.65, 0.65))
    shade = Shade(leaf, 42.0, 0.20)
    leaf.data[:, 0] *= shade.sky(leaf.p, leaf.n)
    wood = join(bark)
    wood.data[:, 0] = shade.sky(wood.p + wood.n * 0.03, wood.n)
    return {"bark": wood, "leaf": leaf}


# Clipped shrubs: an opaque body under pieces of leaf carpet


def ball(cards, wide: float, high: float, seed: int, near: bool) -> dict[str, Mesh]:
    belly = 0.36 * high
    outline = lambda z: wide * np.where(z > belly, np.clip(1 - (np.maximum(z - belly, 0) / (high - belly)) ** 2.3, 0, 1) ** (1 / 2.1), 1 - 0.20 * (np.maximum(belly - z, 0) / belly) ** 2)
    rng = np.random.default_rng([seed, near])
    crown = Crown(cards)
    fill = crown.cards["fill0"]
    # The body, a little smaller than the shrub. Every face shows the same picture; seams lie under the carpet.
    around, z = (10, np.array([0.0, 0.2, 0.45, 0.68, 0.85, 0.955])) if near else (7, np.array([0.0, 0.40, 0.75, 0.95]))
    ring = lambda j, i: np.append(polar(2 * np.pi * i / around, 0)[:2] * outline(np.array(z[j] * high)) * 0.88, z[j] * high * 0.93)
    corners = np.array([[fill.x[0], fill.y[0]], [fill.x[1], fill.y[0]], [fill.x[1], fill.y[1]], [fill.x[0], fill.y[1]]]) * 0.96
    crown.clump()
    for j in range(len(z) - 1):
        for i in range(around):
            p = np.array([ring(j, i), ring(j, i + 1), ring(j + 1, i + 1), ring(j + 1, i)])
            face = unit(np.cross(p[1] - p[0], p[3] - p[0]))
            crown.sheet(fill, p, np.roll(corners, rng.integers(4), 0), face, p[1] - p[0], tint=0.35)
    lid = np.array([ring(len(z) - 1, i) for i in range(around)])
    turn = 2 * np.pi * np.arange(around) / around
    crown.sheet(fill, lid, np.stack([np.cos(turn), np.sin(turn)], 1) * fill.x[1] * 0.9, UP, [1, 0, 0], tint=0.35)

    # Carpet, evenly over the surface.
    levels = np.linspace(0.02, 0.998, 200) * high
    r = outline(levels)
    area = np.cumsum(r * np.hypot(np.gradient(r), np.gradient(levels)))
    gap = 0.155 if near else 0.24
    n = int(area[-1] * 2 * np.pi / gap**2)
    q = np.interp((np.arange(n) + 0.5) / n, area / area[-1], levels)
    a = np.arange(n) * GOLDEN
    slope = np.interp(q, levels, np.gradient(r, levels))
    out = unit(np.stack([np.cos(a), np.sin(a), -slope], 1))
    spots = np.stack([np.cos(a) * outline(q), np.sin(a) * outline(q), q], 1)
    size = gap * (2.1 if near else 1.75) / (crown.cards["top0"].x[1] - crown.cards["top0"].x[0])
    for i, (spot, head) in enumerate(zip(spots, out)):
        crown.clump()
        look = dict(phase=rng.random(), tint=rng.random())
        head = unit(head + rng.normal(0, 0.08, 3))
        s = size * rng.uniform(0.9, 1.15)
        crown.patch(crown.pick("top", i), spot - head * 0.012, head, rng.normal(0, 1, 3), s, 6 if near else 5, dome=0.03 if near else 0.0, flex=0.3, **look)
        first = across(head, rng.normal(0, 1, 3))
        for k in range(2 if near else 1):
            crown.patch(crown.pick("side", i + k), spot - head * rng.uniform(0.005, 0.02), np.cross(head, first) if k else first, head, s * 0.95, 4, flex=0.4, **look)
    middle = np.array([0, 0, belly])
    leaf = crown.finish(lambda p: (p - middle) / [wide**2, wide**2, (high - belly) ** 2], (0.15, 0.25, 0.9), contrast=0.30)
    shade = Shade(leaf, 4.0, 0.09)
    leaf.data[:, 0] *= shade.sky(leaf.p + leaf.n * 0.03, leaf.n)
    return {"leaf": leaf}
