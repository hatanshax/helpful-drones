"""Propulsion shared by the aircraft: folding two-blade propellers, motors, and the disc that stands in for turning blades."""

from dataclasses import dataclass

import numpy as np
from PIL import Image

from kit.art import CHARCOAL, ORANGE, WHITE
from kit.field import rod, turn
from kit.mesh import TAU, Mesh, lathe, loft, move, screw
from kit.model import around
from kit.paint import face

RADIUS = 0.2667
PITCH = 0.193  # advance per turn, m
INNER = 0.030  # where the disc begins
TIP, BAND = 0.2290, (0.2205, 0.2250)  # the coloured end of a blade and the ring before it

# Radius, chord, thickness share, sweep of the quarter chord, droop.
STATIONS = np.array(
    [
        [0.031, 0.020, 0.34, 0.0000, 0.0000],
        [0.042, 0.027, 0.22, 0.0010, 0.0002],
        [0.058, 0.038, 0.155, 0.0030, 0.0006],
        [0.078, 0.0455, 0.13, 0.0048, 0.0011],
        [0.100, 0.0470, 0.12, 0.0052, 0.0017],
        [0.125, 0.0445, 0.112, 0.0045, 0.0024],
        [0.150, 0.0405, 0.105, 0.0030, 0.0031],
        [0.175, 0.0360, 0.100, 0.0010, 0.0039],
        [0.200, 0.0312, 0.095, -0.0016, 0.0047],
        [0.222, 0.0265, 0.092, -0.0044, 0.0054],
        [0.240, 0.0222, 0.090, -0.0074, 0.0060],
        [0.253, 0.0178, 0.090, -0.0104, 0.0064],
        [0.261, 0.0130, 0.090, -0.0132, 0.0066],
        [0.2667, 0.0060, 0.090, -0.0162, 0.0066],
    ]
)


@dataclass(frozen=True)
class Drive:
    """Rotors evenly round a circle, the first `first` degrees from the nose; odd ones turn counter-clockwise."""

    count: int
    reach: float
    height: float
    first: float
    motor: float = 0.0305  # radius

    @property
    def spots(self):
        """Frames under the rotors: x outwards, z as in the vehicle."""
        return [a @ move(self.reach) for a in around(self.count, self.first)]

    @property
    def base(self):
        """Where the motors stand."""
        return self.height - 0.0475

    def nodes(self, model):
        """`rotor_i` turn, `disc_i` stay."""
        at = [(m @ [0, 0, self.height, 1])[:3] for m in self.spots]
        lead = model.node("rotor_1", at[1])
        _propeller(lead, at[1])
        plane = model.node("disc_1", at[1]).mesh("disc", "blade", _disc(at[1]), material="disc")
        for i in (0, *range(2, self.count)):
            model.again(f"rotor_{i}", lead, at[i], under=np.diag([1.0, 1 if i % 2 else -1, 1, 1]))
            model.again(f"disc_{i}", plane, at[i])
        model.pictures["disc.png"] = _blur

    def motors(self, assembly):
        """Outrunners and hubs for an assembly that stands at the `spots`."""
        base, top, r, z = self.base, self.height - 0.0132, self.motor, self.height
        assembly.mesh("motor base", "anodised", lathe([(r * 0.95, base), (r * 0.97, base + 0.0045), (r * 0.80, base + 0.0060)], 28), material="motor")
        assembly.mesh("motor coil", "copper", lathe([(r * 0.80, base + 0.0055), (r * 0.82, base + 0.0125)], 24), weight=0.8, material="motor")
        bell = [(r * 0.86, base + 0.0100), (r - 0.0012, base + 0.0100), (r, base + 0.0112), (r, top - 0.0045), (r - 0.0045, top - 0.0004), (r * 0.42, top + 0.0008), (r * 0.40, top + 0.0034), (0, top + 0.0034)]
        assembly.mesh("motor bell", "anodised", lathe(bell, 28, sharp=30), material="motor")
        # Round, so that nobody sees it stand still while the blades turn.
        lower = [(0.0135, z - 0.0085), (0.0135, z - 0.0066), (0.0295, z - 0.0062), (0.0295, z - 0.0046), (0.0085, z - 0.0046)]
        upper = [(0.0085, z + 0.0046), (0.0290, z + 0.0046), (0.0290, z + 0.0058), (0.0125, z + 0.0062)]
        assembly.mesh("prop clamp", "anodised", lathe([*lower, *upper], 24))
        assembly.mesh("prop nut", "amber", lathe([(0.0125, z + 0.0062), (0.0125, z + 0.0085), (0.0100, z + 0.0125), (0.0045, z + 0.0148), (0, z + 0.0150)], 16, sharp=50))

    def paint(self, c):
        """Blade tips, and the openings of the motor bells."""
        i, spot = c.on("blade"), self.spots[0]
        r = np.hypot(*(c.at[i, :2] - self.spots[1][:2, 3].astype(np.float32)).T)
        c.coat(i[r > TIP], "orange")
        c.coat(i[(r > BAND[0]) & (r < BAND[1])], "white")
        c.sockets("grip bolt", 0.0040)
        c.sectors(face("+z", 0, 0, self.height - 0.0132).under(spot), self.motor * 0.48, self.motor * 0.84, 9, 0.58, "motor bell")
        c.slots(c.on("motor bell"), self.motor, self.base + 0.0150, self.base + 0.0175, 18, 0.62, spot)


