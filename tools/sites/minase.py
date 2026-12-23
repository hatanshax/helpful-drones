#!/usr/bin/env python3
"""Authors the fictional town of Minase: a river plain between hills and sea, before and after an earthquake.

    python3 tools/sites/minase.py [--preview out.png]
"""

import copy
import math
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

sys.path.insert(0, str(Path(__file__).parent))
import far  # noqa: E402
from ground import SURFACE, Land, curve, mix, save, scatter, smooth, write  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "sites" / "minase"
land = Land(320, 1.0, seed=11)
rng = np.random.default_rng(5)
x, y = land.x, land.y

# --- Landform ---------------------------------------------------------------------------------------------
plain = 2.9 + 0.0032 * (y + 200)
east = np.maximum(x - (136 + 7 * np.sin(y / 55)), 0)
west = np.maximum(-(x + 222 + 9 * np.sin(y / 70 + 1)), 0)
rough = land.noise(90, 5)
hills = 0.36 * east**1.08 * (1 + 0.4 * rough) + 0.42 * west**1.08 * (1 + 0.35 * rough)
land.z = plain + 0.10 * land.noise(35, 3) + hills
natural = land.z.copy()

river = curve([(-168, 340), (-150, 230), (-122, 120), (-116, 30), (-124, -60), (-140, -160), (-152, -260), (-156, -340)])
d, i = land.near(river)
bed = (-1.4 + 0.0045 * (river[:, 1] + 250))[i]
crest = plain + 3.1
section = np.select(
    [d < 11, d < 17, d < 25, d < 33, d < 37, d < 45],
    [bed, mix(bed, bed + 2.3, (d - 11) / 6), bed + 2.3 + 0.02 * (d - 17), mix(bed + 2.46, crest, (d - 25) / 8), crest, mix(crest, plain, (d - 37) / 8)],
    land.z)
land.z = np.where(d < 45, ndimage.gaussian_filter(section, 1.0), land.z)
land.kind[d < 17] = SURFACE["gravel"]
land.kind[(d > 33.5) & (d < 36.5)] = SURFACE["gravel"]
on_river = d

# Sea, beach, and a harbour behind a coastal dyke.
shore = -246 + 5 * np.sin(x / 40)
beach = mix(land.z, -7.0, smooth(0, 95, shore + 22 - y))
land.z = np.where((y < shore + 22) & (d > 30), np.minimum(land.z, beach), land.z)
land.z = np.where(y < shore - 6, np.minimum(land.z, -1.2 - 0.06 * np.maximum(shore - 6 - y, 0)), land.z)
land.kind[(y < shore + 24) & (east < 1)] = SURFACE["sand"]
quay = (x > 14) & (x < 198) & (y < -219) & (y > -251)
land.z = np.where(quay, 1.65, land.z)
land.kind[quay] = SURFACE["concrete"]
basin = (x > 14) & (x < 198) & (y <= -251)
land.z = np.where(basin, np.minimum(land.z, -4.0), land.z)
land.kind[basin & (y > -254)] = SURFACE["concrete"]

yard_level = 6.6
land.pad((64, 208), (92, 92), 0, yard_level, margin=0, skirt=6, surface="soil")

# --- Streets ----------------------------------------------------------------------------------------------
roads = []


def road(points, width, kind, level=None, surface="asphalt", **kw):
    line = curve(points)
    land.pave(line, width, surface, level=level, **kw)
    roads.append(dict(points=[tuple(p) for p in line[::6]] + [tuple(line[-1])], width=width, **{"class": kind}))
    return line


dyke = curve([(-104, -212), (0, -213), (100, -212), (150, -210), (206, -207)])
level = np.where(np.abs(dyke[:, 0] - 30) < 7, 3.55, 4.75)
level = ndimage.gaussian_filter1d(level, 3)
land.pave(dyke, 5.0, "asphalt", level=level, skirt=5.0)
roads.append(dict(points=[tuple(p) for p in dyke[::6]], width=5.0, **{"class": "lane"}))

for points in [
    [(-52, 32), (-51, -90), (-54, -205)], [(2, 32), (3, -90), (0, -208)], [(57, 32), (56, -90), (54, -207)],
    [(-70, -26), (20, -27), (114, -29)], [(-72, -82), (20, -83), (110, -86)], [(-80, -137), (20, -138), (106, -141)], [(-88, -188), (20, -189), (102, -191)],
    [(-40, 40), (-39, 96), (-38, 152)], [(33, 40), (33, 96), (34, 156)], [(-68, 95), (20, 96), (118, 97)], [(-74, 152), (20, 153), (122, 154)],
]:
    road(points, 4.0, "lane")
