"""Interface signals: quiet, short and dry. Struck wood and bars, felt piano, breath and radio; one family of notes, D A E.

What each of them must not do matters as much: no chirps, no bright bells, no melody that asks to be hummed.
"""

import numpy as np

from kit import matter
from kit.catalogue import ALARM, SIGNAL, shot
from kit.core import band, causal, clock, convolve, curve, fade, gain, level, low, put, samples, wander
from kit.instruments import hertz, piano, pitch, struck
from kit.space import damped, tail


def tap(rng, hz, dull=0.5, seconds=0.05):
    """A fingertip on a small piece of hard wood."""
    piece = matter.lump(rng, matter.TIMBER, 0.45 * 4000 / hz, 7, 180 + 260 * dull)
    return matter.strike(piece, 0.12 + 0.5 * dull, seconds, 0.0, 0.25)


def breath(rng, seconds, start, end, wide=1.6):
    """Air drawn past the ear, its colour moving from `start` to `end` Hz."""
    n = samples(seconds)
    t = np.linspace(0, 1, n)
    out = np.zeros(n)
    x = rng.standard_normal(n)
    steps = 7
    for k in range(steps):
        hz = start * (end / start) ** (k / (steps - 1))
        out += causal(x, band(hz / wide, hz * wide, 2)) * np.exp(-(((t - k / (steps - 1)) * (steps - 1) / 0.85) ** 2))
    return out * np.sin(np.pi * t) ** 1.2 / np.abs(out).max()


def note(name, seconds, metal=0.0, contact=1.6):
    return struck(hertz(pitch(name)), seconds, contact, metal)


def key(rng, name, force, seconds):
    """A felt piano note in stereo, without the key's own noise before it."""
    sound, lead = piano(pitch(name), force, seconds, rng)
    return sound[:, lead - samples(0.004) :]


def room(x, rng, seconds=0.5, wet=-15.0):
    """A small quiet room around a stereo line."""
    out = []
    for ear in x:
        echo = tail(rng, seconds, damped(low=0.35, mid=0.30, high=0.16)) * (1 - np.exp(-clock(samples(seconds)) / 0.008))
        out.append(np.pad(ear, (0, len(echo) - 1)) + gain(wet) * convolve(ear, echo / np.sqrt(np.sum(echo**2))))
    return np.array(out)


def lay(seconds, *parts):
    """(when, size, sound) on one stereo line; a sound of one channel goes to both ears."""
    out = np.zeros((2, samples(seconds)))
    for when, size, sound in parts:
        for ear, line in zip(out, np.broadcast_to(sound, (2, np.shape(sound)[-1]))):
            put(ear, line, when, size)
    # Whatever still rings at the end is let go, not cut.
    return np.array([fade(ear, 0, seconds / 6) for ear in out])


def closed(x, seconds=0.15):
    return np.array([fade(ear, 0.0005, seconds) for ear in np.atleast_2d(x)])


# --- Touch ------------------------------------------------------------------------------------------------


@shot(kind=SIGNAL)
def tick(rng):
    return closed(np.pad(tap(rng, 1350, 0.4, 0.04), (0, samples(0.04))), 0.02)


@shot(kind=SIGNAL)
def open(rng):
    out = lay(0.30, (0.0, 0.8, tap(rng, 620, 0.6)), (0.065, 0.55, tap(rng, 1050, 0.4)), (0.0, 0.16, breath(rng, 0.17, 700, 2600)))
    return closed(out, 0.08)


@shot(kind=SIGNAL)
def close(rng):
    out = lay(0.30, (0.0, 0.55, tap(rng, 980, 0.4)), (0.065, 0.8, tap(rng, 540, 0.7)), (0.0, 0.16, breath(rng, 0.17, 2400, 600)))
    return closed(out, 0.08)


@shot(kind=SIGNAL)
def confirm(rng):
    """Taken: a firm knock with a fifth in it."""
    x = lay(0.55, (0.0, 0.8, note("D4", 0.32, 0.0, 0.7)), (0.055, 0.9, note("A4", 0.38, 0.0, 0.6)), (0.055, 0.35, tap(rng, 900, 0.3)))
    return closed(x, 0.2)


@shot(kind=SIGNAL)
def refuse(rng):
    """Not possible: the same low piece of wood twice, damped by the hand."""
    dead = [struck(hertz(pitch("G3")) * d, 0.13, 1.4) for d in (1.0, 0.985)]
    x = lay(0.42, (0.0, 1.0, dead[0]), (0.0, 0.7, tap(rng, 420, 0.9)), (0.125, 0.85, dead[1]), (0.125, 0.6, tap(rng, 400, 0.9)))
    return closed(x, 0.12)


