"""Things that are struck, fall or give way: knocks from below, rubble, walls, glass, steps, and the ground itself."""

import numpy as np

from fire import snap
from kit import matter
from kit.catalogue import shot
from kit.core import band, causal, clock, convolve, curve, fade, high, level, low, mix, put, samples, wander
from kit.events import pareto, poisson, scatter
from kit.space import buried, hollow, street

# --- Parts ------------------------------------------------------------------------------------------------


def thud(rng, weight, seconds=0.3):
    """The dull part of a blow: ground and body pushed at once. `weight` from a tool (0) to a slab (3)."""
    n = samples(seconds)
    t = clock(n)
    hz = 150 / (1 + weight) ** 0.75 * rng.uniform(0.9, 1.1)
    push = np.sin(2 * np.pi * hz * (t + 0.05 * np.exp(-t / 0.02))) * np.exp(-t * hz / 1.6)
    dull = causal(rng.standard_normal(n), curve((40, -4), (90, 0), (260, -3), (700, -13), (2500, -30))) * np.exp(-t / (0.010 + 0.012 * weight))
    out = push + 1.1 * dull / np.abs(dull).max()
    return fade(out / np.abs(out).max(), 0.0005, 0.3 * seconds)


def crunch(rng, grains, seconds, steep=1.5):
    """Grit crushed under a load."""
    n = samples(seconds + 0.03)
    at = (rng.beta(1.4, 2.4, grains) * seconds * 48000).astype(int)
    palette = [matter.strike(matter.lump(rng, matter.STONE, rng.uniform(0.012, 0.05), 9, 420), rng.uniform(0.05, 0.22), 0.012, 0.25, 0.8) for _ in range(12)]
    x = scatter(n, at, pareto(grains, rng, steep, 12), rng.integers(0, 12, grains), palette, ring=False)
    return x / np.abs(x).max()


def scrape(rng, seconds):
    """Something heavy dragged a little way over rough concrete."""
    n = samples(seconds)
    t = clock(n)
    jumps = np.abs(wander(n, rng, 95, 0.25, 8)) ** 1.6
    x = causal(rng.standard_normal(n) * jumps, curve((120, -10), (420, -1), (1100, 0), (2600, -5), (7000, -16)))
    x *= np.sin(np.pi * np.clip(t / seconds, 0, 1) ** 0.7) ** 0.8
    return x / np.abs(x).max()


def split(rng, size):
    """Timber breaking: fibres go one after another, then the piece."""
    out = np.zeros(samples(0.45))
    beam = [matter.strike(matter.bar(rng, matter.TIMBER, rng.uniform(0.5, 1.4), rng.uniform(0.04, 0.10), 20, 30), rng.uniform(0.15, 0.6), 0.25, 0.35, 0.7) for _ in range(3)]
    t = 0.0
    while t < 0.16 * size + 0.03:
        put(out, snap(rng, rng.uniform(0.3, 1)), t, rng.uniform(0.2, 0.8))
        t += rng.exponential(0.011)
    for b in beam:
        put(out, b, t + abs(rng.normal(0, 0.008)), rng.uniform(0.5, 1))
    return out / np.abs(out).max()


