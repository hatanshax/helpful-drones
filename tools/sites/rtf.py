#!/usr/bin/env python3
"""The Fukushima Robot Test Field, where disasters are rebuilt to try robots on: a tunnel, a bridge, a plant, a town, a flooded street.

    python3 tools/sites/rtf.py [--preview out.png]

writes `sites/rtf` with an exercise for an aircraft, a crawler and a boat. Ground, roads and outlines come from open data, as `real.py`
fetches them; the sizes of what stands there from the leaflet of the field (as of April 2020), and what neither tells is made up. It is
not an official model, and nothing in it has been measured on the spot.
"""

import argparse
import math

import numpy as np

from ground import SURFACE, mix, smooth, write
from real import SITES, Place, spread

CREDIT = ("An unofficial model of the Fukushima Robot Test Field, made from open data and the figures in its leaflet "
          "(https://www.city.minamisoma.lg.jp/material/files/group/23/robot_test_field_2.pdf). The field has no part in it.")
WATER = 2.7


class Field(Place):
    def __init__(self):
        super().__init__("rtf", 37.63173, 141.01275, 300)
        # The outlines of the buildings served to find the coordinates below; what they are is known better than the map tells.
        self.near = [w for w in self.near if "building" not in w.tags]

    def lay_everything(self):
        # Thin grass on rolled ground, and gravel where vehicles drive and stand.
        inside = self.rect(-300, -235, 292, 240) & np.isin(self.land.kind, [SURFACE[k] for k in ("grass", "gravel", "soil")])
        self.land.kind[inside] = np.where(self.land.noise(11, 4)[inside] > 0.42, SURFACE["soil"], SURFACE["grass"])
        yards = ((-14, 156, 52, 190), (4, -104, 62, -76), (22, -222, 84, -200), (84, -172, 142, -140), (160, -130, 236, -46), (-190, -90, -48, -14), (-10, 8, 126, 58), (52, -46, 100, -14), (124, 132, 140, 160))
        for x0, y0, x1, y1 in yards:
            deep = np.minimum(np.minimum(self.land.x - x0, x1 - self.land.x), np.minimum(self.land.y - y0, y1 - self.land.y))
            self.land.kind[inside & (deep + 6 * self.land.noise(8, 3) > 0)] = SURFACE["gravel"]
        self.lay_water()
        self.lay_roads()
        self.bridges.clear()
        for step in (self.flooded_street, self.tunnel, self.bridge_test, self.plant, self.town, self.rubble, self.landslide, self.road_damage, self.offices, self.ponds, self.tower, self.names):
            step()

    # --- Things to build with ----------------------------------------------------------------------------------------
    def height(self, x, y):
        return float(self.land.at(x, y))

    def rect(self, x0, y0, x1, y1):
        return (self.land.x >= x0) & (self.land.x <= x1) & (self.land.y >= y0) & (self.land.y <= y1)

    def block(self, at, size, skin="concrete", yaw=0.0, pitch=0.0):
        self.slabs.append(dict(at=tuple(at), size=tuple(size), yaw=yaw, pitch=pitch, skin=skin))

    def box(self, x, y, size, skin="concrete", yaw=0.0, lift=0.0):
        """Standing on the ground, or that much above it."""
        self.block((x, y, self.height(x, y) + lift + size[2] / 2), size, skin, yaw)

    def beam(self, a, b, wide=0.2, high=None, skin="steel"):
        a, b = np.asarray(a, float), np.asarray(b, float)
        d = b - a
        flat = math.hypot(d[0], d[1])
        self.block((a + b) / 2, (float(np.linalg.norm(d)), wide, high or wide), skin, math.degrees(math.atan2(d[1], d[0])) if flat > 1e-6 else 0.0, math.degrees(math.atan2(d[2], flat)))

    def rail(self, x0, y0, x1, y1, z):
        """A handrail around a platform."""
        corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        for a, b in zip(corners, corners[1:] + corners[:1]):
            for h in (0.55, 1.1):
                self.beam((*a, z + h), (*b, z + h), 0.05)

    def lumps(self, x0, y0, x1, y1, count, largest):
        """Broken concrete."""
        for _ in range(count):
            x, y = self.rng.uniform(x0, x1), self.rng.uniform(y0, y1)
            a, b, c = np.sort(self.rng.uniform(0.35, 1.0, 3))[::-1] * largest
            self.block((x, y, self.height(x, y) + c * 0.15), (a, b, c * 0.6), "concrete", float(self.rng.uniform(0, 180)), float(self.rng.uniform(-24, 24)))

    def culvert(self, x, y, yaw=0.0, long=2.0, wide=1.8, high=1.6):
        """A box of concrete, open at both ends."""
        t, z = 0.18, self.height(x, y) - 0.05
        side = np.array([-math.sin(math.radians(yaw)), math.cos(math.radians(yaw))]) * (wide - t) / 2
        self.block((x, y, z + t / 2), (long, wide, t), yaw=yaw)
        self.block((x, y, z + high - t / 2), (long, wide, t), yaw=yaw)
        for s in (-1, 1):
            self.block((x + s * side[0], y + s * side[1], z + high / 2), (long, t, high - 2 * t), yaw=yaw)

    # --- What stands on the field --------------------------------------------------------------------------------------
    def flooded_street(self):
        """A basin of 50 by 19 m, 0.7 m deep and in one corner 5 m, with two houses up to their knees and to their necks in water."""
        land = self.land
        a = self.building((6.5, 172.0), 90, "house", (7.28, 7.28), floors=2, wall="plaster_white", skin="tile_grey")
        b = self.building((19.5, 172.5), 0, "house", (7.28, 7.28), floors=2, wall="plaster_white", skin="tile_dark")
        basin = self.rect(-9, 160, 47, 185)
        rim = np.maximum(np.maximum(-5.0 - land.x, land.x - 42.0), np.maximum(164.5 - land.y, land.y - 179.5))
        land.z = np.where(basin, mix(WATER - 0.7, 4.25, smooth(0.0, 3.4, rim)), land.z)
        land.z = np.where(self.rect(29, 166, 39, 176), WATER - 5.0, land.z)
        # The second house stands so low that the water reaches the ceiling of its ground floor.
        land.z = np.where(self.rect(14, 167, 25, 178), WATER - 2.75, land.z)
        land.kind[basin & (rim < 3.6)] = SURFACE["concrete"]
        self.level = np.where(basin & (land.z < WATER), WATER, self.level)
        for x, y in ((-7.5, 186.5), (14.0, 186.5), (35.0, 186.5)):
            self.poles.append(dict(at=(x, y), yaw=0.0, lamp=x == 14.0))
        first = len(self.poles) - 3
        self.wires += [[first, first + 1], [first + 1, first + 2]]
        self.flooded = a, b

    def tunnel(self):
        """50 m long, round, 8.8 m wide and 6.36 m high inside, with a road of 6 m."""
        y, level = -208.0, self.height(50.0, -207.0)
        self.land.pad((52.0, y), (64.0, 13.5), 0, level=level, margin=0.5, skirt=3.0)
        self.road(spread(np.array([(12.0, y), (92.0, y)])), 6.0)
        self.tunnels.append(dict(ends=[(27.0, y), (77.0, y)], width=8.8, height=6.36, level=level))
        # With its shutters down it stands for the middle of a long one.
        self.block((26.8, y, level + 3.3), (0.12, 9.6, 6.7), "aluminium")
        self.block((77.2, y, level + 4.6), (0.12, 9.6, 4.0), "aluminium")

    def bridge_test(self):
        """50 m of road 10 m wide at the end of a ramp: 35 m on steel girders, 15 m on concrete ones."""
        y, x0, x1 = -156.0, 85.0, 136.0
        top = self.height(80.0, y)
        ground = self.height(110.0, y)
        # The survey rounds off the end of the ramp.
        ramp = self.rect(70, y - 5.5, x0 + 1, y + 5.5)
        self.land.z = np.where(ramp, np.maximum(self.land.z, top), self.land.z)
        self.bridge((x0, y), (x1, y), 10.0, level=top, piers=[36.0])
        for k in range(4):
            self.block((x0 + 18.0, y - 3.6 + 2.4 * k, top - 1.6), (35.0, 0.35, 1.3), "steel")
        for k in range(5):
            self.block((x0 + 43.8, y - 4.0 + 2.0 * k, top - 1.45), (14.2, 0.9, 1.0))
        self.block((x0 + 0.6, y, (top + ground) / 2 - 1.2), (1.4, 12.0, top - ground + 0.4))
        self.block((x1 + 0.6, y, (top + ground) / 2 - 0.4), (1.6, 12.0, top - ground + 0.6))

    def plant(self):
        """A steel frame of six storeys, 30 m high, with three chimneys, pipes and tanks to inspect."""
        x0, x1, y0, y1 = 11.4, 31.8, -94.0, -83.0
        z = self.height(21.5, -88.5)
        self.land.pad((21.6, -88.5), (24.0, 14.0), 0, level=z, surface="concrete")
        columns = [(x, y) for x in np.linspace(x0, x1, 4) for y in (y0, (y0 + y1) / 2, y1)]
        for x, y in columns:
            self.beam((x, y, z), (x, y, z + 31.2), 0.36)
        for f in range(1, 7):
            h = z + 5.0 * f
            self.block(((x0 + x1) / 2, (y0 + y1) / 2, h - 0.06), (x1 - x0 + 1.2, y1 - y0 + 1.2, 0.12), "steel")
            for y in (y0, y1):
                self.beam((x0, y, h - 0.32), (x1, y, h - 0.32), 0.2, 0.4)
            self.rail(x0 - 0.55, y0 - 0.55, x1 + 0.55, y1 + 0.55, h)
            for x in (x0, x1):
                for a, b in ((y0, (y0 + y1) / 2), (y1, (y0 + y1) / 2)):
                    self.beam((x, a, h - 5.0), (x, b, h - 0.3), 0.14)
            # Stairs outside, there and back, with a landing half way.
            s = x1 + 1.5
            self.beam((s, y0 + 1.0, h - 5.0), (s, y1 - 3.0, h - 2.5), 1.0, 0.14)
            self.beam((s + 1.1, y1 - 3.0, h - 2.5), (s + 1.1, y0 + 1.0, h), 1.0, 0.14)
            self.block((s + 0.55, y1 - 2.4, h - 2.56), (2.2, 1.2, 0.12), "steel")
            self.block((s + 0.55, y0 + 0.4, h - 0.06), (2.2, 1.2, 0.12), "steel")
        for k, x in enumerate((14.0, 17.6, 28.6)):
            for turn in (0.0, 45.0):
                self.block((x, y1 + 2.4, z + 16.5), (1.0, 1.0, 33.0), "sheet_metal" if k else "aluminium", turn)
        for k in range(6):
            x = x0 + 2.0 + 0.7 * k
            self.beam((x, y0 + 1.2, z + 0.3), (x, y0 + 1.2, z + 24.0 + 0.9 * k), 0.22, skin="aluminium")
            self.beam((x, y0 + 1.2, z + 3.2 + 0.35 * k), (x1 - 2.0, y0 + 1.2 + 0.4 * k, z + 3.2 + 0.35 * k), 0.22, skin="aluminium")
        for f, x, y in ((0, 25.5, -87.6), (1, 16.5, -87.4), (2, 26.5, -88.8), (3, 17.5, -88.0), (4, 25.0, -87.0)):
            for turn in (0.0, 45.0):
                self.block((x, y, z + 5.0 * f + 1.7), (2.1, 2.1, 3.2), "sheet_metal", turn)

    def town(self):
        """Two streets with traffic lines, a building of three floors, two houses and four garages."""
        cross, z = np.array([182.5, -82.5]), self.height(182.5, -82.5)
        self.road(spread(cross + [(-51.0, 0.0), (50.0, 0.0)]), 7.5, "highway")
        self.road(spread(cross + [(0.0, 41.0), (0.0, -37.0)]), 9.0, "highway")
        for sign in (-1, 1):
            for k in range(8):
                u = -3.5 + k
                self.lines.append(dict(points=[(cross[0] + u, cross[1] + sign * 6.0), (cross[0] + u, cross[1] + sign * 9.0)], width=0.45))
            for k in range(7):
                u = -3.0 + k
                self.lines.append(dict(points=[(cross[0] + sign * 6.8, cross[1] + u), (cross[0] + sign * 9.8, cross[1] + u)], width=0.45))
        self.building((200.5, -67.0), 180, "block", (11.0, 9.4), floors=3, wall="plaster_grey", name=dict(ja="ビルA", en="Building A"))
        self.building((197.5, -93.5), 270, "house", (7.28, 7.28), floors=2, wall="plaster_beige", skin="tile_dark", name=dict(ja="住宅A", en="House A"))
        self.building((197.5, -106.0), 270, "house", (7.28, 5.46), floors=1, roof="flat", wall="sheet_metal", skin="sheet_metal")
        self.building((169.5, -94.0), 90, "house", (7.28, 7.28), floors=2, wall="plaster_white", skin="sheet_metal", name=dict(ja="住宅B", en="House B"))
        self.building((169.0, -107.0), 90, "hall", (9.1, 6.2), wall="cladding", skin="tile_dark")
        self.building((170.0, -69.0), 90, "hall", (9.4, 11.8), wall="sheet_metal", skin="sheet_metal")
        self.building((171.5, -55.5), 90, "hall", (8.0, 7.0), wall="cladding", skin="sheet_metal")
        first = len(self.poles)
        self.poles += [dict(at=(188.6, y), yaw=90.0, lamp=i % 2 == 0) for i, y in enumerate((-45.0, -62.0, -88.4, -108.0, -124.0))]
        self.poles += [dict(at=(x, -88.0), yaw=0.0, lamp=i % 2 == 1, transformer=i == 1) for i, x in enumerate((134.0, 154.0, 176.0, 210.0, 230.0))]
        self.wires += [[first + k, first + k + 1] for k in range(4)] + [[first + 5, first + 6], [first + 6, first + 7], [first + 7, first + 2], [first + 2, first + 8], [first + 8, first + 9]]
        self.props += [dict(kind="sedan", at=(185.2, -52.0), yaw=90), dict(kind="kei_truck", at=(160.0, -79.0), yaw=180), dict(kind="vending", at=(206.8, -73.4), yaw=90), dict(kind="bicycle", at=(192.4, -97.8), yaw=20)]
        self.street = z

    def rubble(self):
        """Two beds of broken concrete, and box culverts to crawl through."""
        land = self.land
        for x0, y0, x1, y1 in ((207, -106, 231, -92), (206, -130, 228, -116)):
            inside = smooth(0.0, 1.6, np.minimum(np.minimum(land.x - x0, x1 - land.x), np.minimum(land.y - y0, y1 - land.y)))
            land.z += inside * (0.35 + 0.55 * np.clip(land.noise(5, 3) + 0.4, 0, 1.2))
            land.kind[inside > 0.3] = SURFACE["rubble"]
            self.lumps(x0 + 0.8, y0 + 0.8, x1 - 0.8, y1 - 0.8, 230, 1.15)
        for k in range(6):
            for y in (-109.4, -112.4):
                self.culvert(208.0 + 2.04 * k, y)
        for k in range(5):
            self.culvert(219.0 + 2.04 * k, -91.0)
            if k < 4:
                self.culvert(230.6, -93.2 - 2.04 * k, 90)
        for x, y, yaw in ((206.6, -97.0, 0), (206.6, -99.4, 0), (206.4, -102.6, 90), (208.4, -104.6, 0)):
            self.culvert(x, y, yaw)
        # Panels to break through, on the ground beside the building.
        for k in range(4):
            self.box(212.0 + 2.6 * (k % 2), -68.0 - 2.2 * (k // 2), (1.8, 1.5, 0.25))

    def landslide(self):
        """Slopes of 15 and 30 degrees between end walls, a heap of spoil, and a field of mud."""
        land = self.land
        for y0, y1, angle, high in ((86.0, 116.0, 15.0, 3.0), (116.0, 146.0, 30.0, 7.0)):
            middle, base, run = 232.0, 5.2, high / math.tan(math.radians(angle))
            flat = 15.0 - run
            here = (land.y >= y0) & (land.y < y1) & (np.abs(land.x - middle) < 15.5)
            land.z = np.where(here, base + np.clip((15.0 - np.abs(land.x - middle)) / run, 0, 1) * high + 0.12 * land.noise(3, 2), land.z)
            land.kind[here] = np.where(land.noise(7, 3)[here] > 0.1, SURFACE["grass"], SURFACE["soil"])
            for y in (y0 - 0.6, y1 - 0.4):
                deep = high * math.cos(math.radians(angle)) + 1.8
                for side in (-1, 1):
                    a = np.array([middle + side * 15.3, y, base + 0.1])
                    b = np.array([middle + side * flat, y, base + high + 0.1])
                    down = np.array([-side * math.sin(math.radians(angle)), 0, -math.cos(math.radians(angle))]) * deep / 2
                    self.beam(a + down, b + down, 0.35, deep)
                    self.slabs[-1]["skin"] = "concrete"
                self.block((middle, y, base + high / 2 - 0.7), (2 * flat + 0.4, 0.35, high + 1.6))
        heap = np.minimum(17.0 - np.abs(land.x - 276.0), 31.0 - np.abs(land.y - 112.0))
        land.z += np.clip(heap / 10.0, 0, 1) * 6.0 * (heap > 0) + np.where(heap > 0, 0.25 * land.noise(8, 3), 0)
        land.kind[heap > 0] = SURFACE["soil"]
        mud = np.minimum(15.0 - np.abs(land.x - 227.5), 15.0 - np.abs(land.y - 50.0))
        land.z -= smooth(0.0, 1.0, mud) * (0.30 + 0.05 * land.noise(3, 2))
        land.kind[mud > 0.5] = SURFACE["mud"]

    def road_damage(self):
        """Three short roads: one under soil and trees, one under rubble and cars, one that has caved in."""
        land = self.land
        for x, y1, wide, surface in ((97.0, 166.0, 6.0, "concrete"), (132.0, 156.0, 6.0, "concrete"), (175.0, 156.0, 7.6, "asphalt")):
            self.road(spread(np.array([(x, 133.0), (x, y1)])), wide, surface=surface)
        slide = smooth(0.0, 4.0, np.minimum(4.6 - np.abs(land.x - 97.0), np.minimum(land.y - 144.0, 164.0 - land.y)))
        land.z += slide * (0.75 + 0.5 * land.noise(5, 3))
        land.kind[slide > 0.25] = SURFACE["soil"]
        for k in range(9):
            y = 145.5 + 2.1 * k
            self.props.append(dict(kind="tree_trunk", at=(97.0 + float(self.rng.uniform(-1.6, 1.6)), y), yaw=float(self.rng.uniform(-35, 35)) + 180 * (k % 2), scale=float(self.rng.uniform(0.75, 1.1))))
        self.props += [dict(kind="fallen_oak", at=(93.4, 150.5), yaw=22, scale=0.55), dict(kind="fallen_cedar", at=(101.8, 160.0), yaw=196, scale=0.55)]
        self.lumps(129.6, 142.0, 134.4, 155.0, 60, 1.0)
        self.props += [dict(kind="van", at=(131.0, 139.4), yaw=70), dict(kind="kei_car", at=(133.6, 146.6), yaw=15), dict(kind="fallen_pole", at=(131.8, 150.8), yaw=164)]
        hole = np.hypot((land.x - 175.6) / 2.6, (land.y - 147.0) / 3.4)
        land.z -= smooth(1.25, 0.8, hole) * 1.6
        land.kind[hole < 1.05] = SURFACE["soil"]
        for x, y, yaw, pitch in ((173.2, 143.4, 60, 14), (178.0, 149.6, 215, 16), (173.6, 150.6, 330, 12)):
            self.box(x, y, (2.6, 2.0, 0.12), "bitumen", yaw, 0.12)
            self.slabs[-1]["pitch"] = pitch

    def offices(self):
        """The main building with its testing hall, and the buildings beside the crossroads."""
        white = dict(wall="plaster_white")
        self.land.pad((-128.0, -50.0), (110.0, 58.0), 0, margin=1.0, skirt=5.0)
        self.building((-112.0, -30.5), 180, "block", (76.0, 15.0), floors=2, **white, name=dict(ja="研究棟", en="Main building"))
        self.building((-112.0, -70.5), 0, "block", (76.0, 15.0), floors=2, **white)
        self.building((-83.0, -50.5), 90, "block", (25.0, 18.0), floors=2, **white)
        self.building((-139.0, -50.5), 270, "block", (25.0, 22.0), floors=2, **white)
        self.box(-166.0, -50.0, (32.0, 30.0, 11.0), "plaster_white")
        self.box(-166.0, -50.0, (32.8, 30.8, 0.4), "sheet_metal", lift=11.0)
        self.building((-58.0, -40.5), 90, "block", (29.0, 10.4), floors=2, **white)
        self.building((20.0, 30.6), 0, "hall", (54.0, 27.0), wall="sheet_metal", skin="sheet_metal", name=dict(ja="屋内水槽試験棟", en="Indoor tank"))
        self.box(97.0, 41.0, (46.0, 21.5, 13.0), "plaster_white")
        self.box(97.0, 41.0, (47.0, 22.5, 0.4), "sheet_metal", lift=13.0)
        self.box(88.0, 30.2, (6.0, 0.16, 5.5), "aluminium")
        self.building((45.0, -89.0), 0, "block", (14.6, 9.4), floors=2, wall="plaster_beige")
        self.building((36.0, 223.0), 270, "hall", (12.0, 10.0), wall="cladding", skin="sheet_metal")
        for row, y in enumerate((-101.0, -112.0, -118.0, -129.0)):
            for k in range(44):
                if self.rng.random() < 0.42:
                    kind = str(self.rng.choice(["sedan", "kei_car", "van", "kei_car", "kei_truck"]))
                    self.props.append(dict(kind=kind, at=(-190.0 + 2.75 * k, y + float(self.rng.uniform(-0.3, 0.3))), yaw=90.0 + 180.0 * (row % 2) + float(self.rng.uniform(-3, 3))))

    def ponds(self):
        """Basins that hold back rain, with the water that stands in them."""
        self.pool(self.rect(-198, -224, -71, -209), 2.6)
        basin = self.rect(-182, 200, -56, 296) & (self.land.z < 1.25)
        self.level = np.where(basin, 1.25, self.level)

    def tower(self):
        """A mast for radar and antennas, 30 m high."""
        x, y = 274.0, -214.0
        z = self.height(x, y)
        self.land.pad((x, y), (7.0, 7.0), 0, level=z, surface="concrete")
        half = lambda h: 2.6 - 1.1 * h / 30  # noqa: E731
        corner = lambda k, h: (x + half(h) * (1, -1, -1, 1)[k % 4], y + half(h) * (1, 1, -1, -1)[k % 4], z + h)  # noqa: E731
        for k in range(4):
            self.beam(corner(k, 0), corner(k, 30), 0.24)
            for i in range(10):
                h = 3.0 * i
                self.beam(corner(k, h + 3), corner(k + 1, h + 3), 0.1)
                self.beam(corner(k + i % 2, h), corner(k + 1 - i % 2, h + 3), 0.1)
        for h in (15.0, 30.0):
            w = half(h) + 0.5
            self.block((x, y, z + h), (2 * w, 2 * w, 0.1), "steel")
            self.rail(x - w, y - w, x + w, y + w, z + h)

    def names(self):
        for ja, en, x, y in (("冠水した町", "Flooded street", 18, 172), ("トンネル", "Tunnel", 52, -208), ("橋梁", "Bridge", 110, -156), ("プラント", "Plant", 21, -88), ("市街地", "Town", 182, -84), ("瓦礫", "Rubble", 218, -110),
                             ("土砂の斜面", "Slopes", 232, 116), ("泥濘地", "Mud", 228, 50), ("倒木", "Fallen trees", 97, 154), ("陥没", "Sinkhole", 175, 147), ("研究棟", "Main building", -112, -50), ("周回路", "Circuit", 84, 88)):
            self.places.append(dict(name=dict(ja=ja, en=en), at=(float(x), float(y), self.height(x, y))))


def person(name, ja, en, age, look, at, yaw, posture, story, **more):
    return dict(id=name, name=dict(ja=ja, en=en), age=age, look=look, at=at, yaw=yaw, posture=posture, vitality=0.8, decline=0.002, story=[dict(ja=a, en=b) for a, b in story], **more)


def exercise(field):
    """One search for all three: the aircraft over the open ground, the crawler in the tunnel, the boat among the houses."""
    base = np.array([74.0, -30.0])
    at = lambda dx, dy: tuple(base + (dx, dy))  # noqa: E731
    sector = lambda ja, en, x0, y0, x1, y1, **more: dict(name=dict(ja=ja, en=en), outline=[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], **more)  # noqa: E731
    write(SITES / field.name, "joint.json", dict(
        title=dict(ja="総合訓練：空・陸・水", en="Joint exercise: air, land and water"),
        brief=[dict(ja="豪雨のあとに地震が起きた想定。冠水した町、トンネル、倒木の道に、要救助者役が4人。", en="A quake after days of rain: a flooded street, a crash in a tunnel, fallen trees, and four people playing casualties."),
               dict(ja="トンネルの中は暗く、衛星測位も電波も届きにくい。先にロボットを入れる。", en="It is dark in the tunnel, and satellites and radio hardly reach in. Send the robot first."),
               dict(ja="一人で三台を動かす。待たせる機体を決めてから、次へ。", en="Three vehicles, one operator: decide which can wait.")],
        level=9, seed=3, weather=dict(wind=4.0, gust=6.5, **{"from": 290}, rain=0, celsius=8, visibility=16000, hour=14.6, sky="fair"),
        base=tuple(base), antenna=(274.0, -214.0, 31.5), reception=at(-2.5, 7.5), landings=[(45.5, 172.0)], limit=1500, missing=4, corrected=True,
        units=[dict(id="tobi", name=dict(ja="トビ", en="Tobi"), model="hexa", at=at(8, 6), yaw=60, cargo=["relief", "medicine"]),
               dict(id="mogura", name=dict(ja="モグラ", en="Mogura"), model="crawler", at=at(8, -4), yaw=-90, cargo=["relief"]),
               dict(id="kawauso", name=dict(ja="カワウソ", en="Kawauso"), model="boat", at=(-5.0, 173.0), yaw=0, cargo=["life_buoy"])],
        crews=[dict(id="alpha", name=dict(ja="第1隊", en="Crew 1"), at=at(-3, -6)), dict(id="bravo", name=dict(ja="第2隊", en="Crew 2"), at=at(0, -6.5)), dict(id="charlie", name=dict(ja="第3隊", en="Crew 3"), at=at(3, -6))],
        people=[
            person("daisuke", "木村 大輔", "Daisuke Kimura", 41, "man_b", (22.9, 172.4), 0, "waving", [("要救助者役の木村です。1階が水没して、屋根に逃げた想定です。", "Kimura, playing a casualty. The ground floor is under water and I got out onto the roof."), ("泳げない役です。船をお願いします。", "I'm not supposed to be able to swim. A boat, please.")], spot="top", call="shout"),
            person("mao", "藤田 真央", "Mao Fujita", 29, "woman_a", (58.6, -205.8), 25, "lying", [("藤田です。追突されて、足が動かない想定です。", "Fujita here. We were hit from behind and I can't move my legs. That's the scenario."), ("においは……しません。煙もありません。", "No smell in here... and no smoke.")], pinned=2),
            person("toru", "清水 徹", "Toru Shimizu", 55, "man_a", (103.2, 152.4), 200, "sitting", [("清水です。倒れた木に足を取られました。", "Shimizu. A falling tree caught my foot.")], call="shout", pinned=1),
            person("megumi", "岡本 恵", "Megumi Okamoto", 63, "woman_b", (216.4, -114.6), 90, "lying", [("……はい。岡本です。瓦礫から這い出たところで動けなくなった役です。", "... Yes. Okamoto. I crawled out of the rubble and can't go on. That's my part.")], pinned=1)],
        sectors=[sector("トンネル", "Tunnel", 28, -212, 76, -204, inside=True), sector("倒木の道", "Tree road", 84, 134, 116, 170), sector("土砂の斜面", "Slopes", 206, 84, 254, 150),
                 sector("市街地と瓦礫", "Town and rubble", 156, -132, 236, -50), sector("冠水した町", "Flooded street", -6, 164, 43, 180)],
        events=[dict(kind="note", at=15, place=(18, 172), text=dict(ja="訓練通報：冠水した町の屋根に人が見える。", en="Exercise call: somebody was seen on a roof in the flooded street.")),
                dict(kind="note", at=70, place=(52, -208), text=dict(ja="訓練通報：トンネル内で追突事故。運転手と連絡がとれない。", en="Exercise call: a rear-end crash in the tunnel. The driver does not answer."))],
        staff=[dict(look="rescuer_b", at=at(-6.8, 1.0), seat=0.47, yaw=0), dict(look="rescuer_a", at=at(-3.6, 0.6), yaw=200, talks=True), dict(look="medic", at=at(-0.6, 5.8), yaw=140)],
        props=[dict(kind="tent", at=at(-7, 1), yaw=0), dict(kind="desk", at=at(-6.3, 1), yaw=0), dict(kind="chair", at=at(-7.3, 0.4), yaw=0), dict(kind="chair", at=at(-7.3, 1.7), yaw=8), dict(kind="generator", at=at(-10.8, 2.6), yaw=0),
               dict(kind="crate", at=at(-3.4, 3.4), yaw=5), dict(kind="ambulance", at=at(-1, 12.5), yaw=180), dict(kind="road_cone", at=(24.0, -205.4), yaw=0), dict(kind="road_cone", at=(24.0, -210.6), yaw=0),
               dict(kind="sedan", at=(60.6, -209.2), yaw=172), dict(kind="van", at=(54.6, -208.6), yaw=186), dict(kind="barrier", at=(68.4, -207.0), yaw=70)]))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--preview", help="a picture of the map to look at")
    a = parser.parse_args()
    field = Field()
    field.lay_everything()
    field.surround()
    field.save("福島ロボットテストフィールド", "Fukushima Robot Test Field", CREDIT)
    exercise(field)
    if a.preview:
        field.preview(a.preview)


if __name__ == "__main__":
    main()
