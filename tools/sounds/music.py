"""Two pieces for felt piano and strings. They share one call, A D E F#: somebody asks, somebody answers.

Both are rings: the last bars ring on into the first ones.
"""

import numpy as np

from kit.catalogue import MUSIC, loop
from kit.core import around, curve, gain, samples, shape
from kit.instruments import LOW_RATE, at_full_rate, piano, pitch, section, sympathy, wood
from kit.space import hall

# How the scores are written.
#   piano    bar: `beat notes force` separated by commas; `+` strikes together; a bar starting with `~` keeps the pedal down.
#   strings  bar: one note per player group from low to high, `/` for the second half of the bar, `.` for silence. The last is the tune.

CALM = {
    1: "1 D2 .40, 2 A2 .27, 3 E3 .25, 4 A3 .22",
    2: "~1 A4 .44, 2.5 D5 .40, 4 E5 .36",
    3: "1 G2 .38, 1 F#5 .50, 2 D3 .26, 3 B3 .24, 4 E5 .34",
    4: "~1 D5 .36, 2.5 B4 .38, 4 D3 .17",
    5: "1 B1 .36, 1 A4 .40, 2 F#2 .24, 2.5 D3 .24, 3 C#5 .36, 4 D5 .38",
    6: "1 C#2 .34, 1 E5 .46, 2 A2 .24, 3 E3 .25, 4 C#5 .32",
    7: "1 G1 .36, 1 B4 .42, 2 D2 .23, 2.5 B2 .22, 3 A4 .34, 4 D3 .19",
    8: "1 A1 .34, 1 D4 .30, 2 E2 .22, 2.5 A4 .30, 3 C#4 .26, 4 E4 .22",
    9: "1 D2 .40, 1 A4 .40, 2 A2 .24, 2.5 D5 .38, 3 F#3 .24, 4 E5 .36",
    10: "1 F#2 .34, 1 F#5 .48, 2 D3 .24, 3 A3 .23, 3 E5 .34, 4 D5 .34",
    11: "1 G2 .36, 1 B5 .44, 2 D3 .24, 3 G3 .22, 3 A5 .38, 4 F#5 .34",
    12: "~1 E5 .36, 2 B3 .18, 2.5 D5 .34, 4 B4 .30",
    13: "1 B1 .36, 1 A4 .38, 2 F#2 .23, 2.5 C#5 .34, 3 D3 .23, 4 D5 .36",
    14: "1 C#2 .34, 1 E5 .44, 2 A2 .23, 3 E3 .24, 3 A5 .40",
    15: "1 E2 .34, 1 G5 .42, 2 B2 .23, 2.5 F#5 .34, 3 G3 .22, 4 D5 .32",
    16: "1 A1 .34, 1 E5 .40, 2 E2 .22, 2.5 B4 .28, 3 D3 .22, 3.5 C#5 .30",
    17: "1 E2 .34, 1 G4+B4 .27, 2.5 D5 .25, 4 B4 .22",
    18: "1 F#2 .34, 1 A4+C#5 .28, 2.5 E5 .26, 4 C#5 .22",
    19: "1 G2 .36, 1 B4+D5 .29, 2.5 F#5 .28, 3.5 D3 .18, 4 D5 .23",
    20: "1 A2 .37, 1 C#5+E5 .31, 2.5 A5 .30, 4 E5 .25",
    21: "1 B1 .42, 1 D5+F#5 .35, 2 F#2 .24, 2.5 B5 .35, 4 F#5 .28",
    22: "1 A1 .38, 1 D5+F#5 .31, 2 F#2 .22, 2.5 A5 .30, 4 D5 .25",
    23: "1 G1 .38, 1 B4+D5 .29, 2 D2 .22, 2.5 G5 .28, 4 D5 .23",
    24: "1 A1 .36, 1 A4+D5 .27, 2 E2 .21, 2.5 E5 .26, 3.5 C#5 .24",
    25: "1 D2 .36, 1 A4 .38, 2 A2 .23, 2.5 D5 .34, 3 E3 .22, 4 E5 .31",
    26: "1 C#2 .32, 1 E5 .36, 2 A2 .21, 3 E3 .21, 3.5 C#5 .28",
    27: "1 B1 .33, 1 D5 .36, 2 F#2 .21, 3 D3 .21, 3.5 A4 .29",
    28: "1 G1 .32, 1 B4 .36, 2 D2 .20, 3 B2 .20, 3.5 F#4 .28",
    29: "1 E2 .31, 1 F#4 .30, 2 B2 .20, 2.5 B4 .30, 3 G3 .19, 4 D5 .27",
    30: "1 A1 .30, 1 E4 .27, 2 E2 .19, 3 D3 .20, 3.5 A4 .28",
    31: "1 D2 .33, 2 A2 .21, 3 E3 .20, 4 F#3 .19",
    32: "~2 A4 .24, 3.5 D5 .19",
}
CALM_STRINGS = {
    9: "D2 A2 F#3 A3 .",
    10: "F#2 A2 D3 A3 .",
    11: "G2 B2 D3 B3 .",
    12: "G2 B2 D3 A3 .",
    13: "B1 A2 D3 F#3 .",
    14: "C#2 A2 E3 A3 .",
    15: "E2 B2 D3 G3 .",
    16: "A1 A2 D3 E3 . / A1 A2 C#3 E3 .",
    17: "E2 B2 G3 D4 B4",
    18: "F#2 C#3 A3 E4 C#5",
    19: "G2 D3 B3 F#4 D5",
    20: "A2 E3 C#4 A4 E5",
    21: "B2 F#3 D4 A4 F#5",
    22: "A2 F#3 D4 A4 E5 / A2 F#3 D4 A4 D5",
    23: "G2 D3 B3 G4 D5 / G2 D3 B3 G4 B4",
    24: "A2 E3 A3 D4 A4 / A2 E3 A3 C#4 A4",
    25: "D2 A2 F#3 D4 A4",
    26: "C#2 A2 E3 C#4 A4",
    27: "B1 F#2 D3 A3 F#4",
    28: "G2 D3 B3 D4 F#4",
    29: "E2 B2 G3 B3 E4",
    30: "A1 A2 D3 A3 E4",
    31: "D2 A2 E3 A3 .",
}
# Bar and level of the strings, dB.
CALM_SWELL = ((9, -15), (13, -9), (17, -5), (21, 0), (24, -4), (27, -8), (31, -14), (32, -26))

