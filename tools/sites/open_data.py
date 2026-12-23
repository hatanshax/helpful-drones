"""Real ground and what stands on it, from open data, in metres east and north of a place.

Heights: elevation tiles of 国土地理院 (https://maps.gsi.go.jp/development/ichiran.html#dem) in Japan, laser surveys of 1 and 5 m where there
are any, 10 m contours elsewhere; Terrain Tiles (https://registry.opendata.aws/terrain-tiles/) for the rest of the world.
Everything else: OpenStreetMap. What was fetched is kept in a folder and used again.
"""

import json
import math
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

#: Metres per degree of latitude, as in the Python package: what a real vehicle reports has to land on the same spot.
DEGREE = 111318.84502145034
AGENT = {"User-Agent": "asset-fetch/1.0"}
#: Public servers of the map, asked one after the other.
OVERPASS = ["https://overpass-api.de/api/interpreter", "https://overpass.private.coffee/api/interpreter", "https://overpass.kumi.systems/api/interpreter"]
#: What servers answer when they are busy, not when something is wrong.
BUSY = {429, 500, 502, 503, 504}
#: Finest first: address, zoom, and how many metres its samples lie apart.
JAPAN = [("https://cyberjapandata.gsi.go.jp/xyz/dem1a_png", 17, 1), ("https://cyberjapandata.gsi.go.jp/xyz/dem5a_png", 15, 5),
         ("https://cyberjapandata.gsi.go.jp/xyz/dem5b_png", 15, 5), ("https://cyberjapandata.gsi.go.jp/xyz/dem_png", 14, 10)]
WORLD = [("https://s3.amazonaws.com/elevation-tiles-prod/terrarium", 14, 30)]
#: What the sources ask to be told about them.
CREDIT = {
    "japan": "出典：国土地理院ウェブサイト https://maps.gsi.go.jp/development/ichiran.html\n地理院タイル（標高タイル（基盤地図情報数値標高モデル））を加工して作成",
    "world": "Elevation: Terrain Tiles, https://registry.opendata.aws/terrain-tiles/ (Mapzen; ArcticDEM, ASTER, SRTM, GMTED2010, ETOPO1 and national surveys)",
    "map": "© OpenStreetMap contributors, https://www.openstreetmap.org/copyright\nWhat was taken from their map is available under the Open Database License 1.0, https://opendatacommons.org/licenses/odbl/1-0/",
}


@dataclass
class Origin:
    lat: float
    lon: float

    def globe(self, x, y):
        lat = self.lat + y / DEGREE
        return lat, self.lon + x / DEGREE / np.cos(np.radians((lat + self.lat) / 2))

    def local(self, lat, lon):
        return (lon - self.lon) * DEGREE * np.cos(np.radians((lat + self.lat) / 2)), (lat - self.lat) * DEGREE

    @property
    def japan(self) -> bool:
        return 20 < self.lat < 46 and 122 < self.lon < 154

    @property
    def credit(self) -> str:
        return CREDIT["japan" if self.japan else "world"] + "\n\n" + CREDIT["map"]


@dataclass
class Way:
    """A line or an outline of the map with its tags."""
    tags: dict
    points: np.ndarray
    #: Outlines inside that do not belong to it.
    holes: list = field(default_factory=list)

    @property
    def closed(self) -> bool:
        return len(self.points) > 3 and np.allclose(self.points[0], self.points[-1])


class Store:
    def __init__(self, folder: Path):
        self.folder = folder
        folder.mkdir(parents=True, exist_ok=True)

    def get(self, name: str, *urls: str, data: bytes | None = None) -> bytes | None:
        """What is at an address, or at another one that has the same, or nothing if there is no such thing."""
        file, none = self.folder / name, self.folder / f"{name}.none"
        if file.exists():
            return file.read_bytes()
        if none.exists():
            return None
        for wait in (0, 5, 20, 60):
            time.sleep(wait)
            for url in urls:
                try:
                    with urllib.request.urlopen(urllib.request.Request(url, data, AGENT), timeout=180) as answer:
                        body = answer.read()
                    file.write_bytes(body)
                    return body
                except urllib.error.HTTPError as e:
                    if e.code == 404:
                        none.touch()
                        return None
                    if e.code not in BUSY:
                        raise
                    trouble = e
                except (urllib.error.URLError, TimeoutError) as e:
                    trouble = e
        raise SystemExit(f"{urls[0]} does not answer ({trouble}). Try again later: what has arrived is kept in {self.folder}.")


