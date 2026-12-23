#!/usr/bin/env python3
"""Measures finished sounds and draws them: nobody has to trust that a file is right.

    python3 tools/sounds/check.py [names…] [--sheet folder] [--jobs 4]

Columns: seconds, loudness (LUFS; of the loudest 400 ms for single sounds), true peak (dBTP), spectral centroid (Hz), levels of five
bands relative to the whole (dB) and, for loops, the seam: how a jump and a click at the joint compare with those inside the loop
(1 is as large as the largest hundredth inside).
"""

import argparse
import os
import re
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

os.environ.setdefault("OMP_NUM_THREADS", "1")
sys.dont_write_bytecode = True

import numpy as np  # noqa: E402
from scipy import fft, signal  # noqa: E402

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "game" / "assets"
sys.path.insert(0, str(HERE))

from build import catalogue  # noqa: E402
from kit import master  # noqa: E402
from kit.core import RATE  # noqa: E402

BANDS = (20, 125, 500, 2000, 8000, 20000)


def seam(x):
    """Jump and click at the joint of a loop, over the 99th percentile of the same inside."""
    joined = np.concatenate([x[-4800:], x[:4800]])
    step = np.abs(np.diff(x))
    jump = abs(x[0] - x[-1]) / max(np.percentile(step, 99), 1e-9)
    sharp = signal.butter(4, 5000, "high", fs=RATE, output="sos")
    inside = np.abs(signal.sosfilt(sharp, x))
    blocks = inside[: len(inside) // 96 * 96].reshape(-1, 96).max(axis=1)
    joint = np.abs(signal.sosfilt(sharp, joined))[4752:4900].max()
    # Below -70 dB of the sound itself nobody hears a click.
    return jump, joint / max(np.percentile(blocks, 99), 3e-4 * np.sqrt(np.mean(x**2)))


def official(path):
    """Loudness and true peak as ffmpeg's EBU R128 meter sees them."""
    said = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True).stderr
    found = [re.findall(p, said) for p in (r"I:\s+(-?[\d.]+|-inf) LUFS", r"Peak:\s+(-?[\d.]+|-inf) dBFS")]
    return [float(f[-1]) if f else np.nan for f in found]


def measure(path):
    path = Path(path)
    x = master.read(path)
    ring = path.parent.name in ("loop", "music")
    whole, peak = official(path)
    loud = whole if ring or path.parent.name in ("ja", "en") else master.loudest(x)
    size = fft.next_fast_len(x.shape[1], real=True)
    f, p = fft.rfftfreq(size, 1 / RATE), np.abs(fft.rfft(x.mean(axis=0), size)) ** 2
    centre = (f * p).sum() / p.sum()
    parts = [10 * np.log10(max(p[(f >= a) & (f < b)].sum() / p.sum(), 1e-9)) for a, b in zip(BANDS, BANDS[1:])]
    row = dict(name=f"{path.parent.name}/{path.stem}", seconds=x.shape[1] / RATE, channels=len(x), loud=loud, peak=peak, centre=centre, parts=parts, size=path.stat().st_size)
    if ring:
        row["seam"] = np.max([seam(c) for c in x], axis=0)
    return row


def draw(job):
    """A page of up to six sounds: envelope above, spectrogram below, frequency on a logarithmic axis."""
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    paths, out = job
    figure, axes = plt.subplots(2 * len(paths), 1, figsize=(15, 3.1 * len(paths)), height_ratios=[1, 3] * len(paths), squeeze=False)
    for k, path in enumerate(paths):
        x = master.read(path).mean(axis=0)
        t = np.arange(len(x)) / RATE
        top, low = axes[2 * k, 0], axes[2 * k + 1, 0]
        top.plot(t, x, lw=0.3, color="0.2")
        top.set(xlim=(0, t[-1]), ylim=(-1, 1), title=Path(path).stem)
        size = 4096 if len(x) > RATE * 4 else 1024
        f, at, s = signal.spectrogram(x, RATE, nperseg=size, noverlap=size - max(len(x) // 1600, 32), nfft=max(size, 4096))
        s = 10 * np.log10(s + 1e-14)
        low.pcolormesh(at, f[1:], s[1:], vmin=np.percentile(s, 99.9) - 85, vmax=np.percentile(s, 99.95), cmap="magma", shading="auto", rasterized=True)
        low.set(yscale="log", ylim=(25, 20000))
    figure.tight_layout()
    figure.savefig(out, dpi=70)
    plt.close(figure)


def chosen(names):
    """Files by name, family, module or folder; `voices` is all speech."""
    sounds = catalogue()
    paths = sorted([*(ASSETS / "sounds").rglob("*.ogg"), *(ASSETS / "voices").rglob("*.ogg")])

    def labels(path):
        own = {path.stem, path.parent.name, path.parent.parent.name}
        return own | {sounds[path.stem].family, sounds[path.stem].module} if path.stem in sounds else own

    return [p for p in paths if not names or labels(p) & set(names)]


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("names", nargs="*")
    ask.add_argument("--sheet", type=Path)
    ask.add_argument("--jobs", type=int, default=4)
    told = ask.parse_args()
    paths = chosen(told.names)
    with ProcessPoolExecutor(told.jobs) as pool:
        print(f"{'':30s} {'s':>6s} ch {'LUFS':>6s} {'dBTP':>6s} {'Hz':>6s}   " + " ".join(f"<{b:<5d}" for b in BANDS[1:]) + "  seam    kB")
        for r in pool.map(measure, paths):
            joint = " / ".join(f"{v:.1f}" for v in r["seam"]) if "seam" in r else ""
            print(
                f"{r['name']:30s} {r['seconds']:6.2f} {r['channels']:2d} {r['loud']:6.1f} {r['peak']:6.1f} {r['centre']:6.0f}   "
                + " ".join(f"{p:6.1f}" for p in r["parts"])
                + f"  {joint:9s} {r['size'] / 1024:4.0f}"
            )
        if told.sheet:
            told.sheet.mkdir(parents=True, exist_ok=True)
            pages = [paths[k : k + 4] for k in range(0, len(paths), 4)]
            list(pool.map(draw, [(p, told.sheet / f"{p[0].stem}.png") for p in pages]))


if __name__ == "__main__":
    main()