AFTER = {
    1: "1 B1 .36, 2 F#3+D4 .22, 3 F#5 .38",
    2: "1 A1 .32, 2 F#3+D4 .20, 1 E5 .36, 3 D5 .32",
    3: "1 G1 .34, 2 D3+B3 .21, 1 B4 .38",
    4: "~2 F#3 .16, 3 A4 .30",
    5: "1 F#2 .34, 2 D3+A3 .21, 1 A4 .36, 3 D5 .34",
    6: "1 E2 .32, 2 B2+G3 .20, 1 B4 .36, 3 D5 .30",
    7: "1 A1 .32, 2 E3+D4 .20, 1 E5 .38",
    8: "~1 A2 .18, 2 E3+C#4 .19, 2.5 C#5 .28",
    9: "1 B1 .38, 2 F#3+D4 .23, 1 F#5 .44, 3 A5 .36",
    10: "1 A1 .34, 2 F#3+C#4 .22, 1 E5 .38, 3 C#5 .32",
    11: "1 G1 .36, 2 D3+B3 .22, 1 D5 .42, 3 B4 .32",
    12: "1 F#2 .32, 2 D3+A3 .20, 1 A4 .36",
    13: "1 E2 .34, 2 B2+G3 .21, 1 F#5 .42, 3 E5 .33",
    14: "1 D2 .30, 2 B2+G3 .20, 1 B4 .36",
    15: "1 C#2 .32, 2 A2+E3 .20, 1 E5 .38, 3 D5 .30",
    16: "1 A1 .30, 2 E3+A3 .20, 1 C#5 .36",
    17: "1 D2 .34, 2 A4 .19, 3 F#5 .22",
    18: "1 C#2 .32, 2 A4 .19, 3 E5 .21",
    19: "1 B1 .34, 2 A4 .19, 3 D5 .22",
    20: "1 F#2 .31, 2 A4 .18, 3 C#5 .20",
    21: "1 G1 .36, 2 B4 .20, 3 G5 .24",
    22: "1 F#2 .33, 2 A4 .20, 3 F#5 .24",
    23: "1 E2 .33, 2 G4 .19, 3 D5 .22",
    24: "1 A1 .32, 2 D5 .18, 3 C#5 .20",
    25: "1 D2 .38, 2 A2+F#3 .23, 1 A4 .42, 3 D5 .40",
    26: "1 C#2 .35, 2 A2+E3 .22, 1 E5 .44",
    27: "1 B1 .36, 2 F#2+D3 .22, 1 F#5 .46, 3 E5 .35",
    28: "1 G1 .35, 2 D3+B3 .21, 1 D5 .40, 3 B4 .31",
    29: "1 E2 .32, 2 B2+G3 .20, 1 G4 .33, 3 A4 .30",
    30: "1 A1 .31, 2 E3+D4 .19, 1 A4 .33, 3 E4 .25",
    31: "1 D2 .33, 2 A2+F#3 .20, 3 A4 .27",
    32: "~2 E4 .19",
    33: "1 G1 .28, 2 D3+B3 .18, 1 F#4 .27",
    34: "1 A1 .26, 2 E3+D4 .16, 3 E4 .20",
}
AFTER_STRINGS = {
    9: "B1 F#2 D3 . .",
    10: "A1 F#2 C#3 . .",
    11: "G2 B2 D3 . .",
    12: "F#2 A2 D3 . .",
    13: "E2 B2 D3 G3 .",
    14: "D2 B2 D3 G3 .",
    15: "C#2 A2 E3 G3 .",
    16: "A1 A2 E3 G3 .",
    17: "D2 A2 D3 A3 F#4",
    18: "C#2 A2 E3 A3 E4 / C#2 A2 E3 A3 C#4",
    19: "B1 F#2 D3 A3 D4",
    20: "F#2 C#3 F#3 A3 C#4",
    21: "G2 D3 G3 B3 D4",
    22: "F#2 D3 F#3 A3 F#4",
    23: "E2 B2 G3 D4 G4 / E2 B2 G3 D4 F#4",
    24: "A2 E3 A3 D4 E4 / A2 E3 A3 C#4 E4",
    25: "D2 A2 F#3 D4 .",
    26: "C#2 A2 E3 C#4 .",
    27: "B1 F#2 D3 A3 .",
    28: "G2 B2 D3 B3 .",
    29: "E2 B2 D3 G3 .",
    30: "A1 A2 D3 E3 .",
    31: "D2 A2 D3 F#3 .",
    32: "D2 A2 D3 E3 .",
}
AFTER_SWELL = ((9, -14), (15, -8), (17, -3), (21, 0), (24, -4), (27, -7), (31, -12), (32, -20))


