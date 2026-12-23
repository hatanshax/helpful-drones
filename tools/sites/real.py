#!/usr/bin/env python3
"""Makes a site of a real place: its ground, water, roads, buildings, fences and woods, from open data.

    python3 tools/sites/real.py NAME LAT LON [--half 200] [--ja NAME] [--en NAME] [--preview out.png]

writes `sites/NAME` with a search exercise to start from. What the maps do not know is not there: overhead wires, garden walls,
parked cars, what a house is made of. A script of its own can add what is known about a place, as `rtf.py` does.
"""

import argparse
import math
import os
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage
from scipy.spatial import ConvexHull, cKDTree

sys.path.insert(0, str(Path(__file__).parent))
import far  # noqa: E402
import preview  # noqa: E402
from ground import SURFACE, Land, save, scatter, write  # noqa: E402
from open_data import Origin, Store, heights, survey  # noqa: E402

SITES = Path(os.environ.get("HD_SITES", Path(__file__).resolve().parents[2] / "sites"))
CACHE = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw" / "real"

NEAR = ["highway", "building", "natural", "landuse", "waterway", "barrier", "leisure", "amenity", "power", "aeroway"]
# Class, width and surface of a road, by the tag of the map.
ROADS = {
    "motorway": ("highway", 9.0, "asphalt"), "trunk": ("highway", 8.0, "asphalt"), "primary": ("highway", 7.5, "asphalt"), "secondary": ("highway", 7.0, "asphalt"),
    "tertiary": ("highway", 6.5, "asphalt"), "unclassified": ("lane", 5.0, "asphalt"), "residential": ("lane", 4.5, "asphalt"), "living_street": ("lane", 4.0, "asphalt"),
    "service": ("lane", 4.0, "asphalt"), "track": ("lane", 3.0, "gravel"), "raceway": ("lane", 6.0, "asphalt"), "pedestrian": ("path", 3.0, "concrete"),
    "cycleway": ("path", 2.0, "asphalt"), "footway": ("path", 1.8, "gravel"), "path": ("path", 1.4, "soil"), "steps": ("path", 1.6, "concrete"),
}
LOOSE = {"unpaved", "gravel", "fine_gravel", "compacted", "dirt", "ground", "earth", "grass", "sand", "mud", "pebblestone"}
GROUND = {
    "soil": {"farmland", "farmyard", "construction", "brownfield", "greenfield", "allotments", "orchard", "vineyard", "plant_nursery", "landfill"},
    "gravel": {"railway", "quarry", "scree", "shingle", "bare_rock", "industrial", "depot", "port"}, "sand": {"beach", "sand", "dune"}, "mud": {"wetland", "mud"},
    "asphalt": {"parking", "apron", "runway"}, "concrete": {"helipad"},
}
BUILT = {"residential", "commercial", "retail", "industrial", "education", "institutional", "garages", "school", "university", "hospital"}
WOODS = {"wood", "forest", "scrub"}
HALLS = {"industrial", "warehouse", "hangar", "barn", "garages", "greenhouse", "sports_hall", "roof", "carport", "train_station", "supermarket", "farm_auxiliary", "storage_tank", "manufacture"}
BLOCKS = {"apartments", "school", "hospital", "office", "commercial", "public", "civic", "government", "hotel", "university", "college", "dormitory", "kindergarten", "retail", "fire_station", "clinic", "parking"}
WALLS = ["plaster_white", "plaster_beige", "plaster_yellow", "plaster_grey", "cedar_wall", "cladding"]
ROOFS = ["tile_grey"] * 4 + ["tile_dark"] * 4 + ["sheet_metal"] * 2 + ["tile_clay"]
FENCES = {"fence": (1.6, "aluminium"), "guard_rail": (0.8, "aluminium"), "wall": (1.4, "concrete_block"), "city_wall": (3.0, "concrete"), "retaining_wall": (1.0, "concrete")}
MEALS = {"restaurant", "cafe", "fast_food", "bar", "pub", "biergarten", "food_court"}
MODULE = 1.82


def number(text, default):
    """The first number in a tag such as `4.5 m`."""
    try:
        return float(str(text).replace(",", ".").split()[0].split(";")[0])
    except (ValueError, IndexError):
        return default


def spread(points, step=1.0):
    """The same line with a point every `step` metres or closer."""
    out = [points[:1]]
    for a, b in zip(points[:-1], points[1:]):
        n = max(math.ceil(np.hypot(*(b - a)) / step), 1)
        out.append(a + (b - a) * (np.arange(1, n + 1) / n)[:, None])
    return np.vstack(out)


def within(points, half):
    """The stretches of a line that lie inside a square."""
    keep = np.abs(points).max(axis=1) <= half
    groups, _ = ndimage.label(keep)
    return [points[groups == k] for k in range(1, groups.max() + 1) if (groups == k).sum() > 1]


