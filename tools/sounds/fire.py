"""Burning: cracks, flames, and the alarm that noticed them."""

import numpy as np

from kit import matter
from kit.catalogue import loop
from kit.core import around, band, both, causal, clock, curve, level, low, mix, noise, paint, put, samples, shape, slowly, wander
from kit.events import pareto, poisson, scatter
from kit.space import air, street


def snap(rng, size):
    """A cell of wood bursting: a click that splits the grain, coloured by the piece it sits in."""
    piece = matter.bar(rng, matter.TIMBER, rng.uniform(0.10, 0.45) * (0.6 + size), rng.uniform(0.008, 0.035), 14, 90)
    body = matter.strike(piece, 0.06 + 0.25 * size * rng.uniform(0.5, 1), 0.04, 0.55, 0.9)
    n = samples(rng.uniform(0.0012, 0.004) * (1 + 2 * size))
    tear = causal(rng.standard_normal(n) * np.exp(-np.linspace(0, 5, n)), band(700, 9000, 1))
    put(body, tear / np.abs(tear).max(), 0, 0.9)
    return body


def flames(n, rng, spectrum, puff, flicker):
    """Gas burning in gusts of its own: slow puffs with quick flicker on them."""
    lick = np.exp(0.42 * wander(n, rng, puff, 0.6, 0.3 * puff) + 0.30 * wander(n, rng, flicker, 0.7, 1.5))
    return noise(n, rng, spectrum) * lick


@loop(24)
def fire_crackle(n, rng):
    """A burning wooden house front from a few metres: snaps in clusters, embers ticking, soft flames, steam."""
    ticks = [snap(rng, 0.0) for _ in range(20)]
    snaps = [snap(rng, 0.45) for _ in range(20)]
    pops = [snap(rng, 1.0) for _ in range(12)]
    mood = np.exp(0.8 * wander(n, rng, 0.8, 0.6))
    parents = poisson(n, 6.5, rng, mood)
    brood = rng.geometric(0.24, len(parents))
    at = np.repeat(parents, brood) + (rng.exponential(0.028, brood.sum()) * 48000 * np.repeat(rng.uniform(0.4, 2.2, len(parents)), brood)).astype(int)
    size = pareto(len(at), rng, 1.05, 26)
    kind = np.where(size < 2.5, rng.integers(0, 20, len(at)), np.where(size < 9, rng.integers(20, 40, len(at)), rng.integers(40, 52, len(at))))
    cracks = scatter(n, at, size * rng.uniform(0.6, 1, len(at)), kind, ticks + snaps + pops)
    embers = poisson(n, 60, rng, mood)
    cracks += scatter(n, embers, rng.uniform(0.1, 0.9, len(embers)), rng.integers(0, 20, len(embers)), ticks)
    cracks = around(cracks, street(rng, 5, 6, 8, -17, 0.5))
    soft = flames(n, rng, curve((25, -10), (60, 0), (160, -2), (420, -11), (1200, -24), (4000, -40)), 1.6, 13)
    breath = flames(n, rng, curve((300, -14), (900, -4), (2500, 0), (6000, -5), (13000, -18)), 1.0, 9)
    steam = np.zeros(n)
    for _ in range(7):
        long = rng.uniform(0.25, 0.9)
        m = samples(3 * long)
        t = clock(m)
        jet = causal(rng.standard_normal(m), band(rng.uniform(2200, 4500), rng.uniform(6000, 11000), 2)) * (1 - np.exp(-t / 0.05)) * np.exp(-t / long * 1.6)
        steam += np.roll(np.pad(jet, (0, n - m)), rng.integers(n)) * rng.uniform(0.3, 1)
    return mix((cracks, 0), (soft, -4), (breath, -15), (steam, -19))


@loop(26)
def fire_roar(n, rng):
    """A house fully alight: the low roar of a fire four metres wide, timber giving way inside."""
    deep = flames(n, rng, curve((18, -7), (35, 0), (80, 0), (200, -7), (600, -19), (2000, -35)), 0.9, 7)
    mid = np.stack([slowly(n, rng, 1.6 * (f / 300) ** 0.3, 0.8) for f in _HZ], 1) * 3.4
    body = paint(flames(n, rng, curve((90, -8), (250, 0), (700, -4), (1800, -11), (5000, -20), (12000, -34)), 0.8, 9), _HZ, mid)
    snaps = [snap(rng, s) for s in np.linspace(0.3, 1, 24)]
    at = poisson(n, 16, rng, np.exp(0.9 * wander(n, rng, 0.7, 0.6)))
    cracks = around(scatter(n, at, pareto(len(at), rng, 1.3, 16), rng.integers(0, 24, len(at)), snaps), street(rng, 12, 6, 10, -10, 0.8))
    beams = [causal(matter.strike(matter.bar(rng, matter.TIMBER, 2.4, 0.105, 18, 12), rng.uniform(2, 5), 0.5, 0.1, 0.3), low(900, 1)) for _ in range(4)]
    fall = scatter(n, rng.integers(0, n, 5), rng.uniform(0.4, 1, 5), rng.integers(0, 4, 5), beams)
    return mix((deep, 0), (body, -4), (cracks, -11), (fall, -20))


_HZ = np.geomspace(40, 12000, 20)


@loop(20)
def smoke_alarm_far(n, rng):
    """A household alarm two houses away: three beeps and a rest, over and over, behind a closed window."""
    out = np.zeros(n)
    for beep in range(15):
        m = samples(0.5)
        t = clock(m)
        # A piezo disc in a plastic horn: hard-driven, on its own resonance, slightly unsteady.
        turn = np.cumsum(3140 * (1 + 0.0016 * wander(m, rng, 40, 0.3, 4) + 0.006 * np.exp(-t / 0.015))) / 48000
        tone = np.tanh(2.6 * np.sin(2 * np.pi * turn)) + 0.18 * np.sin(4 * np.pi * turn + 0.6)
        tone *= np.minimum(t / 0.005, 1) * np.minimum((0.5 - t) / 0.012, 1)
        a = samples(4.0 * (beep // 3) + 1.0 * (beep % 3)) + int(rng.normal(0, 60))
        out[(a + np.arange(m)) % n] += tone
    horn = curve((1500, -14), (2600, -3), (3150, 0), (4200, -6), (6300, -8), (9400, -9), (14000, -26))
    window = both(curve((200, 0), (1000, -4), (2500, -8), (5000, -15), (9000, -24)), air(40))
    room = around(shape(out, horn), street(rng, 3, 12, 3.5, -3, 0.6))
    far = around(shape(room, window), street(rng, 40, 9, 16, -7, 1.2))
    drift = np.stack([slowly(n, rng, 0.5) for _ in range(6)], 1) * 1.4
    far = paint(level(far), np.geomspace(500, 9000, 6), drift)
    hush = noise(n, rng, curve((60, 0), (300, -5), (1200, -14), (5000, -28)))
    return mix((far, 0), (hush, -27))