class Pulse:
    """When each beat falls: a steady hand that breathes, and leans back before a new section."""

    def __init__(self, n, bars, beats, rng, leaning):
        long = np.ones(bars * beats)
        for bar in leaning:
            for back, more in enumerate((0.13, 0.07, 0.03)):
                long[bar * beats - 1 - back] += more
        long *= 1 + 0.012 * np.convolve(rng.standard_normal(len(long)), (0.5, 1, 0.5), "same")
        self.beats = beats
        self.edges = np.concatenate([[0], np.cumsum(long)]) / long.sum() * n / 48000

    def at(self, bar, beat=1.0):
        return float(np.interp((bar - 1) * self.beats + beat - 1, np.arange(len(self.edges)), self.edges))


def _add(ring, sound, seconds, size=1.0):
    n = ring.shape[1]
    at = (samples(seconds) + np.arange(sound.shape[1])) % n
    for ear, line in zip(ring, sound):
        np.add.at(ear, at, size * line) if sound.shape[1] > n else ear.__setitem__(at, ear[at] + size * line)


def touch(note):
    """The right hand sings, the left one stays under it."""
    return float(np.interp(note, (33, 60, 66, 88), (0.72, 0.74, 1.24, 1.38)))


def play_piano(n, rng, score, pulse):
    out = np.zeros((2, n))
    bars = sorted(score)
    lifts = [pulse.at(b) for b in bars if not score[b].startswith("~")] + [n / 48000]
    for bar in bars:
        for event in score[bar].lstrip("~").split(","):
            beat, notes, force = event.split()
            when = pulse.at(bar, float(beat)) + rng.normal(0, 0.009)
            hold = next(t for t in lifts if t > pulse.at(bar, float(beat)) + 0.01) - when + 0.06
            for k, name in enumerate(notes.split("+")):
                sound, lead = piano(pitch(name), float(force) * touch(pitch(name)) * rng.normal(1, 0.05), hold - 0.024 * k, rng)
                _add(out, sound, (when + 0.024 * k * rng.uniform(0.7, 1.3) - lead / 48000) % (n / 48000))
    return out


