"""What lies between a sound and the ear: air, ground, walls, rubble. All computed, none recorded."""

import numpy as np

from .core import RATE, band, causal, clock, curve, gain, high, low, samples


def air(metres, celsius=8.0, humidity=75.0):
    """Absorption of sound in air after ISO 9613-1, without the spreading that the game adds."""
    kelvin, room, triple = celsius + 273.15, 293.15, 273.16
    water = humidity * 10 ** (-6.8346 * (triple / kelvin) ** 1.261 + 4.6151)
    oxygen = 24 + 4.04e4 * water * (0.02 + water) / (0.391 + water)
    nitrogen = (kelvin / room) ** -0.5 * (9 + 280 * water * np.exp(-4.170 * ((kelvin / room) ** (-1 / 3) - 1)))

    def response(f):
        f = np.maximum(f, 1.0)
        relax = 0.01275 * np.exp(-2239.1 / kelvin) / (oxygen + f * f / oxygen) + 0.1068 * np.exp(-3352 / kelvin) / (nitrogen + f * f / nitrogen)
        loss = 8.686 * f * f * (1.84e-11 * (kelvin / room) ** 0.5 + (kelvin / room) ** -2.5 * relax)
        return gain(-np.minimum(loss * metres, 200))

    return response


def tail(rng, seconds, t60, sparse=None):
    """The dying end of a room: noise falling by 60 dB in `t60(Hz)` seconds; `sparse` echoes a second instead of a smooth wash."""
    n = samples(seconds)
    t = clock(n)
    out = np.zeros(n)
    x = rng.standard_normal(n)
    if sparse:
        x *= rng.uniform(size=n) < sparse / RATE
        x *= np.sqrt(RATE / sparse)
    for centre in (63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000):
        lane = causal(x, band(centre / 1.414, centre * 1.414, 3))
        out += lane * np.exp(-6.908 * t / t60(centre))
    return out


def damped(**at):
    """T60 over frequency from a few values, as `damped(low=0.5, mid=0.4, high=0.2)` at 100, 1000 and 8000 Hz."""
    f = curve((100, 20 * np.log10(at["low"])), (1000, 20 * np.log10(at["mid"])), (8000, 20 * np.log10(at["high"])))
    return lambda hz: float(f(np.array([hz]))[0])


def street(rng, metres=30.0, walls=9, wide=14.0, wet=-9.0, seconds=1.4):
    """A direct sound with the echoes of house fronts around a street and a thin wash between them."""
    out = np.zeros(samples(seconds))
    out[0] = 1
    for _ in range(walls):
        longer = rng.uniform(0.4, 9) * wide
        a = samples(longer / 340)
        if a >= len(out) - 2000:
            continue
        smear = rng.standard_normal(samples(rng.uniform(0.002, 0.009)))
        smear *= np.hanning(len(smear)) / np.sqrt(np.sum(smear**2))
        smear = causal(smear, low(rng.uniform(1500, 5000), 1), 0.004)
        out[a : a + len(smear)] += smear * rng.uniform(0.3, 0.8) * metres / (metres + longer)
    wash = tail(rng, seconds, damped(low=1.0, mid=0.8, high=0.35))
    wash *= 1 - np.exp(-clock(len(wash)) / 0.02)
    return out + wash * gain(wet) / np.sqrt(np.sum(wash**2))


def valley(rng, seconds=3.0, wet=-3.0, echoes=7):
    """Far across a town between hills: late, soft echoes from slopes."""
    out = tail(rng, seconds, damped(low=2.4, mid=1.6, high=0.5), sparse=900)
    t = clock(len(out))
    hills = sum(rng.uniform(0.3, 1) * np.exp(-(((t - rng.uniform(0.15, seconds * 0.7)) / rng.uniform(0.03, 0.14)) ** 2)) for _ in range(echoes))
    out *= hills + 0.25 * np.exp(-t / 0.4)
    out *= gain(wet) / np.sqrt(np.sum(out**2))
    out[0] += 1
    return out


def hollow(rng, wet=-2.0, across=1.6):
    """The space left under a collapsed house: a few hard echoes within milliseconds, then nothing."""
    seconds = 0.35
    out = np.zeros(samples(seconds))
    out[0] = 1
    for _ in range(14):
        a = samples(rng.uniform(0.3, 2.6) * across / 340)
        out[a] += rng.choice([-1, 1]) * rng.uniform(0.2, 0.65) * np.exp(-a / RATE / 0.012)
    wash = tail(rng, seconds, damped(low=0.22, mid=0.12, high=0.06))
    return out + wash * gain(wet) / np.sqrt(np.sum(wash**2))


def buried(rng, thick=1.0):
    """The way out through debris: treble is gone but for a leak through the gaps, and the pieces colour the rest."""
    ripple = np.interp(np.arange(0, 40, 0.5), np.arange(40), rng.normal(0, 3.2 * thick**0.5, 40))

    def response(f):
        lane = 6 * np.log2(np.maximum(f, 30) / 30)
        solid = low(620 / thick, 2)(f) * gain(np.interp(lane, np.arange(len(ripple)), ripple))
        leak = gain(-19 - 4 * thick) * band(500, 3600, 1)(f)
        return (solid + leak) * high(90, 2)(f)

    return response


def hall(rng, seconds=4.2, low=3.4, mid=2.8, high=1.1, wait=0.022, wet=1.0):
    """A concert room for music, left and right: early reflections, then a wash that is different in each ear."""
    ears = []
    n = samples(seconds)
    early = [(rng.uniform(0.012, 0.085), rng.uniform(0.25, 0.7), rng.uniform(-1, 1)) for _ in range(18)]
    for side in (-1, 1):
        x = tail(rng, seconds, damped(low=low, mid=mid, high=high))
        x *= 1 - np.exp(-clock(n) / 0.05)
        x = np.concatenate([np.zeros(samples(wait)), x])[:n]
        x /= np.sqrt(np.sum(x**2))
        for t, size, pan in early:
            a = samples(t * (1 + 0.012 * side * pan))
            smear = rng.standard_normal(96) * np.hanning(96)
            x[a : a + 96] += 0.14 * size * (1 + 0.5 * side * pan) * smear / np.sqrt(np.sum(smear**2))
        ears.append(wet * x)
    return np.array(ears)
