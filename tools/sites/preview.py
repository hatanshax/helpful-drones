"""A map of an authored site, to look at while writing it."""

import math

import numpy as np
from PIL import Image, ImageDraw

SCALE = 3
KINDS = np.array([[70, 70, 74], [150, 150, 148], [120, 95, 65], [105, 140, 75], [95, 85, 60], [150, 145, 130], [205, 190, 150], [175, 172, 165]] + [[255, 0, 255]] * 9)
TREES = dict(cedar=(30, 70, 35), oak=(60, 105, 40), pine=(20, 60, 50))


def save(path, land, buildings=(), trees=None, poles=(), slabs=(), lines=(), props=(), level=0.2, wet=None):
    gy, gx = np.gradient(land.z)
    shade = np.clip(0.75 + 0.9 * (-gx * 0.6 + gy * 0.5), 0.35, 1.3)
    rgb = np.clip(KINDS[land.kind] * shade[..., None], 0, 255)
    rgb[land.z < level if wet is None else wet] = (60, 95, 120)
    image = Image.fromarray(rgb[::-1].astype(np.uint8)).resize((land.n * SCALE, land.n * SCALE), Image.NEAREST)
    draw = ImageDraw.Draw(image)
    to = lambda p: ((p[0] + land.half) * SCALE, (land.half - p[1]) * SCALE)  # noqa: E731

    def box(at, size, yaw, **kw):
        c, s = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
        w, h = size[0] / 2, size[1] / 2
        draw.polygon([to((at[0] + c * u - s * v, at[1] + s * u + c * v)) for u, v in [(-w, -h), (w, -h), (w, h), (-w, h)]], **kw)

    for b in buildings:
        box(b["at"], b["size"], b["yaw"], fill=(190, 90, 70), outline=(40, 20, 20))
        draw.text(to(b["at"]), b["id"], fill=(255, 255, 255))
    for s in slabs:
        lean = math.radians(s.get("pitch", 0))
        box(s["at"], (abs(s["size"][0] * math.cos(lean)) + abs(s["size"][2] * math.sin(lean)), s["size"][1]), s.get("yaw", 0), fill=(180, 140, 90), outline=(60, 40, 20))
    for line in lines:
        draw.line([to(p) for p in line["points"]], fill=(255, 255, 255))
    for name, stand in (trees or {}).items():
        for t in stand:
            p = to(t)
            draw.ellipse([p[0] - 5, p[1] - 5, p[0] + 5, p[1] + 5], fill=TREES[name])
    for p in poles:
        q = to(p["at"])
        draw.rectangle([q[0] - 2, q[1] - 2, q[0] + 2, q[1] + 2], fill=(255, 230, 80))
    for p in props:
        q = to(p["at"])
        draw.rectangle([q[0] - 1, q[1] - 1, q[0] + 1, q[1] + 1], fill=(250, 120, 30))
    image.save(path)