# --- People and places ------------------------------------------------------------------------------------


@shot(kind=SIGNAL)
def mark_person(rng):
    """Somebody is found. One warm open chord, unhurried, that stays in the room for a moment."""
    x = lay(
        2.0, (0.0, 1.0, key(rng, "D3", 0.42, 1.5)), (0.075, 1.0, key(rng, "A3", 0.44, 1.45)), (0.165, 1.0, key(rng, "E4", 0.52, 1.35)), (0.01, 0.10, breath(rng, 0.8, 400, 1100))
    )
    return closed(room(x, rng), 0.7)


@shot(kind=SIGNAL)
def mark_hazard(rng):
    """Mind this: two close notes on dull metal, stopped short."""
    pair = note("Bb3", 0.30, 1.0, 0.35) + 0.9 * note("B3", 0.30, 1.0, 0.35)
    x = lay(0.55, (0.0, 0.8, pair), (0.0, 0.4, tap(rng, 700, 0.5)), (0.14, 0.62, pair), (0.14, 0.3, tap(rng, 680, 0.5)))
    return closed(x, 0.2)


@shot(kind=SIGNAL)
def stage_up(rng):
    """A person is a step better off: a step up, no more."""
    x = lay(1.15, (0.0, 1.0, key(rng, "A3", 0.40, 0.8)), (0.17, 1.0, key(rng, "D4", 0.46, 0.75)), (0.17, 0.7, key(rng, "F#4", 0.40, 0.75)))
    return closed(room(x, rng, wet=-17), 0.45)


@shot(kind=SIGNAL)
def person_safe(rng):
    """Relief: a held breath lets go. The fourth above the low D sinks to the third."""
    x = lay(
        2.9,
        *((0.0, 1.0, key(rng, name, force, 2.4)) for name, force in (("D2", 0.44), ("A2", 0.36))),
        (0.03, 1.0, key(rng, "D4", 0.40, 2.3)),
        (0.05, 1.0, key(rng, "G4", 0.50, 0.55)),
        (0.62, 1.0, key(rng, "F#4", 0.50, 1.7)),
        (0.64, 1.0, key(rng, "A3", 0.36, 1.7)),
        (1.02, 1.0, key(rng, "A4", 0.40, 1.3)),
        (0.30, 0.10, breath(rng, 1.3, 1200, 350)),
    )
    return closed(room(x, rng, 0.9, -13), 1.1)


# --- Attention --------------------------------------------------------------------------------------------


def reed(rng, hz, seconds, open_=1100.0, rough=0.0):
    """A small horn: many harmonics through a throat, with some life in the lips."""
    n = samples(seconds)
    t = clock(n)
    turn = np.cumsum(hz * (1 + 0.0025 * wander(n, rng, 9, 0.5))) / 48000
    x = sum(np.sin(2 * np.pi * k * turn + 0.4 * k) * k**-0.8 for k in range(1, int(6500 / hz)))
    x *= 1 + rough * wander(n, rng, 45, 0.3, 8)
    x = causal(x, curve((hz * 0.8, -5), (hz * 1.6, 0), (open_, 0), (open_ * 2, -9), (open_ * 5, -30)))
    x += 0.05 * causal(rng.standard_normal(n), band(open_ * 0.7, open_ * 2.4, 1))
    x *= np.clip(t / 0.012, 0, 1) * np.clip((seconds - t) / 0.035, 0, 1) ** 1.5
    return x / np.abs(x).max()


@shot(kind=SIGNAL)
def warn(rng):
    """Caution: a clear bar, struck twice, falling a fourth."""
    x = lay(0.95, (0.0, 0.9, note("A4", 0.45, 1.0, 0.3)), (0.0, 0.3, tap(rng, 1100, 0.3)), (0.19, 1.0, note("E4", 0.60, 1.0, 0.3)), (0.19, 0.3, tap(rng, 900, 0.3)))
    return closed(x, 0.4)


@shot(kind=ALARM)
def alarm_battery(rng):
    """Power is going: three horn notes, each lower and duller than the last."""
    parts = [(0.24 * k, size, reed(rng, hertz(pitch(name)), 0.17, dark, 0.10)) for k, (name, size, dark) in enumerate((("A4", 1.0, 1700), ("F#4", 0.95, 1300), ("D4", 0.95, 950)))]
    return closed(lay(0.80, *parts), 0.06)