road([(34, 156), (40, 164), (52, 172)], 4.0, "lane")
for points in [[(-100, 205), (15, 206)], [(-95, 255), (15, 257)], [(-40, 156), (-41, 300)], [(-205, -60), (-215, 40), (-208, 160), (-214, 300)]]:
    road(points, 3.0, "path", surface="gravel")
hillfoot = road([(140, 335), (128, 240), (123, 150), (119, 70), (117, 0), (113, -80), (107, -160), (103, -209)], 7.0, "highway")
coast = road([(103, -209), (150, -209), (240, -200), (335, -196)], 7.0, "highway")

# The trunk road climbs over the levee onto the bridge.
trunk = curve([(-335, 30), (-250, 33), (-190, 35), (-116, 36), (-60, 36), (20, 35), (118, 34)])
ground = land.at(trunk[:, 0], trunk[:, 1])
deck = 7.6
ramp = np.interp(trunk[:, 0], [-250, -168, -66, -4], [0, 1, 1, 0])
grade = mix(np.where(np.abs(trunk[:, 0] + 116) < 60, 3.4, ground), deck, ramp)
grade = ndimage.gaussian_filter1d(grade, 6)
over = np.abs(trunk[:, 0] + 116.5) < 34
before_bridge = land.z.copy()
kind_before = land.kind.copy()
land.pave(trunk, 7.5, "asphalt", level=grade, skirt=9.0)
# Under the bridge the river keeps its own bed; the deck is a structure.
gap = np.abs(x + 116.5) < 33
land.z = np.where(gap, before_bridge, land.z)
land.kind = np.where(gap, kind_before, land.kind)
roads.append(dict(points=[tuple(p) for p in trunk[::6]], width=7.5, **{"class": "highway"}))

# --- Buildings --------------------------------------------------------------------------------------------
buildings, fences, props = [], [], []
WALLS = ["plaster_white", "plaster_beige", "plaster_yellow", "plaster_grey", "cedar_wall", "cladding", "cedar_wall", "plaster_beige"]
ROOFS = ["tile_grey", "tile_grey", "tile_dark", "tile_dark", "tile_clay", "sheet_metal"]


def building(kind, at, size, yaw=0, **kw):
    level = land.pad(at, size, yaw, margin=1.0, skirt=2.0)
    entry = dict(id=kw.pop("id", f"{kind[0]}{len(buildings) + 1:02d}"), kind=kind, at=at, yaw=yaw, size=size, wall="plaster_white", skin="bitumen", seed=len(buildings) + 1)
    entry.update(kw)
    buildings.append(entry)
    return level


def lot(cx, cy, w, h, yaw):
    """One property: a house set back from its street, a garden wall, some green."""
    nx, ny = rng.choice([8, 8, 10, 10, 12]), rng.choice([6, 8, 8])
    size = (nx * 0.91, ny * 0.91)
    a = math.radians(yaw)
    front = np.array([math.sin(a), -math.cos(a)])
    side = np.array([math.cos(a), math.sin(a)])
    c = np.array([cx, cy]) - front * 1.5 + side * rng.uniform(-1.2, 1.2)
    floors = 2 if rng.random() < 0.8 else 1
    building("house", tuple(c), size, yaw, floors=int(floors), wall=str(rng.choice(WALLS)), skin=str(rng.choice(ROOFS)))
    land.kind[(np.abs(x - cx) < w / 2) & (np.abs(y - cy) < h / 2) & (land.kind == SURFACE["grass"])] = SURFACE["gravel" if rng.random() < 0.55 else "soil"]
    hw, hh = (w / 2 - 0.4, h / 2 - 0.4)
    corner = lambda u, v: tuple(np.array([cx, cy]) + side * u * hw - front * v * hh)  # noqa: E731
    style = rng.choice(["concrete_block", "concrete_block", "aluminium", "none"])
    if style != "none":
        tall = 1.5 if style == "concrete_block" else 1.1
        gate = 0.25
        fences.append(dict(points=[corner(gate, -1), corner(1, -1), corner(1, 1), corner(-1, 1), corner(-1, -1), corner(-gate - 0.2, -1)], height=tall, skin=style))
    for _ in range(rng.integers(1, 4)):
        u, v = rng.uniform(-0.85, 0.85), rng.choice([-0.86, 0.86])
        px = corner(u, v)
        if abs(u) > 0.4 or v > 0:
            props.append(dict(kind=str(rng.choice(["shrub", "shrub", "shrub_round", "small_tree"])), at=px, yaw=float(rng.uniform(0, 360)), scale=float(rng.uniform(0.7, 1.15))))
    if rng.random() < 0.5:
        props.append(dict(kind=str(rng.choice(["kei_car", "van", "kei_truck", "kei_car"])), at=corner(-0.72, -0.45), yaw=yaw + 90 + float(rng.uniform(-4, 4))))


