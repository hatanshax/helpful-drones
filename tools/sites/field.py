#!/usr/bin/env python3
"""Authors Minase's training ground: a flying field, a yard full of obstacles, a lake, and a house that has fallen down.

    python3 tools/sites/field.py [--preview out.png]
"""

import math
import sys
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

sys.path.insert(0, str(Path(__file__).parent))
import far  # noqa: E402
import preview  # noqa: E402
from ground import SURFACE, Land, curve, save, scatter, smooth, write  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "sites" / "field"
HALF, LEVEL = 140, 3.0
land = Land(HALF, 1.0, seed=3)
rng = np.random.default_rng(8)
noise = far.Noise(61)
x, y = land.x, land.y


# --- Landform ---------------------------------------------------------------------------------------------
def shore(px, py):
    """Metres to the shore of the lake, negative on the water."""
    return (np.hypot(px / 760, (py + 436) / 366) - 1) * 340 + 16 * noise(px, py, 210, 3)


def landform(px, py):
    """A terrace along the lake, broad on this side and narrow on the other, and hills behind it."""
    d = shore(px, py)
    up = np.maximum(d - 26 - 146 * smooth(-420, -120, py), 0)
    rough, ridge = noise(px, py, 90, 4), noise(px, py, 680, 6, 0.48, ridged=True)
    high = 80 + 190 * smooth(60, 900, up) * (0.75 + 0.55 * ridge) + 50 * ridge * smooth(40, 400, up)
    hill = high * (1 - np.exp(-0.42 * up**1.05 / np.maximum(high, 20))) * (1 + 0.16 * rough * smooth(0, 60, up))
    return np.where(d > 0, LEVEL * smooth(-1, 24, d) + hill, np.maximum(0.11 * d, -7))


away = shore(x, y)
land.z = landform(x, y) + 0.12 * land.noise(35, 3) * smooth(6, 30, away)
land.kind[away < 9] = SURFACE["sand"]

roads, buildings, fences, props, slabs, lines, poles, wires = [], [], [], [], [], [], [], []


def road(points, width, level=None, **kw):
    line = curve(points)
    land.pave(line, width, "asphalt", level=level, **kw)
    roads.append(dict(points=[tuple(p) for p in line[::6]] + [tuple(line[-1])], width=width, **{"class": "lane"}))


def court(at, size):
    """A paved rectangle."""
    land.pad(at, size, 0, LEVEL, margin=0.5, skirt=6, surface="asphalt")
    roads.append(dict(points=[(at[0] - size[0] / 2, at[1]), (at[0] + size[0] / 2, at[1])], width=size[1], **{"class": "court"}))


def paint(points, width=0.1):
    lines.append(dict(points=points, width=width))


def ring(at, radius, width=0.1):
    paint([(at[0] + radius * math.cos(a), at[1] + radius * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 33)], width)


def dashed(points, width=0.08, on=0.6, off=0.6):
    for a, b in zip(points, points[1:]):
        a, b = np.array(a, float), np.array(b, float)
        long = np.hypot(*(b - a))
        for t in np.arange(0, long, on + off):
            paint([tuple(a + (b - a) * t / long), tuple(a + (b - a) * min(t + on, long) / long)], width)


def box(x0, x1, y0, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]


def put(kind, at, yaw=0.0, **kw):
    props.append(dict(kind=kind, at=at, yaw=yaw, **kw))


def slab(at, size, skin, yaw=0.0, pitch=0.0):
    slabs.append(dict(at=at, size=size, yaw=yaw, pitch=pitch, skin=skin))


def ramp(foot, long, wide, pitch, yaw, skin="plywood", thick=0.05):
    """A board that rises from `foot`, the middle of its lower edge."""
    a, b = math.radians(yaw), math.radians(pitch)
    along, up = long / 2 * math.cos(b) + thick / 2 * math.sin(b), long / 2 * math.sin(b) - thick / 2 * math.cos(b)
    slab((foot[0] + math.cos(a) * along, foot[1] + math.sin(a) * along, foot[2] + up), (long, wide, thick), skin, yaw, pitch)


