"""Instruments for music and signals: an upright piano with felt between hammers and strings, a string section, struck bars.

Every note is computed from what makes it: string stiffness, where the hammer strikes, two ways of dying away, the wood behind it.
"""

from dataclasses import dataclass
from functools import cache

import numpy as np

from .core import RATE, band, causal, clock, convolve, curve, fade, gain, low, samples
from .matter import strike

NOTES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def pitch(name):
    """MIDI number of `F#3`, `Bb2`…"""
    return 12 * (int(name[-1]) + 1) + NOTES[name[0]] + name.count("#") - name[1:].count("b")


def hertz(note):
    return 440.0 * 2 ** ((np.asarray(note, float) - 69) / 12)


def _sine(hz, t, start=0.0):
    """A long sine, quickly: whole turns are dropped before the precision is."""
    turn = hz * t + start
    turn -= np.floor(turn)
    return np.sin((2 * np.pi * turn).astype(np.float32))


# --- Felt piano -------------------------------------------------------------------------------------------


@dataclass(frozen=True)
class Upright:
    """How the piano is built and set up."""

    # Hardness of the felt: where the partials begin to fall, against the usual strip of cloth.
    hard: float = 1.0
    # How long strings sound, and which part of a note dies slowly.
    sustain: float = 1.0
    slow: float = 0.20
    # How badly the strings of one note agree, cents.
    loose: float = 0.55
    # Noise of the hammer's felt and of the key's wood.
    felt: float = 0.13
    wood: float = 0.04


FELT = Upright()


@cache
def _strings(note, make=FELT):
    """What stays the same each time a key is played: partials, their share, how fast they die, how the strings of a note differ."""
    rng = np.random.default_rng([note, 41])
    # A real tuning is stretched, and never perfect.
    hz = hertz(note + 0.000045 * (note - 60) ** 3 / 10 + rng.normal(0, 0.008))
    stiff = np.exp(0.0926 * note - 13.64) + np.exp(-0.0847 * note - 3.73)
    k = np.arange(1, 61)
    partial = k * hz * np.sqrt((1 + stiff * k * k) / (1 + stiff))
    k, partial = k[partial < 7800], partial[partial < 7800]
    where = np.interp(note, (28, 60, 96), (0.122, 0.118, 0.075))
    share = np.abs(np.sin(np.pi * k * where)) + 0.03
    # The board radiates the lowest octave poorly and is uneven above it.
    board = curve((35, -21), (70, -9), (130, -2), (240, 0), (900, -1), (2500, -6), (6000, -15))
    share = share * board(partial) * gain(rng.normal(0, 2.0, len(k)))
    seconds = np.interp(note, (28, 48, 60, 72, 84, 96), (13, 10, 7.5, 5.0, 3.0, 1.6))
    t60 = make.sustain * seconds / (1 + 0.55 * (partial / hz - 1) ** 0.75 + (partial / 2600) ** 1.4)
    detune = rng.normal(0, make.loose, (3 if note > 44 else 2, 1)) + rng.normal(0, 0.12, (3 if note > 44 else 2, len(k)))
    return hz, partial, share, t60, detune, rng.uniform(0, 0.25, detune.shape)


@cache
def _board(side):
    """The wooden body: dense, short resonances, a little different on either side."""
    rng = np.random.default_rng([side, 7])
    shared = np.random.default_rng(11)
    count = 150
    hz = np.sort(shared.uniform(0, 1, count) ** 1.5) * 3300 + 62
    t60 = 0.42 / (1 + (hz / 420) ** 0.75) * shared.uniform(0.7, 1.3, count)
    share = shared.normal(size=count) + 0.55 * rng.normal(size=count)
    n = samples(0.45)
    t = clock(n)
    out = np.zeros(n)
    for f, d, a in zip(hz, t60, share / (1 + (hz / 900) ** 1.1)):
        out += a * np.exp(-6.908 * t / d) * _sine(f, t)
    out *= 0.9 / np.sqrt(np.sum(out**2))
    out[0] += 1.0
    return out


