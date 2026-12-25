# Places and missions

A place is a folder below `sites/`, a mission a JSON file in it. The game, the command line and programs find both by themselves; `HD_SITES`
or `--sites FOLDER` names another folder.

| File | Holds |
|---|---|
| `site.json` | roads, buildings, trees, water: the place as it stood before anything happened |
| `heights.f32` | the ground, metres, a float per sample of the grid, row by row from the south-west |
| `surface.u8` | what it is made of: 0 asphalt, 1 concrete, 2 soil, 3 grass, 4 mud, 5 gravel, 6 sand, 7 rubble |
| `water.f32` | if there is any besides the sea: how high it stands on an ordinary day, NaN on land |
| `far.f32`, `far.png` | the land around, only to look at |
| `NAME.json` | a mission |
| `NAME.f32`, `NAME.u8` | the ground after a landslide, for missions with `"ground": "NAME"` |
| `ruins/`, `NAME.water`, `NAME.smoke` | worked out ahead by `drones prepare` |

Metres with x east, y north and z up from the middle of the place, whose `geo` says where on the globe that is. Angles in degrees from
east, counter-clockwise; only the wind comes `from` a compass bearing.

## A real place

    pip install numpy pillow scipy
    python3 tools/sites/real.py takayama 36.1408 137.2590 --half 200 --ja 高山 --en Takayama

A few minutes later `sites/takayama` holds 400 by 400 m of the town with its river, streets, houses and woods, and a search exercise to begin
with. The ground comes from the Geospatial Information Authority of Japan (surveyed every 5 m or finer, the river bed guessed), elsewhere from
open surveys of about 30 m; the rest from OpenStreetMap. What neither knows is missing: wires, garden walls, parked cars. How tall a house is
and what it is made of is a guess unless the map tells.

Compare it with the real place before relying on it. A script of its own adds what is known better: [rtf.py](../tools/sites/rtf.py) builds
the tunnel, the flooded street, the plant and the rubble of the Fukushima Robot Test Field from the figures in its leaflet.

The `credit` of the site names the sources and their terms, and the game shows it under Credits. Whoever passes such a site on has to
keep it; what came from OpenStreetMap stays under its licence (ODbL).

## A mission

```json
{
  "title": {"ja": "堤防決壊", "en": "The dyke breaks"},
  "brief": [{"ja": "…", "en": "…"}],
  "level": 12,
  "weather": {"wind": 5, "gust": 9, "from": 200, "rain": 20, "celsius": 16, "visibility": 5000, "hour": 15, "sky": "overcast"},
  "flood": {"discharge": 350, "lead": 900},
  "base": [-40, 36],
  "landings": [[-33, 28]],
  "limit": 1500,
  "units": [{"id": "tobi", "name": {"ja": "トビ", "en": "Tobi"}, "model": "hexa", "at": [-34, 36], "cargo": ["relief"]}],
  "crews": [{"id": "alpha", "name": {"ja": "第1隊", "en": "Crew 1"}, "at": [-42, 33]}],
  "people": [{"id": "ryo", "name": {"ja": "…", "en": "…"}, "age": 34, "look": "man_a", "at": [12, 70], "spot": "top",
              "posture": "waving", "vitality": 0.9, "decline": 0.01, "call": "shout", "story": [{"ja": "…", "en": "…"}]}],
  "sectors": [{"name": {"ja": "川沿い", "en": "Riverside"}, "outline": [[0, 40], [60, 40], [60, 100], [0, 100]]}],
  "events": [{"kind": "note", "at": 30, "text": {"ja": "…", "en": "…"}, "place": [12, 70]}]
}
```

| | |
|---|---|
| `level` | lessons below 10, missions from there on: the order in the menu |
| `weather` | `sky` is `fair`, `morning`, `overcast`, `misty` or `dusk`; rain in mm/h, visibility in metres |
| `flood` | `discharge` of the river in m³/s and the `lead` seconds it has been flowing; a `breach` lets a stretch of dyke wear away. Needs a river in the site; `real.py` finds those that cross its edge |
| `falls` | which houses collapse, which way they lean, which hollows stay open and by which crawlway |
| `blaze` | what burns: `building`, `at`, `power` in kW, `lead` |
| `leaks` | escaping gas: `at`, `radius` |
| `base`, `antenna` | the command post, and where the radio stands if not on its own 6 m mast: x, y and height above ground |
| `reception` | where people sit who have been brought in, well away from the aircraft; 10 m to the north-east of the command post if left out |
| `units` | `hexa`, `quad`, `crawler` or `boat`; `cargo` is `relief`, `medicine`, `life_buoy` or `handset`; a `hose` for the crawler |
| `people` | `spot`: `ground`, `top` (roofs, cars), `inside` (with `building`), `water`. `pinned`: minutes a crew needs to free them. `vitality` below 0.35 no longer answers; `decline` is lost per minute |
| `sectors` | where to search: the coach looks for nobody outside them. `inside` ones, under a roof, are the crawler's |
| `events` | a `note` over the radio, an `aftershock`, a `helicopter` that wants the airspace to itself and hoists whoever its `lift` names. For somebody whom nobody else can fetch, such as a swimmer who has passed out, one comes unasked |
| `says` | what the instructor says when a step or fact first comes up |

The types are the reference: [scenario.rs](../crates/sim/src/scenario.rs) for missions, [spec.rs](../crates/sim/src/site/spec.rs) for places. Heights are
found by the simulation, so people and vehicles are placed by x and y alone.

## Trying it out

    drones list                             # every mission, or what is wrong with its file
    drones prepare takayama/search          # collapses, floods and smoke; again after every change to them
    drones near takayama/search 12 70       # what stands there, and how deep the water is
    drones truth takayama/search            # where everybody ended up
    drones demo takayama/search 7           # the coach plays it: what happens, and the score
    drones sweep takayama/search 24         # twenty-four times, each in other gusts, by the coach, a novice, and a novice alone
    drones demo takayama/search 9 --alone   # one of those runs again
    drones sweep takayama/search 24 --varied    # other people, vehicles, crews and weather every time
    drones sweep takayama/search 24 --careless  # by players who keep doing something thoughtless

`drones` is `target/release/drones` after `make build`. The novice does nothing but the next step the game suggests, with one pair of hands; alone,
nobody at the command post sorts people and sends the crews for them. A mission that they cannot win reliably is not finished. In the game, *Watch a
demonstration* shows the coach at work.

A program can change a mission without a file: `sim.read("takayama/search")` returns it as a dictionary, `sim.open(changed)` starts it.
