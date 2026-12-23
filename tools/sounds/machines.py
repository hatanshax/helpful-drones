"""The tracked robot, small drives and latches, and what it sounds like when a vehicle comes to grief."""

import numpy as np

from impacts import collapse, crunch, scrape, thud
from kit import matter
from kit.catalogue import loop, shot
from kit.core import around, band, causal, clock, convolve, curve, fade, gain, level, mix, noise, peak, put, samples, shape, turns, wander
from kit.events import poisson, scatter
from kit.space import street

# Belt lugs every 5 cm: twenty a second on each side at the nominal 1 m/s, 32 to a belt.
LUGS, BELT = 20.0, 32
CARBON = (5200, 0.011)


def shell(rng):
    """The robot's hollow body, as an impulse response."""
    modes = matter.plate(rng, (1900, 0.045), 0.52, 0.005, 26, 34)
    modes[2] *= np.where(modes[0] < 900, 1, 0.5)
    ring = matter.strike(modes, 0.4, 0.35, 0.1, 0.0)
    ring[0] += 0.6
    return ring


def lugs(n, rng, uneven):
    """When each lug of one belt comes down, which one it is, and how hard this one always lands."""
    turn = turns(LUGS * (1 + 0.010 * wander(n, rng, 1.6, 0.8) + 0.004 * wander(n, rng, 8, 1.0)))
    count = int(round(turn[-1]))
    which = np.arange(count) % BELT
    worn = rng.normal(1, uneven, BELT).clip(0.3)[which]
    return np.searchsorted(turn, np.arange(count)), which, worn, turn


def patter(rng, spectrum, long, seconds=0.06):
    n = samples(seconds)
    t = clock(n)
    x = causal(rng.standard_normal(n) * np.exp(-t / long) * (1 - np.exp(-t / (0.25 * long))), spectrum)
    return x / np.abs(x).max()


@loop(16)
def crawler_tracks(n, rng):
    """Rubber belts on asphalt at a metre a second: soft slaps running together, lugs letting go, rollers over the belt's teeth."""
    slaps = [patter(rng, curve((50, -8), (120, 0), (320, -2), (800, -11), (2500, -25), (8000, -44)), rng.uniform(0.004, 0.008)) for _ in range(14)]
    peels = [patter(rng, band(1300, 5200, 1), rng.uniform(0.0008, 0.0022), 0.02) for _ in range(14)]
    teeth = [matter.strike(matter.lump(rng, matter.PLASTIC, rng.uniform(0.022, 0.05), 10, 260), rng.uniform(0.15, 0.4), 0.03, 0.3, 0.5) for _ in range(10)]
    body = shell(rng)
    ground = (1 + 0.24 * wander(n, rng, 2.6, 0.6)).clip(0.3)
    out = np.zeros(n)
    for _ in range(2):
        at, which, worn, turn = lugs(n, rng, 0.20)
        count = len(at)
        hard = worn * ground[at] * rng.lognormal(0, 0.26, count)
        slap = scatter(n, at + rng.integers(-60, 60, count), hard, (which * 5 + rng.integers(0, 2, count)) % 14, slaps)
        peel = scatter(n, at + samples(0.017) + rng.integers(-90, 90, count), hard * rng.uniform(0.3, 1, count), rng.integers(0, 14, count), peels)
        tooth = scatter(n, at + samples(0.031) + rng.integers(-70, 70, count), rng.uniform(0.25, 1, count) ** 1.5, rng.integers(0, 10, count), teeth)
        roll = noise(n, rng, curve((60, -9), (140, -1), (300, 0), (700, -6), (1800, -18))) * (1 + 0.22 * np.cos(2 * np.pi * (turn + 0.3))) * ground
        scrub = noise(n, rng, curve((500, -13), (1300, -2), (2800, 0), (5500, -8), (12000, -24))) * (1 + 0.3 * np.cos(2 * np.pi * (turn + 0.55))) * ground
        out += mix((slap, -2), (peel, -15), (tooth, -10), (roll, -2), (scrub, -9))
    return mix((out, -4), (around(out, body), 0))


