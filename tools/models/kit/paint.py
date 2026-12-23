"""Paints a vehicle's atlas in the vehicle's own space: finish, relief, print and wear, then the three pictures."""

from dataclasses import dataclass
from fnmatch import fnmatch
from functools import cache

import numpy as np
from PIL import Image, ImageDraw, ImageFile
from scipy.ndimage import distance_transform_edt, map_coordinates

from . import art as arts
from .art import colour
from .field import POOL, _polygon, inset
from .finish import FINISH
from .noise import cloud, speck

RIGHT_UP = {
    "+x": ((0, 1, 0), (0, 0, 1)),
    "-x": ((0, -1, 0), (0, 0, 1)),
    "+y": ((-1, 0, 0), (0, 0, 1)),
    "-y": ((1, 0, 0), (0, 0, 1)),
    "+z": ((0, -1, 0), (1, 0, 0)),
    "-z": ((0, 1, 0), (1, 0, 0)),
}

ImageFile.MAXBLOCK = 1 << 24  # room for optimised JPEGs of grainy pictures


@dataclass(frozen=True)
class Frame:
    """A drawing plane: its middle, and which way is right and up for someone facing it."""

    at: tuple
    right: tuple
    up: tuple

    @property
    def out(self):
        return np.cross(self.right, self.up)

    def local(self, p):
        d = p - np.array(self.at, np.float32)
        return tuple(d @ np.array(a, np.float32) for a in (self.right, self.up, self.out))

    def under(self, m):
        r = m[:3, :3]
        return Frame(r @ self.at + m[:3, 3], r @ self.right, r @ self.up)

    def tilt(self, degrees):
        """Leans the plane backwards about its right axis."""
        c, s = np.cos(np.radians(degrees)), np.sin(np.radians(degrees))
        return Frame(self.at, self.right, np.array(self.up) * c - self.out * s)

    def roll(self, degrees):
        """Turns the drawing counter-clockwise in its plane."""
        c, s = np.cos(np.radians(degrees)), np.sin(np.radians(degrees))
        r, u = np.array(self.right, float), np.array(self.up, float)
        return Frame(self.at, r * c + u * s, u * c - r * s)


def face(side, x=0.0, y=0.0, z=0.0):
    """The plane that faces along an axis; text on top or below reads with the nose up."""
    return Frame((x, y, z), *RIGHT_UP[side])


def rect(w, h, r=0.0):
    def f(s, t):
        a, b = np.abs(s) - w / 2 + r, np.abs(t) - h / 2 + r
        return np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - r

    return f


def poly(points, r=0.0):
    """Any outline, its corners rounded by `r`."""
    f = _polygon(inset(points, r) if r else points)
    return lambda s, t: f(np.asarray(s, np.float32), np.asarray(t, np.float32)) - r


def disc(r, x=0.0, y=0.0):
    return lambda s, t: np.hypot(s - x, t - y) - r


