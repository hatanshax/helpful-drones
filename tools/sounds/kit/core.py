"""Time, level, noise and filters.

A loop is a ring: noise, filters, random curves and scattered events all run past its end into its beginning, so nothing has to be
crossfaded. A single sound is a line: `causal` and `fade` keep what follows from reaching back before it.
"""

import numpy as np
from scipy import fft, signal

RATE = 48_000
HOP = 512


def samples(seconds):
    return int(round(seconds * RATE))


def clock(n):
    return np.arange(n) / RATE


def gain(db):
    return 10.0 ** (np.asarray(db) / 20)


def level(x, db=0.0):
    """The same sound at a given RMS."""
    return x * gain(db) / max(np.sqrt(np.mean(np.square(x))), 1e-12)


def mix(*parts):
    """Adds (sound, dB) pairs after bringing each to the same RMS."""
    return sum(level(x, db) for x, db in parts)


# --- Responses: functions of frequency --------------------------------------------------------------------


def bins(n):
    return fft.rfftfreq(n, 1 / RATE)


def curve(*points):
    """Straight lines through (Hz, dB) on a logarithmic frequency axis."""
    hz, db = np.array(points, float).T
    return lambda f: gain(np.interp(np.log2(np.maximum(f, 1e-3)), np.log2(hz), db))


def low(corner, order=2):
    return lambda f: 1 / np.sqrt(1 + (f / corner) ** (2 * order))


def high(corner, order=2):
    return lambda f: 1 / np.sqrt(1 + (corner / np.maximum(f, 1e-3)) ** (2 * order))


def band(lo, hi, order=2):
    return both(high(lo, order), low(hi, order))


def peak(centre, q):
    """A resonance of gain 1 at its centre, with the phase of a real one."""
    return lambda f: 1 / (1 + 1j * q * (np.maximum(f, 1e-3) / centre - centre / np.maximum(f, 1e-3)))


def both(*responses):
    return lambda f: np.prod([r(f) for r in responses], axis=0)


def either(*responses):
    """Paths side by side: (response, dB) pairs."""
    return lambda f: sum(r(f) * gain(db) for r, db in responses)


# --- Rings ------------------------------------------------------------------------------------------------


def shape(x, response):
    """Filters a loop."""
    return fft.irfft(fft.rfft(x) * response(bins(len(x))), len(x))


def noise(n, rng, response=None):
    x = rng.standard_normal(n)
    return x if response is None else level(shape(x, response))


def around(x, echo):
    """Puts a loop through a room shorter than itself."""
    return fft.irfft(fft.rfft(x) * fft.rfft(echo, len(x)), len(x))


def resample(x, n):
    """The same loop at another rate."""
    return fft.irfft(fft.rfft(x), n) * (n / len(x))


def wander(n, rng, fast, slope=1.0, slow=0.0):
    """A smooth random curve of mean 0 and spread 1 whose movements are slower than `fast` a second."""
    f = bins(n)
    size = np.exp(-((f / fast) ** 2)) * np.maximum(f, max(slow, f[1])) ** -slope
    size[0] = 0
    return level(fft.irfft((rng.standard_normal(len(f)) + 1j * rng.standard_normal(len(f))) * size, n))


def turns(hz):
    """Turns made by something spinning at `hz` (per sample); a whole number per loop."""
    step = np.asarray(hz, float) / RATE
    total = step.sum()
    return (np.cumsum(step) - step[0]) * round(total) / total


def whistle(hz, width, rng):
    """Noise a few `width` wide around a moving centre."""
    n = len(hz)
    f = np.abs(fft.fftfreq(n, 1 / RATE))
    z = fft.ifft((rng.standard_normal(n) + 1j * rng.standard_normal(n)) * np.exp(-((f / width) ** 2)))
    return level((z * np.exp(2j * np.pi * turns(hz))).real)


def paint(x, centres, db):
    """Filters a loop with a gain that moves: `db` holds a row per `HOP` samples and a column per centre frequency."""
    n, size = len(x), 4 * HOP
    window = np.sqrt(signal.windows.hann(size, sym=False))
    at = (np.arange(0, n, HOP)[:, None] + np.arange(size)) % n
    where = np.interp(np.log2(np.maximum(bins(size), 1)), np.log2(centres), np.arange(len(centres)))
    left = np.minimum(where.astype(int), len(centres) - 2)
    part = where - left
    gains = gain(db[:, left] * (1 - part) + db[:, left + 1] * part)
    pieces = fft.irfft(fft.rfft(x[at] * window, axis=1) * gains, size, axis=1) * window
    return np.bincount(at.ravel(), pieces.ravel(), n) / 2


def slowly(n, rng, fast, slope=1.0, slow=0.0):
    """`wander` with a value for each row of `paint`."""
    return wander(n // HOP, rng, fast * HOP, slope, slow * HOP)


# --- Lines ------------------------------------------------------------------------------------------------


def causal(x, response, tail=0.0):
    """Filters a single sound with the minimum-phase twin of a response, so nothing sounds before its cause."""
    size = fft.next_fast_len(len(x) + samples(tail) + 16384)
    size += size % 2
    magnitude = np.log(np.maximum(np.abs(response(bins(size))), 1e-7))
    cepstrum = fft.irfft(magnitude, size)
    cepstrum[1 : size // 2] *= 2
    cepstrum[size // 2 + 1 :] = 0
    out = fft.irfft(fft.rfft(x, size) * np.exp(fft.rfft(cepstrum)), size)
    return out[: len(x) + samples(tail)]


def convolve(x, response):
    return signal.fftconvolve(x, response)


def fade(x, start=0.0, end=0.0):
    x = np.array(x, float)
    a, b = samples(start), samples(end)
    if a:
        x[:a] *= np.sin(np.linspace(0, np.pi / 2, a)) ** 2
    if b:
        x[-b:] *= np.cos(np.linspace(0, np.pi / 2, b)) ** 2
    return x


def swell(n, *points):
    """An envelope through (seconds, dB) points."""
    t, db = np.array(points, float).T
    return gain(np.interp(clock(n), t, db))


def put(line, x, seconds, size=1.0):
    """Adds a sound to a line at a time, cutting what does not fit."""
    a = samples(seconds)
    b = min(a + len(x), len(line))
    if 0 <= a < b:
        line[a:b] += size * x[: b - a]
