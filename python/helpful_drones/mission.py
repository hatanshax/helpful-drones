"""One mission, seen from the command post, and the vehicles in it."""

from __future__ import annotations

import math
import time
from collections.abc import Callable, Iterable, Iterator, Sequence
from typing import Any

from .wire import Record, Refused, Wire

Point = Sequence[float]

#: Metres per degree of latitude, the figure ArduPilot uses.
DEGREE = 111318.84502145034


def apart(origin: Record, lat: float, lon: float, alt: float = 0.0) -> tuple[float, float, float]:
    """How far a place on the globe lies east, north and above another, m."""
    return (lon - origin.lon) * DEGREE * math.cos(math.radians((lat + origin.lat) / 2)), (lat - origin.lat) * DEGREE, alt - origin.alt


class Mission:
    """What the command post knows is in `board`, everything that has happened in `facts`."""

    def __init__(self, wire: Wire, shared: bool = False):
        self._wire, self._shared = wire, shared
        #: Name, title and brief of the mission, and the `site`: where on the globe x 0, y 0 is, and what it covers.
        self.brief: Record = wire.ask("brief")
        self.facts: list[Record] = []
        self.board: Record = Record()
        self.run(0)
        self.units = [Unit(self, i, u.id) for i, u in enumerate(self.board.units)]

    def __getitem__(self, unit: str) -> Unit:
        return next(u for u in self.units if u.id == unit)

    @property
    def host(self) -> str:
        """The computer the simulation runs on."""
        return self._wire.host

    @property
    def time(self) -> float:
        return self.board.time

    @property
    def over(self) -> bool:
        return self.board.over

    # Time

    def run(self, seconds: float = 1.0) -> list[Record]:
        """Lets time pass and tells what happened meanwhile."""
        return self._step(seconds, [])[1]

    def wait(self, until: Callable[[], Any], seconds: float = 120.0, every: float = 0.2) -> bool:
        """Lets time pass until something is so. False if it took longer than `seconds` or the mission ended first."""
        end = self.time + seconds
        while not until():
            if self.over or self.time >= end:
                return False
            self.run(every)
        return True

    def live(self, speed: float = 1.0, every: float = 0.05) -> Iterator[list[Record]]:
        """Lets time pass by the clock until the mission is over, and tells again and again what happened meanwhile. In the
        game it passes as fast as whoever plays it wants."""
        start, begun = time.monotonic(), self.time
        while not self.over:
            due = begun + (time.monotonic() - start) * speed
            if self._shared or self.time + every <= due:
                yield self.run(every)
            else:
                time.sleep(every / speed / 4)

    # Orders

    def order(self, do: str, **more: Any) -> None:
        """Gives any order at once; raises `Refused` with the reason if it is turned down."""
        what = {"do": do, **{k: v for k, v in more.items() if v is not None}}
        no = self._step(0, [what])[0][0]
        if no:
            raise Refused(what, no)

    def pin(self, mark: str, at: Point) -> None:
        """Reports a place on the map: `person`, `hazard`, `blocked` or `clear`."""
        self.order("pin", mark=mark, at=list(at))

    def unmark(self, report: int) -> None:
        self.order("unmark", report=report)

    def triage(self, report: int, tag: str) -> None:
        """Sorts somebody who has been talked to or seen close up: `minor`, `delayed` or `immediate`."""
        self.order("triage", report=report, tag=tag)

    def send(self, crew: str, report: int) -> None:
        """Sends a crew to a report. It only walks where the ground has been surveyed."""
        self.order("send", crew=crew, report=report)

    def withdraw(self, crew: str | None = None) -> None:
        """Calls back one crew, or all of them."""
        self.order("withdraw", crew=crew)

    def quiet(self, seconds: float = 20.0) -> None:
        """Has everybody down tools, so that faint sounds can be heard."""
        self.order("quiet", seconds=seconds)

    def finish(self) -> None:
        self.order("finish")

    # Knowledge

    def advice(self) -> list[Record | None]:
        """For every vehicle the next step by the book: `step`, whom or what it is about, and its `orders`."""
        return self._wire.ask("advice")

    def coach(self, on: bool = True) -> None:
        """Has the built-in operator play, or leaves the controls to you."""
        self._wire.ask("coach", on=on)

    def chart(self, layer: str) -> Record:
        """One layer of the shared map: `ground`, `seen`, `change`, `passage` or `water`. `values` run row by row from
        the south-west corner at `origin`, `nx` eastwards and `ny` northwards, `None` where nobody has looked."""
        return self._wire.ask("chart", layer=layer)

    def truth(self) -> Record:
        """Where everything really is, and the score so far. No operator could know: for training and judging only."""
        return self._wire.ask("truth")

    def local(self, lat: float, lon: float, alt: float = 0.0) -> tuple[float, float, float]:
        """A place on the globe, degrees, in metres of the site."""
        return apart(self.brief.site, lat, lon, alt)

    def globe(self, x: float, y: float, z: float = 0.0) -> tuple[float, float, float]:
        """Latitude, longitude and height above sea level of a place at the site."""
        o = self.brief.site
        lat = o.lat + y / DEGREE
        return lat, o.lon + x / DEGREE / math.cos(math.radians((lat + o.lat) / 2)), z + o.alt

    # Housekeeping

    def close(self) -> None:
        self._wire.close()

    def __enter__(self) -> Mission:
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def _step(self, seconds: float, orders: list[dict]) -> tuple[list[Record | None], list[Record]]:
        done = self._wire.ask("step", seconds=seconds, orders=orders)
        self.board = done.board
        self.facts += done.facts
        return done.answers, done.facts