def block(x0, x1, y0, y1, across, skip=()):
    """Two rows of lots back to back between a northern and a southern street."""
    w, h = (x1 - x0) / across, (y1 - y0) / 2
    for row in range(2):
        for c in range(across):
            if (row, c) in skip:
                continue
            lot(x0 + w * (c + 0.5), y0 + h * (row + 0.5), w, h, 0 if row == 0 else 180)


building("block", (86, 2), (14, 12), 0, id="store", floors=1, wall="facade_tile", name=dict(ja="水無瀬ストア", en="Minase Store"))
building("block", (84, -54), (26, 11), 0, id="flats", floors=4, wall="plaster_beige", name=dict(ja="港南アパート", en="Konan Flats"))
building("block", (64, 243), (54, 11), 0, id="school", floors=3, wall="plaster_white", name=dict(ja="水無瀬小学校", en="Minase Elementary School"))
building("block", (88, 62), (18, 13), 0, id="clinic", floors=2, wall="facade_tile", name=dict(ja="水無瀬診療所", en="Minase Clinic"))
building("hall", (30, 200), (22, 15), 90, id="gym", wall="plaster_white", skin="sheet_metal", name=dict(ja="体育館", en="Gymnasium"))
building("hall", (120, -232), (30, 16), 0, id="depot", wall="sheet_metal", skin="sheet_metal", open=True, name=dict(ja="港湾倉庫", en="Harbour warehouse"))
building("hall", (62, -231), (24, 13), 0, id="market", wall="plaster_white", skin="sheet_metal", name=dict(ja="魚市場", en="Fish market"))
building("hall", (168, -231), (20, 12), 0, id="icehouse", wall="rusty_metal", skin="rusty_metal", name=dict(ja="製氷所", en="Ice house"))

for x0, x1, n in [(-49, -1, 3), (6, 53, 3)]:
    for y0, y1 in [(-79, -30), (-134, -86), (-185, -141)]:
        block(x0, x1, y0, y1, n, skip={(0, 1)} if (x0, y0) in [(-49, -134), (6, -185)] else ())
    block(x0, x1, -23, 25, n, skip={(1, 0), (1, 1)} if x0 < 0 else {(1, 1)})
block(60, 108, -134, -90, 3)
block(59, 102, -185, -145, 2)
block(-72, -54, -185, -141, 1)
block(-70, -55, -134, -86, 1)
block(-36, 30, 101, 149, 3, skip={(1, 1)})
block(-36, 30, 44, 92, 3, skip={(0, 0)})
block(38, 74, 44, 92, 2, skip={(0, 1)})
block(38, 114, 101, 149, 4, skip={(1, 0), (0, 3)})
for at, yaw in [((-236, -20), 90), ((-196, 90), 270), ((-198, -110), 270)]:
    building("house", at, (10.92, 7.28), yaw, floors=1, wall="cedar_wall", skin="tile_dark")

# Shrine on the hill, reached by steps.
shrine_level = land.pad((214, 66), (24, 20), 0, None, margin=2, skirt=6, surface="gravel")
building("house", (220, 66), (7.28, 5.46), 270, id="shrine", floors=1, wall="cedar_wall", skin="tile_dark", name=dict(ja="水無瀬神社", en="Minase Shrine"))
steps = curve([(122, 62), (150, 64), (202, 66)])
land.pave(steps, 2.4, "gravel", skirt=2.5, soften=8)
roads.append(dict(points=[tuple(p) for p in steps[::6]] + [tuple(steps[-1])], width=2.4, **{"class": "path"}))

# --- Paddies, trees, street furniture ----------------------------------------------------------------------
field = (y > 160) & (y < 312) & (x > -98) & (x < 14) & (on_river > 47)
field |= (x > -208) & (x < -166) & (on_river > 47) & (y > -200) & (y < 300) & (np.abs(y - 34) > 14)
cells = (np.floor((x + 98) / 27).astype(int) * 7 + np.floor(y / 49).astype(int)) % 5
bund = (np.abs((x + 98) % 27) < 0.8) | (np.abs(y % 49) < 0.8)
paved = (land.kind == SURFACE["asphalt"]) | (land.kind == SURFACE["gravel"])
wet = field & ~paved & ~bund
land.z = np.where(wet, plain - 0.18 + 0.03 * cells, np.where(field & ~paved & bund, plain + 0.18, land.z))
land.kind[wet] = SURFACE["mud"]

