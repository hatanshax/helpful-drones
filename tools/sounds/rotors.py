"""What turns in the air: propellers and motors of the unmanned aircraft, and the crewed helicopter."""

import numpy as np

from kit.catalogue import loop
from kit.core import around, band, both, curve, gain, level, low, mix, noise, paint, resample, shape, slowly, turns, wander, whistle
from kit.space import air, valley

# Nominal speed of the 21 inch propellers, turns a second. The game bends pitch from here.
SPEED = 45.0


def speeds(n, rng, count, hz=SPEED, trim=0.017):
    """How fast each rotor turns: its own trim, the slow correction all share, and quick corrections for balance."""
    height = 0.007 * wander(n, rng, 0.9)
    own = rng.permutation(np.linspace(-trim, trim, count)) + rng.normal(0, 0.2 * trim, count)
    return [hz * (1 + o + height + 0.011 * wander(n, rng, 4.5, 0.6, 0.6)) for o in own]


def tone(n, rng, count, top=120, coarse=4):
    """Pressure pulses of blades passing the arms and each other's wakes: harmonics that turbulence smears more the higher they are.

    Nothing lies above 6 kHz, so the sum is made at a quarter of the rate."""
    m = n // coarse
    drifts = [wander(n, rng, 1.2 * 1.6**k, 0.4)[::coarse] for k in range(9)]
    out = np.zeros(m)
    for hz in speeds(n, rng, count):
        spin = np.exp(2j * np.pi * turns(hz)[::coarse])
        wave = np.ones(m, complex)
        for k in range(1, top + 1):
            wave *= spin
            order = k / 2
            # Two blades that are not quite alike leave a little of the shaft's own rate.
            share = 1.0 if k % 2 == 0 else 0.13
            db = -4.2 * np.log2(max(order, 1)) - 0.34 * order + rng.normal(0, 2.5)
            loose = min(0.10 + 0.035 * order, 0.9)
            a, b = (np.roll(drifts[min(int(np.log2(k + 1) * 1.4), 8)], rng.integers(m)) for _ in range(2))
            size = share * gain(db) * np.exp(2j * np.pi * rng.uniform())
            out += (wave * size * (1 - 0.5 * loose + 0.7 * loose * (a + 1j * b))).real
    return resample(out, n)


def wash(n, rng, count):
    """Air torn by the blades: hiss from their edges that swishes as they pass, and the downwash beneath."""
    out = np.zeros(n)
    edge = curve((200, -24), (900, -9), (2200, -2), (4500, 0), (7000, -3), (11000, -12), (18000, -30))
    body = curve((40, -14), (120, -3), (300, 0), (900, -4), (2500, -14), (8000, -34))
    for hz in speeds(n, rng, count):
        turn = turns(hz)
        pass_by = 0.5 + 0.5 * np.cos(2 * np.pi * (2 * turn + rng.uniform()))
        lean = 0.5 + 0.5 * np.cos(2 * np.pi * (turn + rng.uniform()))
        swish = 0.55 + 0.75 * pass_by**1.6 + 0.12 * lean
        out += noise(n, rng, edge) * swish * (1 + 0.10 * wander(n, rng, 6, 0.6))
        out += 0.75 * noise(n, rng, body) * (0.8 + 0.4 * pass_by) * (1 + 0.16 * wander(n, rng, 5, 0.6))
    down = noise(n, rng, curve((25, -8), (60, 0), (140, -3), (400, -16), (1500, -36))) * (1 + 0.35 * wander(n, rng, 3, 0.5)).clip(0.2)
    return mix((out, 0), (down, -9))


@loop(15)
def rotor_hexa_tone(n, rng):
    return tone(n, rng, 6)


@loop(15)
def rotor_hexa_wash(n, rng):
    return wash(n, rng, 6)


@loop(15)
def rotor_quad_tone(n, rng):
    return tone(n, rng, 4)


@loop(15)
def rotor_quad_wash(n, rng):
    return wash(n, rng, 4)


@loop(12)
def motor_whine(n, rng):
    """Brushless motors with fourteen pole pairs: magnets passing coils, softened by smooth current, each with a trace of its shaft."""
    out = np.zeros(n)
    for hz in speeds(n, rng, 4, trim=0.013):
        turn = turns(hz)
        for order, db in ((14, -17), (28, 0), (42, -19), (56, -11), (84, -8), (112, -21), (168, -17)):
            size = gain(db + rng.normal(0, 1.5))
            beat = 1 + 0.22 * wander(n, rng, 9, 1.0)
            for side, share in ((0, 1.0), (-1, 0.20), (1, 0.24), (-2, 0.08), (2, 0.07)):
                grain = 0.05 * order / 28 * wander(n, rng, 25, 4.0)
                out += size * share * beat * np.sin(2 * np.pi * ((order + side) * turn + rng.uniform() + grain))
    bearing = noise(n, rng, both(band(2600, 9000, 1), curve((1000, -12), (3400, 0), (4300, -6), (6100, -1), (9000, -10))))
    bearing *= 1 + 0.35 * np.cos(2 * np.pi * turns(np.full(n, 2.0 * SPEED * 1.31))) * (1 + 0.5 * wander(n, rng, 4, 0.5))
    return mix((out, 0), (bearing, -13))