def along(here, start):
    """Metres from some cells to every other of an area without leaving it."""
    out, front, far_ = np.full(here.shape, np.inf), start & here, 0.0
    while front.any():
        out[front] = far_
        # Straight and diagonal steps in turn come close to a circle.
        reach = np.ones((3, 3)) if int(far_) % 2 else ndimage.generate_binary_structure(2, 1)
        front = ndimage.binary_dilation(front, reach) & here & np.isinf(out)
        far_ += 1.0
    return out


def area(p):
    return abs(np.dot(p[:-1, 0], p[1:, 1]) - np.dot(p[1:, 0], p[:-1, 1])) / 2


def box(points):
    """The smallest rectangle round an outline: its middle, its size with the longer side first, and its turn in radians."""
    p = points[ConvexHull(points).vertices]
    best = None
    for a, b in zip(p, np.roll(p, -1, axis=0)):
        turn = math.atan2(b[1] - a[1], b[0] - a[0])
        axes = np.array([[math.cos(turn), math.sin(turn)], [-math.sin(turn), math.cos(turn)]])
        q = p @ axes.T
        size, middle = np.ptp(q, axis=0), (q.max(axis=0) + q.min(axis=0)) / 2
        if best is None or size.prod() < best[1].prod():
            best = middle @ axes, size, turn
    middle, size, turn = best
    return (middle, size, turn) if size[0] >= size[1] else (middle, size[::-1], turn + math.pi / 2)


def largest(cells):
    """The largest rectangle of set cells: its first row and column, and the ones after its last."""
    best, high = (0, (0, 0, 0, 0)), np.zeros(cells.shape[1] + 1, int)
    for y, row in enumerate(cells):
        high[:-1] = np.where(row, high[:-1] + 1, 0)
        stack = []
        for x, h in enumerate(high):
            start = x
            while stack and stack[-1][1] >= h:
                start, tall = stack.pop()
                best = max(best, (tall * (x - start), (y + 1 - tall, start, y + 1, x)))
            stack.append((start, h))
    return best[1]


def blocks(way):
    """The rectangles that make up an outline: one for most houses, several for the wings of a school."""
    middle, size, turn = box(way.points)
    if area(way.points) - sum(map(area, way.holes)) > 0.76 * size.prod() or size[1] < 9:
        return [(middle, size, turn)]
    axes = np.array([[math.cos(turn), math.sin(turn)], [-math.sin(turn), math.cos(turn)]])
    n = np.maximum(size.round().astype(int), 1)
    image = Image.new("1", tuple(map(int, n)))
    for ring, fill in [(way.points, 1)] + [(h, 0) for h in way.holes]:
        ImageDraw.Draw(image).polygon([tuple(q) for q in ((ring - middle) @ axes.T / size + 0.5) * n - 0.5], fill=fill)
    left, whole, out = np.array(image), np.array(image).sum(), []
    while left.sum() > 0.1 * whole:
        y0, x0, y1, x1 = largest(left)
        if min(y1 - y0, x1 - x0) < 4:
            break
        left[y0:y1, x0:x1] = False
        part = np.array([x1 - x0, y1 - y0]) * size / n
        at = middle + ((np.array([x0 + x1, y0 + y1]) / 2 / n - 0.5) * size) @ axes
        out.append((at, part, turn) if part[0] >= part[1] else (at, part[::-1], turn + math.pi / 2))
    return out or [(middle, size, turn)]