class Canvas:
    def __init__(self, atlas):
        self.atlas, m = atlas, atlas.maps()
        self.map, self.parts, n = m, atlas.parts, len(m.where)
        self.at, self.normal, self.grain = m.at, m.normal, m.grain
        order = np.argsort(m.zone, kind="stable")
        ends = np.searchsorted(m.zone[order], np.arange(len(self.parts) + 1))
        self.zones = [order[a:b] for a, b in zip(ends[:-1], ends[1:])]
        self.rgb, self.rough, self.metal = np.zeros((n, 3), np.float32), np.zeros(n, np.float32), np.zeros(n, np.float32)
        self.high, self.dim = np.zeros(n, np.float32), np.ones(n, np.float32)
        self.soft = 0.6 / (atlas.density * atlas.over)
        self.big, self.mid, self.fine = (cloud(self.at, s, k) for k, s in enumerate((0.16, 0.03, 0.007)))
        self._coat()

    def on(self, *names):
        """Texels of all parts whose names fit."""
        hits = [z for p, z in zip(self.parts, self.zones) if any(fnmatch(p.name, n) for n in names)]
        if not hits:
            raise KeyError(names)
        return np.concatenate(hits)

    def pose(self, name):
        """Where the painted copy of a part stands."""
        return next(p for p in self.parts if p.name == name).poses[0]

    def kind(self, *kinds):
        hits = [z for p, z in zip(self.parts, self.zones) if p.kind in kinds]
        return np.concatenate(hits) if hits else np.zeros(0, int)

    # Finish ---------------------------------------------------------------------------------------------------------

    def _coat(self):
        for kind in {p.kind for p in self.parts}:
            self.coat(self.kind(kind), kind)

    def coat(self, i, kind, share=1.0):
        """New matter on some texels; `share` is how much of each it covers."""
        layers = (self.rgb, self.rough, self.metal, self.high)
        old = [a[i] for a in layers] if np.ndim(share) else None
        f = FINISH[kind]
        tone = 1 + 2 * f.mottle * (self.big[i] + self.mid[i] - 1)
        self.rgb[i] = colour(f.colour) * tone[:, None]
        self.rough[i] = f.rough + f.smear * (self.big[i] + self.mid[i] - 1)
        self.metal[i] = f.metal
        self.high[i] = 0
        if f.grit:
            self.high[i] = f.grit * 2 * speck(self.at[i], 0.0011, 3)
        if f.pattern:
            getattr(self, "_" + f.pattern)(i, f)
        for a, b in zip(layers, old or ()):
            m = share.reshape(-1, *[1] * (a.ndim - 1))
            a[i] = b + (a[i] - b) * m

    def _twill(self, i, _):
        """Two-by-two twill under smooth resin: each tow shines along its own fibres."""
        tow = 0.0021
        a, b = self.grain[i].T / tow
        over = np.floor(a) + np.floor(b)
        warp = over % 4 < 2
        across = np.where(warp, a, b) % 1 - 0.5
        # Fibres seen end-on stay dark; the light picks one direction at a time.
        lit = 0.5 + 0.5 * np.where(warp, 1, -1) * np.sin(self.big[i] * 9)
        self.rgb[i] *= (0.55 + 1.0 * lit * (1 - across**2 * 2))[:, None]
        self.rough[i] += np.where(warp, -0.03, 0.03)

    def _foam(self, i, _):
        c = speck(self.at[i], 0.0016, 5)
        self.high[i] = 0.00009 * c
        self.rgb[i] *= (0.8 + 0.4 * c)[:, None]

    def _coil(self, i, f):
        bow = np.abs(np.sin(np.pi * self.grain[i, 1] / f.pitch))
        self.high[i] = 0.22 * f.pitch * bow
        self.rgb[i] *= (0.35 + 0.65 * bow**0.5)[:, None]

    def _braid(self, i, _):
        u, v = self.grain[i].T
        a, b = (u + v * 0.6) / 0.0022, (u - v * 0.6) / 0.0022
        over = (np.floor(a) + np.floor(b)) % 2 < 1
        bow = np.abs(np.sin(np.pi * np.where(over, a, b)))
        self.high[i] = 0.0004 * bow
        self.rgb[i] *= (0.55 + 0.5 * bow)[:, None]

    def _lattice(self, i, _):
        """Reflective sheeting: cells between crossed welds."""
        u, v = self.grain[i].T
        d = np.minimum(*(np.abs(w - np.round(w)) for w in ((u + v) / 0.013, (u - v) / 0.013))) * 0.0092
        self.rgb[i] *= (0.55 + 0.45 * np.clip(d / 0.0012, 0, 1))[:, None]

    def _web(self, i, _):
        u, v = self.grain[i].T
        rib = np.abs(np.sin(np.pi * v / 0.0024))
        self.high[i] = 0.00022 * rib + 0.00006 * np.abs(np.sin(np.pi * u / 0.0014))
        self.rgb[i] *= (0.62 + 0.45 * rib)[:, None]

    # Relief ---------------------------------------------------------------------------------------------------------

    def _step(self, d):
        """1 inside, 0 outside, blended over a texel."""
        return np.clip(0.5 - d / self.soft / 2, 0, 1)

    def groove(self, i, distance, width=0.0009, depth=0.0009, dark=0.75):
        """A gap whose middle runs where `distance` is zero."""
        m = self._step(np.abs(distance) - width / 2)
        k = np.flatnonzero(m > 0)
        i, m = i[k], m[k]
        self.high[i] -= depth * m
        self.dim[i] *= 1 - 0.7 * m
        self.rgb[i] *= (1 - dark * m)[:, None]
        self.rough[i] += (0.8 - self.rough[i]) * m

    def seam(self, names, normal, offset, width=0.0009, depth=0.0009, keep=None):
        """The parting line of a housing along a plane."""
        i = self.on(*names)
        n = np.array(normal, np.float32) / np.linalg.norm(normal)
        d, lean = self.at[i] @ n - offset, self.normal[i] @ n
        d = d / np.sqrt(np.maximum(1 - lean * lean, 0.02))
        if keep is not None:
            d = np.where(keep(self.at[i]), d, 1)
        self.groove(i, d, width, depth)

    def _near(self, frame, names, reach, depth, facing=0.3):
        i = self.on(*names)
        s, t, h = frame.local(self.at[i])
        keep = np.flatnonzero((np.abs(h) < depth) & (np.abs(s) < reach[0]) & (np.abs(t) < reach[1]) & (self.normal[i] @ frame.out.astype(np.float32) > facing))
        return i[keep], s[keep], t[keep]

    def outline(self, frame, shape, reach, *names, width=0.0009, depth=0.0009, near=0.02):
        """A panel gap along the rim of a flat shape."""
        i, s, t = self._near(frame, names, reach, near)
        self.groove(i, shape(s, t), width, depth)

    def press(self, frame, shape, reach, *names, depth=0.001, soft=0.0012, near=0.02):
        """Sinks a shape into the surface; a negative depth raises it."""
        i, s, t = self._near(frame, names, reach, near)
        m = np.clip(0.5 - shape(s, t) / soft, 0, 1)
        m = m * m * (3 - 2 * m)
        self.high[i] -= depth * m
        if depth > 0:
            self.dim[i] *= 1 - 0.25 * m

    def fill(self, frame, shape, reach, kind, *names, near=0.02, facing=0.3):
        """Other matter within a flat shape."""
        i, s, t = self._near(frame, names, reach, near, facing)
        m = self._step(shape(s, t))
        self.coat(i[m > 0], kind, m[m > 0])

    def tint(self, frame, shape, reach, code, *names, near=0.02):
        """Another colour within a flat shape, the matter staying as it is."""
        i, s, t = self._near(frame, names, reach, near)
        m = self._step(shape(s, t))[:, None]
        self.rgb[i] += (colour(code) - self.rgb[i]) * m

    def sectors(self, frame, inner, outer, count, share, *names):
        """Openings between spokes."""
        i, s, t = self._near(frame, names, (outer, outer), 0.01)
        r, a = np.hypot(s, t), np.arctan2(t, s) * count / (2 * np.pi)
        side = (np.abs(a - np.round(a)) - share / 2) * 2 * np.pi * r / count
        self.pierce(i, self._step(np.maximum(np.maximum(inner - r, r - outer), side)), 0.003)

    def slots(self, i, radius, low, high, count, share, pose=None):
        """Openings round a drum between two heights in the drum's frame."""
        back = np.linalg.inv(pose if pose is not None else np.eye(4)).astype(np.float32)
        p = self.at[i] @ back[:3, :3].T + back[:3, 3]
        a = np.arctan2(p[:, 1], p[:, 0]) * count / (2 * np.pi)
        side = (np.abs(a - np.round(a)) - share / 2) * 2 * np.pi * radius / count
        far = np.abs(np.hypot(p[:, 0], p[:, 1]) - radius) - 0.002
        d = np.maximum(np.maximum(np.maximum(low - p[:, 2], p[:, 2] - high), side), far)
        self.pierce(i, self._step(d), 0.002)

    def pierce(self, i, m, depth=0.0015, dark=0.92):
        """Holes: `m` is 1 within them."""
        self.high[i] -= depth * m
        self.dim[i] *= 1 - 0.85 * m
        self.rgb[i] *= (1 - dark * m)[:, None]
        self.rough[i] += (0.9 - self.rough[i]) * m
        self.metal[i] *= 1 - m

    def holes(self, frame, points, r, *names, depth=0.0015, near=0.02):
        p = np.array(points, float).reshape(-1, 2)
        i, s, t = self._near(frame, names, np.abs(p).max(0) + r * 2, near)
        d = np.full(len(i), 1.0, np.float32)
        for x, y in p:
            d = np.minimum(d, np.hypot(s - x, t - y) - r)
        self.pierce(i, self._step(d), depth)

    def mesh(self, frame, shape, reach, *names, pitch=0.003, r=0.0011, near=0.02):
        """A field of holes in rows, as in a loudspeaker grille."""
        i, s, t = self._near(frame, names, reach, near)
        row = np.round(t / (pitch * 0.866))
        x = s / pitch - 0.5 * (row % 2)
        d = np.hypot((x - np.round(x)) * pitch, t - row * pitch * 0.866) - r
        self.pierce(i, self._step(np.maximum(d, shape(s, t) + r)))

    def vents(self, frame, w, h, count, *names, share=0.5, r=None, depth=0.0025, near=0.02, slant=0.0):
        """Upright slots side by side over a width `w`."""
        i, s, t = self._near(frame, names, (w, h), near)
        pitch = w / count
        x = s + slant * t
        k = np.clip(np.round(x / pitch - 0.5 * (count % 2 == 0)), -(count // 2), (count - 1) // 2) + 0.5 * (count % 2 == 0)
        wide = pitch * share
        self.pierce(i, self._step(rect(wide, h, wide / 2 if r is None else r)(x - k * pitch, t)), depth)

    def ribs(self, i, along, pitch, depth, share=0.5, dark=0.5):
        """Parallel grooves across a direction given in metres."""
        x = along / pitch
        m = self._step((np.abs(x - np.round(x)) - share / 2) * pitch)
        self.high[i] -= depth * m
        self.dim[i] *= 1 - 0.5 * m
        self.rgb[i] *= (1 - dark * m)[:, None]

    def screws(self, frame, points, r, *names, kind="steel", socket="hex", near=0.012, sunk=0.0002):
        """Countersunk screws, flush with the surface."""
        p = np.array(points, float).reshape(-1, 2)
        i, s, t = self._near(frame, names, np.abs(p).max(0) + r * 2, near)
        for n, (x, y) in enumerate(p):
            a, b = s - x, t - y
            d = np.hypot(a, b)
            k = np.flatnonzero(d < r * 1.5)
            j, a, b, d = i[k], a[k], b[k], d[k]
            head = d < r
            self.coat(j[head], kind)
            self.high[j[head]] = -sunk
            self.groove(j, d - r, 0.0005, 0.0005, 0.8)
            turn = 1.7 * n
            a, b = a * np.cos(turn) - b * np.sin(turn), a * np.sin(turn) + b * np.cos(turn)
            if socket == "cross":
                hole = np.minimum(np.maximum(np.abs(a) - r * 0.6, np.abs(b) - r * 0.13), np.maximum(np.abs(b) - r * 0.6, np.abs(a) - r * 0.13))
            else:
                hole = np.maximum(np.maximum(np.abs(a), np.abs(a * 0.5 + b * 0.866)), np.abs(a * 0.5 - b * 0.866)) - r * 0.45
            self.pierce(j, self._step(hole), 0.0008, 0.85)

    def sockets(self, name, r, share=0.5):
        """Hexagon sockets in the heads of a repeated screw."""
        m = self.pose(name)
        self.pierce(*self._hexagon(Frame((0, 0, 0), (1, 0, 0), (0, 1, 0)).under(m), r * share, name))

    def _hexagon(self, frame, r, name):
        i, s, t = self._near(frame, [name], (r * 2, r * 2), 0.02, 0.7)
        d = np.maximum(np.maximum(np.abs(s), np.abs(s * 0.5 + t * 0.866)), np.abs(s * 0.5 - t * 0.866)) - r
        return i, self._step(d)

    # Print ----------------------------------------------------------------------------------------------------------

    def print(self, art, frame, *names, near=0.02, facing=0.3, **how):
        """Artwork projected along the frame's axis; its middle lies at the frame's origin."""
        w, h = art.size
        i, s, t = self._near(frame, names, (w / 2, h / 2), near, facing)
        self._ink(art, i, s, t, **how)

    def wrap(self, art, middle, *names, quarters=0, **how):
        """Artwork laid along a tube, by its girth and length from the start (m), turned by quarter turns."""
        i = self.on(*names)
        s, t = (self.grain[i] - np.array(middle, np.float32)).T
        for _ in range(quarters % 4):
            s, t = t, -s
        w, h = art.size
        k = np.flatnonzero((np.abs(s) < w / 2) & (np.abs(t) < h / 2))
        self._ink(art, i[k], s[k], t[k], **how)

    def _ink(self, art, i, s, t, rough=0.40, metal=0.0, worn=0.25, film=0.00005):
        if not len(i):
            return
        weight = np.mean([self.parts[z].weight for z in np.unique(self.map.zone[i])])
        pic, ppm = art.linear(self.atlas.density * self.atlas.over * weight * 1.3)
        w, h = art.size
        at = np.stack([(h / 2 - t) * ppm - 0.5, (s + w / 2) * ppm - 0.5])
        c = np.stack([map_coordinates(pic[..., k], at, np.float32, order=1, mode="constant", prefilter=False) for k in range(4)], 1)
        rub = 1 - np.clip((self.fine[i] + self.mid[i] - 2 + worn) * 6, 0, 1)
        c *= rub[:, None]
        a = c[:, 3]
        self.rgb[i] = self.rgb[i] * (1 - a[:, None]) + c[:, :3]
        self.rough[i] += (rough + 0.06 * (self.mid[i] - 0.5) - self.rough[i]) * a
        self.metal[i] += (metal - self.metal[i]) * a
        self.high[i] += film * a

    def glass(self, frame, r, *names, tint=("#1b1030", "#0c2a2c"), near=0.02):
        """Coated optics seen from the front: iris, elements and a coloured bloom."""
        i, s, t = self._near(frame, names, (r, r), near, -1)
        d = np.hypot(s, t) / r
        i, d, s, t = i[d < 1], d[d < 1], s[d < 1], t[d < 1]
        ring = 0.35 + 0.65 * np.exp(-(((d - 0.72) / 0.07) ** 2)) + 0.5 * np.exp(-(((d - 0.45) / 0.05) ** 2))
        glow = np.clip(0.5 + 0.5 * (s + t) / r, 0, 1)[:, None]
        self.rgb[i] = (colour(tint[0]) * (1 - glow) + colour(tint[1]) * glow) * ring[:, None]
        self.rgb[i[d < 0.3]] = 0.0015
        self.rough[i], self.metal[i], self.high[i] = 0.04, 0.0, 0.0

    # Age ------------------------------------------------------------------------------------------------------------

    def weather(self, grime=1.0, dust="#8d877c", low=None):
        """Rubbed edges, scratches, dust that settles from above and in corners. `low`: soil below this height."""
        m, up = self.map, np.clip(self.normal[:, 2], 0, 1)
        scratch = self._scratches()
        self.rgb *= (1 - 0.55 * np.clip(m.nook, 0, 1) ** 1.5)[:, None]
        for kind in {p.kind for p in self.parts}:
            i, f = self.kind(kind), FINISH[kind]
            rub = m.edge[i] * (0.30 + 0.70 * self.mid[i]) * (0.75 + 0.5 * self.fine[i])
            rub = np.clip((rub - (1 - f.wear * 1.6)) * 5, 0, 1) * min(1.0, 0.5 + 0.5 * grime)
            line = scratch[i] * np.clip((self.big[i] - 0.45) * 3, 0, 1) * f.wear * grime
            worn = np.maximum(rub, line * 0.8)
            self.rgb[i] += (colour(f.worn) - self.rgb[i]) * worn[:, None]
            self.rough[i] += (0.5 - self.rough[i]) * 0.5 * worn
            film = f.dust * grime * (0.012 + 0.30 * np.clip(m.nook[i], 0, 1) * (0.3 + 0.7 * self.mid[i]) + 0.05 * up[i] ** 2 * self.mid[i])
            film *= 0.55 + 0.45 * self.fine[i]
            if low is not None:
                film += f.dust * grime * 0.8 * np.clip((low - self.at[i, 2]) / 0.06 + self.mid[i] - 0.6, 0, 1) * (0.4 + 0.6 * self.fine[i])
            film = np.clip(film, 0, 0.9)
            self.rgb[i] += (colour(dust) - self.rgb[i]) * film[:, None]
            self.rough[i] += (0.88 - self.rough[i]) * np.minimum(film * 1.6, 1)
            self.metal[i] *= 1 - np.minimum(film * 1.3, 1)

    def _scratches(self):
        """Fine lines, laid on from whichever axis a texel faces."""
        n, side = _lines(), np.abs(self.normal).argmax(1)
        size, out = 0.22 / n.shape[0], np.zeros(len(side), np.float32)
        for k in range(3):
            i = np.flatnonzero(side == k)
            a = np.delete(self.at[i], k, 1) / size + 137.0 * k
            out[i] = n[np.floor(a[:, 0]).astype(int) % n.shape[0], np.floor(a[:, 1]).astype(int) % n.shape[0]]
        return out

    # Pictures -------------------------------------------------------------------------------------------------------

    def _lean(self):
        """Surface normals against the drawn mesh, from its fields and the painted relief."""
        n, where = self.map.size, self.map.where
        index = np.full(n * n + 2 * n, -1, np.int32)
        index[where] = np.arange(len(where), dtype=np.int32)
        own = np.arange(len(where), dtype=np.int32)

        def rise(ahead, behind):
            a, b = index[where + ahead], index[where + behind]
            a, b = np.where(a < 0, own, a), np.where(b < 0, own, b)
            d = self.at[a] - self.at[b]
            run = np.sqrt((d * d).sum(1))
            far = 5 / (self.atlas.density * self.atlas.over) * 2
            return np.where((run > 1e-7) & (run < far), (self.high[a] - self.high[b]) / np.maximum(run, 1e-7), 0)

        x, y = POOL.map(lambda k: rise(*k), ((1, -1), (-n, n)))
        x, y = self.map.slope[:, 0] - np.clip(x, -2.5, 2.5), self.map.slope[:, 1] - np.clip(y, -2.5, 2.5)
        z = 1 / np.sqrt(x * x + y * y + 1)
        return x * z, y * z, z

    def _shrink(self, values, count):
        n, k = self.map.size, self.atlas.over
        full = np.zeros(n * n, np.float32)
        full[self.map.where] = values
        s = n // k
        return full.reshape(s, k, s, k).sum((1, 3)) / count

    def save(self, folder, name):
        """`<name>_color`, `<name>_normal` and `<name>_arm`."""
        s = self.map.size // self.atlas.over
        cover = np.zeros(self.map.size**2, np.float32)
        cover[self.map.where] = 1
        k = self.atlas.over
        count = cover.reshape(s, k, s, k).sum((1, 3))
        nearest = distance_transform_edt(count == 0, return_distances=False, return_indices=True)
        many = np.maximum(count, 1)

        def picture(channels):
            out = np.stack(list(POOL.map(lambda c: self._shrink(c, many), channels)), 2)
            return out[tuple(nearest)]

        normal = picture(self._lean())
        normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-6)
        color = arts.shown(picture(self.rgb.T))
        arm = picture((self.map.open * self.dim, np.clip(self.rough, 0.03, 1), np.clip(self.metal, 0, 1)))
        for kind, a, q in (("color", color, 92), ("normal", normal * 0.5 + 0.5, 94), ("arm", arm, 90)):
            Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(f"{folder}/{name}_{kind}.jpg", quality=q, subsampling=0, optimize=True)


@cache
def _lines(n=1024):
    """A tile of fine random scratches."""
    rng, image = np.random.default_rng(11), Image.new("L", (n * 2, n * 2))
    d = ImageDraw.Draw(image)
    for _ in range(260):
        x, y, a, r = *rng.uniform(0, 2 * n, 2), rng.uniform(0, np.pi), rng.gamma(1.6, 60)
        b = a + rng.normal(0, 0.12)
        p = [(x, y), (x + r * np.cos(a), y + r * np.sin(a)), (x + r * (np.cos(a) + np.cos(b)), y + r * (np.sin(a) + np.sin(b)))]
        for i in (-2 * n, 0, 2 * n):
            for j in (-2 * n, 0, 2 * n):
                d.line([(u + i, v + j) for u, v in p], int(rng.uniform(60, 255)), 2)
    return np.asarray(image.resize((n, n), Image.BOX), np.float32) / 255
