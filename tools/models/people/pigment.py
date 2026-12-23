"""Painting tools for skins and clothes: colour spaces, masks in texture space, dyeing, healing, lettering.

Pictures are float arrays from 0 to 1, sRGB, rows from the top; places in them are given as u, v shares from the top left.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import binary_dilation, distance_transform_edt, gaussian_filter

SIZE = 1024
FONTS = ('/usr/share/fonts/opentype/noto/NotoSansCJK-Black.ttc', '/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc')

_RGB = np.array([[0.4124564, 0.3575761, 0.1804375], [0.2126729, 0.7151522, 0.0721750], [0.0193339, 0.1191920, 0.9503041]], np.float32)
_BACK = np.linalg.inv(_RGB).astype(np.float32)
_WHITE = np.array([0.95047, 1.0, 1.08883], np.float32)
_STEPS = np.linspace(0, 1, 4097, dtype=np.float32)      # colour curves are read from tables, which is many times quicker
_LIGHT = np.where(_STEPS <= 0.04045, _STEPS / 12.92, ((_STEPS + 0.055) / 1.055) ** 2.4).astype(np.float32)
_SHOWN = np.where(_STEPS ** 2 <= 0.0031308, _STEPS ** 2 * 12.92, 1.055 * _STEPS ** (2 / 2.4) - 0.055).astype(np.float32)


def load(path, size=SIZE):
    """Reads a picture and brings it to working size; three or four channels, as in the file."""
    picture = Image.open(path)
    if picture.size != (size, size):
        picture = picture.resize((size, size), Image.BOX if picture.width % size == 0 and picture.width >= size else Image.LANCZOS)
    return np.asarray(picture, np.float32) / 255


def save(array, path, quality=88):
    picture = Image.fromarray((np.clip(array, 0, 1) * 255 + 0.5).astype(np.uint8))
    path = Path(path)
    if path.suffix == '.jpg':
        picture.save(path, quality=quality, subsampling=0 if quality > 90 else 2, optimize=True)
    else:
        picture.save(path, quality=quality, method=6, exact=True)


def _read(table, x):
    place = np.clip(x, 0, 1) * (len(table) - 1)
    low = np.minimum(place.astype(np.int32), len(table) - 2)
    return table[low] + (table[low + 1] - table[low]) * (place - low)


def light(color):
    """sRGB to linear light."""
    return _read(_LIGHT, np.asarray(color, np.float32))


def shown(linear):
    """Linear light to sRGB."""
    return _read(_SHOWN, np.sqrt(np.clip(np.asarray(linear, np.float32), 0, 1)))


def to_lab(color):
    xyz = np.maximum(light(color[..., :3]) @ _RGB.T / _WHITE, 0)
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1).astype(np.float32)


def from_lab(lab):
    lab = np.asarray(lab, np.float32)
    y = (lab[..., 0] + 16) / 116
    f = np.stack([y + lab[..., 1] / 500, y, y - lab[..., 2] / 200], -1)
    xyz = np.where(f > 0.206893, f * f * f, (f - 16 / 116) / 7.787) * _WHITE
    return shown(xyz @ _BACK.T)


def tint(code):
    """'#rrggbb' as Lab."""
    return to_lab(np.array([[int(code[i:i + 2], 16) / 255 for i in (1, 3, 5)]], np.float32))[0]


# --- masks ----------------------------------------------------------------------------------------------------------

def ramp(values, low, high):
    share = np.clip((values - low) / (high - low), 0, 1)
    return share * share * (3 - 2 * share)


def blur(array, pixels):
    """A Gaussian blur; wide ones are worked out on a smaller picture, which looks the same and is far quicker."""
    if array.ndim == 3:
        return np.stack([blur(array[..., i], pixels) for i in range(array.shape[2])], -1)
    array = array.astype(np.float32, copy=False)
    shrink = next((k for k in (16, 8, 4, 2) if pixels >= 4 * k and array.shape[0] % k == 0), 1)
    if shrink == 1:
        return gaussian_filter(array, pixels, mode='nearest', truncate=3)
    size = array.shape[0] // shrink
    small = array.reshape(size, shrink, size, shrink).mean((1, 3))
    small = gaussian_filter(small, pixels / shrink, mode='nearest', truncate=3)
    return np.asarray(Image.fromarray(small).resize(array.shape[::-1], Image.BILINEAR))


def spot(u, v, wide, high, soft=0.35, size=SIZE):
    """An ellipse that fades over the outer `soft` share of its radius."""
    y, x = (np.mgrid[0:size, 0:size] + 0.5) / size
    return 1 - ramp(np.hypot((x - u) / wide, (y - v) / high), 1 - soft, 1)


def area(points, soft=0.0, size=SIZE):
    """A polygon given by its u, v corners."""
    picture = Image.new('L', (size, size))
    ImageDraw.Draw(picture).polygon([(u * size, v * size) for u, v in points], fill=255)
    mask = np.asarray(picture, np.float32) / 255
    return blur(mask, soft) if soft else mask


def box(u0, v0, u1, v1, soft=0.0, size=SIZE):
    return area([(u0, v0), (u1, v0), (u1, v1), (u0, v1)], soft, size)


def cover(uvs, grow=3, size=SIZE):
    """The part of the picture that triangles cover, grown a little so that their edges are safe."""
    picture = Image.new('L', (size, size))
    draw = ImageDraw.Draw(picture)
    for triangle in uvs * size:
        draw.polygon([tuple(p) for p in triangle], fill=255)
    mask = np.asarray(picture) > 127
    return (binary_dilation(mask, iterations=grow) if grow else mask).astype(np.float32)


def paste(piece, window, sheet, corner, scale):
    """Copies a window of one picture into another, made smaller, changing `sheet` itself."""
    size = sheet.shape[0]
    u0, v0, u1, v1 = (int(round(x * piece.shape[0])) for x in window)
    wide, high = int(round((u1 - u0) * scale)), int(round((v1 - v0) * scale))
    left, top = int(round(corner[0] * size)), int(round(corner[1] * size))
    cut = piece[v0:v1, u0:u1]
    for i in np.ndindex(cut.shape[2:]):
        layer = Image.fromarray(np.ascontiguousarray(cut[(..., *i)]).astype(np.float32)).resize((wide, high), Image.LANCZOS)
        sheet[(slice(top, top + high), slice(left, left + wide), *i)] = np.clip(np.asarray(layer), 0, 1)


# --- changing colour ------------------------------------------------------------------------------------------------

def lay(under, over, mask):
    return under + (over - under) * (mask[..., None] if under.ndim == 3 else mask)


def middle(array, mask):
    """The mean under a mask, for every channel."""
    weight = np.maximum(mask.sum(), 1e-6)
    return (array * mask[..., None]).sum((0, 1)) / weight


def tone(color, mask, target, vary=1.0, over=None):
    """Moves the mean colour under the mask to a Lab colour; `vary` scales how strongly red and yellow vary around it."""
    lab = to_lab(color)
    mean = middle(lab, mask if over is None else over)
    moved = lab - mean
    moved[..., 1:] *= vary
    return lay(color, from_lab(moved + target), mask)


def dye(color, mask, target, depth=1.0, plain=0.0, scale=40, low=0.35, high=1.9):
    """Gives cloth a new colour but keeps its folds: brightness relative to the surroundings, raised to `depth`. `plain`
    smooths away a woven or printed pattern of that many pixels first.
    """
    lab = to_lab(color)
    grey = np.maximum(light(color[..., :3]) @ _RGB[1], 0.0015)
    if plain:
        grey = _within(grey, mask, plain)
    detail = np.clip(grey / np.maximum(_within(grey, mask, scale), 1e-4), low, high) ** depth
    detail = np.minimum(detail, 1 + (detail - 1) * ramp(blur(mask, 1.5), 0.75, 1))      # no bright rims along edges
    broad = np.clip(_within(grey, mask, scale) / max(float((grey * mask).sum() / max(mask.sum(), 1)), 1e-4), 0.55, 1.5) ** (0.6 * depth)
    base = light(from_lab(np.broadcast_to(np.asarray(target, np.float32), lab.shape[:2] + (3,))))
    return lay(color, shown(base * (detail * broad)[..., None]), mask)


def _within(values, mask, pixels):
    """A blur that does not look outside the mask."""
    solid = (mask > 0.5).astype(np.float32)
    return blur(values * solid, pixels) / np.maximum(blur(solid, pixels), 1e-3) * (solid > 0) + values * (solid == 0)


def heal(picture, mask, shift=(0.0, 0.06), grain=1.0):
    """Fills a patch from its edges and borrows the grain from `shift` (u, v) next to it."""
    if mask.max() <= 0.02:
        return picture
    size = picture.shape[0]
    rows, columns = np.flatnonzero(mask.max(1) > 0.02), np.flatnonzero(mask.max(0) > 0.02)
    side = min(size, -(-(max(np.ptp(rows), np.ptp(columns)) + 240) // 16) * 16)
    top, left = (int(np.clip((x[0] + x[-1] - side) // 2, 0, size - side)) for x in (rows, columns))
    window = slice(top, top + side), slice(left, left + side)
    healed = picture.copy()
    healed[window] = _heal(picture[window], mask[window], tuple(int(s * size) for s in shift), grain)
    return healed


def _heal(picture, mask, shift, grain):
    hole = binary_dilation(mask > 0.02, iterations=2)
    keep = (~hole).astype(np.float32)
    filled, known = np.zeros_like(picture), np.zeros(picture.shape[:2], np.float32)
    for pixels in (2, 4, 8, 16, 32, 64):
        weight = blur(keep, pixels)
        trust = np.clip(weight * 6, 0, 1) * (1 - known)
        filled += blur(picture * keep[..., None], pixels) / np.maximum(weight, 1e-5)[..., None] * trust[..., None]
        known += trust
    filled /= np.maximum(known, 1e-5)[..., None]
    fine = np.roll(picture - blur(picture, 6), shift[::-1], (0, 1))
    clean = np.roll(keep, shift[::-1], (0, 1))
    return lay(picture, np.clip(filled + fine * grain * clean[..., None], 0, 1), blur(np.maximum(mask, hole), 1.5))


def letter(text, u, v, wide, high, upside_down=False, bold=0, size=SIZE):
    """A mask with a word, centred at u, v and fitted into a box."""
    fine = 4
    font = next((ImageFont.truetype(f, 400) for f in FONTS if Path(f).exists()), None)
    if font is None:
        raise SystemExit('lettering needs the font package fonts-noto-cjk')
    left, top, right, bottom = font.getbbox(text)
    word = Image.new('L', (right - left + 40, bottom - top + 40))
    ImageDraw.Draw(word).text((20 - left, 20 - top), text, font=font, fill=255, stroke_width=bold)
    word = word.crop(word.getbbox()).resize((max(1, int(wide * size * fine)), max(1, int(high * size * fine))), Image.LANCZOS)
    if upside_down:
        word = word.rotate(180)
    sheet = Image.new('L', (size * fine, size * fine))
    sheet.paste(word, (int((u - wide / 2) * size * fine), int((v - high / 2) * size * fine)))
    return np.asarray(sheet.resize((size, size), Image.BOX), np.float32) / 255


def bleed(picture):
    """Lets the colour of opaque parts run into the transparent ones, so that no pale rims appear around hair."""
    alpha = picture[..., 3]
    near = distance_transform_edt(alpha < 0.55, return_distances=False, return_indices=True)
    solid = picture[..., :3][tuple(near)]
    share = ramp(alpha, 0.35, 0.75)[..., None]
    return np.concatenate([solid * (1 - share) + picture[..., :3] * share, alpha[..., None]], -1)


def reshape_normal(normal, extra, share):
    """Adds the bumps of another normal map."""
    a, b = normal * 2 - 1, extra * 2 - 1
    a, b = a / np.maximum(a[..., 2:], 0.2), b / np.maximum(b[..., 2:], 0.2)
    n = np.stack([a[..., 0] + b[..., 0] * share, a[..., 1] + b[..., 1] * share, np.ones_like(share * a[..., 0])], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True) / 2 + 0.5


def relief(height, strength):
    """A normal map from heights in pixels."""
    dy, dx = np.gradient(height)
    n = np.stack([-dx * strength, dy * strength, np.ones_like(dx)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True) / 2 + 0.5


def extend(picture, covered):
    """Lets the edge of what is used run out into the unused rest, so that small mipmaps do not mix in foreign colours."""
    near = distance_transform_edt(covered < 0.5, return_distances=False, return_indices=True)
    grown = picture[tuple(near)]
    soft = blur(grown, 6)
    return np.where((covered > 0.5)[..., None], picture, soft)


def shrunk(picture, side):
    """Averages the picture down; its size is a multiple of the new one."""
    k = picture.shape[0] // side
    return shown(light(picture).reshape(side, k, side, k, -1).mean((1, 3)))


def hollows(normal, pixels):
    """How deep every place lies compared with what is around it, 0 to 1, read from the slopes of a normal map."""
    n = normal * 2 - 1
    slope = n[..., :2] / np.maximum(n[..., 2:], 0.2)
    down = np.gradient(blur(slope[..., 1], pixels), axis=0) - np.gradient(blur(slope[..., 0], pixels), axis=1)
    return np.clip(down * pixels * 1.6, 0, 1)