def play_strings(n, rng, score, pulse, swell):
    """Each group ties what it repeats and glides over the joints: a note ends while the next one is growing."""
    halves = {b: (text.split("/") * 2)[:2] if "/" in text else [text, text] for b, text in score.items()}
    slots = [(b, h, halves[b][h].split()) for b in sorted(score) for h in (0, 1)]
    middle = 1 + pulse.beats / 2
    out = np.zeros((2, n // 2))
    groups = len(slots[0][2])
    for group in range(groups):
        k = 0
        while k < len(slots):
            name = slots[k][2][group]
            last = k
            while last + 1 < len(slots) and slots[last + 1][2][group] == name:
                last += 1
            if name != ".":
                start = pulse.at(slots[k][0], (1, middle)[slots[k][1]])
                end = pulse.at(slots[last][0] + slots[last][1], (middle, 1)[slots[last][1]])
                tune = group == groups - 1
                db = np.interp(slots[k][0], *np.array(swell, float).T) + (5.5 if tune else (-6, -3, 0, 1)[group])
                fresh = k == 0 or slots[k - 1][2][group] == "."
                x = section(pitch(name), end - start + 0.35, rng, 8 if tune else 6, (1.9 if fresh else 0.95, 1.5 if tune else 0.8, 2.4), 1.0 if tune else 0.6)
                _add_low(out, x * gain(db), start - (0.5 if fresh else 0.25))
            k = last + 1
    return at_full_rate(np.concatenate([out[:, -LOW_RATE:], out, out[:, :LOW_RATE]], axis=1))[:, 48000 : 48000 + n]


def _add_low(ring, sound, seconds):
    at = (int(round(seconds * LOW_RATE)) + np.arange(sound.shape[1])) % ring.shape[1]
    ring[:, at] += sound


def together(rng, keys, bows, balance):
    """The piano close, the strings behind it, one hall around both."""
    halo, room = sympathy(), hall(rng, 4.6, 3.2, 2.6, 1.0)
    keys = keys / np.sqrt(np.mean(keys**2))
    keys = keys + 0.16 * _each(keys, halo)
    bows = np.array([shape(x, wood) for x in bows])
    bows *= gain(balance) / np.sqrt(np.mean(bows**2))
    wet = 0.34 * _each(keys, room) + 0.62 * _each(bows, room)
    # What a room does to the dark end of a mix, undone.
    trim = curve((30, -14), (60, -4), (110, -3), (240, -3), (450, -1), (1000, 1), (2500, 3), (6000, 3), (11000, 0))
    return np.array([shape(x, trim) for x in keys + 0.55 * bows + wet])


def _each(x, echoes):
    return np.array([around(a, e) for a, e in zip(x, echoes)])


@loop(136.5, MUSIC)
def calm(n, rng):
    """Title and briefing: D major, very slow, hopeful but serious. Piano alone, then strings under it, then over it."""
    pulse = Pulse(n, 32, 4, rng, (8, 16, 24, 32))
    return together(rng, play_piano(n, rng, CALM, pulse), play_strings(n, rng, CALM_STRINGS, pulse, CALM_SWELL), 2)


@loop(122.4, MUSIC)
def after(n, rng):
    """Debriefing: the same call in B minor and in three, turned inwards; it finds its way to D and lets go."""
    pulse = Pulse(n, 34, 3, rng, (8, 16, 24, 32, 34))
    return together(rng, play_piano(n, rng, AFTER, pulse), play_strings(n, rng, AFTER_STRINGS, pulse, AFTER_SWELL), 2)