near_road, _ = land.near(np.vstack([np.array(r["points"]) for r in roads]))
taken = np.zeros_like(land.z, bool)
for b in buildings:
    r = math.hypot(*b["size"]) / 2 + 2
    taken |= (x - b["at"][0]) ** 2 + (y - b["at"][1]) ** 2 < r * r


def free(px, py, road_gap=5.5):
    r, c = int(round(py + 320)), int(round(px + 320))
    return 0 <= r < land.n and 0 <= c < land.n and near_road[r, c] > road_gap and not taken[r, c]


def hillside(px, py):
    r, c = int(round(py + 320)), int(round(px + 320))
    return free(px, py) and (east[r, c] > 3 or west[r, c] > 3) and land.z[r, c] > 3.5 and abs(px - 214) + abs(py - 66) > 22


def tree(px, py):
    s = float(rng.uniform(0.8, 1.2))
    return [px, py, s, float(rng.uniform(0, 360))]


stand = land.noise(70, 2)
trees = dict(cedar=[], oak=[], pine=[])
for px, py in scatter(rng, land, 2300, 4.3, hillside):
    r, c = int(round(py + 320)), int(round(px + 320))
    trees["cedar" if stand[r, c] > -0.12 else "oak"].append(tree(px, py))
# The woods close up between the first trees. They have their own dice, so that nothing else moves when they change.
dice = np.random.default_rng(23)
standing = cKDTree([t[:2] for t in trees["cedar"] + trees["oak"]])
for px, py in scatter(dice, land, 6500, 2.9, lambda a, b: hillside(a, b) and standing.query((a, b))[0] > 2.9):
    r, c = int(round(py + 320)), int(round(px + 320))
    trees["cedar" if stand[r, c] > -0.12 else "oak"].append([px, py, float(dice.uniform(0.6, 1.1)), float(dice.uniform(0, 360))])
trees["pine"] = [tree(*p) for p in scatter(rng, land, 46, 6, lambda a, b: free(a, b) and on_river[int(b + 320), int(a + 320)] > 48, ((-90, 10), (-238, -222)))]
trees["oak"] += [tree(*p) for p in scatter(rng, land, 14, 7, lambda a, b: free(a, b, 4), ((14, 112), (163, 172)))]
trees["oak"] += [tree(*p) for p in scatter(rng, land, 16, 5, lambda a, b: math.hypot(a - 214, b - 66) > 11, ((196, 232), (52, 82)))]
trees["pine"] += [tree(*p) for p in scatter(rng, land, 10, 9, lambda a, b: free(a, b, 3), ((-100, -76), (-200, 280)))]

poles, wires = [], []


def pole_line(line, offset, every=31.0):
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
    last = None
    for t in np.arange(8, s[-1] - 4, every):
        k = int(np.searchsorted(s, t))
        way = line[min(k + 1, len(line) - 1)] - line[max(k - 1, 0)]
        way = way / np.hypot(*way)
        p = line[k] + np.array([-way[1], way[0]]) * offset
        if taken[int(round(p[1] + 320)), int(round(p[0] + 320))]:
            last = None
            continue
        poles.append(dict(at=tuple(p), yaw=math.degrees(math.atan2(way[1], way[0])), lamp=bool(rng.random() < 0.5), transformer=bool(rng.random() < 0.3)))
        if last is not None:
            wires.append([last, len(poles) - 1])
        last = len(poles) - 1


for points, offset in [([(-52, 26), (-51, -90), (-54, -200)], 2.6), ([(2, 26), (3, -90), (0, -200)], -2.6), ([(57, 26), (56, -90), (54, -200)], 2.6), ([(33, 44), (33, 96), (34, 152)], 2.6), ([(-40, 44), (-39, 96), (-38, 150)], -2.6)]:
    pole_line(curve(points), offset)
pole_line(hillfoot[20:-6], -4.6, 36)

for at, yaw in [((90, -8), 90), ((92.6, -8), 90), ((101, 5), 0), ((70, -45), 90), ((73, -45), 90), ((79, -45), 90), ((96, 52), 90), ((99, 52), 90), ((-20, 33.4), 178), ((46, 33.2), 182), ((121, 118), 92)]:
    props.append(dict(kind=str(rng.choice(["kei_car", "van", "sedan", "kei_truck"])), at=at, yaw=yaw))
