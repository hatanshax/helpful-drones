#!/usr/bin/env python3
"""Has everything spoken that is new or changed; what is there and still right is left alone.

    python3 tools/sounds/voices.py [--plan] [--recast speaker…]

`voices.lock.json` notes for every file what it was made from and what a recogniser heard. The voices themselves lie in
`speech/voices`: one recording per speaker, from which all of their lines are spoken, so a line added next year has the same voice.
"""

import argparse
import hashlib
import json
import os
import shutil
import sys
from pathlib import Path

os.environ.setdefault("OMP_NUM_THREADS", "2")
sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import numpy as np  # noqa: E402

from kit import master  # noqa: E402
from kit.core import causal, convolve, fade, samples  # noqa: E402
from kit.space import buried, hollow  # noqa: E402
from speech.script import Script  # noqa: E402
from speech.studio import PASS, Order, Studio, finished, words_of  # noqa: E402

OUT = HERE.parents[1] / "game" / "assets" / "voices"
BANK = HERE / "speech" / "voices"
WORK = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "work" / "voices"


def mark(*parts):
    return hashlib.sha256("\n".join(map(str, parts)).encode()).hexdigest()[:16]


class Lock:
    """What each file was made from."""

    def __init__(self, path):
        self.path = path
        self.entries = json.loads(path.read_text()) if path.exists() else {}

    def holds(self, key, made_from, file):
        return file.exists() and self.entries.get(key, {}).get("from") == made_from

    def note(self, key, made_from, **more):
        self.entries[key] = {"from": made_from, **more}
        self.path.write_text(json.dumps(dict(sorted(self.entries.items())), ensure_ascii=False, indent=1) + "\n")


def under_rubble(x, seed):
    """The same call from inside a collapsed house: a dead little hollow, then debris that lets only the dark part through."""
    rng = np.random.default_rng(seed)
    x = np.concatenate([x, np.zeros(samples(0.35))])
    return fade(causal(convolve(x, hollow(rng, -3)), buried(rng, 0.9))[: len(x)], 0, 0.15)


def shouts(speaker):
    """The callers from afar."""
    return speaker.name.startswith("call_")


def file_of(speaker):
    return BANK / speaker.language / f"{speaker.name}.ogg"


def cast(speakers, lock, studio, plan):
    """Finds a voice for everybody who has none."""
    todo = [s for s in speakers if not lock.holds(f"voice/{s.key}", mark(s.describe, s.say), file_of(s))]
    print(f"{len(todo)} of {len(speakers)} voices to cast: {', '.join(s.key for s in todo)}")
    if plan or not todo:
        return
    orders = {s.key: Order(f"voice/{s.key}", s.language, words_of(s), s.say, describe=s.describe, pitch=s.pitch, shouted=shouts(s)) for s in todo}
    studio.record(list(orders.values()))
    for s in todo:
        best = orders[s.key].best
        master.write(file_of(s), finished(orders[s.key].sound), 7)
        lock.note(f"voice/{s.key}", mark(s.describe, s.say), heard=best["heard"], error=best["error"], nature=best["nature"], pitch=best["pitch"])


def speak(lines, lock, studio, plan):
    """Records what is missing or was made from other words or another voice."""

    def made_from(line):
        return mark(line.spoken, mark(line.speaker.describe, line.speaker.say))

    def file(line, more=""):
        return OUT / line.speaker.language / f"{line.name}{more}.ogg"

    todo = [line for line in lines if not lock.holds(line.key, made_from(line), file(line))]
    print(f"{len(todo)} of {len(lines)} lines to speak")
    if plan:
        print("\n".join(f"  {line.key}: {line.words}" for line in todo))
        return
    orders = {
        line.key: Order(line.key, line.speaker.language, line.words, line.spoken, voice=file_of(line.speaker), voice_says=words_of(line.speaker), shouted=shouts(line.speaker))
        for line in todo
    }
    studio.record(list(orders.values()))
    for line in todo:
        best, sound = orders[line.key].best, orders[line.key].sound
        master.write(file(line), finished(sound))
        if shouts(line.speaker):
            master.write(file(line, "_muffled"), finished(under_rubble(sound, int(made_from(line), 16))))
        lock.note(line.key, made_from(line), words=line.words, heard=best["heard"], error=best["error"], nature=best["nature"], seconds=best["seconds"])
    doubtful = [line for line in todo if orders[line.key].best["error"] > PASS]
    for line in doubtful:
        print(f"listen to {line.key}: should be “{line.words}”, heard “{orders[line.key].best['heard']}”")


def sweep(lines, lock):
    """Removes what this tool once made and nobody asks for any more."""
    wanted = {line.key for line in lines} | {f"voice/{line.speaker.key}" for line in lines}
    for key in [k for k in lock.entries if k not in wanted]:
        place = BANK if key.startswith("voice/") else OUT
        # With the notes Godot keeps beside them.
        for more in (".ogg", ".ogg.import", "_muffled.ogg", "_muffled.ogg.import"):
            (place / (key.removeprefix("voice/") + more)).unlink(missing_ok=True)
        del lock.entries[key]


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--plan", action="store_true", help="only say what is missing")
    ask.add_argument("--recast", nargs="*", default=[], help="look for a new voice, as ja/haruko")
    told = ask.parse_args()
    lines = Script().lines()
    lock, studio = Lock(HERE / "voices.lock.json"), Studio(WORK)
    for name in told.recast:
        lock.entries.pop(f"voice/{name}", None)
        for line in lines:
            if line.speaker.key == name:
                lock.entries.pop(line.key, None)
    if not told.plan:
        sweep(lines, lock)
    cast(list({line.speaker.key: line.speaker for line in lines}.values()), lock, studio, told.plan)
    speak(lines, lock, studio, told.plan)
    if not told.plan:
        shutil.rmtree(WORK, ignore_errors=True)


if __name__ == "__main__":
    main()