class Place:
    """A square of the world on its way to becoming a site. What is drawn later adapts to what is there."""

    def __init__(self, name, lat, lon, half=200):
        self.name, self.half, self.origin = name, half, Origin(lat, lon)
        self.store = Store(CACHE / name)
        self.land, self.rng, self.noise = Land(half, 1.0, seed=1), np.random.default_rng(1), far.Noise(7)
        self.near = survey(self.store, self.origin, half + 40, NEAR, "near")
        self.waters = {}
        self.roads, self.bridges, self.tunnels, self.buildings, self.fences, self.props, self.slabs, self.lines, self.poles, self.wires, self.places = ([] for _ in range(11))
        self.trees = dict(cedar=[], oak=[], pine=[])
        self.lay_ground()

    def tagged(self, key, *values):
        return [w for w in self.near if (w.tags.get(key) in values if values else key in w.tags)]

    def mask(self, ways, half=None, n=None):
        """The cells of a grid, this one's unless told otherwise, that lie in any of these areas."""
        half, n = half or self.half, n or self.land.n
        out = np.zeros((n, n), bool)
        plain, pierced = [w for w in ways if not w.holes], [w for w in ways if w.holes]
        for group in [plain] + [[w] for w in pierced]:
            image = Image.new("1", (n, n))
            draw = ImageDraw.Draw(image)
            for w in group:
                for ring, fill in [(w.points, 1)] + [(h, 0) for h in w.holes]:
                    if len(ring) > 2:
                        draw.polygon([tuple(q) for q in (ring + half) / (2 * half) * (n - 1)], fill=fill)
            out |= np.array(image)
        return out

    # --- What the maps say --------------------------------------------------------------------------------------
    def lay_ground(self):
        land = self.land
        z, apart = heights(self.store, self.origin, land.x, land.y)
        self.apart = int(np.median(apart))
        self.sea = np.isnan(z)
        #: Elevation of the water's surface, NaN on dry land.
        self.level = np.where(self.sea, 0.0, np.nan)
        # Low numbers keep the most precision, and by the sea nothing should be shifted at all.
        self.datum = 0.0 if self.sea.any() else float(np.floor(np.nanmin(z)))
        if self.sea.any():
            z = np.where(self.sea, -np.minimum(0.4 + 0.07 * ndimage.distance_transform_edt(self.sea), 6), z)
            self.waters.update(coast=True)
        # A wall that crosses the grid at an angle would look like a saw; and what was surveyed coarsely has facets.
        z = z - self.datum
        land.z = np.where(apart > 1, ndimage.gaussian_filter(z, max(self.apart, apart.max()) / 4), ndimage.gaussian_filter(z, 0.7))
        use = lambda w: {w.tags.get(k) for k in ("natural", "landuse", "leisure", "amenity", "aeroway")}  # noqa: E731
        patches = land.noise(14, 3)
        # Between houses that stand close there is little green.
        houses = self.mask([w for w in self.tagged("building") if w.closed])
        close = ndimage.uniform_filter(houses.astype(float), 41) > 0.22
        built = self.mask([w for w in self.near if w.closed and use(w) & BUILT]) | close
        land.kind[built & (patches > np.where(close, -0.5, -0.1))] = SURFACE["soil"]
        land.kind[built & (patches > np.where(close, -0.2, 0.25))] = SURFACE["gravel"]
        for kind, uses in GROUND.items():
            land.kind[self.mask([w for w in self.near if w.closed and use(w) & uses and not use(w) & BUILT])] = SURFACE[kind]
        land.kind[self.sea] = SURFACE["sand"]

    def lay_water(self):
        """Ponds, canals and rivers. Lasers get no echo from water: across it surveys only guess, often too high. Its level shows
        where it meets the bank, and the bed has to be made up."""
        ways = [w for w in self.tagged("natural", "water") + self.tagged("waterway", "riverbank", "dock") if w.closed]
        groups, count = ndimage.label(self.mask(ways) & ~self.sea, np.ones((3, 3)))
        rivers = []
        for k in range(1, count + 1):
            here = groups == k
            if here.sum() < 12:
                continue
            wide = 2 * ndimage.distance_transform_edt(here).max()
            if here.sum() < 5 * wide**2:
                self.pool(here, float(np.percentile(self.land.z[ndimage.binary_dilation(here, iterations=3)], 15)))
                continue
            here, level, falls, mouth = self.run(here, int(np.clip(wide / 2, 3, 10)))
            self.pool(here, level)
            if mouth is not None and wide > 5:
                rivers.append((here, falls, mouth))
        if rivers:
            self.lay_river(*max(rivers, key=lambda r: r[0].sum()))

    def pool(self, here, level, deep=None):
        """Fills an area to a level, the same everywhere or not, and digs its bed."""
        away = ndimage.distance_transform_edt(here)
        deep = deep or float(np.clip(0.12 * away.max(), 0.5, 3))
        self.level = np.where(here, level, self.level)
        self.land.z = np.where(here, level - np.minimum(0.35 * away, deep), self.land.z)
        self.land.kind[here] = SURFACE["gravel"]

    def run(self, here, bank):
        """Water that flows along a course: its cells, its level there, how steeply it falls, and where it comes in."""
        land, z = self.land, self.land.z
        band = ndimage.binary_dilation(here, iterations=bank)
        rim = here & (np.maximum(np.abs(land.x), np.abs(land.y)) > self.half - 2.5)
        ends, n = ndimage.label(rim, np.ones((3, 3)))
        low = lambda cells: np.percentile(z[ndimage.binary_dilation(cells, iterations=bank) & band], 15)  # noqa: E731
        if n > 1:
            first = ends == 1 + int(np.argmax([low(ends == e) for e in range(1, n + 1)]))
        else:
            # The furthest from anywhere is an end, and the furthest from that is the other one.
            some = along(here, np.arange(here.size).reshape(here.shape) == np.flatnonzero(here)[0])
            one = here & (some == some[here].max())
            other = along(here, one)
            two = here & (other == other[here].max())
            first = max(one, two, key=low)
        far_, step = along(band, first), 8.0
        inside = np.isfinite(far_)
        k = (far_[inside] / step).astype(int)
        line = np.array([np.percentile(z[inside][k == i], 15) for i in range(k.max() + 1)])
        # Water does not run uphill, whatever the bridges and trees in the survey say.
        line = ndimage.median_filter(line, 5, mode="nearest")
        line = (np.minimum.accumulate(line) + np.maximum.accumulate(line[::-1])[::-1]) / 2
        level = np.interp(np.where(inside, far_, 0), (np.arange(len(line)) + 0.5) * step, ndimage.gaussian_filter1d(line, 1.5, mode="nearest"))
        falls = -np.diff(line) / step
        wet = ndimage.binary_closing(np.pad(here | inside & (z < level), 4, mode="edge"), iterations=3)[4:-4, 4:-4]
        return wet, level, (float(np.percentile(falls, 25)), float(falls.mean())), first if n > 1 else None

    def lay_river(self, here, falls, mouth):
        """The largest water that crosses the map flows: in where it is highest, and off the map where it is lowest."""
        land = self.land
        at = np.array([land.x[mouth].mean(), land.y[mouth].mean()])
        near = here & (np.hypot(land.x - at[0], land.y - at[1]) < 40)
        course = np.array([land.x[near].mean(), land.y[near].mean()]) - at
        far_ = along(here, mouth)
        wide, deep = here.sum() / far_[np.isfinite(far_)].max(), (self.level - land.z)[here].mean()
        # What fills its bed no higher than was measured, by Manning's formula for a natural channel, where it runs gently.
        calm = float(wide * deep ** (5 / 3) * math.sqrt(max(falls[0], 4e-4)) / 0.04)
        x, y = land.x[mouth], land.y[mouth]
        inflow = [(float(x.min()) - 0.1, float(y.min()) - 0.1), (float(x.max()) + 0.1, float(y.max()) + 0.1)]
        self.waters.update(river=dict(inflow=inflow, course=tuple(course / np.hypot(*course)), calm=round(calm, 1)), fall=round(max(falls[1], 5e-4) * 1000, 2))

    def lay_roads(self):
        ways = []
        for w in self.tagged("highway"):
            sort = w.tags["highway"].removesuffix("_link")
            if sort not in ROADS or w.tags.get("tunnel", "no") != "no" or w.tags.get("area") == "yes" or len(w.points) < 2 or w.tags.get("indoor") == "yes":
                continue
            look, wide, surface = ROADS[sort]
            if look == "highway" and "lanes" in w.tags:
                wide = max(3.1 * number(w.tags["lanes"], 2), 5.5)
            wide = float(np.clip(number(w.tags.get("width"), wide), 1.0, 20.0))
            told = w.tags.get("surface")
            surface = ("gravel" if surface == "asphalt" else surface) if told in LOOSE else "asphalt" if told in ("asphalt", "paved") else "concrete" if told == "concrete" else surface
            ways.append((look, wide, surface, w))
        # The big ones last, so that small ones meet them flush.
        ways.sort(key=lambda r: (["path", "lane", "highway"].index(r[0]), r[1]))
        for look, wide, surface, w in ways:
            for line in within(spread(w.points), self.half + 8):
                if w.tags.get("bridge", "no") == "no":
                    self.road(line, wide, look, surface)
        for look, wide, _, w in ways:
            if w.tags.get("bridge", "no") != "no" and np.abs(w.points).max() < self.half - 2:
                self.bridge(w.points[0], w.points[-1], wide + (1.0 if look != "path" else 0.4))

    def road(self, line, wide, look="lane", surface="asphalt", level=None):
        """Along a line with a point every metre or so. Where the survey is fine, it knows how the road lies."""
        fine = self.apart <= 1
        self.land.pave(line, wide, surface, level=level, skirt=1.0 if fine else 4.0, soften=5 if fine else 14)
        self.roads.append(dict(points=[tuple(p) for p in line[:-1:5]] + [tuple(line[-1])], width=wide, **{"class": look}))

    def bridge(self, a, b, wide, level=None, piers=None):
        """In flat pieces a hand's breadth apart, if its ends are not equally high."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        ends = [float(self.land.at(*p)) for p in (a, b)] if level is None else [level, level]
        long, n = float(np.hypot(*(b - a))), max(math.ceil(abs(ends[1] - ends[0]) / 0.12), 1)
        if long < 3:
            return
        piers = (np.arange(1, round(long / 22)) * long / round(long / 22) if long > 30 else []) if piers is None else piers
        for k in range(n):
            s, e = k / n, (k + 1) / n
            self.bridges.append(dict(ends=[tuple(a + (b - a) * s), tuple(a + (b - a) * e)], width=wide, level=ends[0] + (ends[1] - ends[0]) * (s + e) / 2,
                                     piers=[float(p - s * long) for p in piers if s * long <= p < e * long]))

    def lay_buildings(self):
        roads = np.vstack([r["points"] for r in self.roads]) if self.roads else np.zeros((1, 2))
        streets = cKDTree(roads)
        for w in self.tagged("building"):
            if not w.closed or area(w.points) < 14 or w.tags["building"] in ("no", "ruins", "collapsed") or w.tags.get("location") == "underground":
                continue
            for middle, size, turn in blocks(w):
                if np.abs(middle).max() + np.hypot(*size) / 2 > self.half - 1:
                    continue
                facts = shape(w.tags, size, self.rng)
                # Its front looks at the street.
                way = roads[streets.query(middle)[1]] - middle
                if way @ np.array([math.sin(turn), -math.cos(turn)]) < 0:
                    turn += math.pi
                name = {"name": dict(ja=w.tags["name"], en=w.tags.get("name:en", w.tags["name"]))} if "name" in w.tags else {}
                self.building(tuple(middle), math.degrees(turn), **facts, **name)

    def building(self, at, yaw, kind, size, **facts):
        self.land.pad(at, size, yaw, margin=1.0, skirt=2.0)
        n = len(self.buildings) + 1
        self.buildings.append(dict(id=f"b{n:03d}", kind=kind, at=at, yaw=round(yaw % 360, 2), size=size, seed=n) | dict(wall="plaster_white", skin="bitumen") | facts)
        return self.buildings[-1]

    def lay_fences(self):
        for w in self.tagged("barrier"):
            if w.tags["barrier"] == "hedge" and len(w.points) > 1:
                for line in within(spread(w.points), self.half - 2):
                    self.props += [dict(kind="shrub", at=tuple(p), yaw=float(self.rng.uniform(0, 360)), scale=float(self.rng.uniform(0.9, 1.3))) for p in line[:200]]
            if w.tags["barrier"] in FENCES and len(w.points) > 1:
                high, skin = FENCES[w.tags["barrier"]]
                for line in within(spread(w.points, 2.0), self.half - 1):
                    self.fences.append(dict(points=[tuple(p) for p in line], height=float(np.clip(number(w.tags.get("height"), high), 0.4, 4)), skin=skin))
        # Wires are only there if somebody mapped the poles that carry them.
        for w in self.tagged("power", "minor_line"):
            for line in within(w.points, self.half - 1):
                first = len(self.poles)
                self.poles += [dict(at=tuple(p), yaw=math.degrees(math.atan2(*(line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)])[::-1]))) for i, p in enumerate(line)]
                self.wires += [[k, k + 1] for k in range(first, len(self.poles) - 1)]

    def lay_woods(self):
        """Trees one by one where they are mapped, and scattered where only their wood is."""
        lines = [np.array(r["points"]) for r in self.roads]
        open_ = np.ones_like(self.sea)
        if lines:
            open_ &= self.land.near(np.vstack([spread(line, 2.0) for line in lines]))[0] > 4.5
        for b in self.buildings:
            open_ &= np.hypot(self.land.x - b["at"][0], self.land.y - b["at"][1]) > math.hypot(*b["size"]) / 2 + 2
        cell = lambda x, y: (int(round(y + self.half)), int(round(x + self.half)))  # noqa: E731
        groves = [w for w in self.near if w.closed and {w.tags.get("natural"), w.tags.get("landuse")} & WOODS]
        wood = self.mask(groves) & open_ & np.isnan(self.level)
        for x, y in scatter(self.rng, self.land, int(min(wood.sum() / 13, 3500)), 3.1, lambda x, y: wood[cell(x, y)]):
            self.tree(x, y, {})
        for w in self.tagged("natural", "tree", "tree_row"):
            for p in spread(w.points, 6.0)[:: 1 if len(w.points) > 1 else 2] if len(w.points) > 1 else w.points:
                if np.abs(p).max() < self.half - 3 and np.isnan(self.level[cell(*p)]):
                    self.tree(*p, w.tags)

    def tree(self, x, y, tags):
        leaves = tags.get("leaf_type")
        needles = leaves == "needleleaved" or leaves is None and self.origin.japan and self.noise(x, y, 70, 2) > 0.0
        kind = ("pine" if self.sea.any() and self.land.at(x, y) < 6 else "cedar") if needles else "oak"
        self.trees[kind].append([float(x), float(y), float(self.rng.uniform(0.6, 1.1)), float(self.rng.uniform(0, 360))])

    def lay_names(self, most=12):
        """Of the largest things that have one, except for shops, which come and go."""
        named = {}
        for w in self.near:
            if "name" in w.tags and w.closed and not {"highway", "waterway", "shop", "office", "tourism"} & set(w.tags) and w.tags.get("amenity") not in MEALS and np.abs(box(w.points)[0]).max() < self.half:
                named.setdefault(w.tags["name"], w)
        for name, w in sorted(named.items(), key=lambda n: -area(n[1].points))[:most]:
            x, y = box(w.points)[0]
            self.places.append(dict(name=dict(ja=name, en=w.tags.get("name:en", name)), at=(float(x), float(y), float(self.land.at(x, y)))))

    def lay_banks(self):
        """Grass grows on the banks of rivers and ponds, but where they are as steep as walls they are walls."""
        kind, wet = self.land.kind, ~np.isnan(self.level) & ~self.sea
        gy, gx = np.gradient(self.land.z)
        steep, paved = np.hypot(gx, gy), np.isin(kind, [SURFACE["asphalt"], SURFACE["concrete"]])
        bank = ndimage.binary_dilation(wet, iterations=12) & ~wet & ~self.sea & ~paved
        kind[bank & (steep > 0.25)] = SURFACE["grass"]
        kind[bank & (steep > 1.2) & ndimage.binary_dilation(paved, iterations=14)] = SURFACE["concrete"]

    def lay_everything(self):
        for step in (self.lay_water, self.lay_roads, self.lay_buildings, self.lay_fences, self.lay_banks, self.lay_woods, self.lay_names):
            step()

    # --- Beyond the edge ------------------------------------------------------------------------------------------
    def surround(self, reach=3600.0, houses=700.0):
        """The same land further out, for the eye only."""
        wide = survey(self.store, self.origin, reach, ["natural=wood|scrub|water", "landuse=forest|residential|retail|commercial|industrial"], "wide")
        n = far.PICTURE
        cell = 2 * reach / n
        area_ = lambda *uses: self.mask([w for w in wide if w.closed and {w.tags.get("natural"), w.tags.get("landuse")} & set(uses)], reach, n)  # noqa: E731
        wood, town = area_(*WOODS).astype(float), area_("residential", "retail", "commercial", "industrial").astype(float)
        # Where many buildings stand, there is a town, whether or not somebody drew its outline.
        spots = np.vstack([w.points for w in survey(self.store, self.origin, 1800.0, ["building"], "town", middles=True)] or [np.zeros((0, 2))])
        count, _, _ = np.histogram2d(spots[:, 1], spots[:, 0], n, [[-reach, reach]] * 2)
        town = np.maximum(town, np.clip(ndimage.gaussian_filter(count, 30 / cell) / cell**2 * 900, 0, 1))
        axis = (np.arange(n) + 0.5) / n * 2 * reach - reach
        x, y = np.meshgrid(axis, axis)
        water = np.isnan(heights(self.store, self.origin, x, y, coarse=True)[0]) | area_("water")
        shore = (ndimage.distance_transform_edt(~water) - ndimage.distance_transform_edt(water)) * cell

        def landform(px, py):
            z = heights(self.store, self.origin, px, py, coarse=True)[0] - self.datum
            return np.where(np.isnan(z), -5.0 - self.datum, z)

        spec, rings, picture = far.around(self.land, landform, lambda *_: shore, lambda *_: (wood, town), reach)
        on = lambda px, py: far.height_at(spec, rings, px, py)  # noqa: E731
        spec["flush"] = True
        spec["houses"], rng = [], np.random.default_rng(17)
        for w in survey(self.store, self.origin, houses, ["building"], "houses"):
            if not w.closed or area(w.points) < 30 or np.abs(w.points).max(axis=0).max() < self.half + 1:
                continue
            for middle, size, turn in blocks(w):
                rim = float(np.abs(middle).max())
                if self.half + np.hypot(*size) / 2 < rim < houses and len(spec["houses"]) < 900:
                    spec["houses"].append(dict(id=f"o{len(spec['houses'])}", at=tuple(middle), z=on(*middle), yaw=round(math.degrees(turn) % 360, 1), seed=1000 + len(spec["houses"]), **shape(w.tags, size, rng)))
        spec["trees"] = dict(cedar=[], oak=[])
        px, py = rng.uniform(-520, 520, (2, 60000))
        rim = np.maximum(np.abs(px), np.abs(py))
        keep = wood[((py + reach) / cell).astype(int), ((px + reach) / cell).astype(int)] > 0
        keep &= (rim > self.half + 3) & (rng.random(len(px)) < np.interp(rim, [self.half, self.half + 120, 520], [0.95, 0.6, 0.2]))
        for a, b in zip(px[keep], py[keep]):
            spec["trees"]["cedar" if self.origin.japan and self.noise(a, b, 70, 2) > -0.05 else "oak"].append([float(a), float(b), on(a, b), float(rng.uniform(0.85, 1.35)), float(rng.uniform(0, 360))])
        self.far = spec, rings, picture

    # --- On to the disk ----------------------------------------------------------------------------------------------
    def save(self, ja, en, credit=""):
        folder = SITES / self.name
        folder.mkdir(parents=True, exist_ok=True)
        spec, rings, picture = self.far
        far.save(folder, rings, picture)
        half = float(self.half)
        write(folder, "site.json", dict(
            id=self.name, name=dict(ja=ja, en=en), credit="\n\n".join(filter(None, [credit, self.origin.credit])),
            geo=dict(lat=self.origin.lat, lon=self.origin.lon, alt=self.datum), grid=dict(origin=(-half, -half), cell=1.0, nx=self.land.n, ny=self.land.n),
            waters=self.waters if self.waters or not np.isnan(self.level).all() else None, roads=self.roads, buildings=self.buildings, fences=self.fences, poles=self.poles, wires=self.wires, bridges=self.bridges, tunnels=self.tunnels, slabs=self.slabs, lines=self.lines,
            props=self.props, places=self.places, trees=self.trees, far=spec))
        save(folder, None, self.land)
        inland = np.where(self.sea, np.nan, self.level)
        if np.isnan(inland).all():
            (folder / "water.f32").unlink(missing_ok=True)
        else:
            inland.astype("<f4").tofile(folder / "water.f32")
        print(f"{folder}: {len(self.roads)} roads, {len(self.buildings)} buildings, {sum(map(len, self.trees.values()))} trees; heights {self.land.z.min():.1f} to {self.land.z.max():.1f} m above {self.datum:.0f} m, "
              f"surveyed every {self.apart} m; around it {len(spec['houses'])} buildings, {sum(map(len, spec['trees'].values()))} trees; {(~np.isnan(self.level)).mean():.0%} of it water")

    def preview(self, path):
        preview.save(path, self.land, self.buildings, self.trees, self.poles, self.slabs, self.lines, self.props, wet=~np.isnan(self.level))


def shape(tags, size, rng):
    """Kind, size and looks of a building, as far as its tags tell and guessed from its size where they do not."""
    use, ground = tags.get("building", "yes"), float(np.prod(size))
    levels = number(tags.get("building:levels"), 0) or round(number(tags.get("height"), 0) / 3.2)
    if use in BLOCKS or "amenity" in tags or "office" in tags or use == "yes" and (levels > 2 or levels == 2 and ground > 200):
        kind = "block"
    elif use in HALLS and min(size) >= 6 or use == "yes" and ground > 320:
        kind = "hall"
    elif ground > 260:
        kind = "block"
    else:
        kind = "house"
    if kind == "house":
        # Mapped are the eaves; the frame stands inside them on a module of its own.
        size = [max(round((s - 0.9) / MODULE), least) * MODULE for s, least in zip(size, (3, 2))]
        flat = {"roof": "flat"} if tags.get("roof:shape") == "flat" else {}
        return dict(kind=kind, size=[round(s, 3) for s in size], floors=int(np.clip(levels or (2 if ground > 45 else 1), 1, 2)), wall=str(rng.choice(WALLS)), skin=str(rng.choice(ROOFS)), **flat)
    size = [float(s) for s in np.maximum(size, 6.0)]
    if kind == "hall":
        return dict(kind=kind, size=size, wall="sheet_metal", skin="sheet_metal")
    return dict(kind=kind, size=size, floors=int(levels or (2 if ground < 400 else 3)), wall=str(rng.choice(["plaster_white", "plaster_beige", "plaster_grey", "facade_tile"])), skin="bitumen")


PEOPLE = [
    dict(id="mika", name=dict(ja="中野 美香", en="Mika Nakano"), age=23, look="woman_a", posture="lying", call="shout",
         story=[dict(ja="はい、聞こえます！ 足をひねって立てません。", en="Yes, I can hear you! I twisted my ankle and can't stand.")]),
    dict(id="goro", name=dict(ja="松井 五郎", en="Goro Matsui"), age=61, look="man_a", posture="sitting", call="shout",
         story=[dict(ja="訓練の要救助者役です。ここから動けない想定です。", en="I'm playing a casualty. The idea is that I can't move from here.")]),
    dict(id="sayuri", name=dict(ja="原田 小百合", en="Sayuri Harada"), age=58, look="woman_b", posture="lying",
         story=[dict(ja="……はい。頭を打ちました。ゆっくりなら話せます。", en="... Yes. I hit my head. I can talk if we take it slowly.")]),
]


def free(place):
    """Where somebody can stand: on dry, gentle ground with nothing in the way."""
    land = place.land
    gy, gx = np.gradient(land.z)
    out = (np.hypot(gx, gy) < 0.35) & ~ndimage.binary_dilation(~np.isnan(place.level), iterations=3) & (np.maximum(np.abs(land.x), np.abs(land.y)) < place.half - 15)
    for b in place.buildings:
        out &= np.hypot(land.x - b["at"][0], land.y - b["at"][1]) > math.hypot(*b["size"]) / 2 + 2.5
    for f in place.fences:
        out &= land.near(spread(np.array(f["points"], float)))[0] > 1.5
    for x, y in [p["at"][:2] for p in place.props + place.poles] + [t[:2] for trees in place.trees.values() for t in trees]:
        out &= np.hypot(land.x - x, land.y - y) > 1.5
    return out


def exercise(place):
    """Something to do there at once: three people to find, wherever somebody can get to on foot."""
    land, rng = place.land, np.random.default_rng(5)
    room = ndimage.distance_transform_edt(free(place))
    groups, _ = ndimage.label(room > 1)
    # The command post: near the middle, on open ground that most of the place can be reached from.
    main = groups == np.bincount(groups.ravel())[1:].argmax() + 1
    good = np.where(main & (room > 9), np.hypot(land.x, land.y), np.inf)
    if not np.isfinite(good).any():
        raise SystemExit("No open ground for a command post: choose another middle or a larger square.")
    r, c = np.unravel_index(good.argmin(), good.shape)
    base = np.array([land.x[r, c], land.y[r, c]])
    # Four areas to search around it, and somebody in as many of them as there are people.
    areas, spots = [], []
    for ja, en, east, north in (("北東", "North-east", 1, 1), ("北西", "North-west", -1, 1), ("南西", "South-west", -1, -1), ("南東", "South-east", 1, -1)):
        near, out = base + 6 * np.array([east, north]), base + 105 * np.array([east, north])
        lo, hi = (np.clip(f(near, out), 14 - place.half, place.half - 14) for f in (np.minimum, np.maximum))
        here = np.argwhere(main & (room > 2) & (land.x > lo[0] + 4) & (land.x < hi[0] - 4) & (land.y > lo[1] + 4) & (land.y < hi[1] - 4) & (np.hypot(land.x - base[0], land.y - base[1]) > 40))
        if min(hi - lo) > 30 and len(here):
            areas.append(dict(name=dict(ja=ja, en=en), outline=[tuple(lo), (hi[0], lo[1]), tuple(hi), (lo[0], hi[1])]))
            spots.append(here[rng.integers(len(here))])
    spots = [(land.x[r, c], land.y[r, c]) for r, c in rng.permutation(np.array(spots).reshape(-1, 2))[:len(PEOPLE)]]
    at = lambda dx, dy: tuple(base + (dx, dy))  # noqa: E731
    write(SITES / place.name, "search.json", dict(
        title=dict(ja="捜索訓練", en="Search exercise"),
        brief=[dict(ja=f"要救助者役は{len(spots)}人。場所はわかっていない。", en=f"{len(spots)} people play casualties. Nobody knows where they are."),
               dict(ja="空から探し、地上から近づき、安全な道を隊に示す。", en="Search from the air, close in on the ground, and show the crew a safe way.")],
        level=12, seed=1, weather=dict(wind=2.0, gust=3.2, **{"from": 230}, rain=0, celsius=17, visibility=20000, hour=9.5, sky="fair"), base=at(0, 0), reception=at(-5.5, 6), limit=1500, missing=len(spots), corrected=True,
        units=[dict(id="tsubame", name=dict(ja="ツバメ", en="Tsubame"), model="quad", at=at(5, -5), yaw=0), dict(id="mogura", name=dict(ja="モグラ", en="Mogura"), model="crawler", at=at(5, 2), yaw=0)],
        crews=[dict(id="alpha", name=dict(ja="第1隊", en="Crew 1"), at=at(-2, 4)), dict(id="bravo", name=dict(ja="第2隊", en="Crew 2"), at=at(1, 4.5))],
        sectors=areas, people=[dict(**p, at=tuple(q), yaw=float(rng.integers(0, 360)), vitality=0.8, decline=0.002, pinned=0.3) for p, q in zip(PEOPLE, spots)],
        staff=[dict(look="rescuer_b", at=at(-2, -2.5), yaw=20)], props=[dict(kind="tent", at=at(-5, -2.5), yaw=0), dict(kind="crate", at=at(-3, -5.6), yaw=5)]))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("name", help="of its folder below sites/")
    parser.add_argument("lat", type=float)
    parser.add_argument("lon", type=float)
    parser.add_argument("--half", type=int, default=200, help="metres from its middle to its edges")
    parser.add_argument("--ja", help="its name in Japanese")
    parser.add_argument("--en", help="its name in English")
    parser.add_argument("--preview", help="a picture of the map to look at")
    a = parser.parse_args()
    if not a.name.isidentifier():
        parser.error("the name has to do as a folder: letters, digits and underscores")
    place = Place(a.name, a.lat, a.lon, a.half)
    place.lay_everything()
    place.surround()
    place.save(a.ja or a.en or a.name, a.en or a.ja or a.name)
    exercise(place)
    if a.preview:
        place.preview(a.preview)
    print(f"try it with: drones demo {a.name}/search")


if __name__ == "__main__":
    main()
