#!/usr/bin/env python3
"""Cuts the sky photographs to what is visible and measures their light.

    python3 -I tools/assets/skies.py [--cache DIR]

Per sky: a sharp picture of the upper hemisphere, a small picture of its light without the sun, and in `skies.json` the
place and strength of the sun and how to undo the photograph's tone curve.
"""
import argparse
import json
import os
from pathlib import Path

import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "game" / "assets" / "skies"
SKIES = {
    "misty": "kloofendal_misty_morning_puresky",
    "overcast": "kloofendal_overcast_puresky",
    "fair": "kloofendal_48d_partly_cloudy_puresky",
    "dusk": "qwantani_dusk_2_puresky",
    "morning": "qwantani_morning_puresky",
}
# Share of the full panorama's height that is kept: down to a little below the horizon.
KEEP = 0.53125
LUMA = np.array([0.2126, 0.7152, 0.0722])


def read_hdr(path: Path) -> np.ndarray:
    data = path.read_bytes()
    head = data.index(b"\n\n") + 2
    end = data.index(b"\n", head)
    _, h, _, w = data[head:end].split()
    h, w = int(h), int(w)
    raw = np.frombuffer(data, np.uint8, offset=end + 1)
    out = np.empty((h, 4, w), np.uint8)
    at = 0
    for y in range(h):
        assert raw[at] == 2 and raw[at + 1] == 2, "only run-length encoded scanlines"
        at += 4
        for c in range(4):
            x = 0
            while x < w:
                n = int(raw[at])
                if n > 128:
                    out[y, c, x : x + n - 128] = raw[at + 1]
                    x, at = x + n - 128, at + 2
                else:
                    out[y, c, x : x + n] = raw[at + 1 : at + 1 + n]
                    x, at = x + n, at + 1 + n
    rgbe = out.transpose(0, 2, 1).astype(np.float64)
    return rgbe[..., :3] * np.exp2(rgbe[..., 3:] - 136.0)


def write_hdr(path: Path, rgb: np.ndarray) -> None:
    top = np.maximum(rgb.max(axis=2), 1e-9)
    e = np.floor(np.log2(top)) + 1
    mantissa = np.clip(rgb * np.exp2(8 - e)[..., None], 0, 255)
    flat = np.concatenate([mantissa, (e + 128)[..., None]], axis=2).astype(np.uint8)
    path.write_bytes(b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y %d +X %d\n" % rgb.shape[:2] + flat.tobytes())


def measure(name: str, source: Path) -> dict:
    light = read_hdr(source.with_suffix(".hdr"))
    h, w, _ = light.shape
    v = (np.arange(h) + 0.5) / h
    up = np.cos(v * np.pi)
    share = np.sin(v * np.pi)[:, None] * (np.pi / h) * (2 * np.pi / w) * np.ones((1, w))
    lum = light @ LUMA
    sky = up > 0.0
    # The sun is whatever outshines the brightest clouds by far.
    limit = 4.0 * np.quantile(lum[sky], 0.97)
    calm = light * np.minimum(1.0, limit / np.maximum(lum, 1e-9))[..., None]
    extra = (light - calm) * share[..., None]
    beam = (extra * (up > 0.02)[:, None, None]).sum(axis=(0, 1))
    glow = (lum * share * sky[:, None]) ** 1.0
    weight = extra @ LUMA if beam @ LUMA > 0.05 else np.where(lum > np.quantile(lum[sky], 0.985), glow, 0.0)
    weight = weight * sky[:, None]
    angle = (np.arange(w) + 0.5) / w * 2 * np.pi
    x, y, z = (weight.sum(axis=0) * np.sin(angle)).sum(), (weight.sum(axis=0) * np.cos(angle)).sum(), (weight.sum(axis=1) * up).sum() / weight.sum()
    u = float(np.arctan2(x, y) / (2 * np.pi) % 1.0)
    diffuse = (calm * share[..., None] * np.maximum(up, 0)[:, None, None]).sum(axis=(0, 1))
    ring = calm[(up > 0.0) & (up < 0.12)].mean(axis=(0, 1))

    picture = Image.open(source.with_suffix(".jpg")).convert("RGB")
    size = (picture.width, int(picture.height * KEEP) // 4 * 4)
    top = picture.crop((0, 0, *size))
    top.save(OUT / f"{name}.webp", quality=88, method=4)
    small = np.asarray(picture.resize((w, h), Image.BOX), float) / 255
    seen = np.where(small <= 0.04045, small / 12.92, ((small + 0.055) / 1.055) ** 2.4)
    mask = sky[:, None] & (lum < limit)
    a, b = (seen @ LUMA)[mask], lum[mask]
    # hdr = gain * x / (1.06 - x) ^ power
    m = np.stack([np.ones_like(a), -np.log(1.06 - np.clip(a, 0, 1))], axis=1)
    (gain, power), *_ = np.linalg.lstsq(m, np.log(np.maximum(b, 1e-6)) - np.log(np.maximum(a, 1e-4)), rcond=None)
    back = np.exp(gain) * a / (1.06 - a) ** power
    print(f"{name:9s} sun u {u:.3f} elevation {np.degrees(np.arcsin(z)):.1f} beam {np.round(beam, 2)} diffuse {np.round(diffuse, 2)} horizon {np.round(ring, 2)} gain {np.exp(gain):.2f} power {power:.2f} error {np.mean(np.abs(back - b) / b):.2f}")

    # Half resolution is plenty for reflections off anything but still water.
    write_hdr(OUT / f"{name}.hdr", calm.reshape(h // 2, 2, w // 2, 2, 3).mean(axis=(1, 3)))
    r = lambda a: [round(float(x), 4) for x in np.atleast_1d(a)]
    return {
        "sun": [round(u, 4), round(float(np.arcsin(z)), 4)],
        "beam": r(beam),
        "diffuse": r(diffuse),
        "horizon": r(ring),
        "gain": round(float(np.exp(gain)), 4),
        "power": round(float(power), 4),
    }


IMPORT = '''[remap]

importer="texture"
type="CompressedTexture2D"

[deps]

source_file="res://assets/skies/{file}"

[params]

compress/mode={mode}
compress/high_quality={quality}
mipmaps/generate=true
process/hdr_as_srgb=false
detect_3d/compress_to=0
'''


def main() -> None:
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--cache", type=Path, default=os.environ.get("HD_CACHE", Path.home() / ".cache" / "helpful-drones"))
    raw = args.parse_args().cache / "raw" / "skies"
    OUT.mkdir(parents=True, exist_ok=True)
    facts = {}
    for name, source in SKIES.items():
        facts[name] = measure(name, raw / f"{source}.jpg")
        (OUT / f"{name}.webp.import").write_text(IMPORT.format(file=f"{name}.webp", mode=2, quality="true"))
        (OUT / f"{name}.hdr.import").write_text(IMPORT.format(file=f"{name}.hdr", mode=3, quality="false"))
    (OUT / "skies.json").write_text(json.dumps(facts, indent=1) + "\n")


if __name__ == "__main__":
    main()
