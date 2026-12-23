"""The town itself: its morning, its sirens, the command post."""

import numpy as np

from kit import matter
from kit.catalogue import loop
from kit.core import around, band, both, causal, clock, convolve, curve, fade, gain, high, level, low, mix, noise, paint, peak, samples, shape, slowly, turns, wander
from kit.events import poisson, scatter
from kit.space import air, street, valley
from weather import buffet, foliage, gusts

# --- Command post -----------------------------------------------------------------------------------------


def engine(n, rng, rev=50.0):
    """A single-cylinder four-stroke at a governed 3000 turns a minute: one shot every second turn, no two alike."""
    speed = rev * (1 + 0.004 * wander(n, rng, 1.2, 0.8) + 0.003 * wander(n, rng, 9, 1.0))
    cycle = turns(speed / 2)
    fires = int(round(cycle[-1]))
    luck = np.clip(rng.normal(1, 0.13, fires), 0.5, 1.4)
    edges = np.searchsorted(cycle, np.arange(fires))
    muffler = [_puff(rng) for _ in range(8)]
    shots = scatter(n, edges, luck, rng.integers(0, 8, fires), muffler)
    tappet = [matter.strike(matter.lump(rng, matter.ALUMINIUM, rng.uniform(0.10, 0.22), 14, 220), rng.uniform(0.10, 0.22), 0.05, 0.4, 0.4) for _ in range(6)]
    clicks = np.concatenate([np.searchsorted(cycle, np.arange(fires) + p) % n for p in (0.13, 0.52, 0.66, 0.91)])
    valves = scatter(n, clicks, rng.uniform(0.4, 1, len(clicks)), rng.integers(0, 6, len(clicks)), tappet)
    fan = noise(n, rng, curve((150, -14), (500, -3), (1100, 0), (2500, -5), (7000, -17), (14000, -32))) * (1 + 0.28 * np.cos(2 * np.pi * 2 * cycle * 1.0))
    blades = sum(gain(db) * np.sin(2 * np.pi * (2 * k * cycle) + rng.uniform(0, 6)) for k, db in ((9, 0), (18, -8), (27, -13)))
    hum = sum(gain(db) * np.sin(2 * np.pi * (2 * k * cycle) + rng.uniform(0, 6)) for k, db in ((2, 0), (4, -9), (6, -8), (12, -15)))
    return dict(shots=shots, valves=valves, fan=fan, blades=blades, hum=hum)


def _puff(rng):
    """One exhaust stroke through a small muffler."""
    n = samples(0.09)
    t = clock(n)
    push = np.exp(-(((t - 0.0045) / 0.0021) ** 2)) - 0.42 * np.exp(-(((t - 0.0112) / 0.0042) ** 2))
    push = causal(push, lambda f: 1 + 1.6 * np.abs(peak(rng.normal(142, 5), 4)(f)) + 0.9 * np.abs(peak(rng.normal(388, 14), 6)(f)) + 0.6 * np.abs(peak(rng.normal(820, 30), 7)(f)))
    gas = causal(rng.standard_normal(n), band(300, 3500, 1)) * np.exp(-(((t - 0.007) / 0.005) ** 2))
    return push / np.abs(push).max() + 0.10 * gas / np.abs(gas).max()


@loop(16)
def generator(n, rng):
    """A three-kilowatt generator behind the command tent, five metres off."""
    p = engine(n, rng)
    dry = mix((p["shots"], 0), (p["valves"], -16), (p["fan"], -10), (p["blades"], -24), (p["hum"], -18))
    frame = curve((30, -6), (70, 0), (300, 0), (1500, -2), (6000, -6), (15000, -14))
    return around(shape(dry, frame), street(rng, 5, 5, 7, -14, 0.4))


@loop(12)
def radio_hiss(n, rng):
    """An open channel on a hand-held set: hiss through a small loudspeaker, flutter, a few sparks."""
    speaker = curve((180, -40), (330, -9), (520, 0), (900, -3), (1500, 2), (2600, 3), (3300, -3), (4200, -24), (8000, -46))
    hiss = noise(n, rng, speaker) * (1 + 0.05 * wander(n, rng, 11, 1) + 0.05 * wander(n, rng, 1.5, 0.3))
    sparks = poisson(n, 5, rng)
    tick = causal(np.eye(1, 400)[0], speaker)
    crackle = scatter(n, sparks, rng.normal(0, 1, len(sparks)) * rng.uniform(0, 1, len(sparks)) ** 2, np.zeros(len(sparks), int), [tick])
    purr = shape(sum(np.sin(2 * np.pi * (k * turns(np.full(n, 100.0)))) / k for k in (3, 4, 5, 7)), speaker)
    return mix((hiss, 0), (crackle, -17), (purr, -30))


# --- Sirens -----------------------------------------------------------------------------------------------


