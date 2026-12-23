"""The cards of every species: which twigs grow on them and from where they are photographed."""
from __future__ import annotations

import numpy as np

from atlas import Card
from geometry import GOLDEN, polar
from shoots import KNOTS, UP, Solid, blades, blend, curve, fuse, leaves, needles, oval, side_shoots, stems, tilt
from sources import tone
from studio import Studio


class Bench:
    """Photographs solids and returns cards."""

    def __init__(self, studio: Studio, per_metre: float, shade: float = 0.05):
        self.studio, self.per_metre, self.shade = studio, per_metre, shade
        self.matters: dict = {}

    def _matter(self, photo):
        """Plain colours, or those times a photograph."""
        if photo not in self.matters:
            def build(n):
                colour, mask = n.attribute("colour"), None
                if photo is not None:
                    picture = n.picture(self.studio.image(photo), n.new("ShaderNodeUVMap").outputs[0])
                    colour = n.math3("MULTIPLY", colour, picture)
                    # Cut-outs overlap the black around the leaves a little.
                    mask = n.math("GREATER_THAN", n.split(picture)[1], 0.012)
                return colour, n.normal(), n.join(n.occlusion(self.shade), 0.0, 0.0), mask

            self.matters[photo] = self.studio.matter(build)
        return self.matters[photo]

    def card(self, name: str, solids: Solid | list[Solid], turn=None, x=None, y=None, margin: float = 0.004) -> Card:
        """`turn` is applied first; then the camera looks down the z axis. `x` and `y` give the window where it is not the whole solid."""
        solids = [s if turn is None else s.turned(turn) for s in (solids if isinstance(solids, list) else [solids])]
        lo, hi = np.min([s.p.min(0) for s in solids], 0), np.max([s.p.max(0) for s in solids], 0)
        x = x or (lo[0] - margin, hi[0] + margin)
        y = y or (lo[1] - margin, hi[1] + margin)
        self.studio.clear()
        for s in solids:
            uv = None if s.uv is None else s.uv * [1, -1] + [0, 1]
            self.studio.mesh(name, s.p, s.f, self._matter(s.photo), uv, {"colour": s.colour}, smooth=s.uv is not None)
        wide = round((x[1] - x[0]) * self.per_metre)
        picture = self.studio.shoot(((x[0] + x[1]) / 2, (y[0] + y[1]) / 2), x[1] - x[0], y[1] - y[0], wide)
        return Card(name, x, y, picture)


# Japanese cedar: rope-like shoots thick with short awls that bend back to the shoot