def collapse(rng, seconds, crest, bricks, tiles, boards, grains, thump=1.0, dust=0.5, drop=1.0, big=1.0):
    """A heap giving way: pieces come down and bounce, the most and the heaviest around `crest`, grit runs after them."""
    n = samples(seconds)
    t = clock(n)
    flow = (t / crest) ** 1.6 * np.exp(1.6 * (1 - t / crest)) + 0.10 * np.exp(-t / (0.35 * seconds))
    line = np.cumsum(flow) / flow.sum()
    out = np.zeros(n)

    def when(late=0.0):
        return np.searchsorted(line, rng.uniform(0.0, 0.97)) / 48000 + rng.exponential(late) if late else np.searchsorted(line, rng.uniform(0.0, 0.92)) / 48000

    def blows(make, count, loud, spring, fall):
        for _ in range(count):
            size = rng.uniform(0.3, 1) ** 0.7
            voices = [make(size) for _ in range(2)]
            start = when()
            for wait, force in matter.bounces(rng, fall * rng.uniform(0.3, 1), spring, 0.12):
                put(out, voices[rng.integers(2)], start + wait, loud * size * force)

    def brick(size):
        block = matter.strike(matter.lump(rng, matter.CONCRETE, 0.06 + 0.22 * size * big), 0.35 + 0.8 * size, 0.09, 0.15, 0.7)
        hollow_block = matter.strike(matter.plate(rng, matter.CONCRETE, 0.16 + 0.22 * size, 0.03, 16, 75), 0.5 + 0.7 * size, 0.09, 0.1, 0.3)
        return 0.6 * block + 0.9 * hollow_block

    blows(brick, bricks, 1.0, 0.24, 0.5 * drop)
    blows(lambda s: matter.strike(matter.plate(rng, matter.CERAMIC, 0.07 + 0.2 * s, 0.014, 26, 34), 0.12 + 0.3 * s, 0.18, 0.4, 0.4), tiles, 0.55, 0.34, 0.6 * drop)
    blows(lambda s: matter.strike(matter.bar(rng, matter.TIMBER, 0.4 + 1.4 * s, 0.02 + 0.05 * s, 16, 32), 0.5 + 1.2 * s, 0.25, 0.1, 0.25), boards, 0.7, 0.30, 0.5 * drop)

    small = [matter.strike(matter.lump(rng, matter.CONCRETE, rng.uniform(0.008, 0.05), 10, 300), rng.uniform(0.05, 0.25), 0.02, 0.2, 0.8) for _ in range(24)]
    late = np.interp(t - 0.05 * seconds, t, flow, left=0) + 0.25 * np.exp(-((t - 0.45 * seconds) ** 2) / (0.25 * seconds) ** 2) * (t > crest)
    at = poisson(n, grains / seconds, rng, late)
    out += 0.16 * scatter(n, at, pareto(len(at), rng, 1.6, 10) * rng.uniform(0.3, 1, len(at)), rng.integers(0, 24, len(at)), small, ring=False)
    if thump:
        for _ in range(int(2 + 4 * thump)):
            put(out, thud(rng, 2.2 * thump, 0.5), when(), thump * rng.uniform(0.3, 1))
        slide = causal(rng.standard_normal(n), curve((35, -6), (80, 0), (250, -2), (700, -8), (2200, -18), (8000, -34)))
        out += 0.55 * thump * level(slide) * flow / flow.max() * (1 + 0.5 * wander(n, rng, 24, 0.6)).clip(0)
    cloud = causal(rng.standard_normal(n), curve((900, -14), (2800, -1), (5500, 0), (11000, -8)))
    haze = np.interp(t - 0.12, t, flow, left=0) / flow.max() + 0.12 * np.exp(-t / (0.4 * seconds)) * np.minimum(t / 0.2, 1)
    out += 0.05 * dust * level(cloud) * haze
    return out


# --- Signs of life ----------------------------------------------------------------------------------------


def blows(rng, voice, gaps, forces, seconds):
    """Somebody knocking on purpose: nearly even, nearly equal."""
    out = np.zeros(samples(seconds))
    t = 0.02
    for gap, force in zip([0.0, *gaps], forces):
        t += gap
        put(out, voice(), t, force)
        # What is held in a weak hand touches twice now and then.
        if rng.uniform() < 0.25:
            put(out, voice(), t + rng.uniform(0.05, 0.08), 0.12 * force)
    return out


PATTERNS = {1: ((0.62, 0.64), (0.95, 1.0, 0.92)), 2: ((0.78, 0.74), (0.85, 0.9, 1.0)), 3: ((0.52, 0.55), (1.0, 0.9, 0.95)), 4: ((0.70, 0.88), (0.9, 0.8, 0.62))}


def from_below(rng, dry, thick, clear, direct):
    """Two ways out: through the hollow and what lies on it, and `clear`, along the piece that sticks out; then across the yard."""
    boxed = convolve(dry, hollow(rng, -6))
    straight = np.pad(causal(dry, clear), (0, len(boxed) - len(dry)))
    return convolve(mix((causal(boxed, buried(rng, thick)), 0), (straight, direct)), street(rng, 7, 6, 10, -17, 0.5))