# --- Ways and yards ---------------------------------------------------------------------------------------
land.pad((0, 30), (126, 88), 0, LEVEL, margin=0, skirt=14)
road([(-140, -40), (-70, -38), (0, -38), (62, -38), (140, -42)], 5.0)
road([(-70, -38), (-72, 0), (-72, 46), (-78, 56)], 4.0)
road([(62, -38), (65, -26), (72, -12)], 4.0)
road([(20, -38), (20, -50), (20, -64)], 5.0, level=np.interp(np.arange(27), [0, 8, 22], [LEVEL, LEVEL, 1.1]))

# --- The flying field. Its figures are those of the Japanese skill tests, 二等 and 一等. ----------------------
PAD = (0.0, 30.0)
court(PAD, (30, 22))
ring(PAD, 1.0)
for u in (-0.32, 0.32):
    paint([(PAD[0] + u, PAD[1] - 0.45), (PAD[0] + u, PAD[1] + 0.45)], 0.14)
paint([(PAD[0] - 0.32, PAD[1]), (PAD[0] + 0.32, PAD[1])], 0.14)
# A metre and a half off the course costs marks, two and a half end the test.
dashed(box(-8.0, 8.0, 26.0, 34.0))
paint(box(-9.0, 9.0, 25.0, 35.0), 0.1)
for u, v in [(0, 27.5), (6.5, 27.5), (6.5, 32.5), (-6.5, 32.5), (-6.5, 27.5)]:
    put("road_cone", (u, v), float(rng.uniform(0, 90)), scale=0.7)
for u in (-2.5, 2.5):
    paint([(u - 0.25, 30), (u + 0.25, 30)], 0.08)
    paint([(u, 29.75), (u, 30.25)], 0.08)
# Where the pupil stands.
ring((0, 21.5), 0.5, 0.08)

put("tent", (-13.5, 14), 90)
put("desk", (-13.2, 14.4), 90)
put("chair", (-13.9, 13.4), 80)
put("chair", (-12.6, 13.3), 95)
put("crate", (-10.4, 14.2), 6)
put("crate", (-10.3, 13.0), -4)
put("tent", (13.5, 14), 90)
put("generator", (17.2, 13.4), 0)
put("van", (24, 12.5), 178)
put("sedan", (-25, 12.5), 2)
put("kei_truck", (-31, 12.3), 184)
put("windsock", (-19.5, 40.5))
put("windsock", (58.5, -9.5))
put("windsock", (-15.0, -61.0))

# --- The yard for tracked vehicles ------------------------------------------------------------------------
court((89, 16), (46, 60))
A, B = 74.0, 90.0
for v in (-3, 2, 7):
    put("road_cone", (A, v), float(rng.uniform(0, 90)))
# Short ramps up and down, the ones for the left track half a turn behind those for the right.
TILT, SIDE = 15, 0.6
for row in range(9):
    for col in range(4):
        rises = (row + col) % 2 == 0
        if (row == 0 and not rises) or (row == 8 and rises):
            continue
        foot = 12.2 + SIDE * (row if rises else row + 1)
        ramp((A + SIDE * (col - 1.5), foot, LEVEL), SIDE / math.cos(math.radians(TILT)), SIDE - 0.01, TILT, 90 if rises else 270)
for v in (19.8, 21.0):
    put("step_field", (A, v), 0 if v < 20 else 90)
for u in (-0.65, 0.65):
    slab((A + u, 20.4, LEVEL + 0.35), (0.05, 2.6, 0.7), "plywood")
# Sills to climb over.
for v, high in ((25.0, 0.10), (22.5, 0.18)):
    slab((B, v, LEVEL + high / 2), (2.0, 0.2, high), "timber")
# Up the stairs, across a gap, and down a ramp.
RISE, RUN, STEPS, WIDE = 0.18, 0.28, 5, 1.8
top = 19.5 - RUN * STEPS
high = RISE * STEPS
for k in range(STEPS):
    slab((B, 19.5 - RUN * (k + 0.5), LEVEL + RISE * (k + 1) / 2), (WIDE, RUN, RISE * (k + 1)), "concrete")
