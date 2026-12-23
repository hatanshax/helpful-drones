"""Solids that are struck and bubbles that ring: short sounds from sizes in metres and the properties of materials."""

import numpy as np

from .core import RATE, clock, samples

# Speed of bending or compression waves (m/s) and loss factor.
STEEL, ALUMINIUM, GLASS = (5100, 0.0012), (5050, 0.002), (5400, 0.0016)
CONCRETE, STONE, CERAMIC = (3400, 0.012), (3900, 0.009), (4200, 0.007)
TIMBER, BOARD, PLASTIC, RUBBER = (4000, 0.022), (2900, 0.035), (1500, 0.06), (300, 0.3)


def _modes(hz, loss, rng, held):
    hz = hz[(hz > 25) & (hz < 19000)]
    # Losses inside the material, to the air, and to whatever holds the piece.
    t60 = 2.2 / (loss * hz + 0.0016 * hz**0.8 + held)
    return np.stack([hz, t60, rng.normal(size=len(hz))])


def bar(rng, matter, length, thick, count=24, held=2.0):
    """A pipe, post or beam, free at both ends: (Hz, seconds to fall by 60 dB, share) for each mode."""
    speed, loss = matter
    k = np.arange(1, count + 1)
    hz = np.pi * speed * (thick / np.sqrt(12)) / (8 * length**2) * (2 * k + 1.0) ** 2
    hz = hz / (1 + hz / 24000) * rng.normal(1, 0.012, count)
    return _modes(hz, loss, rng, held)


def twins(rng, modes):
    """No pipe is perfectly round: every way it bends comes twice, a hair apart, and the two beat."""
    count = modes.shape[1]
    other = modes * [1 + rng.uniform(0.001, 0.007, count), rng.uniform(0.6, 1.1, count), rng.normal(0, 0.8, count)]
    return np.concatenate([modes, other], axis=1)


def plate(rng, matter, across, thick, count=40, held=6.0):
    """A tile, board or shard of irregular outline."""
    speed, loss = matter
    step = 0.577 * speed * thick / across**2
    hz = step * (np.arange(count) + rng.uniform(0.75, 1.45, count))
    return _modes(hz, loss, rng, held)


def lump(rng, matter, across, count=16, held=60.0):
    """A stone or a block: its modes lie high and die quickly."""
    speed, loss = matter
    hz = 0.45 * speed / across * (1 + 0.42 * np.arange(count) ** 0.8) * rng.normal(1, 0.05, count)
    return _modes(hz, loss, rng, held)


def strike(modes, contact, seconds=None, bright=0.5, click=0.35):
    """One blow: `contact` is how long the two bodies touch, in milliseconds. Peak about 1."""
    hz, t60, share = modes
    seconds = seconds or min(max(1.2 * t60.max(initial=0.01), 0.02), 4.0)
    n, touch = samples(seconds), max(contact / 1000, 1 / RATE)
    t = clock(n)
    size = share * (hz / 1000) ** bright / (1 + (1.7 * hz * touch) ** 2)
    x = np.zeros(n)
    for f, d, a in zip(hz, t60, size):
        m = min(n, samples(1.1 * d) + 8)
        x[:m] += a * np.exp(-6.908 / d * t[:m]) * np.sin(2 * np.pi * f * t[:m])
    push = np.sin(np.linspace(0, np.pi, max(samples(touch), 2) + 2)[1:-1])
    x = np.convolve(x, push / push.sum())[:n]
    x /= max(np.abs(x).max(), 1e-9)
    kick = np.diff(push, prepend=0, append=0)
    x[: len(kick)] += click * kick / np.abs(kick).max()
    return x / np.abs(x).max()


def bounces(rng, drop, spring=0.35, least=0.02):
    """Times (s) and strengths of the blows of something let fall from `drop` metres."""
    speed, t, out = np.sqrt(2 * 9.81 * drop), 0.0, []
    first = speed
    while speed / first > least and len(out) < 14:
        out.append((t, speed / first))
        speed *= spring * rng.uniform(0.6, 1.3)
        t += 2 * speed / 9.81
    return out


def bubble(radius, rise=0.0, damp=1.0):
    """An air bubble of `radius` metres in water (Minnaert); `rise` bends its pitch upwards as it nears the surface."""
    hz = 3.26 / radius
    decay = damp * (0.13 / radius + 0.0072 * radius**-1.5)
    n = samples(min(6.9 / decay, 0.5))
    t = clock(n)
    turn = hz * (t + 0.5 * rise * decay * t * t)
    soft = 1 - np.exp(-t * hz * 1.5)
    return np.where(hz * (1 + rise * decay * t) < 0.47 * RATE, np.sin(2 * np.pi * turn), 0) * np.exp(-decay * t) * soft