@loop(20)
def crawler_rubble(n, rng):
    """The same belts over broken concrete, tiles and boards."""
    grit = [crunch(rng, rng.integers(5, 26), rng.uniform(0.02, 0.07)) for _ in range(26)]
    stones = [matter.strike(matter.lump(rng, matter.CONCRETE, rng.uniform(0.03, 0.13)), rng.uniform(0.12, 0.5), 0.05, 0.3, 0.7) for _ in range(16)]
    tiles = [matter.strike(matter.plate(rng, matter.CERAMIC, rng.uniform(0.07, 0.26), 0.014, 24, 40), rng.uniform(0.12, 0.35), 0.16, 0.4, 0.4) for _ in range(12)]
    boards = [matter.strike(matter.bar(rng, matter.TIMBER, rng.uniform(0.5, 1.6), 0.03, 14, 50), rng.uniform(0.6, 2), 0.2, 0.15, 0.2) for _ in range(8)]
    palette = grit + stones + tiles + boards
    lane = np.repeat(np.arange(4), [26, 16, 12, 8])
    odds = np.array([0.66, 0.18, 0.09, 0.07])[lane] / np.array([26, 16, 12, 8])[lane]
    body = shell(rng)
    ground = np.exp(0.55 * wander(n, rng, 2.2, 0.5))
    out = np.zeros(n)
    for _ in range(2):
        at, _, worn, _ = lugs(n, rng, 0.2)
        at = np.concatenate([at, at + rng.integers(0, 2200, len(at))])
        count = len(at)
        out += scatter(
            n, at + rng.integers(-500, 500, count), np.tile(worn, 2) * ground[at % n] * rng.lognormal(-0.2, 0.7, count), rng.choice(len(palette), count, p=odds), palette
        )
    settle = poisson(n, 26, rng, np.roll(ground, 9000) ** 2)
    out += 0.4 * scatter(n, settle, rng.uniform(0, 1, len(settle)) ** 2, rng.integers(26, 54, len(settle)), palette)
    slides = np.zeros(n)
    for _ in range(15):
        x = scrape(rng, rng.uniform(0.12, 0.45))
        slides += np.roll(np.pad(x, (0, n - len(x))), rng.integers(n)) * rng.uniform(0.3, 1)
    knocks = poisson(n, 1.4, rng, ground**2)
    bump = scatter(n, knocks, rng.uniform(0.35, 1, len(knocks)), rng.integers(0, 6, len(knocks)), [thud(rng, 0.25) for _ in range(6)])
    grind = noise(n, rng, curve((60, -6), (160, 0), (500, -3), (1500, -9), (5000, -20))) * ground
    out = mix((out, 0), (slides, -10), (bump, -7), (grind, -10))
    return mix((out, 0), (around(out, body), -4))


# --- Drives -----------------------------------------------------------------------------------------------


def gears(n, rng, rev, meshes, sway=0.015, grain=0.06):
    """A motor through its gears: each (teeth passing per motor turn, dB) is a note with sidebands from wobbling wheels."""
    speed = rev * (1 + sway * wander(n, rng, 3.0, 0.7) + 0.25 * sway * wander(n, rng, 18, 2.0))
    turn = turns(speed)
    load = (1 + 0.20 * wander(n, rng, 4, 0.6)).clip(0.2)
    out = np.zeros(n)
    for order, db in meshes:
        rough = 1 + 0.35 * wander(n, rng, 22, 2.0)
        for side, share in ((0, 1.0), (1, 0.34), (-1, 0.29), (2, 0.12), (-2, 0.10)):
            wave = turns(speed * max(order + side, 0.05)) if (order + side) % 1 else (order + side) * turn
            out += gain(db) * share * rough * np.sin(2 * np.pi * (wave + rng.uniform()) + grain * order**0.5 * wander(n, rng, 60, 5.0))
    return out * load, turn, load


