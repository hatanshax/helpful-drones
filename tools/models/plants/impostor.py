"""Pictures of a whole plant from all around and above, for the quad that stands in for it far away."""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

import atlas
from atlas import Picture
from geometry import Mesh, across, unit
from studio import Studio

AROUND = 16
ROWS = (0.0, 22.5, 45.0, 67.5, 90.0)  # degrees above the horizon
PAD = 3  # clear pixels around each view
SOFT = 4  # mip level of the twigs in the photographs: finer than these show anything
LINES, FIELD = 1080, 60  # the screen the change to the stand-in is made for: lines, and degrees from top to bottom


@dataclass
class Views:
    """`middle` and `half` (half width, half height) describe the upright cylinder the views enclose; `rows` holds for each
    elevation its angle in radians, first line and height as shares of the sheet, and half the height it shows in metres."""

    sheet: Picture
    middle: float
    half: tuple[float, float]
    rows: list[list[float]]


def gaze(azimuth: float, elevation: float) -> np.ndarray:
    """Rows: right, up and towards the viewer, in Blender's axes, of someone who looks at the plant from there (radians).
    Azimuth runs from x towards Godot's z, which is Blender's -y."""
    ca, sa, ce, se = np.cos(azimuth), np.sin(azimuth), np.cos(elevation), np.sin(elevation)
    right, back = np.array([sa, ca, 0.0]), np.array([ce * ca, -ce * sa, se])
    return np.stack([right, np.cross(back, right), back])


def vary(twig: np.ndarray) -> np.ndarray:
    """How the game tints a plant of middling colour from twig to twig: `vary` in plant.gdshaderinc."""
    cold, warm = np.array([0.90, 0.99, 0.95]), np.array([1.16, 1.03, 0.82])
    return (cold + (warm - cold) * (0.5 + (twig[:, None] - 0.5) * 0.35)) / (cold + warm) * 2 * (0.82 + 0.36 * twig[:, None])


def afar(mesh: Mesh, colour: Path, relief: Path, keep: list[float], dense: float, distance: float, folder: Path) -> tuple[Path, Path, float]:
    """The pictures of the twigs as the game sees them from that many metres, and the alpha at which it cuts them. It draws them
    from mip maps, in which twigs melt into tufts that hide more of the crown's dark inside."""
    a, b, c = (mesh.p[mesh.f[:, i]] for i in range(3))
    ua, ub, uc = (mesh.uv[mesh.f[:, i]] for i in range(3))
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum()
    share = np.abs(np.cross(ub - ua, uc - ua)).sum()
    wide, high = Image.open(colour).size
    texels = np.sqrt(share * wide * high / area)  # per metre
    pixels = LINES / (2 * distance * np.tan(np.radians(FIELD / 2)))
    level = np.log2(texels / pixels)
    return atlas.shrink(colour, SOFT, folder), atlas.shrink(relief, SOFT, folder), 0.5 / keep[SOFT] / dense**level


def skin(studio: Studio, mesh: Mesh, colour: Path, relief: Path, cut: float | None = None) -> dict:
    """Object data and material that show what the game's shader would work with. Leaves have a `cut`, bark has none."""
    leafy = cut is not None
    colour, relief = studio.image(colour), studio.image(relief, False)
    relief_depth, micro = (0.8, 0.75) if leafy else (1.0, 0.5)
    tint = vary(mesh.data[:, 3]) if leafy else np.ones((len(mesh.p), 3))
    along = across(mesh.n, mesh.t)
    hand = np.sign(np.einsum("ij,ij->i", np.cross(mesh.n, along), mesh.up))[:, None]
    up = np.cross(mesh.n, along) * np.where(hand == 0, 1, hand)

    def build(n):
        uv = n.new("ShaderNodeUVMap").outputs[0]
        picture = n.picture(colour, uv)
        bump = n.split(n.picture(relief, uv))
        x = n.math("MULTIPLY", n.math("MULTIPLY_ADD", bump[0], 2.0, -1.0), relief_depth)
        y = n.math("MULTIPLY", n.math("MULTIPLY_ADD", bump[1], 2.0, -1.0), relief_depth)
        flat = n.math("ADD", n.math("MULTIPLY", x, x), n.math("MULTIPLY", y, y))
        z = n.math("SQRT", n.math("MAXIMUM", n.math("SUBTRACT", 1.0, flat), 0.1))
        part = lambda name, w: n.math3("MULTIPLY", n.attribute(name), n.join(w, w, w))
        own = n.math3("NORMALIZE", n.math3("ADD", n.math3("ADD", part("along", x), part("up", y)), part("light", z)))
        turn = n.new("ShaderNodeVectorTransform", Vector=own)
        turn.vector_type, turn.convert_from, turn.convert_to = "VECTOR", "OBJECT", "WORLD"
        sky = n.split(n.attribute("extra_"))[0]
        shade = n.math("MULTIPLY", sky, n.math("MULTIPLY_ADD", bump[2], micro, 1.0 - micro))
        depth = n.split(n.new("ShaderNodeNewGeometry").outputs["Position"])[2]
        mask = None if cut is None else n.math("GREATER_THAN", n.picture(colour, uv, "Alpha"), cut)
        # Colour is averaged by how much light it gets: bright twigs also see most of the sky.
        lit = n.math3("MULTIPLY", n.math3("MULTIPLY", picture, n.attribute("tint")), n.join(shade, shade, shade))
        return lit, turn.outputs[0], n.join(shade, depth, 0.0), mask

    uv = mesh.uv * [1, -1] + [0, 1]
    return dict(points=mesh.p, faces=mesh.f, uv=uv, material=studio.matter(build),
                attributes={"along": along, "up": up, "light": mesh.n, "extra_": mesh.data[:, 0], "tint": tint})