@loop(32)
def siren_far(n, rng):
    """A fire engine somewhere beyond the river: a wail that climbs and sinks every eight seconds, and its bell."""
    t = clock(n)
    every = n / 48000 / 4
    p = (t % every) / every
    climb, hold, sink = 0.33, 0.46, 0.93
    up = 1 - np.exp(-p / climb * 2.6)
    down = np.exp(-(p - hold) / (sink - hold) * 2.1)
    height = np.where(p < climb, up / (1 - np.exp(-2.6)), np.where(p < hold, 1, np.where(p < sink, (down - np.exp(-2.1)) / (1 - np.exp(-2.1)), 0)))
    height = shape(height, low(2.2, 1))
    hz = 296 * (742 / 296) ** height * (1 + 0.0022 * np.sin(2 * np.pi * turns(np.full(n, 5.6))) * height + 0.004 * wander(n, rng, 0.3, 1.0))
    turn = turns(hz)
    # Air chopped by a rotor: a reedy wave whose upper parts grow as it speeds up.
    wail = sum(
        gain(db - 5 * (1 - height) * (k > 1)) * np.sin(2 * np.pi * k * turn + ph)
        for k, db, ph in ((1, 0, 0), (2, -1, 0.7), (3, -2, 0.2), (4, -6, 1.9), (5, -7, 0.4), (6, -11, 2.2), (7, -12, 0.9), (8, -16, 1.2), (9, -17, 0.1))
    )
    wail *= gain(-9 * (1 - height))
    count = int(round(n / 48000 / 1.14))
    clang = [_bell(rng) for _ in range(3)]
    at = (np.arange(count) * n / count + rng.normal(0, 180, count)).astype(int)
    bell = scatter(n, at, rng.uniform(0.75, 1, count), rng.integers(0, 3, count), clang)
    dry = mix((wail, 0), (bell, -9))
    far = around(shape(dry, both(air(700), curve((100, -9), (300, 0), (900, 0), (2500, -4)))), valley(rng, 3.4, wet=1.0, echoes=9))
    centres = np.geomspace(150, 5000, 8)
    drift = np.stack([slowly(n, rng, 0.22) for _ in centres], 1) * np.linspace(1.6, 3.6, 8) + 2.0 * slowly(n, rng, 0.09)[:, None]
    hush = noise(n, rng, curve((40, 0), (150, -3), (600, -14), (2500, -30)))
    return mix((paint(level(far), centres, drift), 0), (hush, -25))


def _bell(rng):
    n = samples(1.6)
    t = clock(n)
    parts = ((1.0, 1.5, 0.0), (1.52, 1.1, -5), (2.07, 0.9, -2), (2.81, 0.6, -8), (3.62, 0.45, -9), (4.9, 0.25, -13))
    base = 1012 * rng.normal(1, 0.0015)
    x = sum(gain(db) * np.exp(-6.9 * t / d) * np.sin(2 * np.pi * base * f * t + rng.uniform(0, 6)) for f, d, db in parts)
    return x * (1 - np.exp(-t / 0.0006))


# --- Morning ----------------------------------------------------------------------------------------------


def throat(hz, rng, formants, rough=0.05, breath=0.25, top=7500):
    """An animal's voice: a buzz whose pitch and strength stumble, shaped by a mouth."""
    n = len(hz)
    hz = hz * (1 + rough * wander(n, rng, 90, 0.2, 5))
    phase = 2 * np.pi * np.cumsum(hz) / 48000
    x = np.zeros(n)
    for k in range(1, int(top / hz.min()) + 1):
        x += np.where(k * hz < top, np.sin(k * phase + rng.uniform(0, 1.2)), 0) * k**-0.55
    x *= (1 + 2.2 * rough * np.sin(phase / 2) + 3 * rough * wander(n, rng, 160, 0.2, 20)).clip(0)
    x = level(x) + breath * level(causal(rng.standard_normal(n), band(600, 6000, 1)))
    return causal(x, lambda f: sum(gain(db) * np.abs(peak(c, q)(f)) for c, q, db in formants))


def caw(rng, hz=505.0, seconds=0.38):
    """A large-billed crow: a clear, open "kaa"."""
    n = samples(seconds)
    u = np.linspace(0, 1, n)
    pitch = hz * (0.86 + 0.20 * np.sin(np.pi * u**0.6) - 0.10 * u**3)
    x = throat(pitch, rng, ((1150, 3.0, 0), (1750, 4.0, 1), (2900, 5, -7), (4300, 6, -13)), 0.035, 0.20)
    return fade(x / np.abs(x).max(), 0.022, 0.10) * (1 - 0.35 * u)


