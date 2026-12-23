"""Puts cards onto branches and works out how light reaches them."""
from __future__ import annotations

import numpy as np

from atlas import Card
from geometry import Mesh, across, dot, join, tangents, unit

UP = np.array([0, 0, 1.0])


def bow(start, heading, length: float, sag: float = 0.0, rise: float = 0.0, knots: int = 9) -> np.ndarray:
    """A branch: leaves `start` along `heading`, hangs through by `sag` and turns up by `rise` at its end (shares of the length)."""
    s = np.linspace(0, 1, knots)[:, None]
    return np.asarray(start) + (unit(heading) * s + UP * (rise * s**3 - sag * 4 * s * (1 - s))) * length


def follow(path: np.ndarray, s) -> np.ndarray:
    x = np.clip(np.atleast_1d(s), 0, 1) * (len(path) - 1)
    i = np.minimum(x.astype(int), len(path) - 2)
    return path[i] + (path[i + 1] - path[i]) * (x - i)[:, None]


class Crown:
    def __init__(self, cards: list[Card]):
        self.cards = {c.name: c for c in cards}
        self.parts: list[Mesh] = []
        self.groups: list[int] = []
        self.clumps = 0

    def kinds(self, name: str) -> int:
        """How many pictures of a sort there are: plume0, plume1, …"""
        return sum(key.rstrip("0123456789") == name for key in self.cards)

    def pick(self, name: str, n: int) -> Card:
        return self.cards[f"{name}{n % self.kinds(name)}"]

    @property
    def triangles(self) -> int:
        return sum(m.triangles for m in self.parts)

    def clump(self) -> None:
        """What follows hangs together and takes light as one tuft."""
        self.clumps += 1

    def _add(self, p, own, along, uv, faces, flex, phase, tint):
        n = len(p)
        data = np.empty((n, 4))
        data[:] = [1, 0, phase, tint]
        data[:, 1] = flex
        self.parts.append(Mesh(p, np.broadcast_to(own, (n, 3)), np.broadcast_to(along, (n, 3)), uv, data, np.asarray(faces)))
        self.groups.append(self.clumps)

    def ribbon(self, card: Card, path: np.ndarray, flat, segments: int, scale: float, fold: float = 0.0, flex=(0.2, 1.0), phase=0.0,
               tint=0.5, wide: float = 1.0, mirror: bool = False, foot: float = 0.0):
        """A twig laid along `path`. `flat` is the direction its flat side faces; with `fold` its edges hang down like a roof."""
        a, b = card.span()
        a = a + (b - a) * foot
        x = np.linspace(a, b, segments + 1)
        edge = card.ribbon(x) * [[1.0, 1.0]]
        length = np.linalg.norm(np.diff(path, axis=0), axis=1).sum()
        s = np.clip((x - a) * scale / length, 0, 1)
        centre = follow(path, s)
        t = unit(follow(path, s + 0.02) - follow(path, s - 0.02))
        side = unit(np.cross(np.broadcast_to(flat, t.shape), t)) * (-1 if mirror else 1)
        own = unit(np.cross(t, side)) * (-1 if mirror else 1)
        rows = [edge[:, 0], np.zeros(len(x)), edge[:, 1]] if fold else [edge[:, 0], edge[:, 1]]
        y = np.stack(rows, 1)
        p = centre[:, None] + side[:, None] * (y * scale * wide)[..., None] - own[:, None] * (np.abs(y) * scale * fold)[..., None]
        uv = card.uv(np.stack(np.broadcast_arrays(x[:, None], y), -1))
        k = y.shape[1]
        at = np.arange(len(x) * k).reshape(len(x), k)
        q = np.stack([at[:-1, :-1], at[1:, :-1], at[1:, 1:], at[:-1, 1:]], -1).reshape(-1, 4)
        faces = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
        bend = flex[0] + (flex[1] - flex[0]) * s
        self._add(p.reshape(-1, 3), np.repeat(own, k, 0), np.repeat(t, k, 0), uv.reshape(-1, 2), faces, np.repeat(bend, k), phase, tint)

    def patch(self, card: Card, centre, facing, up, scale: float, corners: int = 6, dome: float = 0.0, flex: float = 1.0, phase=0.0, tint=0.5, spin: float = 0.0):
        """A twig seen from its end, facing `facing`; `dome` lifts its middle towards the viewer."""
        facing = unit(facing)
        up = across(facing, np.asarray(up, float))
        right = np.cross(up, facing)
        c, s = np.cos(spin), np.sin(spin)
        right, up = right * c + up * s, up * c - right * s
        q = card.polygon(corners)
        if dome:
            q = np.concatenate([q, [q.mean(0)]])
            faces = [[i, (i + 1) % corners, corners] for i in range(corners)]
        else:
            faces = [[0, i, i + 1] for i in range(1, corners - 1)]
        p = np.asarray(centre) + (right * q[:, :1] + up * q[:, 1:]) * scale
        if dome:
            p[-1] += facing * dome * scale
        self._add(p, facing, right, card.uv(q), faces, flex, phase, tint)

    def sheet(self, card: Card, points, places, facing, along, phase=0.0, tint=0.5):
        """A flat piece with the corners `points` that shows the card at `places` (metres in it)."""
        fan = [[0, i, i + 1] for i in range(1, len(points) - 1)]
        self._add(np.asarray(points, float), unit(facing), unit(along), card.uv(np.asarray(places)), fan, 0.0, phase, tint)

    def finish(self, outward, weights=(0.35, 0.45, 0.55), lift: float = 0.0, contrast: float = 0.55) -> Mesh:
        """All cards as one mesh. Normals mix the card's own, the way out of its clump and `outward(points)`, the way out of the crown.
        `data[:, 0]` holds how each clump shades itself: up to `contrast` darker below and behind, a little lighter on its outer top."""
        mesh = join(self.parts)
        group = np.repeat(np.unique(self.groups, return_inverse=True)[1], [len(m.p) for m in self.parts])
        count = np.bincount(group)
        mean = lambda v: np.stack([np.bincount(group, v[:, i]) for i in range(3)], 1) / count[:, None]
        heart = mean(mesh.p)
        arm = mesh.p - heart[group]
        size = np.sqrt(np.bincount(group, (arm**2).sum(1)) / count) * 1.25
        out = unit(outward(mesh.p))
        lit = unit(mean(out) * 0.6 + UP)
        height = np.clip((arm * lit[group]).sum(1) / np.maximum(size[group], 1e-3), -1, 1)
        height = height * (1.5 - 0.5 * height**2)
        # The clump's middle lies a little deeper than its points on average, so that tufts look outwards.
        clump = unit(arm + lit[group] * 0.35 * size[group, None])
        own = unit(mesh.n)
        own = own * np.where(dot(own, out + clump) < 0, -1.0, 1.0)
        mesh.n = unit(own * weights[0] + clump * weights[1] + out * weights[2] + UP * lift)
        mesh.data[:, 0] = 1 + contrast * np.where(height < 0, height, 0.45 * height)
        return mesh