class Cedar:
    DARK, MID, TIP = np.array([0.036, 0.066, 0.027]), np.array([0.063, 0.105, 0.036]), np.array([0.138, 0.183, 0.060])
    WOOD, OLD = np.array([0.128, 0.068, 0.039]), np.array([0.135, 0.078, 0.036])

    def __init__(self, rng):
        self.rng = rng

    def _green(self, base: float):
        def colour(s, which, rng):
            # A shoot is as bright as its age; its tip is this year's growth.
            age = np.random.default_rng(7).normal(0, 0.16, which.max() + 1)[which]
            t = np.clip(0.15 + 0.62 * s + base + age + rng.normal(0, 0.08, len(s)), 0, 1)
            c = np.where((t < 0.6)[:, None], blend(self.DARK, self.MID, np.clip(t / 0.6, 0, 1)), blend(self.MID, self.TIP, np.clip((t - 0.6) / 0.4, 0, 1) ** 1.4))
            return c * rng.uniform(0.82, 1.18, (len(s), 1))

        return colour

    def ropes(self, shoots, base: float, dense: float = 1.0, awl: float = 0.0125) -> Solid:
        return needles(shoots, self.rng, 1050 * dense, lambda s: awl * np.interp(s, [0, 0.12, 0.8, 1], [0.55, 1, 1, 0.6]), 0.0017, (50, 24), 0.5, self._green(base))

    def _dress(self, main, side, twigs, bare: float) -> Solid:
        r = self.rng
        return fuse([
            needles(main, r, 900, lambda s: 0.011 + 0 * s, 0.0017, (46, 28), 0.4, lambda s, w, g: blend(self.OLD, self.DARK, np.clip(s * 1.8 - 0.2, 0, 1)), (bare, 1)),
            self.ropes(side, -0.12), self.ropes(twigs, 0.06),
            stems(main, [0.0060, 0.0016], self.WOOD), stems(side, [0.0022, 0.0010], blend(self.WOOD, self.DARK, 0.5)), stems(twigs, [0.0013, 0.0007], self.DARK),
        ])

    def _twigs(self, side, size: float = 1.0) -> np.ndarray:
        """Short ropes on the side shoots; they leave them all around and rise to the light."""
        r = self.rng
        return side_shoots(side, r, 0.021, (0.12, 0.97), lambda s, g: size * np.interp(s, [0, 0.3, 1], [0.05, 0.095, 0.035]) * g.uniform(0.5, 1.35, len(s)),
                           lambda s: 48 - 10 * s, 0.8, forward=0.55, lift=0.16, sway=0.06)[0]

    def plume(self, length: float, half: float, bare: float = 0.06, spread: float = 0.5) -> Solid:
        """A branch end from above: the shoot along x with ropes to both sides."""
        r = self.rng
        main = curve([0, 0, 0], [1, 0, 0.02], length, (0, r.normal(0, 0.05), 0.05), 0.018, r)
        reach = lambda s, g: half * 1.25 * np.interp(s, [0, 0.10, 0.35, 0.7, 1], [0.35, 0.75, 1.0, 0.74, 0.25]) * g.uniform(0.5, 1.15, len(s))
        side = side_shoots(main, r, 0.023, (bare, 0.985), reach, lambda s: 60 - 26 * s, spread, forward=0.40, lift=0.12, sway=0.045)[0]
        return self._dress(main, side, self._twigs(side), bare)

    def brush(self, length: float, half: float) -> Solid:
        """A branch end with ropes all around, to be seen from the front."""
        r = self.rng
        main = curve([0, 0, 0], [1, 0, 0], length, (0, 0, 0.1), 0.02, r)
        reach = lambda s, g: half * np.interp(s, [0, 0.3, 0.75, 1], [0.9, 1.0, 0.75, 0.35]) * g.uniform(0.6, 1.15, len(s))
        side = side_shoots(main, r, 0.0105, (0.12, 0.99), reach, lambda s: 66 - 40 * s, 1.0, forward=0.30, lift=0.10, sway=0.05)[0]
        return self._dress(main, side, self._twigs(side, 0.95), 0.1)

    def spire(self, length: float, half: float) -> Solid:
        """The top shoot from the side."""
        r = self.rng
        main = curve([0, 0, 0], [1, 0, 0], length, (0, 0, 0), 0.01, r)
        reach = lambda s, g: half * np.interp(s, [0, 0.15, 0.6, 1], [0.8, 1.0, 0.55, 0.12]) * g.uniform(0.55, 1.15, len(s))
        side = side_shoots(main, r, 0.014, (0.02, 0.985), reach, lambda s: 58 - 26 * s, 1.0, forward=0.75, sway=0.04)[0]
        return self._dress(main, side, self._twigs(side), 0.0)

    def bare(self, length: float) -> Solid:
        """What is left of a branch in the shade."""
        r = self.rng
        main = curve([0, 0, 0], [1, 0, 0], length, (0, 0.08, -0.05), 0.03, r)
        side = side_shoots(main, r, 0.07, (0.15, 0.95), lambda s, g: length * 0.36 * (1.1 - s) * g.uniform(0.3, 1.2, len(s)), lambda s: 58 + 0 * s, 0.6, forward=0.2, sway=0.09)[0]
        fine = side_shoots(side, r, 0.05, (0.2, 0.95), lambda s, g: 0.07 * g.uniform(0.3, 1.2, len(s)), lambda s: 50 + 0 * s, 0.7, forward=0.2, sway=0.09)[0]
        grey = np.array([0.158, 0.113, 0.083])
        return fuse([stems(main, [0.0075, 0.0025], grey), stems(side, [0.0035, 0.0016], grey * 0.9), stems(fine, [0.0018, 0.0012], grey * 0.8)])

    def cards(self, bench: Bench) -> list[Card]:
        out = [bench.card(f"plume{i}", self.plume(1.30, 0.36)) for i in range(2)]
        out += [bench.card(f"brush{i}", self.brush(0.40, 0.27), tilt(y=-68, z=i * 40)) for i in range(3)]
        out += [bench.card(f"side{i}", self.plume(0.95, 0.24, spread=1.0), tilt(x=-90)) for i in range(2)]
        out += [bench.card(f"spray{i}", self.plume(0.52, 0.15, 0.04, 0.7)) for i in range(3)]
        out += [bench.card("spire", self.spire(1.25, 0.24)), bench.card("bare", self.bare(0.85))]
        return out


