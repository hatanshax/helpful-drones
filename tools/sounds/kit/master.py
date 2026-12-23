"""The last step of every file: loudness by class (ITU-R BS.1770), peaks held down, Ogg Vorbis written."""

import subprocess

import numpy as np
from scipy import ndimage, signal

from .core import RATE, gain, samples

_HEAD = np.array([[1.53512485958697, -2.69169618940638, 1.19839281085285, 1, -1.69065929318241, 0.73248077421585], [1, -2, 1, 1, -1.99004745483398, 0.99007225036621]])


def stereo(x):
    """Channels first, always two dimensions."""
    return np.atleast_2d(np.asarray(x, float))


def _blocks(x, ring):
    """Power of each 400 ms block after the ear's weighting, every 100 ms."""
    x = stereo(x)
    before, block, hop = samples(1), samples(0.4), samples(0.1)
    x = np.concatenate([x[:, -before:] if ring and x.shape[1] >= before else np.zeros((len(x), before)), x], axis=1)
    y = signal.sosfilt(_HEAD, x, axis=1)[:, before:]
    if y.shape[1] < block:
        y = np.pad(y, ((0, 0), (0, block - y.shape[1])))
    total = np.concatenate([[0], np.cumsum(np.sum(y**2, axis=0))])
    at = np.arange(0, y.shape[1] - block + 1, hop)
    return (total[at + block] - total[at]) / block


def loudness(x, ring=False):
    """Integrated loudness, LUFS."""
    power = _blocks(x, ring)
    power = power[power > 10 ** ((-70 + 0.691) / 10)]
    if not len(power):
        return -np.inf
    power = power[power >= 0.1 * power.mean()]
    return -0.691 + 10 * np.log10(power.mean())


def loudest(x, ring=False):
    """Loudness of the loudest 400 ms, LUFS: what counts for a single sound."""
    return -0.691 + 10 * np.log10(max(_blocks(x, ring).max(), 1e-12))


def true_peak(x):
    """dBTP, four times oversampled."""
    return 20 * np.log10(max(max(np.abs(signal.resample_poly(c, 4, 1)).max() for c in stereo(x)), 1e-9))


def hold(x, ceiling, ring=False, reach=0.004):
    """Turns the level down around peaks, a few milliseconds ahead of them, equally in all channels."""
    x = stereo(x)
    n = samples(reach)
    top = np.max([np.abs(signal.resample_poly(c, 4, 1)).reshape(-1, 4).max(axis=1) for c in x], axis=0)
    mode = "wrap" if ring else "nearest"
    need = np.minimum(1, gain(ceiling) / np.maximum(top, 1e-9))
    need = ndimage.minimum_filter1d(need, 2 * n + 1, mode=mode)
    window = np.hanning(2 * n + 1)
    return x * ndimage.convolve1d(need, window / window.sum(), mode=mode)


def finish(x, target, measure, ceiling, ring=False):
    """Brings a sound to its class's loudness, or as near as `ceiling` (dBTP) allows after at most 6 dB of peak holding."""
    x = stereo(x)
    x = x - x.mean(axis=1, keepdims=True)
    for _ in range(3):
        x = x * gain(target - measure(x, ring))
        over = true_peak(x) - ceiling
        if over > 6:
            x *= gain(6 - over)
        if over > 0:
            x = hold(x, ceiling - 0.2, ring)
    return x


def write(path, x, quality=5):
    x = stereo(x)
    path.parent.mkdir(parents=True, exist_ok=True)
    draft = path.with_suffix(".part")
    command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(len(x)), "-i", "-", "-threads", "1"]
    command += ["-c:a", "libvorbis", "-q:a", str(quality), "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-f", "ogg", str(draft)]
    subprocess.run(command, input=x.T.astype("<f4").tobytes(), check=True)
    draft.replace(path)


def read(path, rate=RATE):
    """Decodes a file to channels first."""
    probe = ["ffprobe", "-v", "error", "-show_entries", "stream=channels", "-of", "csv=p=0", str(path)]
    channels = int(subprocess.run(probe, capture_output=True, check=True, text=True).stdout.strip().split(",")[0])
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ar", str(rate), "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, channels).T.astype(float)