class Shade:
    """How much of the sky a leaf sees through the leaves around it, from a grid of leaf area."""

    def __init__(self, leaves: Mesh, area: float, cell: float, stand: tuple[float, float, float] | None = None):
        """`area` is how many square metres of leaves the plant has: cards overlap more than leaves do, so theirs is scaled to it.
        `stand` describes the wood around: loss per metre of depth below the crown's top, that top and the crown's foot."""
        self.cell = cell
        a, b, c = (leaves.p[leaves.f[:, i]] for i in range(3))
        size = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
        size *= area / size.sum()
        self.lo = leaves.p.min(0) - 2 * cell
        self.shape = np.ceil((leaves.p.max(0) + 2 * cell - self.lo) / cell).astype(int) + 1
        rng = np.random.default_rng(0)
        grid = np.zeros(self.shape)
        rounds = 24
        for _ in range(rounds):
            u, v = rng.random((2, len(a), 1))
            u, v = np.where(u + v > 1, 1 - u, u), np.where(u + v > 1, 1 - v, v)
            i = np.floor((a + (b - a) * u + (c - a) * v - self.lo) / cell).astype(int)
            np.add.at(grid, tuple(i.T), size / rounds)
        from scipy import ndimage

        self.grid = ndimage.gaussian_filter(grid / cell**3, 0.7) * 0.5  # leaves lie every way
        self.stand = stand

    def sky(self, p: np.ndarray, n: np.ndarray, ground: float = 0.25, rays: int = 32) -> np.ndarray:
        """Share of the light of an even sky that reaches points `p` with normals `n`; light from below counts as `ground`."""
        cell, stride = self.cell, self.cell * 1.3
        k = np.arange(rays) + 0.5
        z = 1 - 2 * k / rays
        a = k * np.pi * (3 - 5**0.5)
        flat = np.sqrt(1 - z**2)
        total, seen = np.zeros(len(p)), np.zeros(len(p))
        reach = float(np.linalg.norm(self.shape * cell))
        steps = np.arange(0.7 * cell, min(reach, 40 * cell), stride)
        for d in np.stack([flat * np.cos(a), flat * np.sin(a), z], 1):
            cos = np.maximum(n @ d, 0)
            use = np.flatnonzero(cos > 0.02)
            q = p[use, None] + d * steps[None, :, None]
            i = np.floor((q - self.lo) / cell).astype(int)
            ok = ((i >= 0) & (i < self.shape)).all(-1)
            i = np.where(ok[..., None], i, 0)
            depth = (self.grid[i[..., 0], i[..., 1], i[..., 2]] * ok).sum(1) * stride
            if self.stand:
                loss, top, foot = self.stand
                below = np.maximum(top - np.maximum(p[use, 2], foot), 0)
                depth = depth + loss * below / max(d[2], 0.25)
            total[use] += cos[use]
            seen[use] += cos[use] * np.exp(-depth) * (1.0 if d[2] > 0 else ground)
        return seen / np.maximum(total, 1e-6)
