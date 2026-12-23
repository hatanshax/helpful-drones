"""Has ArduPilot's own firmware fly, drive or steer vehicles of a mission.

    python -m helpful_drones.ardupilot tobi mogura --mission minase/quake --firmware FOLDER

FOLDER holds ArduPilot's builds for a computer, `arducopter` and `ardurover`, as published at
https://firmware.ardupilot.org/Copter/stable/SITL_x86_64_linux_gnu/ and
https://firmware.ardupilot.org/Rover/stable/SITL_x86_64_linux_gnu/. Ground stations such as QGroundControl and Mission
Planner reach the first vehicle at tcp:127.0.0.1:5760, the next at 5770, and so on. With --join instead of --mission the
vehicles are those of the mission somebody plays in the game, started with `-- --listen 4810`.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import tempfile
from contextlib import ExitStack
from pathlib import Path
from typing import Any

from .mission import Mission, Unit
from .simulator import Simulator

PARAMS = Path(__file__).parent / "params"
PROGRAMS = {"hexa": "arducopter", "quad": "arducopter", "crawler": "ardurover", "boat": "ardurover"}


class Firmware:
    """ArduPilot at work on one vehicle, until it is closed. Every one that runs at the same time needs a `number` of its
    own. Ground stations and pymavlink find it at `address`. It keeps to the clock, times `speed`."""

    def __init__(self, unit: Unit, folder: str | Path, number: int = 0, speed: float = 1.0, params: str | Path | None = None):
        mission, model = unit.mission, unit.state.model
        self._unit = unit
        self._port = 9002 + 10 * number
        self.address = f"tcp:127.0.0.1:{5760 + 10 * number}"
        unit.ardupilot(self._port)
        defaults = [PARAMS / "common.parm", PARAMS / f"{model}.parm", *([Path(params).resolve()] if params else [])]
        # It measures from its home, which therefore is where the site has x 0, y 0.
        lat, lon, alt = mission.globe(0, 0)
        command = [
            Path(folder).resolve() / PROGRAMS[model],
            *("--model", f"JSON:{mission.host}", "--home", f"{lat:.9f},{lon:.9f},{alt:.2f},0"),
            *("--defaults", ",".join(map(str, defaults)), "-I", str(number), "--sysid", str(number + 1), "--speedup", str(speed)),
        ]
        self._files = tempfile.TemporaryDirectory(prefix="ardupilot-")
        self.log = Path(self._files.name) / "said.txt"
        with self.log.open("w") as log:
            self._process = subprocess.Popen(command, cwd=self._files.name, stdin=subprocess.DEVNULL, stdout=log, stderr=log)

    @property
    def running(self) -> bool:
        return self._process.poll() is None

    def close(self) -> None:
        """Stops it and takes the vehicle back."""
        # It would finish its loop first, and wait for sensors that no longer come.
        self._process.kill()
        self._process.wait()
        self._files.cleanup()
        self._unit.ardupilot(None)

    def __enter__(self) -> Firmware:
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()


def main() -> None:
    parser = argparse.ArgumentParser(prog="python -m helpful_drones.ardupilot", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("unit", nargs="+")
    where = parser.add_mutually_exclusive_group(required=True)
    where.add_argument("--mission")
    where.add_argument("--join", action="store_true")
    parser.add_argument("--firmware", metavar="FOLDER", default=".")
    parser.add_argument("--server", metavar="HOST:PORT")
    args = parser.parse_args()
    with Simulator(args.server) as sim, sim.join() if args.join else sim.open(args.mission) as mission:
        with ExitStack() as running:
            crew = {name: running.enter_context(Firmware(mission[name], args.firmware, i)) for i, name in enumerate(args.unit)}
            for name, firmware in crew.items():
                print(f"{name}: {firmware.address}", flush=True)
            try:
                for _ in mission.live():
                    for name, firmware in crew.items():
                        if not firmware.running:
                            sys.exit(f"{name}: the firmware has ended.\n{firmware.log.read_text()[-2000:]}")
            except KeyboardInterrupt:
                pass


if __name__ == "__main__":
    main()
