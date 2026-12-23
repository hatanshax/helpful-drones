"""Bought-in parts that several vehicles carry: lenses, lamps, antennas. All look or point along their own z."""

import numpy as np

from kit import art
from kit.mesh import box, curve, lathe, move, tube
from kit.paint import Frame, disc, face


def eye():
    """A small machine-vision lens."""
    return lathe([(0.0082, -0.0040), (0.0082, 0.0020), (0.0070, 0.0028), (0.0058, 0.0028), (0.0050, 0.0005), (0, 0.0013)], 18, sharp=30)


def optic(node, name, r, *poses, back=0.018, glass="lens", barrel="black", sides=32):
    """A camera lens of radius `r` in its barrel, whose rim lies at z = 0."""
    rim = [(1.25 * r, -back), (1.25 * r, -0.0066), (1.31 * r, -0.0056), (1.31 * r, -0.0014), (1.25 * r, 0), (1.14 * r, 0), (1.03 * r, -0.0068), (0.98 * r, -0.0084)]
    node.mesh(f"{name} barrel", barrel, lathe(rim, sides, sharp=25), *poses, weight=1.4)
    node.mesh(f"{name} glass", glass, lathe([(r, -0.0084), (0.86 * r, -0.0068), (0.46 * r, -0.0048), (0, -0.0042)], sides - 4, sharp=60), *poses, weight=1.5)


def coated(c, name, r, **tint):
    """Coloured reflections on an `optic`."""
    c.glass(face("+z").under(c.pose(f"{name} glass")), r, f"{name} glass", **tint)


def lamp(node, *poses, long=0.0575, fins=2):
    """A finned search light whose rim lies at z = 0."""
    pod = [(0, -long), (0.0165, -long)]
    for k in range(fins):
        z = 0.0010 - long + 0.0100 * k
        pod += [(0.0215, z), (0.0215, z + 0.0050), (0.0178, z + 0.0050), (0.0178, z + 0.0100)]
    pod += [(0.0225, 0.0110 * fins - long), (0.0225, -0.0085), (0.0236, -0.0075), (0.0236, -0.0010), (0.0226, 0), (0.0208, 0)]
    node.mesh("lamp pod", "charcoal", lathe(pod, 24, sharp=30), *poses, weight=1.1)
    node.mesh("lamp dish", "mirror", lathe([(0.0208, 0), (0.0205, -0.0030), (0.0165, -0.0125), (0.0095, -0.0195), (0.0070, -0.0203)], 28, sharp=60), *poses)
    node.mesh("lamp chip", "white light", lathe([(0.0072, -0.0203), (0.0060, -0.0175), (0.0030, -0.0157), (0, -0.0153)], 18, sharp=60), *poses, material="light_lamp")


def mushroom(assembly, foot, stem, lead=True):
    """A satellite antenna on a stem of a given length, standing at height `foot`."""
    z, top = foot, foot + 0.0195 + stem
    assembly.mesh("mast foot", "charcoal", lathe([(0.0170, z), (0.0170, z + 0.0085), (0.0150, z + 0.0110), (0.0085, z + 0.0135), (0.0085, z + 0.0190), (0.0052, z + 0.0190)], 22, sharp=30))
    assembly.mesh("mast", "carbon", lathe([(0.0052, z + 0.015), (0.0052, top + 0.004)], 14))
    cap = [(0.0052, 0), (0.0200, 0.0010), (0.0330, 0.0050), (0.0360, 0.0090), (0.0360, 0.0130), (0.0335, 0.0185), (0.0260, 0.0230), (0.0140, 0.0253), (0, 0.0260)]
    assembly.mesh("mushroom", "white", lathe([(r, h + top) for r, h in cap], 30, sharp=42), weight=1.2)
    if lead:
        way = [(0.0052, 0, top - 0.004), (0.0085, 0.001, top - 0.35 * stem), (0.0072, -0.001, z + 0.032), (0.0110, 0, z + 0.012), (0.0135, 0, z + 0.004)]
        assembly.mesh("mast lead", "cable", tube(curve(way, 14), 0.0016, 6))


def engraved(c):
    """Rim and maker's mark on the antennas' caps."""
    top = face("+z").under(c.pose("mushroom"))
    c.outline(top, disc(0.0285), (0.03, 0.03), "mushroom", width=0.0008, depth=0.0005, near=1)
    c.print(art.words("GNSS  L1 / L2 / L5", 0.0034, "#8d8f90", track=0.1), Frame(top.at - np.array(top.up) * 0.0120, top.right, top.up), "mushroom", near=1, worn=0)
    c.print(art.logo(0.0062, "#77797b"), top, "mushroom", near=1, worn=0)


def scanner(node, *poses, r=0.043, h=0.040):
    """A laser scanner that sees all round, standing on z = 0."""
    node.mesh("scanner foot", "anodised", lathe([(0, 0), (r, 0), (r, 0.0072), (0.965 * r, 0.0085)], 36, sharp=30), *poses)
    node.mesh("scanner window", "visor", lathe([(0.965 * r, 0.0085), (0.965 * r, h - 0.0085)], 36), *poses)
    node.mesh("scanner cap", "anodised", lathe([(0.965 * r, h - 0.0085), (r, h - 0.0072), (r, h - 0.0024), (0.94 * r, h), (0, h)], 36, sharp=30), *poses)


def beacon(node, pose, r=0.0125, h=0.0120):
    """A flashing light under a red dome; returns its middle."""
    node.mesh("beacon foot", "charcoal", lathe([(1.29 * r, -0.004), (1.29 * r, 0.0030), (1.17 * r, 0.0042), (0.98 * r, 0.0042)], 26, sharp=30), pose)
    dome = [(r, 0), (0.97 * r, 0.51 * h), (0.78 * r, 0.81 * h), (0.39 * r, 0.975 * h), (0, h)]
    node.mesh("beacon", "red light", lathe([(x, 0.0040 + z) for x, z in dome], 24, sharp=60), pose, material="light_nav")
    return (pose @ [0, 0, 0.004 + 0.6 * h, 1])[:3]


def aerial(node, length, *poses):
    """A whip on a spring foot; `length` is all of it."""
    node.mesh("whip foot", "steel", lathe([(0.0095, 0), (0.0095, 0.0040), (0.0062, 0.0060), (0.0062, 0.0240), (0.0050, 0.0260)], 16, sharp=30), *poses)
    node.mesh("whip", "black", whip(length - 0.020), *[p @ move(z=0.0200) for p in poses])


def whip(length=0.112):
    """A rubber-clad rod antenna."""
    return lathe([(0, 0), (0.0068, 0), (0.0075, 0.0015), (0.0075, 0.0120), (0.0060, 0.0145), (0.0048, 0.0190), (0.0046, length - 0.004), (0.0036, length - 0.001), (0, length)], 14, sharp=30)


def pane(width, height, thick=0.0016):
    """The window of a position light, standing upright and facing x."""
    return box(thick, width, height, min(0.0006, thick * 0.4))
