"""Every plant there is: what its twigs look like, how it grows, and from which distances its levels are drawn."""
from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field

import numpy as np

import bark
import cover
import sources
import trees
from atlas import Card
from geometry import Mesh
from studio import Studio
from twigs import Bench, Broadleaf, Carpet, Cedar, Cover, Pine


@dataclass(frozen=True)
class Species:
    tall: float  # metres
    cards: Callable[[Studio], list[Card]]
    sheet: tuple[int, int]  # pixels of the image that holds the cards
    grow: Callable[[list[Card], bool], dict[str, Mesh]]  # with True the near mesh, else the mid one
    levels: dict[str, dict]  # name: end and melt in metres, and shader values of that level alone
    far: tuple[float, float, float, int, int] | None = None  # lowest, highest, radius; pixels of the pictures from all around
    bark: Callable[[], tuple[np.ndarray, np.ndarray]] | None = None
    look: dict[str, dict] = field(default_factory=dict)  # more shader values, under "leaf", "bark" and "far"
    quality: int = 88


@dataclass(frozen=True)
class Tuft:
    """Ground cover: a mesh of its own, but the pictures are shared by all."""

    tall: float
    grow: Callable[[list[Card]], dict[str, Mesh]]
    end: float  # metres; from half of that on tufts begin to sink into the ground
    look: dict = field(default_factory=dict)


def reach(near: float, mid: float, dense: float = 1.18) -> dict[str, dict]:
    return {
        "near": {"end": near, "melt": near * 0.11, "leaf": {"dense": 1.08}},
        "mid": {"end": mid, "melt": mid * 0.07, "leaf": {"dense": dense, "yields": True}, "bark": {"yields": True}},
        "far": {"end": 0, "melt": mid * 0.07},
    }


dice = np.random.default_rng

OAK = trees.Form(height=8.6, foot=2.4, reach=2.6, stem=0.17, lobes=11, lobe=(0.95, 1.35), gaps=(0.47, 0.54), scale=(0.95, 1.10), leaf_area=85, stand=(0.05, 8.6, 2.4))
SMALL = trees.Form(height=3.4, foot=1.45, reach=0.9, stem=0.055, lobes=9, lobe=(0.34, 0.48), gaps=(0.20, 0.235), scale=(1.0, 1.12), leaf_area=9, crooked=0.03)
LOOSE = trees.Form(height=1.0, foot=0.10, reach=0.55, stem=0.012, lobes=7, lobe=(0.19, 0.30), gaps=(0.19, 0.22), scale=(0.95, 1.10), leaf_area=3.2, stems=9)


def oak(studio: Studio) -> list[Card]:
    shapes = sources.leaves("island_tree_01", 1, "island_tree_01_leaves")
    return Broadleaf(dice(4), shapes, (0.053, 0.080, 0.023), (0.112, 0.142, 0.038), (0.10, 0.08, 0.06), leaf=0.095, clump=0.46, close=0.34).cards(Bench(studio, 800, 0.07), 17)


def small_tree(studio: Studio) -> list[Card]:
    shapes = sources.leaves("tree_small_02", 1, "tree_small_02_leaves", tip=(0, 1))
    return Broadleaf(dice(5), shapes, (0.042, 0.075, 0.028), (0.090, 0.135, 0.040), (0.11, 0.09, 0.07), leaf=0.052, clump=0.21, close=0.40).cards(Bench(studio, 1500, 0.04), 15)


def shrub(studio: Studio) -> list[Card]:
    shapes = sources.leaves("shrub_01")
    return Broadleaf(dice(6), shapes, (0.047, 0.084, 0.022), (0.100, 0.150, 0.036), (0.13, 0.11, 0.07), leaf=0.064, clump=0.20, close=0.42).cards(Bench(studio, 1500, 0.05), 11)


def azalea(studio: Studio) -> list[Card]:
    shapes = sources.leaves("shrub_04", green=0.85)
    return Carpet(dice(7), shapes, (0.052, 0.082, 0.026), (0.112, 0.148, 0.042), (0.12, 0.09, 0.06), leaf=0.030, clump=0.20, close=0.36, rise=1.3).cards(Bench(studio, 1300, 0.03))


grey_bark = lambda: bark.photographed("island_tree_01", "island_tree_01_branches", (0.78, 0.74, 0.70), 1.15)

def look(aloof: float, even: tuple[float, float, float], **leaf) -> dict[str, dict]:
    """Values of leaf.gdshaderinc and impostor.gdshader. `even` was measured in the game under a grey sky: how much brighter the
    meshes are there than the pictures from afar."""
    return {"leaf": {"aloof": aloof} | leaf, "far": {"even": even}}


ALL = {
    "cedar": Species(17.5, lambda s: Cedar(dice(3)).cards(Bench(s, 700)), (2048, 2048), lambda c, near: trees.cedar(c, 11, near), reach(28, 85),
                     (-0.4, 17.55, 1.95, 2048, 2048), bark.cedar, look(1.10, (1.30, 1.19, 1.26))),
    "oak": Species(8.6, oak, (2048, 2048), lambda c, near: trees.broadleaf(c, OAK, 5, near), reach(26, 75), (-0.4, 8.9, 3.0, 2048, 832), grey_bark, look(1.40, (1.10, 1.02, 1.22))),
    "pine": Species(11.0, lambda s: Pine(dice(9)).cards(Bench(s, 820, 0.06)), (2048, 2048), lambda c, near: trees.pine(c, 12, near), reach(28, 80), (-0.4, 11.3, 2.7, 2048, 1280),
                    lambda: bark.photographed("island_tree_02", "island_tree_02_branches", (0.62, 0.47, 0.37), 1.35), look(0.80, (1.16, 1.16, 1.19))),
    "small_tree": Species(3.4, small_tree, (2048, 2048), lambda c, near: trees.broadleaf(c, SMALL, 6, near), reach(13, 40), (-0.2, 3.55, 1.05, 1024, 448),
                          lambda: bark.photographed("tree_small_02", "tree_small_02_branch", (0.80, 0.78, 0.74), 1.1), look(0.50, (1.02, 0.94, 0.98))),
    "shrub_round": Species(1.0, azalea, (2048, 1024), lambda c, near: trees.ball(c, 0.53, 0.98, 3, near), reach(9, 30), (-0.02, 1.06, 0.62, 1024, 512), look=look(0.30, (1.07, 1.02, 1.05))),
    "shrub": Species(1.0, shrub, (2048, 1536), lambda c, near: trees.broadleaf(c, LOOSE, 8, near), reach(9, 30), (-0.1, 1.1, 0.66, 1024, 512), grey_bark, look(0.30, (1.03, 0.95, 1.05))),
}

GRASS = {
    "lawn": Tuft(0.10, cover.lawn, 22, {"supple": 0.5}),
    "meadow": Tuft(0.56, cover.meadow, 45),
    "weed": Tuft(0.12, cover.weed, 26, {"supple": 0.35}),
    "fern": Tuft(0.40, cover.fern, 40, {"supple": 0.6}),
}


def grass_cards(studio: Studio) -> list[Card]:
    return Cover(dice(10), sources.leaves("weed_plant_02", tip=None, green=0.95)).cards(studio)