@shot(kind=ALARM)
def alarm_link(rng):
    """The link breaks: a steady horn note torn by static, then only static, then nothing."""
    n = samples(0.95)
    t = clock(n)
    tone = np.zeros(n)
    put(tone, reed(rng, hertz(pitch("B4")), 0.62, 1700), 0)
    holes = np.ones(n)
    for a, b in ((0.21, 0.25), (0.31, 0.38), (0.42, 0.52), (0.56, 0.62)):
        holes[samples(a) : samples(b)] = 0
    holes = np.convolve(holes, np.hanning(97) / np.hanning(97).sum(), "same")
    grit = causal(rng.standard_normal(n) * (1 + 1.2 * np.abs(wander(n, rng, 120, 0.2, 15))), band(700, 4200, 2))
    static = level(grit) * ((1 - holes) * (t < 0.62) + np.where(t >= 0.62, np.exp(-(t - 0.62) / 0.07), 0))
    return closed(0.9 * tone * holes + 0.22 * static, 0.05)


@shot(kind=SIGNAL)
def link_back(rng):
    """Static clears and a clean fifth stands in its place."""
    n = samples(0.16)
    hiss = level(causal(rng.standard_normal(n), band(800, 3800, 2))) * np.linspace(1, 0, n) ** 1.5
    x = lay(0.85, (0.0, 0.10, hiss), (0.09, 0.8, note("D4", 0.40, 1.0, 0.45)), (0.21, 1.0, note("A4", 0.55, 1.0, 0.45)))
    return closed(x, 0.35)


@shot(kind=ALARM)
def quake_warning(rng):
    """Shaking is on its way. One turn of a loop: two hard bursts of a trembling chord, the ground under them, and a gap to act in.

    Kept apart from every public earthquake signal: no rising broken chord, no chime, no sweep, no siren. It shakes instead."""
    seconds = 1.2
    n = samples(seconds)
    t = clock(n)
    out = np.zeros(n)
    for start, names, size in ((0.0, ("F4", "B4"), 1.0), (0.31, ("C4", "F#4"), 1.0)):
        m = samples(0.255)
        u = clock(m)
        shake = 0.5 - 0.5 * np.cos(2 * np.pi * 23.5 * u)
        chord = sum(reed(rng, hertz(pitch(name)), 0.255, 2100, 0.1) for name in names)
        burst = chord * (0.15 + 0.85 * shake**0.7)
        put(out, burst / np.abs(burst).max(), start, size)
    for start, size in ((0.0, 0.5), (0.31, 0.45), (0.74, 0.4)):
        m = samples(0.22)
        u = clock(m)
        ground = np.sin(2 * np.pi * (72 * u + 1.1 * np.exp(-u / 0.03))) * np.exp(-u / 0.06) + 0.35 * level(
            causal(rng.standard_normal(m), curve((60, -4), (140, 0), (500, -12), (1800, -30)))
        ) * np.exp(-u / 0.035)
        put(out, fade(ground, 0.001, 0.05), start, size)
    # Back to nothing at both ends, so that it can be repeated for as long as the ground does.
    return np.array([out * np.clip(t / 0.0008, 0, 1) * np.clip((seconds - t) / 0.02, 0, 1)])


@shot(kind=SIGNAL)
def helicopter_notice(rng):
    """Keep the sky clear: four soft strokes of a big rotor under one low note."""
    parts = []
    for k in range(4):
        m = samples(0.15)
        u = clock(m)
        whup = (
            causal(rng.standard_normal(m), curve((60, -6), (130, 0), (320, -2), (900, -10), (3000, -26))) * np.sin(np.pi * np.clip(u / 0.15, 0, 1)) ** 2 * (1 + 0.8 * (u > 0.075))
        )
        parts.append((0.155 * k, 0.55 - 0.05 * k, whup / np.abs(whup).max()))
    x = lay(1.35, *parts, (0.0, 0.85, note("D3", 0.9, 0.0, 1.2)), (0.31, 0.8, note("G3", 0.95, 0.0, 1.0)))
    return closed(x, 0.45)


# --- Radio ------------------------------------------------------------------------------------------------


def carrier(rng, seconds):
    """What an open receiver breathes."""
    n = samples(seconds)
    return level(causal(rng.standard_normal(n), curve((250, -24), (450, -4), (1100, 0), (2600, -2), (3300, -14), (4200, -40))))


@shot(kind=SIGNAL)
def radio_open(rng):
    n = samples(0.13)
    t = clock(n)
    rush = carrier(rng, 0.13) * (np.exp(-t / 0.022) + 0.28) * np.clip((0.13 - t) / 0.03, 0, 1)
    x = lay(0.20, (0.0, 0.9, tap(rng, 1300, 0.3)), (0.012, 0.16, rush))
    return closed(x, 0.03)


