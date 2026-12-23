"""Four piles of fish crates as they stand on every quay, within 1.20 x 0.90 x 0.80."""

import numpy as np

import age
from kit import art
from kit.mesh import box, fillet, loft, move, sheet
from kit.model import Model, turn
from kit.noise import cloud
from kit.paint import Frame

SIZE = 1024
HEIGHT, PITCH = 0.196, 0.191
INK = {"blue": "#eef0ec", "yellow": "#1f3f78", "grey": "#1f3f78", "orange": "#f2f1ec"}
PILES = {(-0.300, -0.225): ("blue", "blue", "yellow", "blue"), (0.300, -0.225): ("yellow", "blue", "orange"), (-0.300, 0.225): ("blue", "yellow", "blue", "yellow"), (0.300, 0.225): ("grey", "blue", "yellow")}


def crate(full=True):
    """0.60 x 0.40. One that carries another needs no more than a dark mouth."""
    ring = lambda x, y, z: [(a, b, z) for a, b in fillet([(-x, -y), (x, -y), (x, y), (-x, y)], 0.028, 1)]
    rows = [ring(0.270, 0.170, 0.0), ring(0.284, 0.184, HEIGHT - 0.034), ring(0.299, 0.199, HEIGHT - 0.030), ring(0.300, 0.200, HEIGHT)]
    rows += [ring(0.288, 0.188, HEIGHT), *([ring(0.270, 0.170, 0.026), ring(0.258, 0.158, 0.012)] if full else [ring(0.280, 0.180, HEIGHT - 0.030)])]
    return loft(rows, limit=35)


def build():
    m = Model("fish_crates")
    n = m.node("fish_crates")
    rng = np.random.default_rng(4)
    under, top = {}, {}
    for (x, y), pile in PILES.items():
        for k, tone in enumerate(pile):
            pose = move(x + rng.uniform(-0.005, 0.005), y + rng.uniform(-0.012, 0.012), PITCH * k) @ turn("z", rng.uniform(-1.2, 1.2) + (180 if k % 2 else 0))
            (top if k == len(pile) - 1 else under).setdefault(tone, []).append(pose)
    for tone, poses in under.items():
        n.mesh(f"crate {tone}", tone, crate(False), *poses, alone=True)
    for tone, poses in top.items():
        n.mesh(f"top {tone}", tone, crate(), *poses, alone=True)
    # An ice box of white foam in one, a net in another.
    x, y, z = 0.300, 0.225, PITCH * 2
    n.mesh("foam", "cloth", box(0.480, 0.310, 0.150, 0.012), move(x, y, z + 0.100) @ turn("z", 2))
    n.mesh("foam lid", "cloth", box(0.505, 0.335, 0.034, 0.010), move(x + 0.004, y - 0.004, z + 0.191) @ turn("z", -5))
    n.mesh("net", "cloth", heap(0.250, 0.150, 0.055, 0.115, 9), move(-0.300, -0.225, PITCH * 3))
    return [m]


def heap(x, y, low, high, count, seed=7):
    """Twine thrown down within a rectangle."""
    a, b = np.meshgrid(np.linspace(-1, 1, count), np.linspace(-1, 1, count))
    q = np.stack([a.ravel() * x, b.ravel() * y, 0 * a.ravel()], 1).astype(np.float32)
    lump = (0.65 * cloud(q, 0.16, seed) + 0.35 * cloud(q, 0.06, seed + 1)).reshape(count, count)
    arch = np.clip(1 - np.abs(a) ** 3, 0, 1) * np.clip(1 - np.abs(b) ** 3, 0, 1)
    return sheet(np.stack([a * x, b * y, low + arch ** 0.6 * (0.3 + 0.7 * lump) * high], 2), a * x * 1.2, b * y * 1.2, limit=80)


