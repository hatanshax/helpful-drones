"""Which sounds exist. A generator registers itself with the class it belongs to; the class sets folder, loudness and looping."""

import re
import zlib
from collections.abc import Callable
from dataclasses import dataclass

import numpy as np

from . import master
from .core import HOP, RATE


@dataclass(frozen=True)
class Kind:
    folder: str
    ring: bool
    # LUFS, integrated or of the loudest 400 ms.
    target: float
    measure: Callable = master.loudness
    # Highest true peak before encoding, dBTP. Vorbis may add a little; files must stay below -1.
    ceiling: float = -1.8


LOOP = Kind("loop", True, -23)
SHOT = Kind("shot", False, -20, master.loudest)
SIGNAL = Kind("shot", False, -27, master.loudest, -9)
ALARM = Kind("shot", False, -21, master.loudest)
MUSIC = Kind("music", True, -20)


@dataclass(frozen=True)
class Sound:
    name: str
    kind: Kind
    make: Callable
    module: str

    @property
    def family(self):
        """The name without the number of a variant."""
        return re.sub(r"_\d+$", "", self.name)

    def render(self):
        x = self.make()
        return master.finish(x, self.kind.target, self.kind.measure, self.kind.ceiling, self.kind.ring)


SOUNDS: dict[str, Sound] = {}


def _seed(name):
    return np.random.default_rng(zlib.crc32(name.encode()))


def _add(name, kind, make, source):
    SOUNDS[name] = Sound(name, kind, make, source.__module__)


def loop(seconds, kind=LOOP):
    """`make(n, rng)` fills a ring of about that many seconds."""

    def register(make):
        name = make.__name__
        n = round(seconds * RATE / HOP) * HOP
        _add(name, kind, lambda: make(n, _seed(name)), make)
        return make

    return register


def shot(variants=0, kind=SHOT):
    """`make(rng)`, or `make(rng, k)` for variants `name_1`, `name_2`…"""

    def register(make):
        name = make.__name__
        if variants:
            for k in range(1, variants + 1):
                _add(f"{name}_{k}", kind, lambda k=k: make(_seed(f"{name}_{k}"), k), make)
        else:
            _add(name, kind, lambda: make(_seed(name)), make)
        return make

    return register