for at, yaw in [((92.5, -5.4), 0), ((93.8, -5.4), 0), ((56, -224.5), 0)]:
    props.append(dict(kind="vending", at=at, yaw=yaw))
for at, yaw in [((40, -243), 80), ((78, -246), 95), ((150, -247), 90)]:
    props.append(dict(kind="fishing_boat", at=(at[0], at[1] - 11), yaw=yaw, lift=0.0))
for k in range(9):
    props.append(dict(kind="fish_crates", at=(74 + 3.1 * k + rng.uniform(-1, 1), -241 + rng.uniform(-3, 3)), yaw=float(rng.uniform(0, 90))))

# What stands against the houses, and along the streets. Its own dice again: nothing else may move for it.
trim = np.random.default_rng(41)


def beside(house, u, v, out, turn, kind):
    """Puts something in front of a wall: `u` and `v` across the house from -1 to 1, `out` metres clear of it."""
    a = math.radians(house["yaw"])
    w, h = house["size"][0] / 2 + 0.2, house["size"][1] / 2 + 0.2
    lx, ly = u * w + (math.copysign(out, u) if abs(u) == 1 else 0), v * h + (math.copysign(out, v) if abs(v) == 1 else 0)
    at = (house["at"][0] + math.cos(a) * lx - math.sin(a) * ly, house["at"][1] + math.sin(a) * lx + math.cos(a) * ly)
    props.append(dict(kind=kind, at=at, yaw=house["yaw"] + turn))


for house in [b for b in buildings if b["kind"] == "house" and b["id"] != "shrine"]:
    side = int(trim.choice([-1, 1]))
    beside(house, side, trim.uniform(-0.2, 0.7), 0.32, 0 if side > 0 else 180, "aircon")
    beside(house, trim.uniform(0.35, 0.75) * trim.choice([-1, 1]), 1, 0.34, 90, "gas_bottles")
    # The entrance is in the middle of the front.
    place = trim.choice([-1, 1])
    for kind, chance, turn in [("bicycle", 0.4, 180), ("plant_pots", 0.55, -90), ("bin", 0.35, -90)]:
        if trim.random() < chance:
            beside(house, place * trim.uniform(0.45, 0.62), -1, 0.55, turn + trim.uniform(-7, 7), kind)
            place = -place
for at, yaw in [((5.4, -30.9), 45), ((60.0, -80.0), 225), ((-47.5, -85.8), 135), ((-1.6, -134.5), 315), ((36.5, 99.3), 45), ((-36.1, 92.8), 315)]:
    props.append(dict(kind="road_mirror", at=at, yaw=yaw))
for at, yaw in [((36.6, 147.0), 200), ((-37.2, 43.2), 100), ((59.6, 28.6), 190)]:
    props.append(dict(kind="sign_shelter", at=at, yaw=yaw))
for at, yaw in [((78.2, -4.7), -90), ((-36.4, 154.6), 0)]:
    props.append(dict(kind="post_box", at=at, yaw=yaw))
# The outer edge of the ramp up to the bridge.
for k in range(5):
    px = -79.0 + 4.0 * k
    props.append(dict(kind="guard_rail", at=(px, float(np.interp(px, trunk[:, 0], trunk[:, 1])) - 4.0), yaw=0))

# The bridge deck and piers are a fixed structure.
bridge = dict(ends=[(-150, 35.6), (-83, 36)], width=9.0, level=float(deck), piers=[-134, -117, -100])

places = [
    dict(name=dict(ja="水無瀬小学校（指揮所）", en="Elementary school (command post)"), at=(64, 200, yard_level)),
    dict(name=dict(ja="水無瀬大橋", en="Minase Bridge"), at=(-116, 36, deck)),
    dict(name=dict(ja="水無瀬神社", en="Shrine"), at=(214, 66, shrine_level)),
    dict(name=dict(ja="漁港", en="Harbour"), at=(100, -236, 1.7)),
    dict(name=dict(ja="上町", en="Kamicho"), at=(0, 95, 4)),
    dict(name=dict(ja="中町", en="Nakamachi"), at=(0, -50, 3.5)),
    dict(name=dict(ja="浜町", en="Hamacho"), at=(0, -165, 3)),
]

