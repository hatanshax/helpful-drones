"""What years outdoors do: runs of water, rust, mud from the road, moss."""

import numpy as np

from kit.art import colour
from kit.noise import cloud, speck

MUD, SOOT, ALGAE = "#6e6353", "#2c2a27", "#4a4f35"


def stain(c, i, code, share, rough=0.85, metal=0.0):
    """Another colour, thinly or thickly."""
    share = np.clip(share, 0, 1)
    c.rgb[i] += (colour(code) - c.rgb[i]) * share[:, None]
    c.rough[i] += (rough - c.rough[i]) * np.minimum(share * 1.4, 1)
    c.metal[i] += (metal - c.metal[i]) * np.minimum(share * 1.4, 1)


def runs(c, i, code=SOOT, width=0.03, long=0.7, amount=0.35, strength=0.35, seed=5, rough=0.8):
    """Streaks that water leaves on upright faces."""
    p = c.at[i] * np.array([1, 1, width / long], np.float32)
    v = cloud(p, width * 2.2, seed) * 0.65 + cloud(p, width * 0.7, seed + 1) * 0.35
    m = np.clip((v - (1 - amount) * 0.62) / 0.25, 0, 1) * np.clip(1 - np.abs(c.normal[i, 2]) * 1.3, 0, 1)
    stain(c, i, code, m * strength, rough)


def spatter(c, i, top, code=MUD, strength=0.75, fine=0.012, seed=8, foot=0.0, rough=0.92):
    """Mud thrown up from the road: dense at `foot`, gone at height `top`."""
    h = np.clip((c.at[i, 2] - foot) / max(top - foot, 1e-6), 0, 1)
    spots = speck(c.at[i], fine, seed)
    haze = cloud(c.at[i], 0.18, seed + 1) * 0.6 + cloud(c.at[i], 0.045, seed + 2) * 0.4
    m = np.clip((1 - h) ** 1.6 * (0.55 + 0.9 * haze) + np.clip(spots - 0.35 - 0.62 * h, 0, 1) * 1.4 * (1 - h), 0, 1)
    stain(c, i, code, m * strength, rough)


def rust(c, i, amount=0.3, size=0.05, seed=12, edge=0.5, code="#6b3a1e", bleed=0.35):
    """Rust from edges, crevices and at random, with a paler halo that has run into the paint."""
    v = 0.55 * cloud(c.at[i], size, seed) + 0.45 * cloud(c.at[i], size * 0.22, seed + 1)
    v = v + edge * np.maximum(c.map.edge[i] * 0.55, np.clip(c.map.nook[i], 0, 1) * 0.4)
    m = np.clip((v - (1 - amount * 0.72)) / 0.06, 0, 1)
    halo = np.clip((v - (1 - amount * 0.72) + 0.10) / 0.12, 0, 1)
    stain(c, i, "#9a6238", halo * bleed, 0.8)
    tone = 0.65 + 0.7 * speck(c.at[i], 0.004, seed + 2)
    c.rgb[i] += (colour(code) * tone[:, None] - c.rgb[i]) * m[:, None]
    c.rough[i] += (0.92 - c.rough[i]) * m
    c.metal[i] *= 1 - m
    c.high[i] += 0.0004 * m * (speck(c.at[i], 0.005, seed + 3) - 0.3)


def moss(c, i, amount=0.3, code=ALGAE, up=0.6, seed=21, strength=0.7):
    """Growth on what stays wet: tops, ledges, the foot of things."""
    v = 0.6 * cloud(c.at[i], 0.09, seed) + 0.4 * cloud(c.at[i], 0.02, seed + 1)
    v = v * (1 - up) + up * v * np.clip(c.normal[i, 2] * 1.2, 0, 1) + 0.12 * np.clip(c.map.nook[i], 0, 1)
    stain(c, i, code, np.clip((v - (1 - amount * 0.8)) / 0.2, 0, 1) * strength, 0.95)


def sheet(c, i, tone=0.60, rough=0.40, metal=0.72):
    """Large plain sheets of aluminium: even, a little dull, no marbling."""
    c.metal[i], c.rgb[i] = metal, tone * (1 + 0.10 * (c.mid[i, None] - 0.5))
    c.rough[i] = rough + 0.08 * (c.fine[i] - 0.5) + 0.06 * (c.big[i] - 0.5)


def film(c, i, code="#8d877c", amount=0.15, seed=31, rough=0.85, up=0.5):
    """An even coat of dust, thicker on what faces up."""
    v = 0.5 + 0.5 * cloud(c.at[i], 0.12, seed) + 0.25 * (cloud(c.at[i], 0.02, seed + 1) - 0.5)
    stain(c, i, code, amount * v * (1 - up + up * np.clip(c.normal[i, 2], 0, 1)), rough)