# Broadleaves: twigs in clumps, leaf by leaf


def evened(shapes: list[Solid], level: float = 0.6) -> list[Solid]:
    """Brings photographed leaves closer to one another, so that tints decide how light they are: their mean becomes grey at one."""
    tones = np.stack([tone(s.uv, s.f, s.photo) for s in shapes])
    common = tones.mean(0)
    return [Solid(s.p, s.f, s.colour / (c**level * common ** (1 - level)), s.uv, s.photo) for s, c in zip(shapes, tones)]


class Broadleaf:
    """`leaf` and `clump` are the length of a leaf and the radius of a tuft of twigs in metres; colours are what leaves come out as."""

    def __init__(self, rng, shapes: list[Solid], old, young, wood, leaf: float, clump: float, close: float = 0.55, rise: float = 1.0):
        self.rng, self.shapes = rng, evened(shapes)
        self.old, self.young, self.wood = np.asarray(old), np.asarray(young), np.asarray(wood)
        self.leaf, self.clump, self.close, self.rise = leaf, clump, close, rise

    def _dress(self, main, side, rows: bool = False) -> list[Solid]:
        def colour(s, which, rng):
            # Leaves at the tips are younger; every one has its own shade, and some hang on from last year.
            t = np.clip(0.75 * s**2 + rng.normal(0.05, 0.22, len(s)), 0, 1)
            c = blend(self.old, self.young, t) * rng.uniform(0.70, 1.25, (len(s), 1))
            return c * np.where(rng.random(len(s)) < 0.012, 1.0, 0.0)[:, None] * [2.2, 1.3, 0.8] + c * np.where(rng.random(len(s)) < 0.012, 0.6, 1.0)[:, None]

        size = lambda s, rng: self.leaf * rng.uniform(0.62, 1.12, len(s)) * np.interp(s, [0, 0.7, 1], [0.95, 1.0, 0.8])
        dress = lambda shoots, span: leaves(shoots, self.rng, self.shapes, self.leaf * self.close, size, colour, (68, 22), span, rows, self.rise)
        thick = 0.008 * self.clump
        return [dress(side, (0.12, 1.0)), dress(main, (0.45, 1.0)),
                fuse([stems(main, [thick, 0.35 * thick], self.wood), stems(side, [0.45 * thick, 0.25 * thick], self.wood * 0.9)])]

    def tuft(self, shoots: int, open_: float = 80) -> list[Solid]:
        """Twigs rising from the origin into a dome around z, `open_` degrees wide to each side."""
        r, n = self.rng, shoots
        z = 1 - (1 - np.cos(np.radians(open_))) * (np.arange(n) + 0.5) / n
        head = polar(np.arange(n) * GOLDEN + r.normal(0, 0.3, n), np.arcsin(z)) + r.normal(0, 0.10, (n, 3))
        main = curve(np.zeros((n, 3)), head, self.clump * r.uniform(0.72, 1.08, n) * (0.82 + 0.18 * z), (0, 0, 0.12), 0.04, r)
        side = side_shoots(main, r, self.clump * 0.13, (0.25, 0.97), lambda s, g: self.clump * np.interp(s, [0, 0.5, 1], [0.30, 0.42, 0.22]) * g.uniform(0.6, 1.2, len(s)),
                           lambda s: 52 - 14 * s, 0.9, forward=0.3, lift=0.25, sway=0.05)[0]
        return self._dress(main, side)

    def twig(self, length: float) -> list[Solid]:
        """One flat twig along x, from above."""
        r = self.rng
        main = curve([0, 0, 0], [1, 0, 0.05], length, (0, r.normal(0, 0.10), 0.05), 0.03, r)
        side = side_shoots(main, r, length * 0.14, (0.18, 0.9), lambda s, g: length * np.interp(s, [0, 0.4, 1], [0.35, 0.45, 0.2]) * g.uniform(0.6, 1.2, len(s)),
                           lambda s: 50 - 10 * s, 0.25, forward=0.3, sway=0.05)[0]
        return self._dress(main, side, True)

    def cards(self, bench: Bench, shoots: int = 13) -> list[Card]:
        """`top` tufts from their outer end, `side` tufts standing on the origin, and `spray` twigs lying along x."""
        out = [bench.card(f"top{i}", self.tuft(shoots)) for i in range(2)]
        out += [bench.card("top2", self.tuft(shoots), tilt(x=-38))]
        out += [bench.card(f"side{i}", self.tuft(shoots - 2, 72), tilt(x=-90, y=60 * i)) for i in range(3)]
        out += [bench.card(f"spray{i}", self.twig(self.clump * (1.15, 0.95, 1.05)[i])) for i in range(3)]
        return out