def piano(note, force, seconds, rng, make=FELT):
    """One key held for `seconds` in left and right. `force` from 0 (barely sounding) to 1; the felt keeps even 1 dark."""
    hz, partial, share, t60, detune, phase = _strings(note, make)
    ring = min(1.25 * t60[0], seconds + 0.7)
    n = samples(ring + 0.05)
    t = clock(n)
    # Soft felt touches longer and longer the softer the blow: fewer partials.
    bright = make.hard * np.interp(note, (28, 48, 64, 84), (330, 560, 900, 1500)) * (0.55 + 1.15 * force)
    size = share / (1 + (partial / bright) ** 2) ** 1.15
    tone = np.zeros(n)
    m = len(detune)
    for j in range(len(partial)):
        if size[j] < 2e-4 * size.max():
            continue
        last = min(n, samples(1.15 * t60[j]) + 1)
        u = t[:last]
        v = u.astype(np.float32)
        strings = sum(_sine(partial[j] * 2 ** (detune[i, j] / 1200), u, phase[i, j]) for i in range(m)) / m
        # Upright motion feeds the board and dies fast; sideways motion lives on.
        slow = np.exp(np.float32(-6.908 / t60[j]) * v)
        envelope = (1 - make.slow) * np.exp(np.float32(-6.908 * 2.7 / t60[j]) * v) + make.slow * slow
        tone[:last] += size[j] * envelope * strings
    rise = samples(np.interp(force, (0, 1), (0.0075, 0.0035)) * np.interp(note, (28, 84), (1.5, 0.7)))
    tone[:rise] *= np.sin(np.linspace(0, np.pi / 2, rise)) ** 2
    damper = np.exp(-np.maximum(t - seconds, 0) / np.interp(note, (28, 84), (0.16, 0.05)))
    tone *= damper
    loud = gain(-34 + 34 * force**0.7)
    tone *= loud / np.sqrt(np.sum(size**2))
    # Key, hammer and felt: noises that tell a piano from a tone.
    lead = samples(0.030)
    noise = np.zeros(n + lead)
    felt = causal(rng.standard_normal(samples(0.09)), curve((60, -8), (170, 0), (500, -5), (1500, -16), (5000, -32))) * np.exp(-clock(samples(0.09)) / 0.014)
    felt = fade(felt, 0.0015, 0.02)
    noise[lead : lead + len(felt)] += make.felt * loud**0.7 * felt / np.abs(felt).max()
    knock = causal(rng.standard_normal(samples(0.12)), curve((45, -4), (95, 0), (240, -7), (900, -20))) * np.exp(-clock(samples(0.12)) / 0.022)
    knock = fade(knock, 0.002, 0.04)
    noise[: len(knock)] += make.wood * rng.uniform(0.6, 1.2) * knock / np.abs(knock).max()
    if seconds + 0.12 < ring:
        a = lead + samples(seconds)
        lift = causal(rng.standard_normal(samples(0.10)), curve((90, -6), (300, 0), (900, -8), (3000, -22))) * np.exp(-clock(samples(0.10)) / 0.020)
        noise[a : a + len(lift)] += 0.012 * rng.uniform(0.5, 1.2) * fade(lift / np.abs(lift).max(), 0.004, 0.03)[: len(noise) - a]
    dry = noise
    dry[lead:] += tone
    side = np.interp(note, (33, 60, 88), (-0.42, 0.0, 0.42))
    left, right = convolve(dry, _board(0)), convolve(dry, _board(1))
    return np.array([left * np.cos((side + 1) * np.pi / 4), right * np.sin((side + 1) * np.pi / 4)]) * 1.414, lead


@cache
def sympathy(seconds=5.5):
    """The other strings with the dampers up: they answer whatever is played, left and right."""
    n = samples(seconds)
    t = clock(n)
    ears = []
    for side in range(2):
        rng = np.random.default_rng([side, 23])
        out = np.zeros(n)
        for note in range(33, 91):
            hz, partial, share, t60, detune, _ = _strings(note)
            for j in range(min(3, len(partial))):
                d = min(t60[j], seconds)
                out += share[j] * np.exp(-6.908 * t / d) * _sine(partial[j], t, rng.uniform()) / (j + 1)
        out *= 1 - np.exp(-t / 0.05)
        ears.append(out / np.sqrt(np.sum(out**2)))
    return np.array(ears)


# --- Strings ----------------------------------------------------------------------------------------------

LOW_RATE = RATE // 2


@cache
def _bowed(top, dark):
    """One turn of a bowed string, softly played: all partials up to `top`, falling a little faster than a sawtooth."""
    k = np.arange(1, top + 1)
    turn = np.arange(4096) / 4096
    rng = np.random.default_rng(5)
    size = k**-1.0 * gain(rng.normal(0, 1.5, top)) / (1 + (k / dark) ** 2)
    x = (size[:, None] * np.sin(2 * np.pi * k[:, None] * turn)).sum(axis=0)
    return np.append(x, x[0]) / np.sqrt(np.mean(x**2))