class Unit:
    """A vehicle. `state` is what it reports; the methods are what can be asked of it."""

    def __init__(self, mission: Mission, index: int, name: str):
        self.mission, self._index, self.id = mission, index, name

    @property
    def state(self) -> Record:
        """Position `at`, `heading` as a compass bearing, `height` above whatever is below, `charge` from 0 to 1,
        `sightings`, `camera` and much more."""
        return self.mission.board.units[self._index]

    def order(self, do: str, **more: Any) -> None:
        self.mission.order(do, unit=self.id, **more)

    # Moving

    def check(self) -> None:
        """The check before use: battery, propellers, position, way home."""
        self.order("check")

    def take_off(self, height: float = 10.0) -> None:
        self.order("take_off", height=height)

    def go(self, route: Iterable[Point | dict], speed: float | None = None, over: bool = False) -> None:
        """Along points `(x, y)` or `(x, y, z)`, `z` above the place of take-off, exactly as they are given. With `over`,
        an aircraft climbs over whatever the map shows between them. A dictionary may add `speed`, `heading` as a compass
        bearing, and a `pause`."""
        stops = [dict(p) if isinstance(p, dict) else dict(zip("xyz", p)) for p in route]
        self.order("go", route=[{"speed": speed, **s} if speed else s for s in stops], over=over)

    def reach(self, x: float, y: float, z: float | None = None, speed: float | None = None, near: float | None = None) -> None:
        """Finds its own way to within `near` metres of a place, by what the shared map knows. An aircraft ends up `z`
        above the place of take-off, but never close to what is known to stand there."""
        self.order("reach", x=x, y=y, z=z, speed=speed, near=near)

    def hold(self) -> None:
        self.order("hold")

    def home(self) -> None:
        """An aircraft climbs, returns and lands."""
        self.order("mode", mode="home")

    def transit(self, height: float) -> None:
        """How high above home an aircraft returns: 15 to 150 metres, 40 if nobody says."""
        self.order("transit", height=height)

    def land(self) -> None:
        self.order("mode", mode="land")

    def mode(self, mode: str) -> None:
        """`off`, `attitude`, `hold`, `go`, `home` or `land`."""
        self.order("mode", mode=mode)

    def hands(self, x: float = 0.0, y: float = 0.0, z: float = 0.0, r: float = 0.0) -> None:
        """The sticks, each from -1 to 1: forward, right, up, clockwise. They stay where they are put."""
        self.order("hands", x=x, y=y, z=z, r=r)

    def guard(self, on: bool = True) -> None:
        """Whether an aircraft stops short of whatever its sensors see in its way. They see 40 m, so with the guard on it
        flies no faster than 14 metres per second."""
        self.order("guard", on=on)

    def flippers(self, front: float | None = None, rear: float | None = None) -> None:
        """Angles of a robot's flippers in radians: 0 is level and outstretched, more raises the tips. Without any, it
        chooses them itself."""
        self.order("flippers", front=front, rear=rear)

    # Looking and speaking

    def look(self, yaw: float, pitch: float, fov: float | None = None, pan: float = 0.0) -> None:
        """Turns the camera from the nose; with `pan` it goes on turning, in radians per second."""
        self.order("look", yaw=yaw, pitch=pitch, fov=fov, pan=pan)

    def zoom(self, by: float) -> None:
        """Shows more by a factor, or less by one below 1, and goes on looking at the same: a camera that turns all round stops there."""
        self.order("zoom", by=by)

    def track(self, at: Point | None) -> None:
        """Keeps the camera on a place, or lets it go."""
        self.order("track", at=list(at) if at is not None else None)

    def watch(self, whom: "Unit | str", across: float = 10.0) -> None:
        """Keeps the camera on another vehicle, with so many metres around it in the picture, to steer that one by."""
        self.order("watch", whom=whom if isinstance(whom, str) else whom.id, across=across)

    def thermal(self, on: bool = True) -> None:
        self.order("thermal", on=on)

    def lamp(self, on: bool = True) -> None:
        self.order("lamp", on=on)

    def speaker(self, on: bool = True) -> None:
        """Talks with whoever is close enough to hear."""
        self.order("speaker", on=on)

    def mast(self, up: float) -> None:
        """Raises the camera of a robot, 0 to 1."""
        self.order("mast", up=up)

    def mark(self, mark: str, right: float = 0.0, up: float = 0.0) -> None:
        """Reports what the camera shows at a place in its picture, counted from the middle; 1 is its upper edge."""
        self.order("mark", mark=mark, at=[right, up])

    def depth(self, width: int = 64, height: int = 48, fov: float | None = None, reach: float = 100.0) -> Record:
        """Distances along the rays of the camera's picture, row by row from the upper left, `None` beyond `reach`."""
        return self.mission._wire.ask("depth", unit=self.id, width=width, height=height, fov=fov, reach=reach)

    # Helping

    def release(self, item: str) -> None:
        """Lets go of `relief`, `life_buoy`, `medicine` or `handset`."""
        self.order("release", item=item)

    def service(self, cargo: Iterable[str] = ()) -> None:
        """Fresh batteries and new cargo, at the command post."""
        self.order("service", cargo=list(cargo))

    def hose(self, on: bool = True, at: Point | None = None, auto: bool = False) -> None:
        """Water on a place, where the camera looks or, with `auto`, on whatever is known to burn within reach."""
        self.order("hose", on=on, at=list(at) if at is not None else None, auto=auto)

    def relay(self, on: bool = True) -> None:
        """Whether an aircraft passes on the radio of the others while it flies."""
        self.order("relay", on=on)

    # Real hardware and firmware

    def ardupilot(self, port: int | None = 9002) -> None:
        """Hands the vehicle to ArduPilot's own firmware, which is to call at this UDP port; `None` takes it back, and it
        stays where it is."""
        self.mission._wire.ask("ardupilot", unit=self.id, port=port)

    def mirror(
        self,
        at: Point,
        heading: float,
        velocity: Point = (0.0, 0.0, 0.0),
        pitch: float = 0.0,
        roll: float = 0.0,
        running: bool = True,
        charge: float | None = None,
    ) -> None:
        """Puts the vehicle where the real one it stands for reports to be; `heading` is a compass bearing. Repeat it
        with every report: between two of them it goes on as fast as it went."""
        real = {"at": list(at), "velocity": list(velocity), "heading": heading, "pitch": pitch, "roll": roll, "running": running, "charge": charge}
        self.mission._wire.ask("mirror", unit=self.id, real=real)

    def unmirror(self) -> None:
        """It is a simulated vehicle again."""
        self.mission._wire.ask("mirror", unit=self.id)
