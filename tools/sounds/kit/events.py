"""Many small sounds at once: when they happen, how loud they are, and adding them up quickly."""

from functools import cache

import numpy as np
from scipy import fft

from .core import RATE
from .matter import bubble


def scatter(n, at, size, kind, palette, ring=True):
    """Adds sound `palette[kind]` at every sample `at`, scaled by `size`. On a ring the tails run into the beginning.

    Sounds of similar length share short transforms, made only where something happens."""
    at, size, kind = np.asarray(at, int), np.asarray(size, float), np.asarray(kind, int)
    if ring:
        at = at % n
    out = np.zeros(n + 4 * max(len(p) for p in palette) + 8192)
    order = np.argsort(kind, kind="stable")
    edges = np.searchsorted(kind[order], np.arange(len(palette) + 1))
    classes = {}
    for k, sound in enumerate(palette):
        if edges[k + 1] > edges[k]:
            classes.setdefault(max(int(np.ceil(np.log2(len(sound)))), 9), []).append(k)
    for power, members in classes.items():
        reach = 2**power
        step = max(reach, 4096)
        total = {}
        for k in members:
            those = order[edges[k] : edges[k + 1]]
            block, inside = np.divmod(at[those], step)
            used, row = np.unique(block, return_inverse=True)
            trains = np.bincount(row * step + inside, size[those], len(used) * step).reshape(-1, step).astype(np.float32)
            lanes = fft.rfft(trains, step + reach, axis=1) * fft.rfft(palette[k].astype(np.float32), step + reach)
            for b, lane in zip(used, lanes):
                if b in total:
                    total[b] += lane
                else:
                    total[b] = lane.copy()
        starts = np.array(sorted(total))
        for b, piece in zip(starts, fft.irfft(np.stack([total[b] for b in starts]), step + reach, axis=1)):
            out[b * step : (b + 1) * step + reach] += piece
    if ring:
        rest = out[n:]
        for a in range(0, len(rest), n):
            piece = rest[a : a + n]
            out[: len(piece)] += piece
    return out[:n]


def poisson(n, rate, rng, gate=None):
    """Sample numbers of independent events, `rate` a second on average; `gate` (per sample) says how that varies."""
    if gate is None:
        return rng.integers(0, n, rng.poisson(rate * n / RATE))
    lane = np.cumsum(np.maximum(gate, 0))
    count = rng.poisson(rate * n / RATE * lane[-1] / n / max(np.mean(gate), 1e-12))
    return np.searchsorted(lane, rng.uniform(0, lane[-1], count))


def plane(count, rng, near, far):
    """How loud equal sources spread evenly over the ground are, from `near` to `far` metres away; 1 at one metre."""
    return 1 / np.sqrt(rng.uniform(near**2, far**2, count))


def pareto(count, rng, steep=1.4, most=100.0):
    """Sizes of cracks and grains: many small ones, few large ones. The smallest is 1."""
    return np.minimum(rng.uniform(0, 1, count) ** (-1 / steep), most)


@cache
def _sizes(smallest, largest, damp):
    """Bubbles of 44 sizes, each steady, rising and rising fast."""
    radii = np.geomspace(smallest, largest, 44)
    return radii, [bubble(r, up, damp) * (r / largest) ** 1.2 for r in radii for up in (0.0, 0.06, 0.16)]


def bubbles(n, rate, rng, smallest=0.0004, largest=0.006, steep=1.8, gate=None, rising=0.25, damp=1.0, ring=True):
    """Water: bubbles between two radii (m), the number falling with radius to the power `steep`."""
    radii, palette = _sizes(smallest, largest, damp)
    at = poisson(n, rate, rng, gate)
    lane = np.cumsum(radii ** (1 - steep))
    size = np.searchsorted(lane, rng.uniform(0, lane[-1], len(at)))
    lift = np.where(rng.uniform(size=len(at)) < rising, rng.integers(1, 3, len(at)), 0)
    return scatter(n, at, rng.uniform(0, 1, len(at)) ** 2, size * 3 + lift, palette, ring)
