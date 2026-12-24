#!/usr/bin/env python3
"""Runs a check unless it has passed before on exactly the same things.

    tools/passed.py NAME PATH… -- COMMAND…

Instead of a path it takes any other word that makes a difference, such as a version. What has passed is noted by content, not by
date, in `passed` below CARGO_TARGET_DIR: going back to an earlier state finds its note again. With AGAIN=1 in the environment
everything runs."""

import hashlib
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NOTES = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "passed"


def files(path: Path) -> list[Path]:
    """The files at or below a path that git would keep, or the path itself if git knows nothing of it."""
    if path.is_file():
        return [path]
    told = subprocess.run(["git", "ls-files", "-coz", "--exclude-standard", "--", path], cwd=ROOT, capture_output=True, text=True)
    if told.returncode == 0:
        return sorted(ROOT / f for f in told.stdout.split("\0") if f and (ROOT / f).is_file())
    return sorted(f for f in path.rglob("*") if f.is_file() and not {".godot", "__pycache__"} & set(f.parts))


def mark(*of: object) -> str:
    """One name for the contents of all these files and words."""
    all = hashlib.sha256()
    for thing in of:
        if isinstance(thing, Path):
            for file in files(thing):
                all.update(f"\0{file.relative_to(thing) if thing.is_dir() else file.name}\0".encode() + file.read_bytes())
        else:
            all.update(f"\0{thing}\0".encode())
    return all.hexdigest()[:32]


def known(note: str) -> bool:
    return not os.environ.get("AGAIN") and (NOTES / note).exists()


def remember(note: str) -> None:
    NOTES.mkdir(parents=True, exist_ok=True)
    (NOTES / note).touch()


def main() -> int:
    name, *rest = sys.argv[1:]
    paths, command = rest[: rest.index("--")], rest[rest.index("--") + 1 :]
    note = f"{name}-{mark(*(Path(p).resolve() if Path(p).exists() else p for p in paths), *command)}"
    if known(note):
        print(f"{name}: passed before, and nothing has changed since")
        return 0
    code = subprocess.run(command).returncode
    if code == 0:
        remember(note)
    return code


if __name__ == "__main__":
    sys.exit(main())
