"""Printed matter: names, labels and markings, drawn at true size."""

import subprocess
from dataclasses import dataclass
from functools import cache

import numpy as np
from PIL import Image, ImageDraw, ImageFont

PPM = 4000  # dots per metre while drawing
WHITE, ORANGE, CHARCOAL, BLACK, YELLOW, RED = "#eceae4", "#e04a06", "#2b2d30", "#141516", "#f2b90f", "#c3201c"


@cache
def _face(name):
    """File and index of an installed font, by fontconfig pattern."""
    out = subprocess.run(["fc-match", "-f", "%{file}|%{index}", name], capture_output=True, text=True, check=True).stdout
    file, index = out.split("|")
    return file, int(index)


@cache
def font(style, dots):
    """`ja` heavy Japanese, `la` condensed Latin, `tx` plain text for both."""
    if style == "la":
        f = ImageFont.truetype(_face("Ubuntu Sans")[0], dots)
        f.set_variation_by_axes([82, 800])
        return f
    file, index = _face("Noto Sans CJK JP:" + ("black" if style == "ja" else "medium" if style == "tx" else "bold"))
    return ImageFont.truetype(file, dots, index=index & 0xFFFF)


@dataclass
class Art:
    image: Image.Image

    @property
    def size(self):
        return self.image.width / PPM, self.image.height / PPM

    def linear(self, ppm):
        """Linear light times coverage, and coverage, at about `ppm` dots per metre."""
        a = np.asarray(self.image, np.float32) / 255
        rgb, cover = light(a[..., :3]), a[..., 3:]
        out = np.concatenate([rgb * cover, cover], 2)
        k = max(1, round(PPM / ppm))
        if k > 1:
            h, w = (np.ceil(np.array(out.shape[:2]) / k) * k).astype(int)
            out = np.pad(out, ((0, h - out.shape[0]), (0, w - out.shape[1]), (0, 0)))
            out = out.reshape(h // k, k, w // k, k, 4).mean((1, 3))
        return out, PPM / k


def light(c):
    """sRGB to linear."""
    c = np.asarray(c, np.float32)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def shown(c):
    """Linear to sRGB."""
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def colour(code):
    """Linear colour of an sRGB hex code."""
    return light(np.array([int(code[i : i + 2], 16) for i in (1, 3, 5)]) / 255)


def sheet(width, height, fill=None, corner=0.0, rim=None, line=0.0006):
    """An empty label, `rim` being the colour of its border."""
    w, h = round(width * PPM), round(height * PPM)
    image = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    if fill or rim:
        ImageDraw.Draw(image).rounded_rectangle((0, 0, w - 1, h - 1), corner * PPM, fill, rim, round(line * PPM) if rim else 0)
    return Art(image)


def write(art, s, x, y, height, fill=CHARCOAL, style="la", anchor="ls", track=0.0):
    """Text whose capitals are `height` metres tall; x, y from the upper left. Returns where it ends."""
    d = ImageDraw.Draw(art.image)
    dots = round(height * PPM / (0.70 if style == "la" else 0.735 if style != "ja" else 0.80))
    f = font(style, dots)
    if track == 0:
        d.text((x * PPM, y * PPM), s, fill, f, anchor)
        return x + f.getlength(s) / PPM
    step = track * height * PPM
    wide = sum(f.getlength(c) + step for c in s) - step
    at = x * PPM - {"l": 0, "m": wide / 2, "r": wide}[anchor[0]]
    for c in s:
        d.text((at, y * PPM), c, fill, f, "l" + anchor[1])
        at += f.getlength(c) + step
    return (at - step) / PPM


def words(s, height, fill=CHARCOAL, style="la", track=0.0, lean=0.0):
    """Free-standing text, trimmed to its ink."""
    art = sheet(height * (len(s) + 2) * 1.5, height * 2.4)
    write(art, s, height, height * 1.7, height, fill, style, track=track)
    if lean:
        w, h = art.image.size
        art.image = art.image.transform((w, h), Image.AFFINE, (1, lean, -lean * h * 0.7, 0, 1, 0), Image.BICUBIC)
    art.image = art.image.crop(art.image.getbbox())
    return art


def stack(*rows, gap=0.004, align="l"):
    """Artworks below each other."""
    w = max(r.image.width for r in rows)
    h = sum(r.image.height for r in rows) + round(gap * PPM) * (len(rows) - 1)
    out, y = Image.new("RGBA", (w, h), (0, 0, 0, 0)), 0
    for r in rows:
        out.paste(r.image, ({"l": 0, "m": (w - r.image.width) // 2, "r": w - r.image.width}[align], y))
        y += r.image.height + round(gap * PPM)
    return Art(out)


def beside(*cells, gap=0.006, align="b"):
    """Artworks next to each other."""
    h = max(c.image.height for c in cells)
    w = sum(c.image.width for c in cells) + round(gap * PPM) * (len(cells) - 1)
    out, x = Image.new("RGBA", (w, h), (0, 0, 0, 0)), 0
    for c in cells:
        out.paste(c.image, (x, {"t": 0, "m": (h - c.image.height) // 2, "b": h - c.image.height}[align]))
        x += c.image.width + round(gap * PPM)
    return Art(out)


def logo(height, fill=CHARCOAL, accent=ORANGE):
    """The maker's mark: a hand of three rotor arcs, and the name in small capitals."""
    s = height * PPM * 4
    mark = Image.new("RGBA", (round(s), round(s)), (0, 0, 0, 0))
    d = ImageDraw.Draw(mark)
    for k in range(3):
        a = 120 * k - 90
        d.arc((s * 0.06, s * 0.06, s * 0.94, s * 0.94), a + 14, a + 106, accent if k == 0 else fill, round(s * 0.15))
    d.ellipse((s * 0.35, s * 0.35, s * 0.65, s * 0.65), fill)
    mark = Art(mark.resize((round(s / 4), round(s / 4)), Image.LANCZOS))
    return beside(mark, words("HELPFUL DRONES", height * 0.62, fill, track=0.12), gap=height * 0.3, align="m")


def triangle(size, mark="!"):
    """A warning sign."""
    k = size * PPM * 4
    image = Image.new("RGBA", (round(k), round(k * 0.9)), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    p = [(k * 0.5, k * 0.03), (k * 0.98, k * 0.87), (k * 0.02, k * 0.87)]
    d.polygon(p, YELLOW)
    d.line([*p, p[0], p[1]], BLACK, round(k * 0.07), "curve")
    if mark == "bolt":
        d.polygon([(k * x, k * y) for x, y in ((0.55, 0.26), (0.36, 0.58), (0.48, 0.58), (0.43, 0.80), (0.64, 0.48), (0.52, 0.48))], BLACK)
    elif mark == "rotor":
        d.ellipse((k * 0.45, k * 0.53, k * 0.55, k * 0.63), BLACK)
        d.pieslice((k * 0.22, k * 0.44, k * 0.50, k * 0.72), -28, 28, BLACK)
        d.pieslice((k * 0.50, k * 0.44, k * 0.78, k * 0.72), 152, 208, BLACK)
    else:
        d.polygon([(k * 0.455, k * 0.30), (k * 0.545, k * 0.30), (k * 0.525, k * 0.62), (k * 0.475, k * 0.62)], BLACK)
        d.ellipse((k * 0.455, k * 0.68, k * 0.545, k * 0.77), BLACK)
    return Art(image.resize((round(k / 4), round(k * 0.9 / 4)), Image.LANCZOS))


def caution(width, head, lines, sign="!"):
    """A warning label with a yellow band."""
    height = width * 0.42
    art = sheet(width, height, WHITE, height * 0.08, BLACK, height * 0.025)
    d = ImageDraw.Draw(art.image)
    w, h = art.image.size
    band = 0.34 * h
    d.rounded_rectangle((h * 0.025, h * 0.025, w - h * 0.025, band), h * 0.06, YELLOW)
    d.rectangle((h * 0.025, band - h * 0.08, w - h * 0.025, band), YELLOW)
    tri = triangle(height * 0.52, sign)
    write(art, head, width * 0.5, height * 0.27, height * 0.18, BLACK, "bd", "ms")
    art.image.alpha_composite(tri.image, (round(h * 0.10), round(h * 0.42)))
    for i, s in enumerate(lines):
        write(art, s, width * 0.32, height * (0.55 + 0.19 * i), height * 0.105, BLACK, "tx")
    return art


def matrix(size, seed=0, count=18, fill=BLACK, back=WHITE):
    """A data matrix that says nothing."""
    rng = np.random.default_rng(seed)
    a = rng.random((count, count)) < 0.5
    a[:, 0] = a[-1] = True
    a[0], a[:, -1] = np.arange(count) % 2 == 0, np.arange(count) % 2 == 1
    k = max(1, round(size * PPM / (count + 2)))
    image = Image.new("RGBA", ((count + 2) * k,) * 2, back)
    d = ImageDraw.Draw(image)
    for y, x in np.argwhere(a):
        d.rectangle(((x + 1) * k, (y + 1) * k, (x + 2) * k - 1, (y + 2) * k - 1), fill)
    return Art(image)


def nameplate(width, model, title, serial, rows, fill="#c9cbcc", ink=BLACK):
    """The maker's plate: type, serial number, ratings."""
    height = width * 0.52
    art = sheet(width, height, fill, height * 0.05, ink, height * 0.015)
    m = logo(height * 0.13, ink, ink)
    art.image.alpha_composite(m.image, (round(width * 0.05 * PPM), round(height * 0.08 * PPM)))
    write(art, model, width * 0.05, height * 0.42, height * 0.13, ink)
    write(art, title, width * 0.95, height * 0.42, height * 0.12, ink, "bd", "rs")
    ImageDraw.Draw(art.image).line((width * 0.05 * PPM, height * 0.48 * PPM, width * 0.95 * PPM, height * 0.48 * PPM), ink, max(1, round(height * 0.01 * PPM)))
    for i, row in enumerate((f"S/N {serial}", *rows)):
        write(art, row, width * 0.05, height * (0.60 + 0.115 * i), height * 0.07, ink, "tx")
    code = matrix(height * 0.34, sum(map(ord, serial)), back=fill, fill=ink)
    art.image.paste(code.image, (round(width * 0.95 * PPM) - code.image.width, round(height * 0.55 * PPM)))
    return art


def turned(art, quarters):
    """Turned counter-clockwise by quarter turns."""
    return Art(art.image.rotate(90 * quarters, expand=True))