# Black pine: stiff needles in brushes at the ends of shoots that turn up


class Pine:
    DARK, MID, TIP = np.array([0.030, 0.056, 0.024]), np.array([0.056, 0.092, 0.034]), np.array([0.110, 0.150, 0.050])
    WOOD = np.array([0.105, 0.072, 0.048])

    def __init__(self, rng, needle: float = 0.088):
        self.rng, self.needle = rng, needle

    def _dress(self, limbs, ends) -> list[Solid]:
        def colour(s, which, rng):
            age = np.random.default_rng(3).normal(0, 0.15, which.max() + 1)[which]
            t = np.clip(0.10 + 0.75 * s + age + rng.normal(0, 0.10, len(s)), 0, 1)
            c = np.where((t < 0.6)[:, None], blend(self.DARK, self.MID, t / 0.6), blend(self.MID, self.TIP, np.clip((t - 0.6) / 0.4, 0, 1)))
            return c * rng.uniform(0.75, 1.2, (len(s), 1))

        size = lambda s: self.needle * np.interp(s, [0, 0.7, 1], [0.9, 1.0, 0.72])
        return [needles(ends, self.rng, 1150, size, 0.0019, (72, 30), 0.12, colour, (0.12, 1.0)), stems(limbs, [0.0065, 0.0040], self.WOOD), stems(ends, [0.0042, 0.0034], self.WOOD * 1.2)]

    def _ends(self, limbs, spacing: float, first: float):
        """This and last year's shoots: along the limbs and at their tips, all bending upwards."""
        r = self.rng
        side = side_shoots(limbs, r, spacing, (first, 0.97), lambda s, g: 0.115 * g.uniform(0.75, 1.25, len(s)), lambda s: 62 - 15 * s, 0.7, forward=0.1, lift=0.9, sway=0.03)[0]
        tips = limbs[:, -1]
        return np.concatenate([side, curve(tips, limbs[:, -1] - limbs[:, -2], 0.13, (0, 0, 0.8), 0.02, r)])

    def tuft(self, limbs: int, reach: float = 0.34) -> list[Solid]:
        """The end of a bough: limbs spread flat from the origin."""
        r = self.rng
        rise = np.radians(np.linspace(62, 6, limbs))
        head = polar(np.arange(limbs) * GOLDEN + r.normal(0, 0.25, limbs), rise)
        main = curve(np.zeros((limbs, 3)), head, reach * np.interp(np.degrees(rise), [0, 60], [1.0, 0.55]) * r.uniform(0.8, 1.1, limbs), (0, 0, 0.18), 0.05, r)
        return self._dress(main, self._ends(main, 0.062, 0.35))

    def twig(self, length: float) -> list[Solid]:
        r = self.rng
        main = curve([0, 0, 0], [1, 0, 0.05], length, (0, r.normal(0, 0.12), 0.12), 0.04, r)
        side = side_shoots(main, r, length * 0.2, (0.3, 0.85), lambda s, g: length * 0.38 * g.uniform(0.7, 1.2, len(s)), lambda s: 48 + 0 * s, 0.2, forward=0.2, lift=0.2, sway=0.04)[0]
        limbs = np.concatenate([main, side])
        return self._dress(limbs, self._ends(limbs, 0.075, 0.45))

    def cards(self, bench: Bench) -> list[Card]:
        out = [bench.card(f"top{i}", self.tuft(14)) for i in range(2)] + [bench.card("top2", self.tuft(14), tilt(x=-40))]
        out += [bench.card(f"side{i}", self.tuft(12), tilt(x=-90, y=50 * i)) for i in range(3)]
        out += [bench.card(f"spray{i}", self.twig(0.42 + 0.05 * i), tilt(x=-30 * i)) for i in range(3)]
        return out


# Clipped azalea: rosettes of small leaves, as dense as a carpet


