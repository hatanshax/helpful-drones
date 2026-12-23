"""Drawings with a scale of their own, for what is too large to be drawn at the kit's 4000 dots per metre."""

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from kit.art import light


class Picture:
    """A drawing `width` by `height` metres; points are in metres from its middle, y up."""

    def __init__(self, width, height, ppm=800, fill=None):
        self.ppm = ppm
        self.image = Image.new("RGBA", (round(width * ppm), round(height * ppm)), fill or (0, 0, 0, 0))
        self.draw = ImageDraw.Draw(self.image)

    @property
    def size(self):
        return self.image.width / self.ppm, self.image.height / self.ppm

    def linear(self, ppm):
        a = np.asarray(self.image, np.float32) / 255
        out = np.concatenate([light(a[..., :3]) * a[..., 3:], a[..., 3:]], 2)
        k = max(1, round(self.ppm / ppm))
        if k > 1:
            h, w = (np.ceil(np.array(out.shape[:2]) / k) * k).astype(int)
            out = np.pad(out, ((0, h - out.shape[0]), (0, w - out.shape[1]), (0, 0)))
            out = out.reshape(h // k, k, w // k, k, 4).mean((1, 3))
        return out, self.ppm / k

    def _at(self, points):
        p = np.asarray(points, float).reshape(-1, 2)
        return [tuple(q) for q in np.stack([self.image.width / 2 + p[:, 0] * self.ppm, self.image.height / 2 - p[:, 1] * self.ppm], 1)]

    def area(self, points, fill, line=None, width=0.0):
        p = self._at(points)
        if fill:
            self.draw.polygon(p, fill)
        if line:
            self.draw.line([*p, p[0], p[1]], line, max(1, round(width * self.ppm)), "curve")
        return self

    def line(self, points, fill, width):
        self.draw.line(self._at(points), fill, max(1, round(width * self.ppm)), "curve")
        return self

    def oval(self, x, y, rx, ry, fill, line=None, width=0.0):
        (a, b), (c, d) = self._at([(x - rx, y + ry), (x + rx, y - ry)])
        self.draw.ellipse((a, b, c, d), fill, line, max(1, round(width * self.ppm)) if line else 0)
        return self

    def soft(self, r):
        """Blurs what has been drawn so far."""
        self.image = self.image.filter(ImageFilter.GaussianBlur(r * self.ppm))
        self.draw = ImageDraw.Draw(self.image)
        return self

    def shade(self, f):
        """Multiplies the colours by a function of x and y (m)."""
        a = np.asarray(self.image, np.float32).copy()
        h, w = a.shape[:2]
        x, y = np.meshgrid((np.arange(w) + 0.5 - w / 2) / self.ppm, (h / 2 - np.arange(h) - 0.5) / self.ppm)
        a[..., :3] = np.clip(a[..., :3] * f(x, y)[..., None], 0, 255)
        self.image = Image.fromarray(a.astype(np.uint8))
        self.draw = ImageDraw.Draw(self.image)
        return self

    def put(self, art, x, y):
        """Pastes a kit artwork, its middle at x, y."""
        w, h = art.size
        im = art.image.resize((max(1, round(w * self.ppm)), max(1, round(h * self.ppm))), Image.LANCZOS)
        ((a, b),) = self._at([(x - w / 2, y + h / 2)])
        self.image.alpha_composite(im, (max(0, round(a)), max(0, round(b))))
        self.draw = ImageDraw.Draw(self.image)
        return self
