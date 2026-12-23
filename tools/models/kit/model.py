"""What a vehicle consists of: nodes that move, parts that belong to them, and marked places."""

from dataclasses import dataclass, field

import numpy as np

from . import mesh as meshes
from .field import Field, turn
from .mesh import Mesh, move

HERE = np.eye(4)

# Matter with a place in the model's atlas. Some goes by a name of its own, because it is warm, glows or is recoloured.
PAINTED = ("atlas", "motor", "battery", "light_nav", "paint", "glass", "light_red", "light_front")


@dataclass
class Part:
    """One piece of one matter. Repeats share its place in the atlas, so they look alike down to the last scratch."""

    name: str
    kind: str
    mesh: Mesh
    poses: list
    field: Field | None = None
    weight: float = 1.0
    material: str = "atlas"
    alone: bool = False  # traced without its neighbours, for repeats that stand in different company

    @property
    def first(self):
        return self.mesh.moved(self.poses[0])

    @property
    def painted(self):
        return self.material in PAINTED


@dataclass
class Node:
    """`at` is its pivot. Parts are drawn in the vehicle's own frame, wherever the pivot is."""

    name: str
    at: np.ndarray
    parent: "Node | None" = None
    parts: list = field(default_factory=list)
    like: "Node | None" = None
    under: np.ndarray = field(default_factory=lambda: HERE)
    on: "Node | None" = None

    @property
    def ground(self):
        """The node it keeps its place on, and so shares light and shade with."""
        return self.on.ground if self.on else self

    def mesh(self, name, kind, mesh, *poses, weight=1.0, material="atlas", alone=False):
        self.parts.append(Part(name, kind, mesh, list(poses) or [HERE], None, weight, material, alone))
        return self

    def solid(self, name, kind, solid, faces, *poses, step=0.0015, reach=0.4, box=None, weight=1.0, bend=50.0, material="atlas"):
        cut = meshes.cut(solid, faces, step, reach, box, bend)
        self.parts.append(Part(name, kind, cut, list(poses) or [HERE], solid, weight, material))
        return self

    def many(self, *poses):
        return Many(self, list(poses))


@dataclass
class Many:
    """Repeats of a whole assembly."""

    node: Node
    outer: list

    def _all(self, poses):
        return [o @ p for o in self.outer for p in (poses or [HERE])]

    def mesh(self, name, kind, mesh, *poses, **how):
        self.node.mesh(name, kind, mesh, *self._all(poses), **how)
        return self

    def solid(self, name, kind, solid, faces, *poses, **how):
        self.node.solid(name, kind, solid, faces, *self._all(poses), **how)
        return self

    def many(self, *poses):
        return Many(self.node, self._all(poses))


@dataclass
class Mark:
    """A named place whose x axis points along `x`."""

    name: str
    at: np.ndarray
    parent: Node | None
    x: tuple = (1.0, 0.0, 0.0)


class Model:
    """`pictures` holds what is painted apart from the atlas: file name to a function that returns the image."""

    def __init__(self, name):
        self.name, self.nodes, self.marks, self.pictures = name, [], [], {}

    def node(self, name, at=(0, 0, 0), parent=None, on=None):
        """`on` names the node that this one never moves against."""
        self.nodes.append(Node(name, np.array(at, float), parent, on=on))
        return self.nodes[-1]

    def again(self, name, like, at, parent=None, under=HERE):
        """A node that shows the same thing about its own pivot, perhaps turned or mirrored."""
        self.nodes.append(Node(name, np.array(at, float), parent, [], like, under))
        return self.nodes[-1]

    def mark(self, name, at, parent=None, x=(1, 0, 0)):
        self.marks.append(Mark(name, np.array(at, float), parent, x))

    @property
    def parts(self):
        return [p for n in self.nodes for p in n.parts]

    def part(self, name):
        return next(p for p in self.parts if p.name == name)

    def triangles(self):
        """Triangles drawn, per node."""
        own = {n.name: sum(len(p.mesh.t) * len(p.poses) for p in n.parts) for n in self.nodes}
        return {n.name: own[n.like.name] if n.like else own[n.name] for n in self.nodes}


def around(count, first=0.0):
    return [turn("z", first + 360 * i / count) for i in range(count)]


__all__ = ["HERE", "Mark", "Model", "Node", "Part", "around", "move", "turn"]