def paint(c):
    for p in c.parts:
        if p.name.startswith(("crate ", "top ")):
            livery(c, p.name, INK[p.kind])
    twine(c, "net", "#1f5d4c", 0.028)
    i = c.on("foam", "foam lid")
    age.stain(c, i, "#e9eae7", np.ones(len(i), np.float32), 0.85)
    c.print(art.words("鮮魚", 0.050, "#1b56a8", "tx"), Frame((0.304, 0.221, PITCH * 2 + 0.208), (-1, 0, 0), (0, -1, 0)).roll(-5), "foam lid", near=0.02, worn=0.2)
    c.weather(0.6)
    age.stain(c, i, "#8a8672", 0.35 * cloud(c.at[i], 0.05, 63) ** 2, 0.9)


def livery(c, name, ink):
    """Ribs, handholds, the name of the fishermen's cooperative, and years of use, in the crate's own frame."""
    i = c.on(name)
    back = np.linalg.inv(c.pose(name)).astype(np.float32)
    p, m = c.at[i] @ back[:3, :3].T + back[:3, 3], c.normal[i] @ back[:3, :3].T
    long = np.abs(m[:, 1]) > np.abs(m[:, 0])
    along, side = np.where(long, p[:, 0], p[:, 1]), np.abs(m[:, 2]) < 0.5
    wall = side & (p[:, 2] < HEIGHT - 0.040)
    rib = np.abs(along / 0.044 - np.round(along / 0.044)) * 0.044
    plain = np.maximum(np.abs(along) - np.where(long, 0.150, 0.085), np.abs(p[:, 2] - 0.085) - 0.036)
    raised = np.where(wall, 0.0030 * np.clip((0.0065 - rib) / 0.003, 0, 1), 0)
    c.high[i] += np.where(wall & (plain < 0), 0.0030 * np.clip(-plain / 0.003, 0, 1), raised).astype(np.float32)
    grip = np.maximum(np.abs(along) - 0.052, np.abs(p[:, 2] - 0.140) - 0.013)
    c.pierce(i, np.where(~long & side, c._step(grip), 0), 0.006)
    # Bleached by the sun, scratched along the rims, slime and mud low down.
    grey = c.rgb[i].mean(1, keepdims=True)
    faded = (0.10 + 0.28 * cloud(c.at[i], 0.20, 61))[:, None]
    c.rgb[i] = c.rgb[i] * (1 - faded) + (0.35 * grey + 0.32) * faded
    scratch = np.clip((cloud(np.stack([along * 0.10, p[:, 2], 0 * along], 1), 0.004, 60) - 0.80) / 0.06, 0, 1)
    age.stain(c, i, "#d8d6cc", scratch * side * 0.35 * np.clip(cloud(c.at[i], 0.16, 59) * 2 - 0.8, 0, 1), 0.8)
    if not name.startswith("top") and name != "gear crate":
        c.rgb[i[(m[:, 2] > 0.5) & (p[:, 2] < HEIGHT - 0.01)]] *= 0.06
    inside = (np.sign(np.where(long, p[:, 1] * m[:, 1], p[:, 0] * m[:, 0])) < 0) | (m[:, 2] > 0.5)
    age.stain(c, i, "#4e4a3c", np.clip(1 - p[:, 2] / np.where(inside, 0.10, 0.06), 0, 1) * (0.25 + 0.5 * cloud(c.at[i], 0.03, 62)), 0.85)
    for s in (1, -1):
        c.print(art.words("水無瀬漁協", 0.036, ink, "tx", 0.05), Frame((0, s * 0.178, 0.085), (-s, 0, 0), (0, 0, 1)).under(c.pose(name)), name, near=0.014, worn=0.22)


def twine(c, name, code, pitch):
    """A heaped net: lit knots over dark gaps."""
    i = c.on(name)
    u, v = c.grain[i, 0] / pitch, c.grain[i, 1] / pitch
    a, b = (u + v) + 0.35 * np.sin(v * 1.7), (u - v) + 0.35 * np.sin(u * 1.3)
    gap = np.minimum(np.abs(a - np.round(a)), np.abs(b - np.round(b)))
    line = np.clip((0.22 - gap) / 0.12, 0, 1)
    age.stain(c, i, code, np.ones(len(i), np.float32), 0.9)
    c.rgb[i] *= (0.30 + 0.9 * line + 0.35 * cloud(c.at[i], 0.05, 9))[:, None]
    c.high[i] += (0.10 * pitch * line).astype(np.float32)