def held(modes):
    """No single mode may drown the others: hands and stones never hit one alone."""
    return np.stack([modes[0], modes[1], np.sign(modes[2]) * np.abs(modes[2]) ** 0.35])


@shot(4)
def knock_pipe(rng, k):
    """Three knocks with a stone on a water pipe that comes up through the rubble."""
    pipe = matter.twins(rng, held(matter.bar(rng, matter.STEEL, (2.1, 1.6, 2.6, 1.9)[k - 1], 0.030, 46, (14, 20, 16, 24)[k - 1])))
    wall = held(matter.lump(rng, matter.STEEL, 0.12, 10, 60)) * [[1], [1], [0.25]]
    modes = np.concatenate([pipe, wall], axis=1)
    contact = (0.12, 0.16, 0.12, 0.20)[k - 1]
    stone = matter.strike(matter.lump(rng, matter.STONE, 0.11, 14, 200), 0.16, 0.06, 0.3, 0.8)
    gaps, forces = PATTERNS[k]

    def voice():
        touched = modes * np.stack([np.ones_like(modes[0]), np.ones_like(modes[0]), rng.normal(1, 0.3, modes.shape[1])])
        return (
            matter.strike(touched, contact * rng.uniform(0.85, 1.2), 1.0, 0.5, 0.4) + 0.5 * np.pad(stone, (0, samples(0.94))) + 0.2 * np.pad(thud(rng, 0.1, 0.2), (0, samples(0.8)))
        )

    out = from_below(rng, blows(rng, voice, gaps, forces, 2.6), (0.6, 0.9, 0.7, 1.1)[k - 1], band(400, (7000, 6000, 6500, 5000)[k - 1], 1), (6, 4, 5, 3)[k - 1])
    return fade(causal(out[: samples(2.9)], high(130, 1)), 0, 0.5)


@shot(2)
def knock_wood(rng, k):
    """The same on a fallen beam, or on the boards of a floor."""
    beam = held(matter.bar(rng, matter.TIMBER, (2.3, 1.7)[k - 1], (0.105, 0.09)[k - 1], 22, 26))
    board = held(matter.plate(rng, matter.BOARD, (0.40, 0.52)[k - 1], 0.014, 26, 28)) * [[1], [1], [0.6]]
    modes = np.concatenate([beam, board], axis=1)
    gaps, forces = PATTERNS[k + 1]

    def voice():
        return matter.strike(modes, (0.6, 0.9)[k - 1] * rng.uniform(0.9, 1.2), 0.5, 0.25, 0.25) + 0.25 * np.pad(thud(rng, 0.1, 0.25), (0, samples(0.25)))

    out = from_below(rng, blows(rng, voice, gaps, forces, 2.6), 0.8, band(260, (3000, 2200)[k - 1], 1), -3)
    return fade(causal(out[: samples(2.9)], high(140, 2)), 0, 0.5)


# --- Rubble -----------------------------------------------------------------------------------------------


@shot(4)
def rubble_small(rng, k):
    """A few stones come loose and trickle down."""
    seconds, crest = ((1.5, 0.12), (2.0, 0.35), (1.2, 0.08), (2.4, 0.55))[k - 1]
    x = collapse(rng, seconds, crest, (3, 5, 2, 4)[k - 1], (1, 3, 0, 4)[k - 1], (0, 1, 0, 0)[k - 1], (150, 260, 90, 340)[k - 1], thump=0.0, dust=0.5, drop=0.7, big=0.35)
    return fade(convolve(x, street(rng, 5, 6, 10, -16, 0.6)), 0, 0.6)