def shoot(studio: Studio, skins: list[dict], low: float, high: float, radius: float, wide: int, tall: int, finer: int = 1) -> Views:
    """`skins` come from `skin`; the plant fills the heights `low` to `high` and the `radius` around its axis."""
    middle, hh = (low + high) / 2, (high - low) / 2
    tile = wide // AROUND
    hw = radius * tile / (tile - 2 * PAD)
    per = tile / (2 * hw)  # pixels per metre
    spans = [hh * np.cos(np.radians(e)) + radius * np.sin(np.radians(e)) for e in ROWS]
    lines = [2 * s * per + 2 * PAD for s in spans]
    squeeze = min(1.0, tall / sum(lines))  # pixels may be taller than wide
    heights = [int(l * squeeze) for l in lines]
    studio.clear()
    first = [studio.mesh(f"skin{i}", s["points"], s["faces"], s["material"], s["uv"], s["attributes"]) for i, s in enumerate(skins)]
    import bpy

    copies = [[o] + [bpy.data.objects.new("copy", o.data) for _ in range(AROUND - 1)] for o in first]
    for group in copies:
        for o in group[1:]:
            studio.scene.collection.objects.link(o)
    parts, rows, line = [], [], 0
    for e, h in zip(ROWS, heights):
        around = AROUND if e < 89 else 1
        for i in range(AROUND):
            turn = gaze(2 * np.pi * i / AROUND if around > 1 else np.pi / 2, np.radians(e))
            place = np.eye(4)
            place[:3, :3] = turn
            place[:3, 3] = turn @ [0, 0, -middle] + [(i + 0.5 - AROUND / 2) * 2 * hw, 0, 0]
            for group in copies:
                group[i].matrix_world = _matrix(place)
        shown = h / (per * squeeze)  # metres
        picture = studio.shoot((0, 0), AROUND * 2 * hw, shown, wide * finer)
        part = _shrink(picture, wide, h)
        part.colour /= np.maximum(part.data[..., :1], 0.02)
        part.normal = unit(part.normal)  # the shader works out z from x and y
        parts.append(part)
        rows.append([float(np.radians(e)), line / tall, h / tall, shown / 2])
        line += h
    join = lambda key: np.concatenate([getattr(p, key) for p in parts] + [np.zeros((tall - line,) + getattr(parts[0], key).shape[1:], np.float32)])
    sheet = Picture(join("colour"), join("alpha"), join("normal"), join("data"))
    return Views(atlas.bleed(sheet, 0.25), middle, (hw, hh), rows)


def _matrix(m: np.ndarray):
    from mathutils import Matrix

    return Matrix(m.tolist())


def _shrink(p: Picture, w: int, h: int) -> Picture:
    """Averages to `w` by `h` pixels, weighted by coverage."""
    def fit(a: np.ndarray) -> np.ndarray:
        a = a.reshape(a.shape[0], a.shape[1], -1)
        for axis, size in ((0, h), (1, w)):
            edge = np.linspace(0, a.shape[axis], size + 1)
            total = np.concatenate([np.zeros_like(np.take(a, [0], axis)), np.cumsum(a, axis, dtype=np.float64)], axis)
            i = np.minimum(edge.astype(int), a.shape[axis] - 1)
            shape = [-1 if k == axis else 1 for k in range(3)]
            at = np.take(total, i, axis) + np.take(a, i, axis) * (edge - i).reshape(shape)
            a = np.diff(at, axis=axis) / np.diff(edge).reshape(shape)
        return a

    alpha = fit(p.alpha)
    seen = np.maximum(alpha, 1e-6)
    return Picture(*(v.astype(np.float32) for v in (fit(p.colour * p.alpha[..., None]) / seen, alpha[..., 0], fit(p.normal * p.alpha[..., None]) / seen, fit(p.data * p.alpha[..., None]) / seen)))


def depth_map(views: Views, shrink: int = 4) -> np.ndarray:
    """How far the surface stands before the plane through the middle, smooth, 0 to 1 for -1 to 1 times the half height or width."""
    a, d = views.sheet.alpha, views.sheet.data[..., 1]
    h, w = (s // shrink for s in a.shape)
    box = lambda v: v[: h * shrink, : w * shrink].reshape(h, shrink, w, shrink).mean((1, 3))
    weight, value = box(a), box(a * d)
    weight, value = ndimage.gaussian_filter(weight, 0.8), ndimage.gaussian_filter(value, 0.8)
    small = np.where(weight > 0.02, value / np.maximum(weight, 0.02), 0)
    far, (i, j) = ndimage.distance_transform_edt(weight <= 0.02, return_indices=True)
    reach = max(views.half)
    return np.clip(small[i, j] / reach * 0.5 + 0.5, 0, 1)


def strip(views: Views, segments: int = 3) -> Mesh:
    """What the pictures are drawn on. The shader places it by its texture coordinates; the points only span the right bounds."""
    v = np.repeat(np.linspace(0, 1, segments + 1), 2)
    u = np.tile([0.0, 1.0], segments + 1)
    r = views.half[0]
    p = np.stack([(u * 2 - 1) * r, np.where(np.arange(len(u)) // 2 % 2, r, -r), np.maximum(views.middle + (v * 2 - 1) * views.half[1], 0)], 1)
    at = np.arange(segments)[:, None] * 2
    faces = np.concatenate([at + [0, 1, 3], at + [0, 3, 2]])
    along = np.broadcast_to([1.0, 0, 0], p.shape)
    return Mesh(p, np.broadcast_to([0, -1.0, 0], p.shape), along, np.stack([u, v], 1), np.zeros((len(p), 4)), faces)