# --- The headland east of the harbour -------------------------------------------------------------------------
# Shaped last, so that nothing else moves. The coast road leaves through a gallery into a tunnel, harbour and road have
# cut slopes with benches above them, and beyond the quay the hill falls to the sea as a cliff.
PORTAL, SHED, LEVEL = 190.0, 162.0, 4.9


def benches(d):
    """How high ground may stand this far behind the foot of a cut: lifts of 7 m at 60 degrees with a bench on each."""
    n, r = np.divmod(np.maximum(d, 0), 6.4)
    return 7.0 * (n + np.minimum(r / 4.2, 1))


course = np.interp(np.minimum(x, PORTAL), coast[:, 0], coast[:, 1])
gallery = dict(ends=[(px, float(np.interp(px, coast[:, 0], coast[:, 1]))) for px in (SHED, PORTAL)], width=9.0, level=LEVEL)
past = np.maximum(x - PORTAL, 0)
off_road = np.hypot(past, y - course) - 5.6
off_quay = np.hypot(np.maximum(x - 198, 0), np.maximum(y + 219, 0))
above = LEVEL + np.where((x > SHED) & (off_road > 0), 6.6, 0) + benches(off_road)
above = np.where((y < course) & (x < PORTAL + 1), LEVEL, above)
cut = np.minimum(above, 1.65 + benches(off_quay))
sea_cliff = 0.6 + 2.4 * np.maximum(y - (shore - 6), 0) * (1 + 0.5 * rough)
old_road, _ = land.near(np.vstack([coast, dyke]))
base = np.where((old_road < 13) & (x > PORTAL - 4), natural, land.z)
head = (x > 138) & (y > -300) & (y < -150) & ~quay & ~basin
shaped = np.where(head, np.minimum(base, np.where(x > 198, np.minimum(cut, sea_cliff), cut)), land.z)
bared = head & (shaped < base - 0.4)
land.kind[head & (old_road < 13) & (x > PORTAL)] = SURFACE["grass"]
land.kind[bared & ((cut < sea_cliff) | (x < 198)) & ((off_road > -0.6) | (x > PORTAL))] = SURFACE["concrete"]
land.z = shaped
gy, gx = np.gradient(land.z)
bare = ndimage.binary_dilation(bared, iterations=2) | (np.hypot(gx, gy) > 1.1) | (head & (x < PORTAL + 4) & (off_road < 6))
for name in trees:
    trees[name] = [t for t in trees[name] if not (t[0] > 150 and t[1] < -150 and bare[int(round(t[1] + 320)), int(round(t[0] + 320))])]
grown = cKDTree([t[:2] for t in trees["cedar"] + trees["oak"]])
wild = np.random.default_rng(31)
for px, py in scatter(wild, land, 160, 3.0, lambda a, b: old_road[int(round(b + 320)), int(round(a + 320))] < 13 and not bare[int(round(b + 320)), int(round(a + 320))] and grown.query((a, b))[0] > 2.9,
                      ((PORTAL + 6, 318), (-222, -180))):
    trees["cedar" if stand[int(round(py + 320)), int(round(px + 320))] > -0.12 else "oak"].append([px, py, float(wild.uniform(0.7, 1.15)), float(wild.uniform(0, 360))])
for r in roads:
    pts = r["points"]
    if pts[0][1] < -200 and pts[-1][0] > 200:
        stop = PORTAL if r["class"] == "highway" else 156.0
        r["points"] = [q for q in pts if q[0] < stop - 1] + [(stop, float(np.interp(stop, [q[0] for q in pts], [q[1] for q in pts])))]

# --- Beyond the edge -----------------------------------------------------------------------------------------
noise = far.Noise(23)
upstream = curve([(-168, 330), (-206, 520), (-150, 780), (-40, 1050), (-80, 1400), (60, 1800), (90, 2400), (260, 3900)], 8.0)
to_river = far.near(upstream)


def coast(px):
    return -252 - 0.42 * np.maximum(px - 330, 0) - 0.55 * np.maximum(-px - 330, 0) + 60 * np.sin(px / 210) * smooth(330, 700, np.abs(px))