class Carpet(Broadleaf):
    """`clump` is the radius of a round piece of it, which is arched like the shrub it lies on."""

    ARCH = 0.45  # metres, the shrub's radius

    def piece(self, spacing: float, tall: float) -> list[Solid]:
        r = self.rng
        n = int((self.clump / spacing) ** 2 * np.pi)
        a, d = np.arange(n) * GOLDEN, self.clump * np.sqrt((np.arange(n) + 0.5) / n)
        foot = np.stack([d * np.cos(a), d * np.sin(a), -tall - d**2 / (2 * self.ARCH)], 1) + r.normal(0, 0.3 * spacing, (n, 3)) * [1, 1, 0]
        # Outer shoots lean outwards.
        head = UP + foot * [1, 1, 0] / self.clump * 0.35 + r.normal(0, 0.16, (n, 3))
        shoots = curve(foot, head, tall * r.uniform(0.72, 1.12, n), sway=0.04, rng=r)
        return self._dress(shoots, side_shoots(shoots, r, tall * 0.35, (0.35, 0.9), lambda s, g: tall * 0.4 * g.uniform(0.6, 1.2, len(s)), lambda s: 45 + 0 * s, 0.9, lift=0.3)[0])

    def cards(self, bench: Bench) -> list[Card]:
        """`top` pieces from above, `side` pieces from the side with their highest leaves around y = 0, and `fill` without a gap."""
        piece = lambda: self.piece(self.leaf * 0.62, self.leaf * 2.0)
        out = [bench.card(f"top{i}", piece()) for i in range(3)]
        out += [bench.card(f"side{i}", piece(), tilt(x=-90, y=60 * i), y=(-self.clump**2 / (2 * self.ARCH) - self.leaf, self.leaf * 1.3)) for i in range(3)]
        h = self.clump * 0.62
        back = Solid(np.array([[-1, -1, 0], [1, -1, 0], [1, 1, 0], [-1, 1, 0]]) * 2.0 * self.clump - UP * self.leaf * 4.0, np.array([[0, 1, 2], [0, 2, 3]]), np.tile(self.old * 0.25, (4, 1)))
        return out + [bench.card("fill0", piece() + [back], x=(-h, h), y=(-h, h))]


# Ground cover. Everything grows along x in the picture.


