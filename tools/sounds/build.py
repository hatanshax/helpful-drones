#!/usr/bin/env python3
"""Computes every sound of the game, and has the speech synthesisers say what is new.

    python3 tools/sounds/build.py [names…] [--jobs 5] [--list]

A name is a file (`rain_open`), a family (`knock_pipe`), a folder (`loop`, `shot`, `music`, `voices`) or a module (`water`).
"""

import argparse
import importlib
import os
import subprocess
import sys
import time
from concurrent.futures import ProcessPoolExecutor, as_completed
from pathlib import Path

for key in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"):
    os.environ.setdefault(key, "1")
sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "game" / "assets" / "sounds"
sys.path.insert(0, str(HERE))
MODULES = ("rotors", "machines", "weather", "water", "fire", "town", "impacts", "signals", "music")

LOOPED = """[remap]

importer="oggvorbisstr"
type="AudioStreamOggVorbis"

[deps]

source_file="res://assets/sounds/{path}"

[params]

loop=true
"""


def catalogue():
    from kit.catalogue import SOUNDS

    for module in MODULES:
        importlib.import_module(module)
    return SOUNDS


def chosen(names):
    sounds = catalogue()
    labels = {name: {name, s.family, s.module, s.kind.folder} for name, s in sounds.items()}
    if unknown := set(names) - set().union(*labels.values()):
        sys.exit(f"no such sound: {', '.join(sorted(unknown))}")
    return [name for name in sounds if not names or labels[name] & set(names)]


def make(name):
    from kit import master

    start = time.time()
    sound = catalogue()[name]
    x = sound.render()
    path = OUT / sound.kind.folder / f"{name}.ogg"
    master.write(path, x)
    if sound.kind.ring:
        # Godot fills in the rest and keeps it; writing it again would only change identifiers.
        note = path.with_suffix(".ogg.import")
        if not note.exists():
            note.write_text(LOOPED.format(path=f"{sound.kind.folder}/{name}.ogg"))
    return f"{name:22s} {x.shape[1] / 48000:6.2f} s  {path.stat().st_size / 1024:6.0f} kB  ({time.time() - start:.1f} s)"


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("names", nargs="*")
    ask.add_argument("--jobs", type=int, default=5)
    ask.add_argument("--list", action="store_true")
    told = ask.parse_args()
    speech = not told.names or "voices" in told.names
    names = [n for n in told.names if n != "voices"]
    todo = chosen(names) if names or not told.names else []
    if told.list:
        print("\n".join(todo))
        return
    with ProcessPoolExecutor(told.jobs) as pool:
        for job in as_completed([pool.submit(make, name) for name in todo]):
            print(job.result(), flush=True)
    if speech:
        subprocess.run([sys.executable, str(HERE / "voices.py")], check=True)


if __name__ == "__main__":
    main()
