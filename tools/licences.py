"""Collects the licences of the Rust libraries linked into the game, and the game's own, for its credits page.

    python3 tools/licences.py            # after a dependency changed
    python3 tools/licences.py --check    # fails if they are out of date
"""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "game/assets/licences/libraries.txt"
OWN = ROOT / "game/assets/licences/helpful-drones.txt"
LINKED = "hd-godot"
# Where a library lets us choose, the first of these.
PREFERRED = ["MIT", "ZLIB", "BSD", "MPL", "APACHE", "UNLICENSE"]


def linked(meta: dict) -> list[dict]:
    """Everything that ends up in the extension: no build scripts, no macros."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen, queue = set(), [i for i, p in packages.items() if p["name"] == LINKED]
    while queue:
        i = queue.pop()
        if i in seen or any("proc-macro" in t["kind"] for t in packages[i]["targets"]):
            continue
        seen.add(i)
        queue += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return sorted((packages[i] for i in seen if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))


def text(package: dict) -> str:
    folder = Path(package["manifest_path"]).parent
    files = [f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "UNLICENSE"))]
    for kind in PREFERRED:
        for f in sorted(files):
            if kind in f.name.upper():
                return f.read_text().strip()
    return sorted(files)[0].read_text().strip() if files else f"Licence: {package['license']}, https://spdx.org/licenses/{package['license']}.html"


def collect() -> str:
    run = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-unknown-linux-gnu"]
    meta = json.loads(subprocess.run(run, cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    groups: dict[str, list[dict]] = {}
    for p in linked(meta):
        groups.setdefault(text(p), []).append(p)
    parts = []
    for licence, packages in groups.items():
        names = ", ".join(f"{p['name']} {p['version']}" for p in packages)
        homes = "\n".join(dict.fromkeys(p["repository"] for p in packages if p["repository"]))
        parts.append(f"{names}\n{homes}\n\n{licence}\n")
    return "\n\n".join(parts)


if __name__ == "__main__":
    now, own = collect(), (ROOT / "LICENSE").read_text()
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != now:
            sys.exit(f"{OUT} is out of date: run python3 tools/licences.py")
        if not OWN.exists() or OWN.read_text() != own:
            sys.exit(f"{OWN} is out of date: run python3 tools/licences.py")
        sys.exit(0)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(now)
    OWN.write_text(own)
    print(f"{OUT}: {len(now) // 1024} KB, {OWN}: {len(own) // 1024} KB")