@shot(3)
def rubble_large(rng, k):
    """Part of a ruin slides: slabs, beams, roof tiles, then the grit."""
    seconds, crest = ((4.0, 0.5), (4.6, 0.9), (3.6, 0.35))[k - 1]
    x = collapse(rng, seconds, crest, (20, 30, 16)[k - 1], (16, 26, 34)[k - 1], (8, 9, 5)[k - 1], 1500, thump=1.0, dust=1.0, drop=2.0)
    for at in ((0.05, 0.42), (0.1, 0.5, 1.2), (0.02,))[k - 1]:
        put(x, split(rng, 1), at, 0.9)
    return fade(convolve(x, street(rng, 12, 9, 14, -11, 1.1)), 0, 1.0)


@shot(2)
def wall_fall(rng, k):
    """A garden wall of concrete blocks: a grinding start, then it goes over in one piece and breaks."""
    out = np.zeros(samples(3.6))
    fall = (0.62, 0.45)[k - 1]
    put(out, scrape(rng, fall), 0.0, 0.4)
    put(out, crunch(rng, 90, fall, 1.7), 0.05, 0.35)
    put(out, thud(rng, 3.0, 0.8), fall, 2.4)
    put(out, thud(rng, 2.2, 0.6), fall + (0.075, 0.12)[k - 1], 1.5)
    put(out, collapse(rng, 2.6, 0.10, (22, 30)[k - 1], 0, 0, 1100, thump=0.8, dust=1.0, drop=1.1), fall - 0.03, 1.0)
    return fade(convolve(out, street(rng, 10, 8, 12, -12, 1.0)), 0.01, 1.0)


@shot(2)
def glass(rng, k):
    """A window breaks and falls onto the pavement."""
    out = np.zeros(samples(2.3))
    widths = np.geomspace(0.03, 0.30, 60)
    panes = [matter.strike(matter.plate(rng, matter.GLASS, rng.uniform(0.35, 0.9), 0.003, 70, 40), 0.15, 0.25, 0.0, 0.8) for _ in range(3)]
    for pane in panes:
        put(out, pane, rng.exponential(0.009), rng.uniform(1.3, 1.9))
    for _ in range(40):
        put(out, snap(rng, 0.25), rng.exponential(0.03), rng.uniform(0.1, 0.55))
    shards = [matter.strike(matter.plate(rng, matter.GLASS, w, 0.003, 18, rng.uniform(14, 40)), rng.uniform(0.03, 0.09), None, 0.1, 0.45) for w in widths]
    arrive = (0.36, 0.52)[k - 1]
    for _ in range((80, 105)[k - 1]):
        which = int(60 * rng.beta(1.5, 1.6))
        start = rng.exponential(0.05) if rng.uniform() < 0.22 else arrive + rng.normal(0, 0.075) + rng.exponential(0.06)
        for j, (wait, force) in enumerate(matter.bounces(rng, rng.uniform(0.04, 0.35), 0.38, 0.1)):
            put(out, shards[min(max(which - 3 * j, 0), 59)], max(start + wait, 0), force * rng.uniform(0.06, 0.42) * (0.4 + which / 60))
    n = len(out)
    t = clock(n)
    spill = np.exp(-(((t - arrive - 0.03) / 0.07) ** 2)) + 0.12 * np.exp(-np.maximum(t - arrive, 0) / 0.28) * (t > arrive)
    at = poisson(n, 900, rng, spill)
    out += 0.06 * scatter(n, at, pareto(len(at), rng, 1.5, 8), rng.integers(0, 40, len(at)), shards[:40], ring=False)
    return fade(convolve(causal(out, low(9000, 1)), street(rng, 5, 7, 9, -14, 0.8)), 0, 0.7)


# --- Structures -------------------------------------------------------------------------------------------


def creak(rng, pace, modes, seconds, strain=1.0):
    """Wood sliding on wood by jerks: `pace` lists (seconds, slips a second). Slower means harder jerks and a lower groan."""
    n = samples(seconds)
    t = clock(n)
    at, slips = np.array(pace, float).T
    rate = np.exp(np.interp(t, at, np.log(slips))) * (1 + 0.10 * wander(n, rng, 9, 0.7) + 0.05 * wander(n, rng, 45, 0.3, 6))
    phase = np.cumsum(rate) / 48000
    count = int(phase[-1])
    when = np.searchsorted(phase, np.arange(1, count + 1) + rng.normal(0, 0.05, count)).clip(0, n - 1)
    size = (40 / rate[when]) ** 0.45 * rng.lognormal(0, 0.28, count)
    voices = [matter.strike(modes, touch, 0.35, 0.3, 0.35) for touch in (0.15, 0.25, 0.4, 0.65)]
    x = scatter(n, when, size, rng.integers(0, 4, count), voices, ring=False)
    rub = causal(rng.standard_normal(n), band(500, 3200, 1)) * np.interp(t, when / 48000, size)
    x = level(x) + 0.10 * level(rub)
    return fade(x * np.sin(np.pi * np.clip(t / seconds, 0, 1) ** 0.6) ** 0.7 * strain, 0.02, 0.15)


