"""Recording: runs the engines, has every take listened to, keeps the best one."""

import json
import os
import subprocess
import time
import zlib
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from kit.core import RATE, causal, fade, high, samples
from kit.master import finish, loudness, read

from .script import plain

HERE = Path(__file__).resolve().parent
# Which engine speaks a language, and how many takes it makes at a time: four of the larger English one do not fit on a shared card.
ENGINES = {"ja": ("japanese.py", 4), "en": ("english.py", 2)}
# LUFS and dBTP of all speech.
LOUD, PEAK = -19, -1.8
ROUNDS = 3
# Share of wrong sounds that still passes: a character read another way, not a lost word.
PASS = 0.13
# Seconds to wait while somebody else fills the graphics card: longer each time in a row that nothing got done.
PATIENCE = (20, 60, 180, 600)


@dataclass
class Order:
    """One thing to record. `voice` is a recording to speak like, with its words; without it the voice is invented from `describe`."""

    key: str
    language: str
    words: str
    spoken: str
    describe: str = ""
    voice: Path | None = None
    voice_says: str = ""
    pitch: tuple[float, float] | None = None
    # A shout from afar: how natural it sounds does not count, the calmest take would win.
    shouted: bool = False
    best: dict = field(default_factory=dict)

    @property
    def done(self):
        return bool(self.best) and self.best["fault"] <= PASS

    @property
    def sound(self):
        """The take that was kept, without the silence around it."""
        return trimmed(read(self.best["file"])[0])


class Studio:
    def __init__(self, work):
        self.work = Path(work)

    def record(self, orders):
        """Fills in `best` of every order; asks again, with other seeds, for what was not understood."""
        for turn in range(ROUNDS):
            for language in ENGINES:
                todo = [o for o in orders if o.language == language and not o.done]
                if todo:
                    self._session(language, todo, turn)

    def _session(self, language, orders, turn):
        engine, count = ENGINES[language]
        jobs, takes = [], {}
        for order in orders:
            seed = zlib.crc32(order.key.encode()) % 900_000 + 7919 * turn
            files = [str(self.work / f"{order.key.replace('/', '_')}_{turn}{k}.wav") for k in range(count)]
            takes[order.key] = files
            job = {"files": files, "text": order.spoken, "seed": seed}
            job |= {"voice": str(order.voice), "voice_says": order.voice_says} if order.voice else {"describe": order.describe}
            jobs.append(job)
        self._run(engine, jobs, f"{language}_{turn}", [f for files in takes.values() for f in files])
        answer = self.work / f"{language}_{turn}_heard.answer"
        self._run(
            "listener.py",
            [{"file": f, "language": language, "texts": [o.words, plain(o.spoken)]} for o in orders for f in takes[o.key]],
            f"{language}_{turn}_heard",
            [answer],
            answer,
        )
        heard = json.loads(answer.read_text())
        for order in orders:
            sounds = [trimmed(read(f)[0]) for f in takes[order.key]]
            usual = np.median([len(x) for x in sounds])
            for file, x in zip(takes[order.key], sounds):
                take = {**heard[file], "pitch": round(pitch(x)), "seconds": round(len(x) / RATE, 2), "file": file}
                take["fault"] = take["error"] + self._off(order, take["pitch"])
                # Between takes without a fault the more natural one wins; a whole mark weighs as much as one wrong sound in twenty.
                take["score"] = take["fault"] + 0.05 * abs(len(x) / usual - 1) - (0 if order.shouted else 0.05 * take["nature"])
                if not order.best or take["score"] < order.best["score"]:
                    order.best = take
            best = order.best
            print(f"  {order.key:24s} wrong {best['error']:.2f}  natural {best['nature']:.1f}  {best['pitch']:3d} Hz  {best['seconds']:5.2f} s  {best['heard']}", flush=True)

    @staticmethod
    def _off(order, hz):
        """How far a new voice lies from where it should, in octaves."""
        if not order.pitch:
            return 0.0
        low, top = order.pitch
        middle = (low * top) ** 0.5
        outside = max(np.log2(low / hz), np.log2(hz / top), 0) if hz else 1.0
        return 2 * outside + 0.05 * (abs(np.log2(hz / middle)) if hz else 1)

    def _run(self, engine, jobs, name, makes, *more):
        """Has an engine make the files `makes`. What an interrupted run of the same jobs has made is kept."""
        ask, log = self.work / f"{name}.json", self.work / f"{name}.log"
        wanted = json.dumps(jobs, ensure_ascii=False, indent=1)
        if not ask.exists() or ask.read_text() != wanted:
            self.work.mkdir(parents=True, exist_ok=True)
            for file in makes:
                Path(file).unlink(missing_ok=True)
            ask.write_text(wanted)
        command = ["uv", "run", "--script", str(HERE / engine), str(ask), *map(str, more)]
        tries = 0
        while left := sum(not Path(file).exists() for file in makes):
            with log.open("w") as out:
                failed = subprocess.run(command, stdout=out, stderr=subprocess.STDOUT, env=os.environ | {"PYTHONDONTWRITEBYTECODE": "1"}).returncode
            if not failed:
                return
            said = log.read_text()
            tries = tries + 1 if sum(not Path(file).exists() for file in makes) == left else 0
            if tries == len(PATIENCE) or "out of memory" not in said:
                raise RuntimeError(f"{engine} failed:\n" + "\n".join(said.splitlines()[-15:]))
            print(f"  no room on the graphics card, trying again in {PATIENCE[tries]} s", flush=True)
            time.sleep(PATIENCE[tries])


def trimmed(x):
    """Speech without the silence around it. A breath that runs into the first or out of the last word stays; one apart from them goes, as does a click."""
    step, pause, word = samples(0.01), 12, 8
    power = np.sqrt(np.mean(x[: len(x) // step * step].reshape(-1, step) ** 2, axis=1))
    power /= power.max()
    heard = power > 0.006
    words = np.nonzero(np.convolve(power > 0.03, np.ones(word), "valid") == word)[0]
    first, last = words[0], words[-1] + word - 1
    while heard[max(first - pause, 0) : first].any():
        first -= 1
    while heard[last + 1 : last + 1 + pause].any():
        last += 1
    a, b = max(first * step - samples(0.03), 0), min((last + 1) * step + samples(0.12), len(x))
    return fade(causal(x[a:b], high(65, 2)), 0.01, 0.06)


def finished(x):
    return finish(x, LOUD, loudness, PEAK)


def pitch(x):
    """Median pitch of the voiced parts, Hz, from the autocorrelation of 40 ms frames."""
    from scipy.signal import resample_poly

    y, rate = resample_poly(x, 1, 4), RATE // 4
    size, step = int(0.04 * rate), int(0.01 * rate)
    if len(y) < 2 * size:
        return 0.0
    frames = np.lib.stride_tricks.sliding_window_view(y, size)[::step] * np.hanning(size)
    loud = np.mean(frames**2, axis=1)
    frames = frames[loud > 0.03 * loud.max()]
    power = np.abs(np.fft.rfft(frames, 2 * size)) ** 2
    same = np.fft.irfft(power)[:, :size] / (np.fft.irfft(np.abs(np.fft.rfft(np.hanning(size), 2 * size)) ** 2)[:size] + 1e-9)
    same /= same[:, :1]
    lags = np.arange(rate // 600, rate // 65)
    best = same[:, lags].argmax(axis=1)
    voiced = same[np.arange(len(same)), lags[best]] > 0.55
    return float(rate / np.median(lags[best[voiced]])) if voiced.any() else 0.0


def words_of(speaker):
    return plain(speaker.say)
