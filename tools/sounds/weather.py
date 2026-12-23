"""Wind and rain."""

import numpy as np

from kit import matter
from kit.catalogue import loop
from kit.core import HOP, band, both, causal, clock, curve, fade, high, low, mix, noise, paint, samples, shape, slowly, wander, whistle
from kit.events import bubbles, plane, poisson, scatter

HZ = np.geomspace(40, 16000, 26)


def gusts(n, rng, strength):
    """Wind speed over its mean, with the spectrum of turbulence near the ground."""
    return (1 + strength * wander(n, rng, 0.8, 0.83, 0.04)).clip(0.2)


def foliage(n, rng, wind, metres_a_second, wide=1.0, thin=0.0011):
    """Hiss of needles, grass and twigs: each sheds eddies at a rate set by wind and thickness, so gusts are higher as well as louder."""
    speed = wind[::HOP] * metres_a_second
    centre = np.log2(0.2 * speed / thin)[:, None]
    shimmer = np.stack([slowly(n, rng, 0.5 + 0.12 * k) for k in range(len(HZ))], 1)
    db = -7.5 * ((np.log2(HZ) - centre) / wide) ** 2 / 2 + 52 * np.log10(speed / metres_a_second)[:, None] + 1.7 * shimmer
    return paint(noise(n, rng), HZ, np.maximum(db, -70))


def buffet(n, rng, wind):
    """Eddies rolling past walls and past the ear."""
    x = noise(n, rng, curve((18, -9), (35, 0), (90, -4), (250, -15), (700, -29), (2000, -48)))
    return x * wind**2.2 * (1 + 0.42 * wander(n, rng, 7, 0.5, 0.5)).clip(0.1)


def howl(n, rng, wind, metres_a_second, across, sharp=0.035, from_speed=6.0):
    """Air singing at a wire or an edge `across` metres thick, once the wind is strong enough."""
    speed = wind * metres_a_second
    calm = np.convolve(np.pad(speed, 1200, mode="wrap"), np.ones(2401) / 2401, "valid")
    hz = 0.2 * calm / across * (1 + 0.012 * wander(n, rng, 3, 0.5))
    push = (np.maximum(calm - from_speed, 0) / metres_a_second) ** 2.2
    return whistle(hz, sharp * hz.mean(), rng) * push * (1 + 0.3 * wander(n, rng, 5, 0.5)).clip(0)


@loop(24)
def wind_light(n, rng):
    """Three metres a second over dry grass, hedges and roofs."""
    wind = gusts(n, rng, 0.19)
    lanes = [np.roll(wind, samples(s)) * gusts(n, rng, 0.10) for s in (0, 1.7, -2.4)]
    grass = foliage(n, rng, lanes[0], 3.0, 1.15, 0.00045)
    trees = foliage(n, rng, lanes[1], 3.6, 1.3, 0.0012)
    far = shape(foliage(n, rng, lanes[2], 4.0, 1.5, 0.0022), low(1200, 1))
    # Dry leaves and blades of grass touch each other, more often the harder it blows.
    touch = [causal(rng.standard_normal(m) * np.exp(-np.linspace(0, 6, m)), band(rng.uniform(1500, 4000), rng.uniform(5000, 11000), 1)) for m in rng.integers(100, 700, 24)]
    at = poisson(n, 70, rng, np.maximum(lanes[1] - 0.55, 0) ** 3)
    rustle = scatter(n, at, rng.uniform(0.05, 1, len(at)) ** 2.5, rng.integers(0, 24, len(at)), touch)
    eaves = sum(howl(n, rng, lanes[k], 3.4, across, 0.05, 1.5) for k, across in enumerate((0.0011, 0.0017, 0.0024)))
    return mix((buffet(n, rng, wind), 0), (far, -7), (trees, -10), (grass, -20), (rustle, -17), (eaves, -21))


@loop(30)
def wind_strong(n, rng):
    """Twelve metres a second, gusting, through a town with loose sheet metal and overhead wires."""
    wind = gusts(n, rng, 0.21)
    lanes = [np.roll(wind, samples(s)) * gusts(n, rng, 0.10) for s in (0, 1.1, -1.6, 2.6)]
    trees = foliage(n, rng, lanes[0], 12, 1.35, 0.0018)
    cedars = foliage(n, rng, lanes[1], 13, 1.5, 0.0034)
    eaves = [howl(n, rng, lanes[k % 4], 12, across, sharp) for k, (across, sharp) in enumerate(((0.0105, 0.05), (0.0066, 0.045), (0.0049, 0.05), (0.0084, 0.07)))]
    wires = howl(n, rng, lanes[2], 12.5, 0.0024, 0.03, 9.0)
    # A corrugated sheet that has worked loose slams a few times when a gust peaks.
    peaks = np.maximum(lanes[3] - 1.18, 0) ** 1.5
    at = poisson(n, 5.0 if peaks.any() else 0, rng, peaks)
    sheets = [matter.strike(matter.plate(rng, matter.STEEL, rng.uniform(0.5, 0.9), 0.0006, 60, 26), rng.uniform(1.0, 2.6), 0.5, 0.2) for _ in range(8)]
    slam = shape(scatter(n, at, rng.uniform(0.2, 1, len(at)) ** 1.5, rng.integers(0, 8, len(at)), sheets), both(low(1800, 1), high(140, 1)))
    out = mix((cedars, 0), (trees, -5), (buffet(n, rng, wind), 0), (sum(eaves), -13), (wires, -25))
    return out + slam * 0.10 * out.std() / max(np.sqrt(np.mean(slam**2)), 1e-9)


# --- Rain -------------------------------------------------------------------------------------------------