def frame(rng, low_note=180.0):
    """How a braced timber frame with plaster on it answers."""
    hz = low_note * np.array([1, 1.53, 2.21, 2.9, 3.86, 5.1, 6.4, 8.3, 10.6, 13.7, 17.9]) * rng.normal(1, 0.05, 11)
    return np.stack([hz, 9.0 / hz**0.72, rng.uniform(0.4, 1, 11) * rng.choice([-1, 1], 11) * np.array([0.8, 1, 1, 0.9, 0.8, 0.7, 0.55, 0.45, 0.35, 0.25, 0.2])])


@shot(3)
def building_creak(rng, k):
    """A damaged house settles: a groan in the frame, a tick or a crack as it finds a new hold."""
    note = (165, 230, 140)[k - 1]
    pace, seconds = (
        ([(0, 9), (0.7, 26), (1.5, 58), (2.1, 34), (2.6, 12)], 2.6),
        ([(0, 60), (0.35, 105), (0.8, 70), (1.15, 135), (1.6, 48)], 1.6),
        ([(0, 5), (1.0, 11), (1.9, 19), (2.7, 38), (3.4, 14)], 3.4),
    )[k - 1]
    out = np.zeros(samples(seconds + 0.8))
    put(out, creak(rng, pace, frame(rng, note), seconds), 0)
    second = [(a * 0.7, b * 1.35) for a, b in pace]
    put(out, creak(rng, second, frame(rng, note * 1.4), seconds * 0.7), 0.25 * seconds, 0.35)
    out = level(out)
    for at, size in (((2.45, 3.0),), ((0.02, 2.2), (1.45, 1.6)), ((1.6, 1.6), (3.2, 4.2)))[k - 1]:
        put(out, split(rng, 0.15) if size > 2.5 else snap(rng, 0.9), at, size)
    put(out, crunch(rng, 24, 0.35, 1.8), seconds * 0.9, 0.35)
    wood = causal(out, curve((70, -8), (160, 0), (900, 0), (2600, -6), (8000, -18)))
    return fade(convolve(wood, street(rng, 9, 7, 9, -12, 0.9)), 0, 0.8)