for v, deep in ((top - 1.1, 2.2), (top - 2.2 - 0.25 - 1.1, 2.2)):
    slab((B, v, LEVEL + high - 0.04), (WIDE, deep, 0.08), "plywood")
    for u in (-1, 1):
        slab((B + u * (WIDE / 2 - 0.05), v, LEVEL + high / 2 - 0.04), (0.1, deep, high - 0.08), "timber")
        slab((B + u * (WIDE / 2 + 0.03), v, LEVEL + high + 0.02), (0.06, deep, 0.24), "timber")
last = top - 4.65
fall = high / math.sin(math.radians(18))
ramp((B, last - fall * math.cos(math.radians(18)), LEVEL), fall, WIDE, 18, 90)
for u in (-1, 1):
    ramp((B + u * (WIDE / 2 + 0.03), last - fall * math.cos(math.radians(18)), LEVEL + 0.1), fall, 0.06, 18, 90, "timber", 0.24)
# A dark passage with something to read at its end.
for u in (-1.15, 1.15):
    slab((B + u, -0.1, LEVEL + 0.75), (0.1, 8.2, 1.5), "plywood")
slab((B, -4.25, LEVEL + 0.75), (2.4, 0.1, 1.5), "plywood")
slab((B, -0.1, LEVEL + 1.54), (2.6, 8.6, 0.08), "plywood")
put("placard", (B, -4.05), 90)
ring((80, -6), 1.0)
dashed([(A, -12), (A, 24), (76, 29), (81, 30), (87, 30), (B, 27.5), (B, 5)], 0.08, 0.8, 1.2)

# --- The lake: a quay, a landing stage, buoys -------------------------------------------------------------
quay = (x >= -16) & (x <= 56) & (y >= -70) & (y <= -58)
drop = (x >= -20) & (x <= 60) & (y < -70)
bank = (x > -30) & (x < 70) & (y > -58) & (y < -44)
fade = smooth(-30, -16, x) * (1 - smooth(56, 70, x))
land.z = np.where(bank & (np.abs(x - 20) > 3.2), land.z + (np.minimum(land.z, 1.1 + (y + 58) * 0.136) - land.z) * fade, land.z)
land.z = np.where(quay, 1.1, land.z)
land.kind[quay | (x >= -17) & (x <= 57) & (y >= -73) & (y < -69)] = SURFACE["concrete"]
land.z = np.where(drop, np.minimum(land.z, -3.0 * smooth(-22, -16, x) * (1 - smooth(56, 62, x))), land.z)
# Its edge: a coping, a hand's breadth higher than the rest, on a wall that goes down to the bed.
slab((20, -69.9, -0.93), (72, 1.8, 4.3), "concrete")
slab((24, -79, 0.15), (14, 2.6, 0.6), "planks")
gang = math.hypot(7.7, 0.8)
ramp((24, -77.8, 0.47), gang, 1.3, math.degrees(math.asin(0.8 / gang)), 90, "aluminium", 0.08)
for u in (-6.7, 6.7):
    for v in (-1.45, 1.45):
        slab((24 + u, -79 + v, -0.7), (0.24, 0.24, 4.6), "timber")
GATES = [((2, -90), 200), ((-26, -99), 180), ((-54, -94), 150), ((-64, -114), 280), ((-34, -124), 10)]
for (u, v), way in GATES:
    a = math.radians(way + 90)
    for side in (-3.5, 3.5):
        put("buoy", (u + math.cos(a) * side, v + math.sin(a) * side))
put("buoy", (14, -110.5))

# --- What fell down -----------------------------------------------------------------------------------------
WALLS = dict(ruin="plaster_beige", stands="cedar_wall")


def building(kind, at, size, yaw=0, **kw):
    land.pad(at, size, yaw, margin=1.0, skirt=2.0)
    entry = dict(id=f"b{len(buildings) + 1:02d}", kind=kind, at=at, yaw=yaw, size=size, wall="plaster_white", skin="bitumen", seed=len(buildings) + 1)
    entry.update(kw)
    buildings.append(entry)


