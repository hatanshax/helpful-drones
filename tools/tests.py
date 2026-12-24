#!/usr/bin/env python3
"""Runs the engine's tests, all but those whose outcome cannot have changed: a test program that is the same to the last byte has
passed on the same places before. With cargo-nextest at hand all of them share the processor, otherwise one program follows the
other."""

import json
import os
import subprocess
import sys
from pathlib import Path

from passed import ROOT, known, mark, remember

BUILD = ["cargo", "test", "--release", "--workspace", "--locked", "--no-run", "--message-format", "json-render-diagnostics"]


def programs() -> dict[str, tuple[str, str]]:
    """Builds all test programs. By the name nextest has for each: where it is, and the folder it belongs in."""
    built = subprocess.run(BUILD, cwd=ROOT, stdout=subprocess.PIPE, text=True)
    if built.returncode:
        sys.exit(built.returncode)
    out = {}
    for made in map(json.loads, filter(None, built.stdout.splitlines())):
        if made["reason"] == "compiler-artifact" and made["profile"]["test"] and made["executable"]:
            package, target, kind = made["package_id"].split("#")[-1].split("@")[0], made["target"]["name"], made["target"]["kind"][0]
            name = package + {"test": f"::{target}", "bin": f"::bin/{target}"}.get(kind, "")
            out[name] = made["executable"], os.path.dirname(made["manifest_path"])
    return out


def main() -> int:
    places, every = mark(ROOT / "sites"), programs()
    notes = {name: f"test-{mark(places, Path(file))}" for name, (file, _) in every.items()}
    due = [name for name in every if not known(notes[name])]
    print(f"{len(every) - len(due)} of {len(every)} test programs have passed before, and nothing has changed for them since", flush=True)
    # Every test keeps to one thread: there are more tests than threads.
    environment = {**os.environ, "RAYON_NUM_THREADS": "1"}
    if due and subprocess.run(["cargo", "nextest", "--version"], capture_output=True).returncode == 0:
        which = " + ".join(f"binary_id(={name})" for name in due)
        run = ["cargo", "nextest", "run", "--release", "--workspace", "--locked", "--no-tests", "pass", "-E", which]
        failed = due if subprocess.run(run, cwd=ROOT, env=environment).returncode else []
    else:
        failed = [name for name in due if subprocess.run([every[name][0]], cwd=every[name][1], env=environment).returncode]
    for name in set(due) - set(failed):
        remember(notes[name])
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
