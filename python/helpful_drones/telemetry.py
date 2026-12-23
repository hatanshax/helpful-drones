"""Has a vehicle of a mission stand in for a real one: it goes wherever the real one reports to be over MAVLink.

    python -m helpful_drones.telemetry tobi udpin:0.0.0.0:14550 --mission minase/quake

The address is any that pymavlink understands, a serial port such as /dev/ttyUSB0 among them. The real one is to be at the
site; with --here it may be anywhere and only its movements count, so that a drone over an empty field searches a town.
With --join instead of --mission the vehicle is one of the mission somebody plays in the game, started with
`-- --listen 4810`. Nothing is ever sent to the real one but the wish for its reports.
"""

from __future__ import annotations

import argparse
import math
from typing import Any

from .mission import Point, Unit, apart
from .simulator import Simulator
from .wire import Failed, Record

#: A real vehicle farther from the site than this is somewhere else, m.
FAR = 5000.0
#: What it is asked to report, and how often, in microseconds.
REPORTS = {"GLOBAL_POSITION_INT": 100_000, "ATTITUDE": 100_000, "SYS_STATUS": 1_000_000}


class Telemetry:
    """A real vehicle on the line. `update` moves its stand-in; call it often."""

    def __init__(self, unit: Unit, address: str, here: bool = False, patience: float = 60.0, **line: Any):
        from pymavlink import mavutil

        self.unit, self._here = unit, here
        self._frame: tuple[Record, Point] | None = None
        self._charge, self._attitude = None, None
        self._link = mavutil.mavlink_connection(address, **line)
        if not self._link.wait_heartbeat(timeout=patience):
            self._link.close()
            raise Failed(f"nothing heard at {address}")
        for name, every in REPORTS.items():
            message = getattr(mavutil.mavlink, f"MAVLINK_MSG_ID_{name}")
            wish = mavutil.mavlink.MAV_CMD_SET_MESSAGE_INTERVAL
            self._link.mav.command_long_send(self._link.target_system, self._link.target_component, wish, 0, message, every, 0, 0, 0, 0, 0)

    def update(self) -> bool:
        """Takes in all that has been reported since. Says whether the stand-in was given a new position."""
        place = None
        while message := self._link.recv_match(blocking=False):
            match message.get_type():
                case "SYS_STATUS" if message.battery_remaining >= 0:
                    self._charge = message.battery_remaining / 100
                case "ATTITUDE":
                    self._attitude = message
                # Without satellites it says 0, 0.
                case "GLOBAL_POSITION_INT" if message.lat or message.lon:
                    place = message
        if place is None or self._attitude is None:
            return False
        running = bool(self._link.motors_armed())
        self.unit.mirror(
            at=self._local(place.lat / 1e7, place.lon / 1e7, place.alt / 1e3, running),
            velocity=(place.vy / 100, place.vx / 100, -place.vz / 100) if running else (0.0, 0.0, 0.0),
            heading=math.degrees(self._attitude.yaw) % 360,
            pitch=self._attitude.pitch,
            roll=self._attitude.roll,
            running=running,
            charge=self._charge,
        )
        return True

    def close(self) -> None:
        self._link.close()
        self.unit.unmirror()

    def __enter__(self) -> Telemetry:
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def _local(self, lat: float, lon: float, alt: float, running: bool) -> Point:
        if self._here and not running:
            # Wherever it stands when its motors start is where its stand-in stands.
            self._frame = Record(lat=lat, lon=lon, alt=alt), self.unit.state.at
        elif self._frame is None:
            self._frame = self.unit.mission.brief.site, (0.0, 0.0, 0.0)
            away = math.hypot(*apart(self._frame[0], lat, lon)[:2])
            if away > FAR:
                raise Failed(f"the real one is {away / 1000:.0f} km from the site; `here` lets it be anywhere")
        origin, start = self._frame
        return [a + b for a, b in zip(start, apart(origin, lat, lon, alt))]


def main() -> None:
    parser = argparse.ArgumentParser(prog="python -m helpful_drones.telemetry", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("unit")
    parser.add_argument("address")
    where = parser.add_mutually_exclusive_group(required=True)
    where.add_argument("--mission")
    where.add_argument("--join", action="store_true")
    parser.add_argument("--here", action="store_true")
    parser.add_argument("--baud", type=int, default=57600)
    parser.add_argument("--server", metavar="HOST:PORT")
    args = parser.parse_args()
    with Simulator(args.server) as sim, sim.join() if args.join else sim.open(args.mission) as mission:
        with Telemetry(mission[args.unit], args.address, here=args.here, baud=args.baud) as real:
            try:
                for _ in mission.live():
                    real.update()
            except KeyboardInterrupt:
                pass


if __name__ == "__main__":
    main()