def housing(*places):
    return lambda f: 0.35 + sum(gain(db) * np.abs(peak(hz, q)(f)) for hz, q, db in places)


@loop(14)
def crawler_motor(n, rng):
    """Two geared drives straining a little: whirr and growl through an aluminium case."""
    out = np.zeros(n)
    rush = np.zeros(n)
    for rev in (87.0, 88.6):
        x, turn, load = gears(n, rng, rev, ((17, 0), (34, -8), (5.13, -11), (10.26, -13), (1.66, -18), (4, -16), (24, -9), (51, -15)), 0.017, 0.14)
        out += x
        rush += noise(n, rng, curve((400, -12), (1500, 0), (3800, -3), (8000, -13), (15000, -30))) * (1 + 0.35 * np.cos(2 * np.pi * turn)) * load
    case = housing((470, 6, 3), (1130, 7, 4), (1620, 9, 2), (2450, 8, 0))
    return mix((shape(out, case), 0), (shape(rush, case), -5))


@loop(8)
def servo(n, rng):
    """The small drive of a flipper or the mast: a thin busy buzz."""
    x, turn, load = gears(n, rng, 118, ((12, 0), (24, -6), (3, -5), (6, -8), (2.571, -3), (36, -14)), 0.012, 0.10)
    grit = noise(n, rng, band(1800, 7500, 1)) * (1 + 0.6 * np.cos(2 * np.pi * turn)) * load
    case = housing((760, 5, 2), (1480, 6, 5), (2900, 7, 2))
    return mix((shape(x * (1 + 0.25 * np.cos(2 * np.pi * turns(np.full(n, 13.6)))), case), 0), (shape(grit, case), -8))


@loop(12)
def winch(n, rng):
    """The cable drum under an aircraft: a small motor, pawl ticking, cable layers creeping over each other."""
    x, turn, load = gears(n, rng, 71, ((13, -5), (26, -5), (3.2, -7), (6.4, -9), (39, -8), (52, -13), (17.3, -8)), 0.02, 0.30)
    ticks = [matter.strike(matter.lump(rng, matter.STEEL, rng.uniform(0.02, 0.035), 10, 160), rng.uniform(0.06, 0.14), 0.04, 0.3, 0.6) for _ in range(8)]
    at = np.searchsorted(turns(np.full(n, 10.5)), np.arange(round(10.5 * n / 48000))) + rng.integers(-250, 250, round(10.5 * n / 48000))
    pawl = scatter(n, at, rng.uniform(0.25, 1, len(at)), rng.integers(0, 8, len(at)), ticks)
    creep = noise(n, rng, curve((500, -10), (1200, 0), (2600, -2), (6000, -13))) * np.exp(1.1 * wander(n, rng, 6, 0.6)) * (1 + 0.4 * np.cos(2 * np.pi * turns(np.full(n, 0.92))))
    return mix((shape(x, housing((620, 4, 2), (1200, 3, 2), (2300, 4, 3))), 0), (pawl, -13), (creep, -5))


@shot()
def zoom(rng):
    """A lens group sliding on its rails: under half a second, almost nothing."""
    n = samples(0.55)
    t = clock(n)
    go = np.clip(t / 0.07, 0, 1) * np.clip((0.42 - t) / 0.06, 0, 1)
    pace = 860 * (0.55 + 0.45 * go) * (1 + 0.012 * wander(n, rng, 40, 0.6))
    step = 2 * np.pi * np.cumsum(pace) / 48000
    whirr = sum(gain(db) * np.sin(k * step + rng.uniform(0, 6)) for k, db in ((1, 0), (2, -3), (3, -8), (5, -10), (8, -17)))
    slide = causal(rng.standard_normal(n), band(2500, 9000, 1)) * (1 + 0.4 * np.sin(step / 8))
    out = causal(level(whirr) + 0.6 * level(slide), housing((1700, 5, 3), (3300, 6, 2))) * go * (1 + 0.15 * wander(n, rng, 25, 0.6))
    for at, size in ((0.0, 0.35), (0.425, 0.6)):
        put(out, matter.strike(matter.lump(rng, matter.PLASTIC, 0.012, 8, 400), 0.12, 0.03, 0.3, 0.4), at, size * np.abs(out).max())
    return out