def landform(px, py):
    """Hills on both sides of a valley that narrows inland, and headlands around a bay."""
    dr, ir = to_river(px, py)
    rx = np.where(py > 320, upstream[ir, 0], -166)
    up = np.maximum(py - 320, 0)
    level = 2.9 + 0.0032 * (py + 200) + 0.000008 * up**2
    e = np.maximum(px - (rx + np.maximum(302 - 0.11 * up, 90) + 7 * np.sin(py / 55)), 0)
    w = np.maximum(-(px - (rx - np.maximum(56 + 0.05 * up, 50) - 9 * np.sin(py / 70 + 1))), 0)
    rough, ridge = noise(px, py, 90, 4), noise(px, py, 620, 6, 0.48, ridged=True)
    d = np.maximum(e, w)
    slope = 0.38 * d**1.08
    high = 95 + 200 * smooth(150, 1300, d) * (0.75 + 0.55 * ridge) + 60 * ridge * smooth(100, 500, d)
    hill = high * (1 - np.exp(-slope / np.maximum(high, 20))) * (1 + 0.16 * rough * smooth(0, 60, d))
    z = level + hill
    # The river between its dykes.
    crest = level + 3.1 * np.exp(-up / 900)
    z = np.where((dr < 45) & (py > 300), np.select([dr < 17, dr < 33, dr < 37], [level - 2.6, mix(level - 2.4, crest, (dr - 17) / 16), crest], mix(crest, level, (dr - 37) / 8)), z)
    # Cliffs and beaches fall to the sea.
    out = coast(px) - py
    z = np.where(out > -120, np.minimum(z, np.maximum(-0.9 * out, 0) + 2.0 * smooth(20, -20, out)), z)
    return np.where(out > 6, np.minimum(z, -1.0 - 0.05 * out), z)


def shore(px, py):
    dr, _ = to_river(px, py)
    return np.minimum(np.where(py > 300, dr - 17, 1e3), py - coast(px))


def cover(px, py, z, steep):
    wood = smooth(0.10, 0.22, steep) * (0.82 + 0.18 * noise(px, py, 160, 3))
    dr, _ = to_river(px, py)
    flat = smooth(0.06, 0.02, steep) * smooth(48, 80, dr)
    town = flat * smooth(0.02, 0.22, noise(px, py, 420, 2) + 0.25 * smooth(1400, 400, py) - 0.12)
    return wood * (z > 0.5), town * (py > 300)


round_, heights, picture = far.around(land, landform, shore, cover)
outside = np.random.default_rng(17)
on = lambda px, py: far.height_at(round_, heights, px, py)  # noqa: E731
round_["houses"] = []
for px in np.arange(-96, 112, 23.0):
    for py in np.arange(338, 900, 26.0):
        dr, _ = to_river(px, py)
        if dr < 62 or abs(px - 137 + (py - 335) * 0.1) < 20 or outside.random() < 0.35 + 0.5 * smooth(420, 900, py):
            continue
        at = (px + outside.uniform(-3, 3), py + outside.uniform(-4, 4))
        size = (float(outside.choice([8, 10, 10, 12])) * 0.91, float(outside.choice([6, 8])) * 0.91)
        round_["houses"].append(dict(id=f"o{len(round_['houses'])}", kind="house", at=at, z=on(*at), yaw=float(outside.choice([0, 90, 180, 270]) + outside.normal() * 4), size=size,
                                     floors=int(outside.random() < 0.75) + 1, wall=str(outside.choice(WALLS)), skin=str(outside.choice(ROOFS)), seed=1000 + len(round_["houses"])))
round_["trees"] = dict(cedar=[], oak=[])
px, py = outside.uniform(-620, 620, (2, 60000))
gx = (landform(px + 3, py) - landform(px - 3, py)) / 6
gy = (landform(px, py + 3) - landform(px, py - 3)) / 6
keep = (np.maximum(np.abs(px), np.abs(py)) > 323) & (np.hypot(gx, gy) > 0.17) & (shore(px, py) > 14)
keep &= outside.random(len(px)) < np.interp(np.maximum(np.abs(px), np.abs(py)), [320, 420, 620], [0.95, 0.55, 0.22])
species = noise(px, py, 70, 2)
for a, b, k in zip(px[keep], py[keep], species[keep]):
    round_["trees"]["cedar" if k > -0.12 else "oak"].append([a, b, on(a, b), float(outside.uniform(0.85, 1.35)), float(outside.uniform(0, 360))])
far.save(OUT, heights, picture)

site = dict(
    id="minase", name=dict(ja="水無瀬町", en="Minase"), credit="Fictional town, authored for this project.",
    geo=dict(lat=37.2, lon=136.6, alt=0.0), grid=dict(origin=(-320.0, -320.0), cell=1.0, nx=land.n, ny=land.n),
    river=dict(inflow=[(-178, 304), (-148, 318)], course=(0.16, -0.99), shore=-262.0, tide=0.0),
    roads=roads, buildings=buildings, fences=fences, poles=poles, wires=wires, bridges=[bridge], galleries=[gallery], props=props, places=places, trees=trees, far=round_)