def heights(store: Store, origin: Origin, x, y, coarse: bool = False):
    """Elevations at places, NaN on the sea, and how many metres apart they were surveyed there; finer sources first unless
    `coarse` will do."""
    lat, lon = origin.globe(np.asarray(x, float), np.asarray(y, float))
    out, apart = np.full(lat.shape, np.nan), np.zeros(lat.shape, int)
    for url, zoom, step in (JAPAN[-1:] if coarse else JAPAN) if origin.japan else WORLD:
        open_ = np.isnan(out)
        if not open_.any():
            break
        out[open_] = _sample(store, url, zoom, lat[open_], lon[open_], _gsi if origin.japan else _terrarium)
        apart[open_] = step
    return out, apart


def _gsi(rgb):
    v = rgb[..., 0] * 65536.0 + rgb[..., 1] * 256.0 + rgb[..., 2]
    return np.where(v == 2**23, np.nan, np.where(v > 2**23, v - 2**24, v) * 0.01)


def _terrarium(rgb):
    z = rgb[..., 0] * 256.0 + rgb[..., 1] + rgb[..., 2] / 256.0 - 32768.0
    return np.where(z <= 0.0, np.nan, z)


def _sample(store, url, zoom, lat, lon, read):
    n = 2**zoom * 256
    px = (lon + 180) / 360 * n - 0.5
    py = (1 - np.arcsinh(np.tan(np.radians(lat))) / math.pi) / 2 * n - 0.5
    left, top = int(px.min()) // 256, int(py.min()) // 256
    wide, high = int(px.max() + 1) // 256 - left + 1, int(py.max() + 1) // 256 - top + 1
    mosaic = np.full((high * 256, wide * 256), np.nan)
    kind = url.rsplit("/", 1)[1]
    for j in range(high):
        for i in range(wide):
            name = f"{kind}-{zoom}-{left + i}-{top + j}.png"
            if store.get(name, f"{url}/{zoom}/{left + i}/{top + j}.png") is not None:
                mosaic[j * 256:j * 256 + 256, i * 256:i * 256 + 256] = read(np.asarray(Image.open(store.folder / name).convert("RGB"), float))
    return ndimage.map_coordinates(mosaic, [py - top * 256, px - left * 256], order=1, mode="nearest", prefilter=False)


def survey(store: Store, origin: Origin, half: float, kinds: list[str], name: str, middles: bool = False) -> list[Way]:
    """Everything of some kinds within a square of the map: a tag such as `building`, or `landuse=forest|meadow` for some of its
    values. Of many things their `middles` may do."""
    (south, west), (north, east) = (tuple(float(v) for v in origin.globe(s * half, s * half)) for s in (-1, 1))
    box = f"({south:.6f},{west:.6f},{north:.6f},{east:.6f})"
    pick = lambda k: '"{}"'.format(k) if "=" not in k else '"{}"~"^({})$"'.format(*k.split("="))  # noqa: E731
    wants = "".join(f"nwr[{pick(k)}]{box};" for k in kinds)
    body = store.get(f"{name}.json", *OVERPASS, data=urllib.parse.urlencode({"data": f"[out:json][timeout:120];({wants});out {'skel center' if middles else 'geom'};"}).encode())
    out = []
    for e in json.loads(body)["elements"]:
        tags = e.get("tags", {})
        if e["type"] == "node" or middles:
            out.append(Way(tags, _points(origin, [e.get("center", e)])))
        elif e["type"] == "way":
            out.append(Way(tags, _points(origin, e["geometry"])))
        else:
            rings = {role: _rings([_points(origin, m["geometry"]) for m in e["members"] if m.get("geometry") and (m["role"] == "inner") == (role == "inner")]) for role in ("outer", "inner")}
            out += [Way(tags, ring, rings["inner"]) for ring in rings["outer"]]
    return out


def _points(origin, geometry):
    lat, lon = (np.array([g[k] for g in geometry if g]) for k in ("lat", "lon"))
    return np.column_stack(origin.local(lat, lon))


def _rings(lines):
    """Pieces of an outline joined end to end."""
    lines, out = [np.asarray(line) for line in lines if len(line) > 1], []
    while lines:
        ring = lines.pop()
        while not np.allclose(ring[0], ring[-1], atol=0.01):
            k = next((k for k, line in enumerate(lines) if min(np.hypot(*(line[0] - ring[-1])), np.hypot(*(line[-1] - ring[-1]))) < 0.01), None)
            if k is None:
                break
            line = lines.pop(k)
            ring = np.vstack([ring, line[1:] if np.hypot(*(line[0] - ring[-1])) < 0.01 else line[-2::-1]])
        out.append(ring)
    return out