@shot(kind=SIGNAL)
def radio_close(rng):
    n = samples(0.17)
    t = clock(n)
    rush = carrier(rng, 0.17) * np.clip(t / 0.004, 0, 1) * (t < 0.125) * (1 + 0.5 * np.exp(-t / 0.01))
    rush = causal(rush, low(3600, 1))
    x = lay(0.26, (0.0, 0.18, rush), (0.122, 0.7, tap(rng, 900, 0.5)))
    return closed(x, 0.05)


# --- Silence and missions ---------------------------------------------------------------------------------


@shot(kind=SIGNAL)
def quiet_begin(rng):
    """Everybody stops and listens: one deep note, the air goes out, the room is left empty."""
    x = lay(
        2.4, (0.0, 1.0, key(rng, "D2", 0.50, 2.0)), (0.0, 0.9, key(rng, "D3", 0.36, 2.0)), (0.02, 0.8, note("A2", 1.3, 0.0, 4.0)), (0.0, 0.20, breath(rng, 1.5, 1700, 180, 1.8))
    )
    return closed(room(x, rng, 0.9, -14), 1.2)


@shot(kind=SIGNAL)
def quiet_end(rng):
    """And carry on: the air comes back."""
    x = lay(
        1.2,
        (0.0, 0.22, breath(rng, 0.55, 220, 1700, 1.8)),
        (0.20, 1.0, key(rng, "A2", 0.38, 0.8)),
        (0.38, 1.0, key(rng, "D3", 0.44, 0.75)),
        (0.38, 0.5, note("D4", 0.45, 0.0, 2.0)),
    )
    return closed(room(x, rng, wet=-16), 0.5)


@shot(kind=SIGNAL)
def mission_start(rng):
    """Ready: a low stroke, then the first three notes of the call the music is made of."""
    m = samples(0.5)
    u = clock(m)
    drum = np.sin(2 * np.pi * (58 * u + 0.9 * np.exp(-u / 0.04))) * np.exp(-u / 0.13) + 0.3 * level(causal(rng.standard_normal(m), low(260, 2))) * np.exp(-u / 0.05)
    x = lay(
        2.5,
        (0.0, 0.42, fade(drum, 0.002, 0.2)),
        (0.0, 1.0, key(rng, "D2", 0.52, 2.0)),
        (0.02, 1.0, key(rng, "A2", 0.42, 2.0)),
        (0.36, 1.0, key(rng, "A3", 0.46, 1.6)),
        (0.60, 1.0, key(rng, "D4", 0.50, 1.4)),
        (0.84, 1.0, key(rng, "E4", 0.54, 1.2)),
    )
    return closed(room(x, rng, 0.9, -13), 1.0)


@shot(kind=SIGNAL)
def mission_done(rng):
    """It is over and it was worth it: the call with its answer, F sharp, on a full D."""
    x = lay(
        3.6,
        *((0.02 * k, 1.0, key(rng, name, force, 3.0)) for k, (name, force) in enumerate((("D2", 0.50), ("A2", 0.40), ("F#3", 0.38)))),
        (0.10, 1.0, key(rng, "A3", 0.46, 2.8)),
        (0.36, 1.0, key(rng, "D4", 0.48, 2.6)),
        (0.62, 1.0, key(rng, "E4", 0.50, 0.35)),
        (0.92, 1.0, key(rng, "F#4", 0.56, 2.0)),
        (0.95, 1.0, key(rng, "A4", 0.38, 2.0)),
    )
    return closed(room(x, rng, 1.1, -12), 1.4)


@shot(kind=SIGNAL)
def mission_failed(rng):
    """It is over. The call does not get its answer: it sinks to a low B and stays open."""
    x = lay(
        3.6,
        (0.0, 1.0, key(rng, "D3", 0.42, 1.0)),
        (0.02, 1.0, key(rng, "A3", 0.44, 1.0)),
        (0.62, 1.0, key(rng, "C#3", 0.38, 0.8)),
        (0.62, 1.0, key(rng, "E3", 0.38, 0.8)),
        (1.28, 1.0, key(rng, "B1", 0.52, 2.0)),
        (1.30, 1.0, key(rng, "F#2", 0.42, 2.0)),
        (1.32, 1.0, key(rng, "D3", 0.36, 2.0)),
        (0.9, 0.09, breath(rng, 1.6, 800, 200)),
    )
    return closed(room(x, rng, 1.1, -12), 1.4)