def bark(rng, hz=430.0, seconds=0.17):
    """A middling dog."""
    n = samples(seconds)
    u = np.linspace(0, 1, n)
    pitch = hz * (0.62 + 0.55 * np.sin(np.pi * u**0.55) ** 1.2)
    x = throat(pitch, rng, ((680, 2.6, 0), (1250, 4, -3), (2450, 5, -11), (3600, 5, -16)), 0.07, 0.45)
    return fade(x / np.abs(x).max(), 0.012, 0.09) * np.exp(-1.2 * u)


class Place:
    """Somewhere in the stereo picture: `where` from -1 (left) to 1, so many metres off, with the town's echoes around it."""

    def __init__(self, rng, where, metres, wet):
        reach = causal(np.eye(1, 64)[0], both(air(metres), high(140, 1)), 0.05)
        self.ears = []
        for side in (-1, 1):
            lag = samples(0.00032 * (1 - side * where))
            direct = causal(reach, low(3500 + 9000 * (0.5 + 0.5 * side * where), 1)) * gain(-3.5 * (1 - side * where))
            echo = 0.75 * convolve(reach, valley(rng, 2.2, wet=wet, echoes=5)[1:])
            echo[lag : lag + len(direct)] += direct
            self.ears.append(echo)

    def put(self, out, sound, at, db=0.0):
        """Adds a sound whose loudest eighth of a second stands `db` above the hush of the town."""
        n = out.shape[1]
        heard = [convolve(sound, room) for room in self.ears]
        power = np.cumsum(np.pad(sum(x**2 for x in heard) / 2, (6000, 6000)))
        loudest = (power[6000:] - power[:-6000]).max() / 6000
        for ear, x in zip(out, heard):
            np.add.at(ear, (samples(at) + np.arange(len(x))) % n, gain(db) / np.sqrt(loudest) * x)


@loop(84)
def town_morning(n, rng):
    """A quiet town after the shock: still air, somebody's generator streets away, a dog that will not settle, crows. No traffic."""
    out = np.zeros((2, n))
    hush = curve((30, -6), (70, 0), (200, -5), (600, -13), (1800, -20), (5000, -29), (12000, -42))
    shared = noise(n, rng, hush)
    wind = gusts(n, rng, 0.16)
    for ear in range(2):
        own = np.roll(wind, rng.integers(-9000, 9000))
        out[ear] = 0.55 * shared + 0.83 * noise(n, rng, hush) * (0.8 + 0.2 * own) + 0.20 * level(foliage(n, rng, own, 2.3, 1.4, 0.0011)) + 0.25 * level(buffet(n, rng, own))
    out = level(out, 0)

    # The generator: only its low notes reach this far, wavering.
    p = engine(n, rng)
    far = shape(mix((p["shots"], 0), (p["fan"], -16)), both(air(320), curve((30, -8), (60, 0), (260, 0), (700, -10), (2000, -26))))
    waver = np.exp(0.35 * wander(n, rng, 0.25, 0.8))
    for ear, share in ((0, 1.0), (1, 0.55)):
        room = around(far, valley(rng, 2.0, wet=1.0, echoes=6))
        out[ear] += gain(-7) * share * level(room) * waver

    seconds = n / 48000
    # Crows: one near the harbour, one answering from the hill, and a passing pair.
    harbour, hill, passing = Place(rng, 0.65, 95, 0.0), Place(rng, -0.7, 250, 0.0), Place(rng, 0.1, 160, 0.0)
    for start, calls, hz, place, db in (
        (4.5, 4, 505, harbour, 8),
        (15.5, 3, 452, hill, 0),
        (31.0, 5, 512, harbour, 6),
        (47.0, 3, 455, hill, 1),
        (58.5, 2, 535, passing, 3),
        (71.0, 4, 500, harbour, 7),
    ):
        t = start + rng.uniform(-0.8, 0.8)
        for k in range(calls):
            place.put(out, caw(rng, hz * rng.normal(1, 0.012), rng.uniform(0.30, 0.44)), t % seconds, db - 0.8 * k)
            t += rng.uniform(0.58, 0.80)
    # The dog, a few streets off.
    yard = Place(rng, -0.35, 190, 2.5)
    for start, groups in ((9.5, (3, 2)), (37.0, (2, 4, 1)), (63.5, (3,)), (77.5, (1, 2))):
        t = start
        for barks in groups:
            for _ in range(barks):
                yard.put(out, bark(rng, 430 * rng.normal(1, 0.03), rng.uniform(0.14, 0.20)), t % seconds, 3 + rng.normal(0, 1.2))
                t += rng.uniform(0.27, 0.40)
            t += rng.uniform(0.8, 1.9)
    # Somebody moves something made of steel, far away, three times in all.
    works = Place(rng, 0.3, 300, 3.0)
    for at in (22.3, 23.1, 52.8):
        works.put(out, matter.strike(matter.plate(rng, matter.STEEL, 0.7, 0.003, 40, 9), 1.4, 0.8, 0.1, 0.2), at, -4)
    return out