lot = (x > -118) & (x < -84) & (y > 12) & (y < 40)
land.kind[lot] = SURFACE["soil"]
building("house", (-98, 26), (9.1, 7.28), 90, id="ruin", floors=2, wall="plaster_beige", skin="tile_grey")
building("house", (-114, 27), (7.28, 7.28), 90, id="beside", floors=1, wall="cedar_wall", skin="tile_dark")
building("hall", (-104, 66), (24, 14), 0, id="hangar", wall="sheet_metal", skin="sheet_metal", name=dict(ja="格納庫", en="Hangar"))
building("block", (-104, -10), (22, 10), 90, id="office", floors=2, wall="plaster_white", name=dict(ja="訓練センター", en="Training centre"))
for kind, at, yaw in [("block_wall_debris", (-88.5, 21), 20), ("block_wall_debris", (-90, 33.5), -35), ("fallen_pole", (-84.5, 37), 72), ("boulder", (-106, 17.5), 10), ("tree_trunk", (-104.5, 37), 160)]:
    put(kind, at, yaw)
for at, yaw in [((-88, -18), 90), ((-88, -14.4), 90), ((-88, -3.5), 270)]:
    put(str(rng.choice(["kei_car", "van", "sedan"])), at, yaw)
put("fire_engine", (-79.5, 7), 92)
put("ambulance", (-66.5, 34.5), 88)
put("flood_light", (-85.5, 15), 135)
for at, yaw in [((-92.5, -20.3), 0), ((-91.2, -20.3), 0)]:
    put("vending", at, yaw)
fences.append(dict(points=[(-63, 78), (-20, 78), (20, 78), (63, 78)], height=1.1, skin="aluminium"))

# --- Trees ------------------------------------------------------------------------------------------------
near_road, _ = land.near(np.vstack([np.array(r["points"]) for r in roads if r["class"] != "court"]))
clear = (np.abs(x) < 64) & (y > -34) & (y < 80) | (np.abs(x - 89) < 30) & (np.abs(y - 16) < 38) | (x < -74) & (x > -124) & (y > -30) & (y < 80) | (np.abs(x - 20) < 48) & (y < -42)
for b in buildings:
    clear |= np.hypot(x - b["at"][0], y - b["at"][1]) < math.hypot(*b["size"]) / 2 + 3
cell = lambda px, py: (int(round(py + HALF)), int(round(px + HALF)))  # noqa: E731
belt = land.noise(60, 2)


def wild(px, py):
    r, c = cell(px, py)
    return not clear[r, c] and near_road[r, c] > 5 and away[r, c] > 9 and (land.z[r, c] > 4.2 or belt[r, c] > 0.12)


trees = dict(cedar=[], oak=[], pine=[])
for px, py in scatter(rng, land, 2600, 3.2, wild):
    r, c = cell(px, py)
    kind = "pine" if away[r, c] < 26 else "cedar" if belt[r, c] + 0.2 * noise(px, py, 40, 2) > 0.02 and land.z[r, c] > 4.2 else "oak"
    trees[kind].append([px, py, float(rng.uniform(0.7, 1.15)), float(rng.uniform(0, 360))])
for px in np.arange(-58, 60, 13.0):
    trees["oak"].append([px + float(rng.uniform(-1, 1)), -28.5 + float(rng.uniform(-0.6, 0.6)), float(rng.uniform(0.6, 0.8)), float(rng.uniform(0, 360))])
for k, px in enumerate(np.arange(-132, 136, 33.0)):
    poles.append(dict(at=(px, -34.2 if abs(px - 20) > 4 else -34.6), yaw=0.0, lamp=k % 2 == 0, transformer=k == 4))
    if k:
        wires.append([k - 1, k])


# --- Beyond the edge -----------------------------------------------------------------------------------------
def cover(px, py, z, steep):
    """Woods on every hill, fields on the flat, and houses only from where they no longer need to be seen one by one."""
    wood = np.maximum(smooth(0.06, 0.13, steep), smooth(9, 16, z)) * (0.94 + 0.06 * noise(px, py, 160, 3))
    flat = smooth(0.06, 0.02, steep) * smooth(20, 60, shore(px, py)) * smooth(430, 640, np.hypot(px, py))
    return wood * (z > 0.5), flat * smooth(0.05, 0.25, noise(px, py, 380, 2) + 0.3 * smooth(250, 900, np.abs(px)) - 0.2)