def section(note, seconds, rng, players=7, swell=(1.6, 0.0, 2.2), vibrato=1.0):
    """Several players on one note, left and right at half the sample rate. `swell`: seconds to arrive, dB gained while held, seconds to leave."""
    arrive, grow, leave = swell
    n = int((seconds + leave) * LOW_RATE)
    hz = hertz(note)
    table = _bowed(max(int(5200 / hz), 4), max(1500 / hz, 2.0)).astype(np.float32)
    # Hands and bows move slowly: their curves are worked out for every 64th sample.
    fine, t = np.arange(n) / 64, np.arange(n // 64 + 2) * 64 / LOW_RATE
    out = np.zeros((2, n))
    for _ in range(players):
        shake = _drift(len(t), t[-1], rng, 1.2)
        rate, begin, end = rng.uniform(4.7, 6.0), rng.uniform(0, 0.3 * arrive), seconds + rng.normal(0, 0.05 * leave)
        depth = vibrato * rng.uniform(7, 14) * np.clip((t - rng.uniform(0.3, 1.1)) / 1.4, 0, 1) * (1 + 0.35 * shake)
        cents = (
            rng.normal(0, 4.5) + 3.5 * _drift(len(t), t[-1], rng, 0.35) + depth * np.sin(2 * np.pi * np.cumsum(rate * (1 + 0.05 * shake)) * 64 / LOW_RATE + rng.uniform(0, 6.28))
        )
        up = np.clip((t - begin) / (arrive * rng.uniform(0.8, 1.2)), 0, 1)
        down = np.clip((end + leave - t) / leave, 0, 1)
        force = np.sin(up * np.pi / 2) ** 2 * np.sin(down * np.pi / 2) ** 1.6 * gain(grow * np.clip(t / seconds, 0, 1) + 1.1 * _drift(len(t), t[-1], rng, 1.6))
        turn = np.cumsum(np.interp(fine, np.arange(len(t)), hz / LOW_RATE * 2 ** (cents / 1200))) + rng.uniform()
        turn = (turn - np.floor(turn)) * 4096
        at = turn.astype(np.int32)
        x = table[at] + (turn - at) * (table[at + 1] - table[at])
        # The bow itself: breath of rosin, strongest where the string lets go.
        x += rng.standard_normal(n, np.float32) * np.where(at < 900, 0.14, 0.06)
        side = (rng.uniform(-0.8, 0.8) + 1) * np.pi / 4
        x *= np.interp(fine, np.arange(len(t)), force)
        out[0] += np.cos(side) * x
        out[1] += np.sin(side) * x
    return out / np.sqrt(players)


def _drift(count, seconds, rng, fast):
    """A slow random curve of `count` values over so many seconds."""
    knots = int(seconds * fast * 2) + 5
    return np.interp(np.linspace(1, knots - 2, count), np.arange(knots), rng.standard_normal(knots))


def wood(f):
    """Bodies of violins, violas and cellos taken together, played over the fingerboard."""
    shape = curve((55, -16), (95, -5), (180, 0), (290, 3), (400, 0), (560, 2), (800, -2), (1100, 0), (1700, -5), (2600, -8), (4200, -18), (8000, -38), (14000, -70))
    return shape(f)


# --- Bars -------------------------------------------------------------------------------------------------


def struck(hz, seconds, contact=1.6, metal=0.0, rng=None):
    """A tuned bar under a yarn mallet: warm wood, or `metal` up to 1 for a longer, clearer note."""
    rng = rng or np.random.default_rng(int(hz * 10))
    ratio = np.array([1.0, 3.98, 9.9, 1.004]) if metal < 0.5 else np.array([1.0, 2.76, 5.40, 1.0025])
    t60 = seconds * np.array([1.0, 0.30, 0.12, 0.8])
    share = np.array([1.0, -0.42, 0.20, 0.35]) if metal < 0.5 else np.array([1.0, -0.75, 0.45, 0.35])
    modes = np.stack([hz * ratio, t60, share])
    tone = strike(modes, contact, 1.25 * seconds, 0.0, 0.05)
    tap = causal(rng.standard_normal(samples(0.05)), band(300, 2600, 1)) * np.exp(-clock(samples(0.05)) / 0.005)
    tone[: len(tap)] += 0.16 * tap / np.abs(tap).max()
    return fade(causal(tone, low(6500, 1)), 0.0004, 0.2 * seconds)


def at_full_rate(x):
    """From the strings' lower rate to the common one."""
    from scipy.signal import resample_poly

    return resample_poly(x, RATE // LOW_RATE, 1, axis=-1)


__all__ = ["at_full_rate", "hertz", "piano", "pitch", "section", "struck", "sympathy", "wood"]