@shot()
def latch(rng):
    """The cargo hook lets go: a solenoid, the jaw, the hook swinging free."""
    out = np.zeros(samples(0.75))
    # Thick pieces, bolted to the frame: they clack, and what little rings is over in a tenth of a second.
    jaw = [matter.strike(matter.plate(rng, matter.STEEL, w, 0.006, 30, 260), c, 0.09, 0.05, 0.7) for w, c in ((0.090, 0.30), (0.140, 0.45), (0.070, 0.24))]
    clack = [patter(rng, curve((250, -10), (700, -1), (1600, 0), (3800, -4), (9000, -18)), long) for long in (0.0035, 0.006)]
    coil = matter.strike(matter.lump(rng, matter.STEEL, 0.05, 12, 220), 0.35, 0.06, 0.1, 0.7)
    put(out, coil, 0.010, 0.4)
    put(out, clack[0], 0.010, 0.35)
    put(out, jaw[0], 0.034, 0.7)
    put(out, clack[1], 0.034, 1.0)
    put(out, jaw[1], 0.042, 0.5)
    put(out, clack[0], 0.042, 0.6)
    # The frame it hangs from answers with a short knock.
    frame = matter.strike(matter.plate(rng, CARBON, 0.30, 0.0022, 16, 90), 1.1, 0.12, 0.0, 0.0)
    put(out, frame, 0.035, 0.8)
    put(out, frame, 0.010, 0.25)
    for t, size in ((0.128, 0.26), (0.203, 0.15), (0.262, 0.08)):
        t += rng.normal(0, 0.004)
        put(out, jaw[2], t, size)
        put(out, clack[0], t, 0.8 * size)
    return fade(convolve(out, street(rng, 3, 4, 8, -20, 0.3))[: samples(0.9)], 0, 0.2)


# --- Accidents --------------------------------------------------------------------------------------------


def chop(rng, seconds=0.34, rev=45.0, hardness=0.12):
    """A spinning propeller beating itself to a stop against something."""
    out = np.zeros(samples(seconds + 0.35))
    blades = [matter.strike(matter.plate(rng, CARBON, rng.uniform(0.07, 0.12), 0.0022, 26, 60), hardness * rng.uniform(0.7, 1.5), 0.10, 0.45, 0.8) for _ in range(6)]
    t, speed, force = 0.0, 2 * rev, 1.0
    while t < seconds and speed > 9:
        put(out, blades[rng.integers(6)], t, force * rng.uniform(0.5, 1))
        put(out, thud(rng, 0.02, 0.12), t, 0.35 * force)
        t += rng.normal(1, 0.09) / speed
        speed *= rng.uniform(0.80, 0.95)
        force *= rng.uniform(0.84, 0.98)
    return out


@shot()
def prop_strike(rng):
    """One propeller touches a branch or a wall: a rattling burst, splinters flying off, the motor racing for a moment."""
    out = np.zeros(samples(1.5))
    put(out, chop(rng), 0)
    n = samples(0.5)
    t = clock(n)
    hz = 1260 * (1 + 0.55 * np.minimum(t / 0.12, 1)) * np.exp(-np.maximum(t - 0.16, 0) / 0.30)
    race = np.sin(2 * np.pi * np.cumsum(hz) / 48000 + 0.7 * wander(n, rng, 60, 0.5)) * np.minimum(t / 0.02, 1) * np.exp(-t / 0.14)
    put(out, race, 0.02, 0.10)
    for _ in range(4):
        # A splinter whirls through the air and lands.
        m = samples(rng.uniform(0.18, 0.4))
        u = clock(m)
        whirl = causal(rng.standard_normal(m), band(700, 3500, 1)) * (0.5 + 0.5 * np.sin(2 * np.pi * rng.uniform(28, 55) * u)) ** 3 * np.exp(-u / 0.12)
        put(out, whirl / np.abs(whirl).max(), rng.uniform(0.02, 0.1), 0.13)
        land = rng.uniform(0.35, 1.0)
        chip = matter.strike(matter.plate(rng, CARBON, rng.uniform(0.02, 0.05), 0.002, 12, 120), 0.08, 0.05, 0.4, 0.5)
        for wait, size in matter.bounces(rng, 0.10, 0.4, 0.15):
            put(out, chip, land + wait, 0.14 * size)
    return fade(convolve(out, street(rng, 8, 6, 12, -14, 0.6)), 0, 0.5)