@shot()
def quake_rumble(rng):
    """Sixteen seconds, heard from a street: doors and panes begin to rattle, then the town shakes, then it lets go."""
    seconds = 16.0
    n = samples(seconds)
    t = clock(n)
    first = 0.13 * np.clip(t / 0.5, 0, 1) * np.exp(-np.maximum(t - 3.4, 0) / 2)
    strong = np.interp(t, (3.0, 3.7, 4.8, 6.0, 8.4, 11.0, 13.6, 16.0), (0, 0.75, 1.0, 0.86, 0.55, 0.20, 0.06, 0.0))
    force = first + strong
    sway = wander(n, rng, 6.5, 0.3, 1.2)
    quick = wander(n, rng, 14, 0.2, 5)
    motion = np.abs(sway) * 0.75 + np.abs(quick) * 0.45

    def rattle(make, count, rate, gate, ear):
        """Loose things knock each time the ground turns back."""
        voices = [make() for _ in range(count)]
        at = poisson(n, rate, ear, gate)
        return scatter(n, at, ear.uniform(0.1, 1, len(at)) ** 1.6 * np.sqrt(gate[at]), ear.integers(0, count, len(at)), voices, ring=False)

    deep = causal(rng.standard_normal(n), curve((14, -10), (24, 0), (55, 0), (110, -7), (260, -20), (900, -40)))
    ears = []
    for side in range(2):
        ear = np.random.default_rng([rng.integers(1 << 31), side])
        own = causal(ear.standard_normal(n), curve((20, -4), (45, 0), (120, -2), (300, -9), (800, -20), (2500, -36)))
        ground = (0.75 * level(deep) + 0.65 * level(own)) * force**1.1 * (0.6 + 0.5 * motion)
        gate = (force * (0.35 + motion)) ** 1.5
        doors = rattle(
            lambda: matter.strike(
                np.concatenate(
                    [matter.plate(ear, matter.GLASS, ear.uniform(0.5, 0.9), 0.003, 26, 60), matter.bar(ear, matter.TIMBER, ear.uniform(0.7, 1.7), 0.03, 12, 60)], axis=1
                ),
                ear.uniform(0.4, 1.3),
                0.12,
                0.05,
                0.3,
            ),
            14,
            240,
            gate + 0.2 * (first > 0.05) * motion**2,
            ear,
        )
        tiles = rattle(
            lambda: matter.strike(matter.plate(ear, matter.CERAMIC, ear.uniform(0.2, 0.3), 0.015, 24, 55), ear.uniform(0.2, 0.5), 0.12, 0.3, 0.3),
            14,
            170,
            np.maximum(gate - 0.25, 0) * 1.3,
            ear,
        )
        joints = rattle(
            lambda: matter.strike(matter.bar(ear, matter.TIMBER, ear.uniform(1.6, 3.2), 0.105, 16, 20), ear.uniform(1.0, 3.5), 0.35, 0.0, 0.2),
            10,
            26,
            np.maximum(gate - 0.12, 0),
            ear,
        )
        dishes = rattle(lambda: matter.strike(matter.plate(ear, matter.CERAMIC, ear.uniform(0.09, 0.2), 0.005, 12, 30), ear.uniform(0.06, 0.15), 0.25, 0.4, 0.3), 12, 34, gate, ear)
        x = 2.4 * ground + 0.62 * doors + 0.40 * tiles + 1.0 * joints + 0.10 * dishes
        for at in ear.uniform(3.8, 11.5, 6):
            long = ear.uniform(0.6, 1.5)
            pace = [(0, ear.uniform(8, 25)), (0.5 * long, ear.uniform(30, 80)), (long, ear.uniform(8, 25))]
            put(x, creak(ear, pace, frame(ear, ear.uniform(120, 220)), long), at, 0.20)
        for at, size in ((5.1 + 0.9 * side, 0.9), (8.6 - 0.7 * side, 0.5)):
            put(x, causal(collapse(ear, 2.6, 0.35, 12, 16, 5, 500, thump=1.0, drop=2.0), low(1700, 1)), at, size)
        # The last things to come to rest.
        for at in 11.0 + ear.exponential(1.4, 7):
            piece = matter.strike(matter.plate(ear, matter.CERAMIC, ear.uniform(0.1, 0.28), 0.014, 20, 40), 0.2, 0.2, 0.3, 0.3)
            for wait, bounce in matter.bounces(ear, 0.3, 0.35, 0.15):
                put(x, piece, at + wait, 0.16 * bounce)
        ears.append(convolve(x, street(ear, 14, 9, 14, -10, 1.0))[:n])
    return np.array([fade(e, 0.25, 1.6) for e in ears])


# --- Small things -----------------------------------------------------------------------------------------