def _section(points=7):
    """A cambered aerofoil of chord one: stations from nose to tail, camber line, half thickness."""
    x = (1 - np.cos(np.linspace(0, np.pi, points))) / 2
    m, p = 0.045, 0.4
    camber = np.where(x < p, m / p**2 * (2 * p * x - x**2), m / (1 - p) ** 2 * (1 - 2 * p + 2 * p * x - x**2))
    half = 5 * (0.2969 * np.sqrt(x) - 0.1260 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1036 * x**4)
    return x, camber, half


def _blade():
    """One blade along +x that lifts when it moves towards +y, its hinge at x 0.021."""
    x, camber, half = _section()
    rings = []
    for r, chord, thick, sweep, droop in STATIONS:
        a = min(np.arctan2(PITCH, TAU * r), np.radians(24))
        low = np.stack([x[-2:0:-1], (camber - half * thick)[-2:0:-1]], 1)
        s = np.r_[low, np.stack([x, camber + half * thick], 1)]
        ahead, up = (0.27 - s[:, 0]) * chord + sweep, s[:, 1] * chord
        y, z = ahead * np.cos(a) - up * np.sin(a), ahead * np.sin(a) + up * np.cos(a)
        rings.append(np.stack([np.full(len(s), r), y, z + droop], 1))
    skin = loft(rings, start=False, limit=75, bend=80)
    span = skin.v[skin.t]
    skin.grain = np.stack([span[..., 0], span[..., 1]], 2)
    return skin


def _propeller(node, at):
    """Both blades of a counter-clockwise propeller, each with an eye round its hinge bolt."""
    pair = node.many(move(*at), move(*at) @ turn("z", 180))
    pair.mesh("blade", "blade", _blade(), weight=1.1)
    eye = rod(0.0088, 0.0040, r=0.0012).at(0.021, 0, 0)
    neck = rod(0.0062, 0.010, "x", 0.002).at(0.0275, 0.0008, 0.0006)
    pair.solid("grip", "blade", eye.join(neck, 0.010), 130, step=0.0009, reach=0.06)
    pair.mesh("grip bolt", "steel", screw(0.0040, 0.0030), move(0.021, 0, 0.0062))


def _disc(centre):
    """A flat ring: u once round from the nose, v from the axis to the tip."""
    n = 48
    a = np.arange(n + 1) * TAU / n
    v = np.concatenate([np.stack([centre[0] + r * np.cos(a), centre[1] + r * np.sin(a), np.full(n + 1, centre[2])], 1) for r in (INNER, RADIUS)])
    j = np.arange(n)
    t = np.concatenate([np.stack([j, j + n + 1, j + n + 2], 1), np.stack([j, j + n + 2, j + 1], 1)])
    uv = np.concatenate([np.stack([a / TAU, np.full(n + 1, r / RADIUS)], 1) for r in (INNER, RADIUS)])
    up = np.broadcast_to([0, 0, 1.0], (len(t), 3, 3)).copy()
    return Mesh(v, t, up, uv[t], np.zeros(len(t), int), uv[t])


def _blur(width=512, height=256):
    """What an eye makes of the blades at speed: as opaque as the share of the circle they cover, with two faint ghosts."""
    r = (np.arange(height) + 0.5) / height * RADIUS
    cover = np.interp(r, STATIONS[:, 0], STATIONS[:, 1]) * 2 / (TAU * np.maximum(r, 0.02))
    cover = cover * np.clip((RADIUS - r) / 0.004, 0, 1)
    ghost = 1 + 0.45 * np.cos(2 * TAU * (np.arange(width) + 0.5) / width)
    alpha = np.clip(1.9 * cover[:, None] * ghost, 0, 0.6)
    code = np.where(r > TIP, ORANGE, np.where((r > BAND[0]) & (r < BAND[1]), WHITE, CHARCOAL))
    rgb = np.array([[int(c[k : k + 2], 16) for k in (1, 3, 5)] for c in code])
    rgba = np.concatenate([np.repeat(rgb[:, None], width, 1), alpha[..., None] * 255], 2)
    return Image.fromarray(rgba.round().astype(np.uint8), "RGBA")