# --- Helicopter -------------------------------------------------------------------------------------------


def helicopter(n, rng, rev=5.4):
    """Four broad blades at 324 turns a minute, a tail rotor and two turbines, a hundred metres off."""
    speed = rev * (1 + 0.004 * wander(n, rng, 0.5))
    turn = turns(speed)
    near = 1 + 0.16 * wander(n, rng, 0.6, 0.08)
    blades = 4 * turn
    which = np.floor(blades + 1e-9).astype(int) % 4
    phase = blades % 1
    unlike = np.array([1.0, 0.86, 1.08, 0.93])[which]
    passes = int(round(blades[-1])) + 2
    luck = rng.normal(1, 0.10, passes)[np.minimum(np.floor(blades).astype(int), passes - 1)]

    # The thump: a pressure dip and rise as each blade comes towards the ear.
    pulse = (phase - 0.5) / 0.055
    thump = -pulse * np.exp(-0.5 * pulse**2) * unlike * luck
    thump = shape(thump, curve((15, -4), (30, 0), (90, 0), (220, -5), (600, -16), (1500, -34)))
    # The slap: blades cutting the vortices of those before them; it comes and goes.
    snap = (phase - 0.47) / 0.011
    slap = (1 - snap**2) * np.exp(-0.5 * snap**2) * unlike * luck**3
    slap = shape(slap, band(110, 1300, 1)) * (0.55 + 0.45 * np.tanh(1.2 * wander(n, rng, 0.45, 0.06))) * near
    # Air: loud while a blade passes.
    swell = np.exp(-(((phase - 0.5) / 0.17) ** 2)) * unlike * luck
    rush = noise(n, rng, curve((60, -10), (160, 0), (500, -2), (1300, -8), (4000, -19), (9000, -34))) * (0.22 + swell)
    hiss = noise(n, rng, curve((700, -10), (2500, 0), (6000, -5), (12000, -20))) * (0.6 + 0.5 * swell)

    tail = np.zeros(n)
    spin = turns(speed * 27.6 / rev)
    for k in range(1, 15):
        tail += gain(-3.0 * np.log2(k) - 0.7 * k + rng.normal(0, 2)) * np.sin(2 * np.pi * (2 * k * spin + rng.uniform())) * (1 + 0.25 * np.roll(near, rng.integers(n)))
    engine = np.zeros(n)
    for hz, db, wide in ((1012, -6, 5), (1021, -8, 5), (2310, -4, 9), (6240, 0, 22), (6335, -2, 22), (9150, -9, 45)):
        engine += gain(db) * whistle(hz * (1 + 0.0015 * wander(n, rng, 0.4)), wide, rng)
    exhaust = noise(n, rng, curve((60, -3), (200, 0), (900, -7), (3000, -13), (8000, -22)))
    return dict(thump=thump * near, slap=slap, rush=rush * near, hiss=hiss, tail=tail, engine=engine, exhaust=exhaust)


@loop(16)
def helicopter_near(n, rng):
    p = helicopter(n, rng)
    dry = mix((p["thump"], 0), (p["slap"], -5), (p["rush"], -6), (p["hiss"], -17), (p["tail"], -12), (p["engine"], -22), (p["exhaust"], -13))
    ground = np.roll(shape(dry, low(1800, 1)), 190)
    return shape(dry + 0.6 * ground, air(90))


@loop(24)
def helicopter_far(n, rng):
    """Behind the hills: what air and distance leave, wavering as the wind carries it."""
    p = helicopter(n, rng)
    dry = mix((p["thump"], 0), (p["slap"], -3), (p["rush"], -5), (p["tail"], -9), (p["engine"], -34), (p["exhaust"], -11))
    dry = shape(dry, both(air(1500), curve((15, -14), (40, -4), (90, 0), (300, 0), (900, -6), (3000, -20))))
    wet = around(dry, valley(rng, 2.6, wet=0.0))
    centres = np.geomspace(30, 4000, 9)
    drift = np.stack([slowly(n, rng, 0.35) for _ in centres], 1) * np.linspace(1.0, 3.5, len(centres))
    return paint(level(wet), centres, drift)
