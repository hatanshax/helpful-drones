"""Water: running, breaking, pumped, slapping and struck."""

import numpy as np

from kit import matter
from kit.catalogue import loop, shot
from kit.core import band, both, causal, clock, convolve, curve, fade, gain, high, level, low, mix, noise, paint, peak, put, samples, shape, slowly, turns, wander
from kit.events import bubbles, poisson, scatter
from kit.space import air, street
from weather import spit, splash

HZ = np.geomspace(30, 14000, 24)


def torrent(n, rng, spectrum, restless=2.5, pace=0.7, surge=None):
    """Turbulent water as a body of sound: every part of the spectrum rises and falls on its own, the high parts faster."""
    db = np.stack([slowly(n, rng, pace * (f / 300) ** 0.35, 0.8) for f in HZ], 1) * restless
    if surge is not None:
        db += surge[:: len(surge) // len(db)][: len(db), None]
    return paint(noise(n, rng, spectrum), HZ, db)


def bursts(n, rng, pace, sharp=2.0):
    """A gate that opens now and then."""
    return np.exp(sharp * wander(n, rng, pace, 0.6))


@loop(28)
def river(n, rng):
    """A broad quick river heard from its gravel bank."""
    body = torrent(n, rng, curve((40, -20), (120, -7), (300, 0), (700, -1), (1500, -6), (4000, -16), (12000, -32)), 1.8, 0.5)
    riffle = bubbles(n, 9000, rng, 0.0006, 0.0042, 1.9, bursts(n, rng, 1.2, 0.5))
    bank = bubbles(n, 34, rng, 0.0022, 0.0085, 1.3, bursts(n, rng, 1.6, 1.5), rising=0.6)
    spray = torrent(n, rng, curve((800, -18), (2500, -3), (5000, 0), (9000, -8), (16000, -24)), 2.5, 1.0)
    return mix((body, 0), (riffle, -5), (bank, -12), (spray, -17))


@loop(28)
def flood(n, rng):
    """Muddy water rushing down a street, round poles and through fences, carrying things along."""
    surge = 3.2 * wander(n, rng, 0.9, 0.7, 0.1)
    body = torrent(n, rng, curve((35, -12), (80, -2), (200, 0), (500, -2), (1200, -9), (3000, -19), (9000, -36)), 3.0, 0.9, surge)
    churn = bubbles(n, 5200, rng, 0.0011, 0.0060, 1.7, bursts(n, rng, 2.2, 0.8), damp=1.7)
    churn = shape(churn, low(2300, 1))
    gulp = bubbles(n, 11, rng, 0.0055, 0.015, 1.0, bursts(n, rng, 1.4, 1.8), rising=0.7, damp=1.5)
    foam = torrent(n, rng, curve((900, -14), (2200, 0), (4500, -4), (11000, -20)), 4.0, 1.2, surge)
    # Boards, bins and crates nudge walls and each other.
    things = [matter.strike(matter.bar(rng, matter.TIMBER, rng.uniform(0.8, 2.2), 0.06, 14, 45), rng.uniform(1.5, 4), 0.25, 0.1, 0.1) for _ in range(7)]
    things += [matter.strike(matter.plate(rng, matter.PLASTIC, rng.uniform(0.3, 0.5), 0.004, 14, 50), rng.uniform(1.5, 3.5), 0.2, 0.1, 0.1) for _ in range(5)]
    at = poisson(n, 0.75, rng, bursts(n, rng, 0.8, 1.2))
    at = np.concatenate([at, at[::2] + rng.integers(4000, 16000, len(at[::2]))])
    knocks = shape(scatter(n, at, rng.uniform(0.15, 1, len(at)) ** 2, rng.integers(0, len(things), len(at)), things), both(low(900, 1), high(90, 1)))
    out = mix((body, 0), (churn, -8), (gulp, -13), (foam, -15))
    return out + 0.085 * knocks / max(np.abs(knocks).max(), 1e-9) * np.abs(out).max() * 4


@loop(28)
def breach(n, rng):
    """The gap in the dyke, eighty metres away: a steady thunder with water falling over earth in it."""
    boil = 1.6 * wander(n, rng, 1.6, 0.7, 0.1)
    deep = torrent(n, rng, curve((22, -8), (45, 0), (90, 0), (180, -4), (400, -12), (1000, -26)), 3.2, 1.3, boil)
    fall = torrent(n, rng, curve((90, -14), (220, -3), (500, 0), (1100, -4), (2500, -11), (6000, -23), (14000, -46)), 2.2, 0.8, boil)
    out = mix((deep, 0), (fall, -2))
    # The wave along the ground cancels part of the direct one.
    return shape(out, both(air(80), curve((60, 0), (220, 0), (430, -6), (800, -2), (1500, 0))))


@loop(30)
def sea(n, rng):
    """Small waves against a concrete quay, open water behind."""
    far = torrent(n, rng, curve((50, -10), (150, 0), (500, -4), (1500, -14), (5000, -30)), 2.5, 0.25)
    out = level(far, -15)
    seconds = n / 48000
    t = 0.6
    while t < seconds - 0.4:
        size = rng.uniform(0.35, 1.0)
        out += np.roll(_ring(lap(rng, size), n), samples(t)) * size
        t += rng.normal(2.9, 0.75) if rng.uniform() > 0.2 else rng.uniform(0.8, 1.6)
    return out


def _ring(x, n):
    return np.bincount(np.arange(len(x)) % n, x, n)


def lap(rng, size):
    """One wave: it heaps up, claps into the corner of the wall, and drains back over weed and tyres."""
    n = samples(3.4)
    t = clock(n)
    heap = causal(rng.standard_normal(n), curve((60, -10), (180, 0), (500, -3), (1400, -14), (5000, -32))) * np.exp(-(((t - 0.75) / 0.36) ** 2))
    a = 0.95 + rng.uniform(-0.1, 0.1)
    hard = size * rng.uniform(0, 1)
    hit = np.where(t > a, np.exp(-np.maximum(t - a, 0) / rng.uniform(0.06, 0.16)), np.exp(np.minimum(t - a, 0) / (0.06 - 0.045 * hard)))
    clap = causal(rng.standard_normal(n), curve((70, -8), (170, -1), (300, 0), (600, -4), (1300, -10), (3500, -20), (12000, -36))) * hit
    drain = np.where(t > a, 1 - np.exp(-np.maximum(t - a, 0) / 0.15), 0) * np.exp(-np.maximum(t - a, 0) / rng.uniform(0.5, 0.9))
    fizz = causal(rng.standard_normal(n), curve((500, -16), (1600, -3), (3500, 0), (7000, -5), (14000, -18))) * drain
    gate = (0.3 * np.exp(-(((t - 0.8) / 0.3) ** 2)) + drain) * np.exp(1.2 * wander(n, rng, 5, 0.5))
    trickle = bubbles(n, 260 * size, rng, 0.0012, 0.0075, 1.5, gate, rising=0.4, ring=False)
    out = level(heap, -4) + 0.9 * level(clap, 9 * hard - 7) + 0.30 * level(fizz) + 0.55 * level(trickle)
    return fade(out, 0.02, 0.5)


def ripple(rng, size):
    """A wavelet runs along the side of a boat, claps into the corner under the chine and drains off the hull."""
    n = samples(1.7)
    t = clock(n)
    a = 0.42 + rng.uniform(-0.05, 0.05)
    heap = causal(rng.standard_normal(n), curve((80, -12), (220, 0), (600, -3), (1600, -12), (5000, -28))) * np.exp(-(((t - 0.33) / 0.15) ** 2))
    hard = size * rng.uniform(0, 1)
    hit = np.where(t > a, np.exp(-np.maximum(t - a, 0) / rng.uniform(0.03, 0.09)), np.exp(np.minimum(t - a, 0) / (0.035 - 0.027 * hard)))
    clap = causal(rng.standard_normal(n), curve((80, -10), (190, -2), (340, 0), (700, -3), (1500, -8), (4000, -18), (12000, -34))) * hit
    # The hull is hollow, but water and foam leave it no time to ring.
    shell = matter.plate(rng, (2200, 0.35), 0.75, 0.006, 14, 220)
    shell[0] = np.maximum(shell[0], 130)
    body = np.convolve(clap, matter.strike(shell, 3.0, 0.2, 0.0, 0.05))[:n]
    drain = np.where(t > a, 1 - np.exp(-np.maximum(t - a, 0) / 0.06), 0) * np.exp(-np.maximum(t - a, 0) / rng.uniform(0.18, 0.36))
    fizz = causal(rng.standard_normal(n), curve((500, -14), (1500, -2), (3200, 0), (7000, -6), (14000, -20))) * drain
    gate = (0.3 * np.exp(-(((t - 0.36) / 0.13) ** 2)) + drain) * np.exp(1.2 * wander(n, rng, 9, 0.5))
    trickle = bubbles(n, 420 * size, rng, 0.0009, 0.0055, 1.5, gate, rising=0.35, ring=False)
    out = level(heap, -3) + level(clap, 9 * hard - 5) + level(body, 9 * hard - 9) + level(fizz, -12) + level(trickle, -14)
    return fade(out, 0.02, 0.3)


@loop(24)
def hull_slap(n, rng):
    """A small stiff hull lying on ripples: soft claps under the chine, water running off, now and then two close together."""
    out = level(torrent(n, rng, curve((70, -10), (200, 0), (600, -3), (1700, -12), (5000, -28)), 2.5, 0.5), -12)
    seconds = n / 48000
    t = 0.1
    while t < seconds:
        size = rng.uniform(0.35, 1)
        out += np.roll(_ring(size * ripple(rng, size), n), samples(t))
        t += rng.normal(1.0, 0.28) if rng.uniform() > 0.25 else rng.uniform(0.35, 0.6)
    return out


@loop(14)
def hose(n, rng):
    """A fire nozzle at one metre: a hard hiss with the jet's own turbulence in it, spray coming down farther off."""
    flutter = 1 + 0.10 * wander(n, rng, 35, 3.0, 0.4) + 0.05 * wander(n, rng, 2, 0.2)
    jet = noise(n, rng, curve((120, -20), (400, -11), (1000, -5), (2200, -1), (4500, 0), (8000, -2), (13000, -8), (20000, -20))) * flutter
    throat = noise(n, rng, both(curve((60, -4), (150, 0), (420, -4), (1200, -18)), either_reeds)) * (1 + 0.25 * wander(n, rng, 12, 1.0)).clip(0)
    spray = torrent(n, rng, curve((500, -16), (1800, -4), (4000, 0), (9000, -7), (16000, -22)), 3.5, 1.6)
    spatter = bubbles(n, 1500, rng, 0.0004, 0.0022, 1.8, bursts(n, rng, 3, 0.6))
    return mix((jet, 0), (throat, -8), (spray, -10), (spatter, -17))


def either_reeds(f):
    return 1 + 0.8 * np.abs(peak(210, 4)(f)) + 0.6 * np.abs(peak(480, 5)(f))


@loop(12)
def jet_pump(n, rng):
    """An electric water jet working under the stern: impeller and motor heard through the hull, water boiling out behind."""
    speed = 52 * (1 + 0.006 * wander(n, rng, 3, 0.4) + 0.004 * wander(n, rng, 14, 2))
    turn = turns(speed)
    drone = np.zeros(n)
    for order, db in ((1, -16), (2, -20), (3, 0), (6, -4), (9, -9), (12, -13), (15, -16), (18, -20), (21, -23), (24, -26)):
        loose = 1 + 0.35 * wander(n, rng, 6 + order, 0.8)
        drone += gain(db) * loose * np.sin(2 * np.pi * (order * turn + rng.uniform() + 0.05 * order / 6 * wander(n, rng, 20, 3)))
    whine = np.zeros(n)
    for order, db in ((28, 0), (56, -7), (84, -12), (17, -8)):
        whine += gain(db) * (1 + 0.3 * wander(n, rng, 10, 1)) * np.sin(2 * np.pi * (order * turn + 0.08 * wander(n, rng, 30, 4) + rng.uniform()))
    boil = torrent(n, rng, curve((60, -12), (180, -2), (420, 0), (900, -3), (2200, -11), (6000, -24), (14000, -42)), 3.5, 2.2)
    gulps = bubbles(n, 850, rng, 0.0016, 0.0088, 1.5, bursts(n, rng, 5, 0.7), rising=0.5, damp=1.6)
    cavitation = noise(n, rng, band(1800, 7000, 1)) * (1 + 0.5 * np.cos(2 * np.pi * 3 * turn)) * (1 + 0.4 * wander(n, rng, 9, 1)).clip(0.1)
    hull = curve((60, -4), (140, 2), (260, 0), (420, 3), (700, -2), (1600, -5), (4000, -12))
    inside = shape(mix((drone, 0), (whine, -10)), hull)
    return mix((inside, -3), (boil, 0), (gulps, -7), (cavitation, -17))


# --- Splashes ---------------------------------------------------------------------------------------------


def plunge(rng, size, seconds, flat=0.3):
    """Something falls in: the smack, the cavity closing with a deep note, spray thrown up and raining back."""
    n = samples(seconds)
    t = clock(n)
    slow = size**0.5
    smack = rng.standard_normal(n) * np.exp(-t / (0.006 + 0.014 * size)) * (1 - np.exp(-t / 0.0006))
    smack = causal(smack, curve((40, -10), (120 / slow, -2), (500, 0), (2500, -5), (9000, -14), (18000, -26)))
    a = 0.035 + 0.075 * slow
    rush = np.where(t < a, (t / a) ** 0.6, np.exp(-(t - a) / (0.09 + 0.24 * size)))
    sheet = causal(rng.standard_normal(n), curve((90, -14), (350, -3), (1100, 0), (3200, -3), (8000, -12), (16000, -26))) * rush
    out = level(sheet)
    put(out, smack / np.abs(smack).max() * (6 + 4 * flat), 0)
    for k in range(1 + int(2.5 * size)):
        deep = matter.bubble(rng.uniform(0.007, 0.011) * (0.75 + 1.1 * slow), rng.uniform(0.10, 0.25), 1.25)
        put(out, deep, a * rng.uniform(0.8, 1.5) + 0.07 * k, 2.4 * (1 - flat) * rng.uniform(0.7, 1))
    foam = np.where(t > 0.6 * a, np.exp(-(t - 0.6 * a) / (0.10 + 0.22 * size)), 0)
    out += 1.1 * level(bubbles(n, 900 * size + 260, rng, 0.0008, 0.006, 1.6, foam, rising=0.5, ring=False))
    # What was thrown up comes down again, drop by drop.
    top = 0.16 + 0.26 * slow
    back = np.exp(-(((t - 1.7 * top) / (0.75 * top)) ** 2))
    drops = [splash(rng, r) for r in np.geomspace(0.0006, 0.0030, 14)] + [spit(rng, False) for _ in range(6)]
    at = poisson(n, 260 * size + 45, rng, back)
    out += 0.9 * scatter(n, at, rng.uniform(0.15, 1, len(at)) ** 2, rng.integers(0, len(drops), len(at)), drops, ring=False)
    return out


def outdoors(x, rng, wet=-15.0):
    return convolve(x, street(rng, 6, 5, 20, wet, 0.6))


@shot(2)
def splash_small(rng, k):
    return fade(outdoors(plunge(rng, (0.10, 0.17)[k - 1], 1.3, (0.15, 0.5)[k - 1]), rng), 0, 0.5)


@shot()
def splash_large(rng):
    return fade(outdoors(plunge(rng, 1.0, 2.9, 0.35), rng), 0, 0.8)


@shot()
def parcel_water(rng):
    """A lifebuoy or a light parcel dropped from a few metres: it slaps flat, bobs and drips."""
    out = plunge(rng, 0.30, 2.0, 1.0)
    shell = matter.strike(matter.plate(rng, matter.PLASTIC, 0.42, 0.006, 14, 60), 3.5, 0.3, 0.0, 0.1)
    put(out, shell, 0, 1.6)
    # The waves it made come back and lap at it.
    for t, size in ((0.15, 0.5), (0.62, 0.3)):
        put(out, ripple(rng, 1.0), t, size)
    return fade(outdoors(out, rng), 0, 0.7)