round_, heights, picture = far.around(land, landform, shore, cover)
outside = np.random.default_rng(17)
on = lambda px, py: far.height_at(round_, heights, px, py)  # noqa: E731
round_["houses"] = []
for px in np.r_[np.arange(-690, -330, 24.0), np.arange(340, 700, 24.0)]:
    for py in np.arange(-40, 90, 27.0):
        at = (float(px + outside.uniform(-4, 4)), float(py + outside.uniform(-5, 5)))
        if outside.random() < 0.55 or shore(*at) < 34:
            continue
        size = (float(outside.choice([8, 10, 10, 12])) * 0.91, float(outside.choice([6, 8])) * 0.91)
        round_["houses"].append(dict(id=f"o{len(round_['houses'])}", kind="house", at=at, z=on(*at), yaw=float(outside.choice([0, 90, 180, 270]) + outside.normal() * 4), size=size, floors=int(outside.random() < 0.75) + 1,
                                     wall=str(outside.choice(["plaster_white", "plaster_beige", "cedar_wall", "cladding"])), skin=str(outside.choice(["tile_grey", "tile_dark", "tile_clay"])), seed=1000 + len(round_["houses"])))
round_["trees"] = dict(cedar=[], oak=[])
px, py = outside.uniform(-520, 520, (2, 60000))
steep = np.hypot(landform(px + 3, py) - landform(px - 3, py), landform(px, py + 3) - landform(px, py - 3)) / 6
rim = np.maximum(np.abs(px), np.abs(py))
# Hills are wooded, and so are the edges between some of the fields.
grove = np.abs(noise(px, py, 120, 2)) < 0.035
keep = (rim > HALF + 3) & (shore(px, py) > 14) & ((steep > 0.17) & (outside.random(len(px)) < np.interp(rim, [140, 260, 520], [0.95, 0.6, 0.2])) | grove & (outside.random(len(px)) < 0.8))
species = noise(px, py, 70, 2)
for a, b, k in zip(px[keep], py[keep], species[keep]):
    round_["trees"]["cedar" if k > -0.05 else "oak"].append([a, b, on(a, b), float(outside.uniform(0.85, 1.35)), float(outside.uniform(0, 360))])
standing = cKDTree([t[:2] for t in sum(trees.values(), [])])

places = [
    dict(name=dict(ja="飛行場", en="Flying field"), at=(0, 30, LEVEL)), dict(name=dict(ja="走行場", en="Vehicle yard"), at=(89, 16, LEVEL)),
    dict(name=dict(ja="湖", en="Lake"), at=(0, -108, 0)), dict(name=dict(ja="倒壊家屋", en="Fallen house"), at=(-98, 26, LEVEL)),
]
site = dict(
    id="field", name=dict(ja="水無瀬 訓練場", en="Minase training ground"), credit="Fictional place, authored for this project.",
    geo=dict(lat=37.23, lon=136.64, alt=0.0), grid=dict(origin=(-float(HALF), -float(HALF)), cell=1.0, nx=land.n, ny=land.n),
    waters=dict(shore=-112.0, tide=0.0), roads=roads, buildings=buildings, fences=fences, poles=poles, wires=wires, slabs=slabs, lines=lines, props=props, places=places, trees=trees, far=round_)
OUT.mkdir(parents=True, exist_ok=True)
far.save(OUT, heights, picture)
write(OUT, "site.json", site)
save(OUT, None, land)
print(f"{len(slabs)} slabs, {len(lines)} lines, {len(props)} props, {sum(map(len, trees.values()))} trees; heights {land.z.min():.1f} to {land.z.max():.1f} m; around it {len(round_['houses'])} houses, {sum(map(len, round_['trees'].values()))} trees")

if "--preview" in sys.argv:
    preview.save(sys.argv[sys.argv.index("--preview") + 1], land, buildings, trees, poles, slabs, lines, props, 0.0)