@shot()
def crash_air(rng):
    """An aircraft of ten kilograms hits the ground: arms fold, propellers chop at the asphalt, parts skitter away."""
    out = np.zeros(samples(2.6))
    for _ in range(5):
        put(out, chop(rng, rng.uniform(0.12, 0.34), hardness=0.09), rng.uniform(0, 0.07), rng.uniform(0.3, 0.7))
    crack = [matter.strike(matter.plate(rng, CARBON, rng.uniform(0.08, 0.3), 0.003, 40, 45), rng.uniform(0.08, 0.3), 0.2, 0.3, 0.8) for _ in range(8)]
    case = [matter.strike(matter.plate(rng, matter.PLASTIC, rng.uniform(0.12, 0.35), 0.003, 30, 50), rng.uniform(0.3, 1.0), 0.2, 0.2, 0.5) for _ in range(6)]
    for blow, weight in matter.bounces(rng, 0.55, 0.42, 0.10):
        put(out, thud(rng, 0.8, 0.35), blow, 1.5 * weight)
        for _ in range(int(3 + 16 * weight)):
            pick = crack if rng.uniform() < 0.55 else case
            put(out, pick[rng.integers(len(pick))], blow + abs(rng.normal(0, 0.028)), weight * rng.uniform(0.15, 0.9))
    for _ in range(9):
        chip = matter.strike(matter.plate(rng, CARBON if rng.uniform() < 0.6 else matter.PLASTIC, rng.uniform(0.02, 0.07), 0.002, 14, 90), 0.1, 0.06, 0.4, 0.5)
        land = 0.25 + rng.exponential(0.32)
        for wait, size in matter.bounces(rng, rng.uniform(0.05, 0.3), 0.42, 0.12):
            put(out, chip, land + wait, rng.uniform(0.06, 0.22) * size)
    put(out, scrape(rng, 0.5), 0.42, 0.22)
    return fade(convolve(out, street(rng, 10, 8, 14, -13, 0.8)), 0, 0.8)


@shot()
def crash_ground(rng):
    """The robot falls on its side among debris: twenty-five kilograms of case and belts."""
    out = np.zeros(samples(2.2))
    plates = [matter.strike(matter.plate(rng, matter.ALUMINIUM, rng.uniform(0.14, 0.45), 0.003, 44, 24), rng.uniform(0.3, 1.2), 0.4, 0.2, 0.4) for _ in range(7)]
    for t, weight in ((0.0, 1.0), (0.19, 0.55), (0.47, 0.32), (0.63, 0.14)):
        t += rng.normal(0, 0.012) if t else 0
        put(out, thud(rng, 1.0, 0.4), t, 1.6 * weight)
        for _ in range(int(2 + 7 * weight)):
            put(out, plates[rng.integers(7)], t + abs(rng.normal(0, 0.02)), weight * rng.uniform(0.15, 0.6))
        put(out, crunch(rng, 40, 0.10), t, 0.5 * weight)
    put(out, collapse(rng, 1.4, 0.16, bricks=2, tiles=2, boards=0, grains=110, thump=0.0, dust=0.1), 0.08, 0.35)
    return fade(convolve(out, street(rng, 6, 7, 10, -15, 0.7)), 0, 0.6)