write(OUT, "site.json", site)
save(OUT, None, land)

# --- After the earthquake ------------------------------------------------------------------------------------
after = copy.deepcopy(land)
fine = after.noise(9, 3)
# Surface rupture: the southern side drops, most at the line itself.
line = curve([(-74, -47), (-20, -50), (30, -52), (112, -58), (136, -60)])
dl, il = after.near(line)
south = y < np.interp(x, line[:, 0], line[:, 1])
drop = 0.46 * np.exp(-dl / 16) * np.interp(x, [-78, -66, 112, 140], [0, 1, 1, 0])
after.z -= np.where(south, drop, -0.12 * np.exp(-dl / 6) * np.interp(x, [-78, -66, 112, 140], [0, 1, 1, 0]))
# Landslide across the hillfoot road.
u, v = (x - 121) / 21, (y - 92) / 17
tongue = np.clip(1 - u**2 - v**2, 0, None)
slide = 3.4 * np.sqrt(tongue) * (1 + 0.45 * fine) * smooth(98, 112, x)
scar = np.clip(1 - ((x - 158) / 26) ** 2 - ((y - 94) / 15) ** 2, 0, None)
after.z += np.maximum(slide, 0) - 3.2 * np.sqrt(scar) * (1 + 0.3 * fine)
after.kind[(slide > 0.12) | (scar > 0.02)] = SURFACE["soil"]
# The bridge approach settles away from its abutment.
settle = 0.55 * np.exp(-np.clip(x + 82.5, 0, None) / 12) * (x > -82.5) * (np.abs(y - 36) < 10)
after.z -= settle
# Liquefaction: a sinkhole and sand boils in Hamacho.
hole = np.hypot(x - 1.5, y + 160)
after.z -= 1.5 * np.exp(-(hole / 2.6) ** 4)
after.kind[hole < 3.2] = SURFACE["mud"]
for px, py in [(20, -138), (-24, -188), (56, -120), (-52, -160)]:
    r = np.hypot(x - px, y - py)
    after.z += 0.12 * np.exp(-(r / 3) ** 2)
    after.kind[r < 3.4] = SURFACE["sand"]
save(OUT, "quake", after)

print(f"{len(buildings)} buildings, {len(fences)} fences, {len(poles)} poles, {len(props)} props, {sum(map(len, trees.values()))} trees; heights {land.z.min():.1f} to {land.z.max():.1f} m; around it {len(round_['houses'])} houses, {sum(map(len, round_['trees'].values()))} trees")

if "--preview" in sys.argv:
    from PIL import Image, ImageDraw
    k = 3
    palette = np.array([[70, 70, 74], [150, 150, 148], [120, 95, 65], [105, 140, 75], [95, 85, 60], [150, 145, 130], [205, 190, 150]] + [[255, 0, 255]] * 10)
    gy, gx = np.gradient(after.z)
    shade = np.clip(0.75 + 0.9 * (-gx * 0.6 + gy * 0.5), 0.35, 1.3)
    rgb = np.clip(palette[after.kind] * shade[..., None], 0, 255)
    rgb[after.z < 0.2] = (60, 95, 120)
    image = Image.fromarray(rgb[::-1].astype(np.uint8)).resize((land.n * k, land.n * k), Image.NEAREST)
    draw = ImageDraw.Draw(image)
    to = lambda p: ((p[0] + 320) * k, (320 - p[1]) * k)  # noqa: E731
    for b in buildings:
        a = math.radians(b["yaw"])
        c, s = math.cos(a), math.sin(a)
        w, h = b["size"][0] / 2, b["size"][1] / 2
        draw.polygon([to((b["at"][0] + c * u - s * v, b["at"][1] + s * u + c * v)) for u, v in [(-w, -h), (w, -h), (w, h), (-w, h)]], fill=(190, 90, 70), outline=(40, 20, 20))
        draw.text(to(b["at"]), b["id"], fill=(255, 255, 255))
    for name, color in [("cedar", (30, 70, 35)), ("oak", (60, 105, 40)), ("pine", (20, 60, 50))]:
        for t in trees[name]:
            p = to(t)
            draw.ellipse([p[0] - 5, p[1] - 5, p[0] + 5, p[1] + 5], fill=color)
    for p in poles:
        q = to(p["at"])
        draw.rectangle([q[0] - 2, q[1] - 2, q[0] + 2, q[1] + 2], fill=(255, 230, 80))
    image.save(sys.argv[sys.argv.index("--preview") + 1])
