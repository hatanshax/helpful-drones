"""Pictures of twigs side by side in one image, and what a mesh has to know to cut them out again."""
from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

GUTTER = 10  # pixels between pictures, so that small mip levels do not mix them


@dataclass
class Picture:
    """Rows from top to bottom; all but `alpha` are averages over the covered part of a pixel. Colour is linear."""

    colour: np.ndarray
    alpha: np.ndarray
    normal: np.ndarray
    data: np.ndarray


@dataclass
class Card:
    """One picture. Metres in the picture's own axes: x to the right, y up, the twig's foot at the origin."""

    name: str
    x: tuple[float, float]
    y: tuple[float, float]
    picture: Picture
    corner: tuple[int, int] = (0, 0)  # of the picture's top left pixel
    sheet: tuple[int, int] = (1, 1)
    known: dict = field(default_factory=dict, repr=False)  # outlines once worked out

    @property
    def pixels(self) -> tuple[int, int]:
        h, w = self.picture.alpha.shape
        return w, h

    def uv(self, points: np.ndarray) -> np.ndarray:
        """Texture coordinates (v downwards) of points in metres."""
        w, h = self.pixels
        u = (points[..., 0] - self.x[0]) / (self.x[1] - self.x[0]) * w + self.corner[0]
        v = (self.y[1] - points[..., 1]) / (self.y[1] - self.y[0]) * h + self.corner[1]
        return np.stack([u / self.sheet[0], v / self.sheet[1]], -1)

    def _once(self, key, work):
        if key not in self.known:
            self.known[key] = work()
        return self.known[key]

    def _mask(self) -> np.ndarray:
        """Where a triangle has to cover the picture: everything but specks."""
        def find():
            grown = ndimage.maximum_filter(ndimage.uniform_filter(self.picture.alpha, 3), 5) > 0.22
            blobs, n = ndimage.label(grown)
            sizes = np.bincount(blobs.ravel())
            sizes[0] = 0
            return sizes[blobs] > 0.004 * grown.size if n else grown

        return self._once("mask", find)

    def _edges(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Along x: the places of the columns, and the highest and lowest point covered in each."""
        def find():
            mask = self._mask()
            w, h = self.pixels
            rows = np.arange(h)[:, None]
            some = mask.any(0)
            top = np.where(some, np.where(mask, rows, h).min(0), h // 2)
            low = np.where(some, np.where(mask, rows, -1).max(0) + 1, h // 2)
            per = (self.y[1] - self.y[0]) / h
            return self.x[0] + (np.arange(w) + 0.5) * (self.x[1] - self.x[0]) / w, self.y[1] - top * per, self.y[1] - low * per

        return self._once("edges", find)

    def ribbon(self, stations: np.ndarray) -> np.ndarray:
        """Lower and upper edge of the twig (metres) at the places `stations` along x, so that straight lines between them enclose it."""
        x, high, deep = self._edges()
        out = np.zeros((len(stations), 2))
        out[:, 1], out[:, 0] = _envelope(x, high, stations), -_envelope(x, -deep, stations)
        return np.clip(out, self.y[0], self.y[1])

    def span(self) -> tuple[float, float]:
        """Where along x there is anything."""
        some = self._once("some", lambda: np.flatnonzero(self._mask().any(0)))
        per = (self.x[1] - self.x[0]) / self.pixels[0]
        return self.x[0] + some[0] * per, self.x[0] + (some[-1] + 1) * per

    def polygon(self, corners: int) -> np.ndarray:
        """A convex outline with `corners` corners around the twig, counter-clockwise."""
        return self._once(corners, lambda: self._polygon(corners))

    def _polygon(self, corners: int) -> np.ndarray:
        from scipy.spatial import ConvexHull

        mask = self._mask()
        v, u = np.nonzero(mask & ~ndimage.binary_erosion(mask, border_value=0))
        w, h = self.pixels
        p = np.stack([self.x[0] + (u + 0.5) / w * (self.x[1] - self.x[0]), self.y[1] - (v + 0.5) / h * (self.y[1] - self.y[0])], 1)
        hull = p[ConvexHull(p).vertices]
        # Straight lines touching the hull in evenly spread directions; the spread is turned until the area is least.
        best = None
        for first in np.linspace(0, 2 * np.pi / corners, 24, endpoint=False):
            a = first + np.arange(corners) * 2 * np.pi / corners
            n = np.stack([np.cos(a), np.sin(a)], 1)
            c = (hull @ n.T).max(0)
            m, d = np.roll(n, -1, 0), np.roll(c, -1)
            det = n[:, 0] * m[:, 1] - n[:, 1] * m[:, 0]
            q = np.stack([(c * m[:, 1] - d * n[:, 1]) / det, (n[:, 0] * d - m[:, 0] * c) / det], 1)
            area = 0.5 * abs(np.sum(q[:, 0] * np.roll(q[:, 1], -1) - q[:, 1] * np.roll(q[:, 0], -1)))
            if best is None or area < best[0]:
                best = (area, q)
        q = best[1]
        return np.stack([np.clip(q[:, 0], *self.x), np.clip(q[:, 1], *self.y)], 1)


def _envelope(x: np.ndarray, high: np.ndarray, stations: np.ndarray) -> np.ndarray:
    """Heights at `stations` whose connecting lines stay above the curve `high`."""
    out = np.interp(stations, x, high)
    for _ in range(12):
        line = np.interp(x, stations, out)
        over = high - line
        if over.max() <= 1e-4:
            break
        for i in range(len(stations)):
            lo = stations[max(i - 1, 0)]
            hi = stations[min(i + 1, len(stations) - 1)]
            near = (x >= lo) & (x <= hi)
            if near.any():
                out[i] += max(over[near].max(), 0) * 0.6
    return out


def pack(cards: list[Card], width: int, height: int) -> None:
    """Puts each picture into the free rectangle it fits most tightly. Raises when the sheet is too small."""
    keys = [lambda c: -c.pixels[1], lambda c: -c.pixels[0], lambda c: -c.pixels[0] * c.pixels[1], lambda c: -max(c.pixels)]
    for key in keys:
        free, spots = [(0, 0, width, height)], {}
        for card in sorted(cards, key=key):
            w, h = card.pixels[0] + GUTTER, card.pixels[1] + GUTTER
            fits = [(min(fw - w, fh - h), max(fw - w, fh - h), x, y) for x, y, fw, fh in free if fw >= w and fh >= h]
            if not fits:
                break
            _, _, x, y = min(fits)
            spots[card.name] = (x + GUTTER // 2, y + GUTTER // 2)
            cut = []
            for fx, fy, fw, fh in free:
                if x >= fx + fw or x + w <= fx or y >= fy + fh or y + h <= fy:
                    cut.append((fx, fy, fw, fh))
                    continue
                cut += [(fx, fy, x - fx, fh), (x + w, fy, fx + fw - x - w, fh), (fx, fy, fw, y - fy), (fx, y + h, fw, fy + fh - y - h)]
            cut = list(dict.fromkeys(r for r in cut if r[2] > 0 and r[3] > 0))
            inside = lambda a, b: b != a and b[0] <= a[0] and b[1] <= a[1] and b[0] + b[2] >= a[0] + a[2] and b[1] + b[3] >= a[1] + a[3]
            free = [r for r in cut if not any(inside(r, o) for o in cut)]
        else:
            for card in cards:
                card.corner, card.sheet = spots[card.name], (width, height)
            return
    raise ValueError(f"the sheet of {width}x{height} is too small for " + ", ".join(f"{c.name} {c.pixels[0]}x{c.pixels[1]}" for c in cards))


def sheet(cards: list[Card], width: int, height: int) -> Picture:
    colour, normal, data = (np.zeros((height, width, 3), np.float32) for _ in range(3))
    alpha = np.zeros((height, width), np.float32)
    for card in cards:
        (x, y), (w, h) = card.corner, card.pixels
        where = np.s_[y : y + h, x : x + w]
        colour[where], alpha[where] = card.picture.colour, card.picture.alpha
        normal[where], data[where] = card.picture.normal, card.picture.data
    return bleed(Picture(colour, alpha, normal, data))


def bleed(p: Picture, sure: float = 0.35) -> Picture:
    """Carries colours of covered pixels into the empty ones, so that no background shows along edges."""
    far, (i, j) = ndimage.distance_transform_edt(p.alpha < sure, return_indices=True)
    spread = lambda a: np.where(far[..., None] > 0, a[i, j], a).astype(np.float32)
    return Picture(spread(p.colour), p.alpha, spread(p.normal), spread(p.data))


def coverage(alpha: np.ndarray, levels: int, boost: float = 1.0) -> list[float]:
    """For each mip level the factor on alpha with which a cut at one half keeps the share of covered area."""
    want = np.clip(alpha, 0, 1).mean() * boost
    out, a = [], alpha.astype(np.float64)
    for _ in range(levels):
        values = np.sort(a.ravel())[::-1]
        cut = values[min(int(want * len(values)), len(values) - 1)]
        out.append(float(np.clip(0.5 / max(cut, 0.02), 0.5, 8.0)))
        if min(a.shape) < 2:
            break
        a = a[: a.shape[0] // 2 * 2, : a.shape[1] // 2 * 2]
        a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
    return out


# Files


def display(c: np.ndarray) -> np.ndarray:
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def linear(c: np.ndarray) -> np.ndarray:
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def bytes_of(a: np.ndarray) -> np.ndarray:
    return (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)


def save_colour(path: Path, colour: np.ndarray, alpha: np.ndarray, quality: int = 90) -> None:
    picture = np.dstack([bytes_of(display(colour)), bytes_of(alpha)])
    Image.fromarray(picture, "RGBA").save(path, quality=quality, alpha_quality=95, method=6, exact=True)


def shrink(path: Path, level: int, folder: Path) -> Path:
    """Writes the mip map of that level, averaged from the stored values as Godot does it, as a picture of its own."""
    a = np.asarray(Image.open(path), float)
    n = 2**level
    h, w = a.shape[0] // n, a.shape[1] // n
    a = a[: h * n, : w * n].reshape(h, n, w, n, -1).mean((1, 3))
    out = folder / f"{path.stem}_{level}.png"
    Image.fromarray((a + 0.5).astype(np.uint8)).save(out)
    return out


def save_data(path: Path, channels: np.ndarray, quality: int = 90) -> None:
    Image.fromarray(bytes_of(channels), "RGB").save(path, quality=quality, subsampling=0, optimize=True)