@shot(2)
def parcel_drop(rng, k):
    """A light parcel let down hard: on asphalt, on gravel."""
    out = np.zeros(samples(1.2))
    box = [matter.strike(matter.plate(rng, matter.BOARD, rng.uniform(0.18, 0.34), 0.004, 18, 48), rng.uniform(2.0, 4.0), 0.18, 0.0, 0.05) for _ in range(3)]
    goods = [matter.strike(matter.lump(rng, matter.PLASTIC, rng.uniform(0.015, 0.05), 8, 170), rng.uniform(0.2, 0.5), 0.04, 0.2, 0.3) for _ in range(6)]
    for wait, force in matter.bounces(rng, 0.16, (0.38, 0.22)[k - 1], 0.08):
        put(out, thud(rng, 0.35, 0.22), wait, 1.0 * force)
        put(out, box[rng.integers(3)], wait + 0.001, 0.8 * force)
        for _ in range(int(11 * force) + 2):
            put(out, goods[rng.integers(6)], wait + 0.004 + rng.exponential(0.022), 0.16 * force * rng.uniform(0.3, 1))
        if k == 2:
            put(out, crunch(rng, 90, 0.09), wait, 0.55 * force)
        else:
            put(out, crunch(rng, 14, 0.04), wait, 0.12 * force)
    return fade(convolve(out, street(rng, 5, 5, 9, -17, 0.5)), 0, 0.4)


@shot(4)
def footsteps_gravel(rng, k):
    """One step of a loaded rescuer in boots: heel, sole, and the push of the toes."""
    out = np.zeros(samples(0.72))
    roll = (0.13, 0.16, 0.12, 0.15)[k - 1]
    put(out, thud(rng, 0.45, 0.18), 0.012, 0.42)
    put(out, crunch(rng, 46, 0.075, 1.0), 0.010, 0.95)
    put(out, crunch(rng, 60, 0.17, 1.15), 0.045, 0.55)
    put(out, crunch(rng, 52, 0.13, 1.0), 0.05 + roll, 0.80 + 0.1 * (k % 2))
    n = len(out)
    t = clock(n)
    slip = causal(rng.standard_normal(n), curve((700, -9), (2000, 0), (4500, -1), (10000, -12))) * (
        np.exp(-(((t - 0.05) / 0.035) ** 2)) + 0.8 * np.exp(-(((t - 0.10 - roll) / 0.04) ** 2))
    )
    out += 0.035 * level(slip)
    for _ in range(3):
        put(out, crunch(rng, 3, 0.01), 0.26 + rng.exponential(0.07), 0.10)
    earth = causal(out, curve((60, -2), (180, 0), (900, -3), (2200, 0), (5000, -2), (9000, -9), (16000, -20)))
    return fade(convolve(earth, street(rng, 4, 4, 9, -20, 0.3))[: samples(0.8)], 0, 0.25)


@shot()
def stretcher(rng):
    """A folding stretcher opened: canvas pulled tight, tubes clinking, two locks."""
    out = np.zeros(samples(2.2))
    tubes = [matter.strike(matter.twins(rng, matter.bar(rng, matter.ALUMINIUM, rng.uniform(0.7, 1.9), 0.028, 26, 26)), rng.uniform(0.25, 0.6), 0.4, 0.1, 0.35) for _ in range(5)]
    n = len(out)
    t = clock(n)
    pull = np.exp(-(((t - 0.42) / 0.20) ** 2)) + 0.55 * np.exp(-(((t - 1.02) / 0.11) ** 2)) + 0.25 * np.exp(-(((t - 1.55) / 0.10) ** 2))
    folds = np.abs(wander(n, rng, 60, 0.3, 4)) ** 1.5
    out += 0.17 * level(causal(rng.standard_normal(n) * folds, curve((300, -9), (900, 0), (2600, -2), (6000, -8), (13000, -22)))) * pull
    for at, size in ((0.10, 0.6), (0.17, 0.3), (0.31, 0.45), (0.66, 0.8), (0.73, 0.4), (0.79, 0.25), (1.22, 0.55), (1.30, 0.3)):
        put(out, tubes[rng.integers(5)], at, size)
    lock = [matter.strike(matter.plate(rng, matter.STEEL, 0.05, 0.003, 18, 150), 0.2, 0.1, 0.1, 0.7) for _ in range(2)]
    for at in (0.88, 1.43):
        put(out, lock[0], at, 0.8)
        put(out, lock[1], at + 0.035, 0.5)
        put(out, tubes[rng.integers(5)], at + 0.004, 0.45)
        put(out, thud(rng, 0.2, 0.2), at, 0.4)
    return fade(convolve(out, street(rng, 4, 5, 8, -18, 0.4)), 0.01, 0.5)