def spit(rng, soft):
    """A drop breaking on something hard and wet: a tick and a breath of spray."""
    n = samples(0.022)
    x = rng.standard_normal(n) * np.exp(-clock(n) / rng.uniform(0.0006, 0.0028))
    x = causal(x, both(high(rng.uniform(900, 2600) * (0.5 if soft else 1), 1), low(rng.uniform(5000, 12000) * (0.35 if soft else 1), 2)))
    x[: samples(0.0002)] *= 2.2
    return fade(x / np.abs(x).max(), 0, 0.004)


def leaf(rng):
    return matter.strike(matter.plate(rng, matter.PLASTIC, rng.uniform(0.035, 0.09), 0.0004, 14, 160), rng.uniform(0.25, 0.7), 0.05, 0.2, 0.5)


def splash(rng, radius):
    """A drop on standing water: often nothing but a tick, sometimes a bubble that sings."""
    ring = matter.bubble(radius, rng.choice([0.0, 0.05, 0.12]))
    x = np.zeros(max(len(ring), 400) + 200)
    tick = spit(rng, False)[:300]
    x[: len(tick)] += 0.25 * tick
    a = samples(rng.uniform(0.001, 0.004))
    x[a : a + len(ring)] += ring[: len(x) - a]
    return x


def drops(n, rng, palette, share, flux=130.0, near=0.55, far=8.0, spread=0.42):
    """Rain on the ground around the ear. `share` is how often each surface of `palette` is hit."""
    count = rng.poisson(flux * np.pi * (far**2 - near**2) * n / 48000)
    millimetres = 0.7 + rng.exponential(spread, count)
    size = millimetres**3.2 * plane(count, rng, near, far) * rng.uniform(0.4, 1, count)
    lanes = np.repeat(np.arange(len(share)), [len(p) for p in palette])
    odds = np.concatenate([np.full(len(p), s / len(p)) for p, s in zip(palette, share)])
    kind = rng.choice(len(lanes), count, p=odds / odds.sum())
    return scatter(n, rng.integers(0, n, count), size, kind, [s for p in palette for s in p])


@loop(20)
def rain_open(n, rng):
    """Steady rain on wet asphalt, soil, leaves and small puddles."""
    hard = [spit(rng, False) for _ in range(20)]
    soft = [spit(rng, True) * 0.8 for _ in range(14)]
    leaves = [leaf(rng) * 0.9 for _ in range(12)]
    puddle = [splash(rng, r) * 0.9 for r in np.geomspace(0.0005, 0.0024, 12)]
    close = shape(drops(n, rng, (hard, soft, leaves, puddle), (0.52, 0.34, 0.06, 0.08)), high(170, 2))
    sheet = np.stack([slowly(n, rng, 0.35) for _ in HZ], 1)
    veil = paint(noise(n, rng, curve((90, -30), (300, -17), (900, -7), (2500, -1), (5000, 0), (9000, -5), (16000, -17))), HZ, 1.2 * sheet)
    return mix((close, 0), (veil, -5), (noise(n, rng, curve((40, -10), (120, 0), (400, -8), (1200, -24))), -19))


@loop(20)
def rain_roof(n, rng):
    """Under the eaves: tiles and a tin awning overhead, a gutter running, drips from the edge."""
    tiles = [matter.strike(matter.plate(rng, matter.CERAMIC, rng.uniform(0.24, 0.31), 0.015, 22, 120), rng.uniform(0.08, 0.2), 0.08, 0.6, 0.6) for _ in range(16)]
    tin = [matter.strike(matter.plate(rng, matter.STEEL, rng.uniform(0.35, 0.7), 0.0005, 90, 55), rng.uniform(0.12, 0.3), 0.18, 0.4, 0.5) for _ in range(12)]
    above = drops(n, rng, (tiles, tin, [spit(rng, False) for _ in range(12)]), (0.18, 0.67, 0.15), flux=60, near=1.0, far=5, spread=0.60)
    above = shape(above, curve((60, -26), (250, -7), (600, 0), (4000, 0), (12000, -8)))
    gutter = bubbles(n, 900, rng, 0.0011, 0.0048, 2.2, (1 + 0.5 * wander(n, rng, 2.5, 0.4)).clip(0.1))
    gutter = shape(gutter, both(band(350, 5000, 1), curve((300, -4), (520, 5), (800, -2), (1500, 2), (2600, -3))))
    edge = np.zeros(n)
    for _ in range(9):
        every, luck = rng.uniform(0.35, 1.3), rng.uniform(0.35, 1)
        at = (np.cumsum(rng.normal(every, 0.06 * every, int(n / 48000 / every))) * 48000).astype(int)
        falls = [splash(rng, rng.uniform(0.0011, 0.0030)) for _ in range(5)]
        edge += scatter(n, at, luck * rng.uniform(0.5, 1, len(at)), rng.integers(0, 5, len(at)), falls)
    beyond = noise(n, rng, curve((150, -14), (600, -3), (2500, 0), (6000, -5), (14000, -20)))
    return mix((above, 0), (beyond, -13), (gutter, -31), (edge, -21))


@loop(20)
def rain_water(n, rng):
    """Rain on a flooded street: thousands of small bubbles singing, a few near ones on their own."""
    small = bubbles(n, 26000, rng, 0.00019, 0.0011, 1.6, rising=0.1)
    singing = [splash(rng, r) for r in np.geomspace(0.0007, 0.0036, 18)]
    ticks = [spit(rng, False) for _ in range(14)]
    close = drops(n, rng, (singing, ticks), (0.30, 0.70), flux=60, near=0.5, far=6)
    veil = noise(n, rng, curve((200, -26), (800, -12), (2500, -4), (7000, 0), (13000, -4), (19000, -16)))
    return mix((close, 0), (small, -3), (veil, -8))