class Cover:
    GREEN, FRESH, STRAW = np.array([0.058, 0.092, 0.024]), np.array([0.100, 0.145, 0.036]), np.array([0.330, 0.250, 0.125])
    FERN, FERN_TIP = np.array([0.034, 0.066, 0.020]), np.array([0.066, 0.110, 0.030])

    def __init__(self, rng, weeds: list[Solid]):
        self.rng, self.weeds = rng, evened(weeds, 0.8)

    def grass(self, wide: float, deep: float, count: int, long: tuple[float, float], broad: tuple[float, float], lean: float, dry: float, light: float = 1.0) -> Solid:
        """A strip of grass along y."""
        r = self.rng
        foot = np.stack([r.uniform(-deep / 2, deep / 2, count), r.uniform(-wide / 2, wide / 2, count), np.zeros(count)], 1)
        out = np.stack([r.normal(0, 1, count), foot[:, 1] / wide * 1.4 + r.normal(0, 0.8, count)], 1) * lean
        head = np.column_stack([out, np.ones(count)])
        # Shorter towards the ends, so that strips do not end like a hedge.
        size = r.uniform(*long, count) * np.sqrt(np.clip(1.08 - (2 * foot[:, 1] / wide) ** 2, 0.1, 1))
        old = (r.random(count) < dry)[:, None]
        body = np.where(old, self.STRAW * r.uniform(0.5, 1.1, (count, 1)), blend(self.GREEN, self.FRESH, r.uniform(0, 1, count)) * r.uniform(0.75, 1.2, (count, 1))) * light
        root = blend(body, self.STRAW * 0.7, np.where(old[:, 0], 0.0, 0.45))
        tip = np.where(r.random((count, 1)) < 0.25, blend(body, self.STRAW, np.full(count, 0.6)), body * 1.12)
        return blades(foot, head, size, r.uniform(*broad, count), r.uniform(0.05, 0.55, count) * min(lean * 3, 1), np.stack([root, body, tip], 1), r.uniform(-2.5, 2.5, count))

    def ears(self, wide: float, count: int, tall: float) -> Solid:
        """Stalks with loose seed heads."""
        r = self.rng
        foot = np.stack([r.uniform(-0.03, 0.03, count), r.uniform(-wide / 3, wide / 3, count), np.zeros(count)], 1)
        stalks = curve(foot, UP + r.normal(0, 0.12, (count, 3)), tall * r.uniform(0.8, 1.05, count), np.array([0.0, 0.0, -0.06]) + r.normal(0, 0.10, (count, 3)) * [1, 1, 0], rng=r)
        straw = self.STRAW * 0.8
        awns = side_shoots(stalks, r, 0.007, (0.76, 0.99), lambda s, g: 0.045 * g.uniform(0.5, 1.2, len(s)) * np.interp(s, [0.76, 0.85, 1], [0.8, 1, 0.4]), lambda s: 26 + 0 * s, 1.0, sway=0.04)[0]
        return fuse([stems(stalks, [0.0016, 0.0008], blend(self.FRESH, straw, 0.5)), stems(awns, [0.0010, 0.0014], straw * 1.15, 3)])

    def frond(self, long: float) -> list[Solid]:
        """A fern's leaf, twice feathered."""
        r = self.rng
        spine = curve([0, 0, 0], [1, 0, 0], long, (0, r.normal(0, 0.05), 0), 0.02, r)
        count = 19
        s = np.repeat(np.linspace(0.20, 0.985, count), 2)
        hand = np.tile([1.0, -1.0], count)
        root = np.interp(s, np.linspace(0, 1, KNOTS), spine[0, :, 1])
        at = np.stack([s * long, root, np.zeros(len(s))], 1)
        size = long * 0.27 * np.interp(s, [0.20, 0.34, 0.7, 1], [0.72, 1.0, 0.62, 0.06]) * r.uniform(0.92, 1.06, len(s))
        head = np.stack([np.interp(s, [0.2, 1], [0.12, 0.65]), hand, r.normal(0, 0.05, len(s))], 1)
        feathers = curve(at, head, size, np.stack([np.full(len(s), 0.18), 0 * s, -0.10 + 0 * s], 1), 0.01, r)
        colour = lambda s, which, rng: blend(self.FERN, self.FERN_TIP, np.clip(0.2 + 0.4 * s + 0.4 * which / len(at) + rng.normal(0, 0.12, len(s)), 0, 1))
        small = lambda s, rng: 0.0145 * long / 0.5 * np.interp(s, [0, 0.15, 0.7, 1], [0.8, 1.0, 0.7, 0.35]) * rng.uniform(0.9, 1.1, len(s))
        green = leaves(feathers, r, [oval(0.40)], 0.0028 * long / 0.5, small, colour, (70, 38), (0.02, 1.0), True, 6.0, 0.10, 0.1, 0.1)
        brown = np.array([0.16, 0.11, 0.05])
        return [green, stems(spine, [0.0024, 0.0007], brown), stems(feathers, [0.0009, 0.0004], blend(brown, self.FERN_TIP, 0.6))]

    def cards(self, studio: Studio) -> list[Card]:
        """`lawn`, `mat` (lawn from above), `meadow`, `frond` and `dock`."""
        fine, tall, wide = Bench(studio, 1600, 0.02), Bench(studio, 880, 0.05), Bench(studio, 1100, 0.02)
        up = tilt(y=90)  # what grew towards z now runs along x
        out = [fine.card(f"lawn{i}", self.grass(0.34, 0.06, 260, (0.045, 0.105), (0.0022, 0.0042), 0.42, 0.10, 1.2), up) for i in range(3)]
        mat = self.grass(0.40, 0.40, 900, (0.045, 0.095), (0.0024, 0.0045), 0.75, 0.10, 1.2)
        out.append(Bench(studio, 1000, 0.02).card("mat0", mat))
        high = lambda: self.grass(0.26, 0.10, 95, (0.24, 0.60), (0.0035, 0.0075), 0.20, 0.13)
        out += [tall.card("meadow0", [high(), self.ears(0.26, 5, 0.62)], up), tall.card("meadow1", high(), up), tall.card("meadow2", [high(), self.ears(0.26, 3, 0.62)], up)]
        out += [wide.card(f"frond{i}", self.frond(0.50)) for i in range(2)]
        for i, shape in enumerate(self.weeds[:4]):
            long = 0.17
            flat = Solid(shape.p * long + UP * (np.abs(shape.p[:, 1:2]) * 0.25 * long), shape.f, shape.colour * [0.056, 0.086, 0.026], shape.uv, shape.photo)
            out.append(fine.card(f"dock{i}", flat))
        return out
