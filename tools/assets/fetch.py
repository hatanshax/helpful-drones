#!/usr/bin/env python3
"""Download the raw CC0 / MIT source assets named in manifest.json into the cache.

    tools/assets/fetch.py [--cache DIR] [--only skies|surfaces|models|people]

The cache is disposable; the processed assets in game/assets are what the game loads.
Standard library only.
"""
import argparse
import concurrent.futures as cf
import hashlib
import json
import os
import pathlib
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).parent
AGENT = {"User-Agent": "asset-fetch/1.0"}
ROCKETBOX = "https://raw.githubusercontent.com/microsoft/Microsoft-Rocketbox/master/"
ROCKETBOX_TREE = "https://api.github.com/repos/microsoft/Microsoft-Rocketbox/git/trees/master?recursive=1"


def get(url: str) -> bytes:
    for attempt in range(5):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=120) as r:
                return r.read()
        except Exception as error:  # noqa: BLE001 - retried, then raised
            if attempt == 4:
                raise RuntimeError(f"{url}: {error}") from error
            time.sleep(1.5 * (attempt + 1))
    raise AssertionError


def save(url: str, path: pathlib.Path, md5: str | None = None) -> str:
    if path.exists() and (md5 is None or hashlib.md5(path.read_bytes()).hexdigest() == md5):
        return f"cached {path.name}"
    data = get(url)
    if md5 and hashlib.md5(data).hexdigest() != md5:
        raise RuntimeError(f"checksum mismatch: {url}")
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_suffix(path.suffix + ".part")
    part.write_bytes(data)
    part.rename(path)
    return f"got {path.name} {len(data) // 1024} KiB"


def polyhaven_files(asset: str) -> dict:
    return json.loads(get(f"https://api.polyhaven.com/files/{asset}"))


def plan_sky(asset: str, spec: dict, out: pathlib.Path):
    files = polyhaven_files(asset)
    light = files["hdri"][spec["light_resolution"]]["hdr"]
    yield light["url"], out / "skies" / f"{asset}.hdr", light["md5"]
    view = files["tonemapped"]  # 8k LDR for the picture; the small HDR lights the scene
    yield view["url"], out / "skies" / f"{asset}.jpg", view["md5"]


def plan_surface(asset: str, size: str, out: pathlib.Path):
    files = polyhaven_files(asset)
    wanted = {"diff": ("Diffuse", "diff"), "nor": ("nor_gl",), "arm": ("arm",), "rough": ("Rough",), "ao": ("AO",), "disp": ("Displacement",)}
    if "arm" in files:
        wanted.pop("rough"), wanted.pop("ao")
    for short, keys in wanted.items():
        for key in keys:
            if key in files and size in files[key]:
                pick = files[key][size]["jpg"]
                yield pick["url"], out / "surfaces" / asset / f"{short}.jpg", pick["md5"]
                break


def plan_model(asset: str, size: str, out: pathlib.Path):
    entry = polyhaven_files(asset)["gltf"][size]["gltf"]
    root = out / "models" / asset
    yield entry["url"], root / f"{asset}.gltf", entry["md5"]
    for name, item in entry["include"].items():
        yield item["url"], root / name, item["md5"]


def plan_people(spec: dict, out: pathlib.Path):
    tree = [x["path"] for x in json.loads(get(ROCKETBOX_TREE))["tree"] if x["type"] == "blob"]
    for avatar in spec["avatars"]:
        name = avatar.split("/")[-1]
        for path in tree:
            if not path.startswith(f"Assets/Avatars/{avatar}/"):
                continue
            leaf = path.split("/")[-1]
            if leaf == f"{name}.fbx" or leaf.endswith((".tga", ".TGA")):
                yield ROCKETBOX + path.replace(" ", "%20"), out / "people" / name / leaf, None
    for clip in spec["clips"]:
        found = [p for p in tree if p.split("/")[-1] == f"{clip}.max.fbx"]
        if not found:
            print("no such clip", clip, file=sys.stderr)
            continue
        yield ROCKETBOX + found[0].replace(" ", "%20"), out / "people" / "clips" / f"{clip}.fbx", None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", default=os.environ.get("HD_CACHE", str(pathlib.Path.home() / ".cache/helpful-drones")))
    parser.add_argument("--only", choices=["skies", "surfaces", "models", "people"])
    args = parser.parse_args()
    out = pathlib.Path(args.cache) / "raw"
    manifest = json.loads((HERE / "manifest.json").read_text())
    ph = manifest["polyhaven"]
    plans = []
    if args.only in (None, "skies"):
        plans += [(plan_sky, (i, ph["skies"], out)) for i in ph["skies"]["ids"]]
    if args.only in (None, "surfaces"):
        plans += [(plan_surface, (i, size, out)) for size, ids in ph["surfaces"].items() for i in ids]
    if args.only in (None, "models"):
        plans += [(plan_model, (i, size, out)) for size, ids in ph["models"].items() for i in ids]
    if args.only in (None, "people"):
        plans += [(plan_people, (manifest["rocketbox"], out))]
    failed = 0
    with cf.ThreadPoolExecutor(8) as pool:
        jobs = []
        for plan in cf.as_completed([pool.submit(lambda f=f, a=a: list(f(*a))) for f, a in plans]):
            try:
                jobs += [pool.submit(save, *item) for item in plan.result()]
            except Exception as error:  # noqa: BLE001
                failed += 1
                print("PLAN FAILED", error, file=sys.stderr)
        for job in cf.as_completed(jobs):
            try:
                job.result()
            except Exception as error:  # noqa: BLE001
                failed += 1
                print("FAILED", error, file=sys.stderr)
    print(f"done: {len(jobs)} files, {failed} failed, in {out}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
