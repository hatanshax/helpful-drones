"""Where missions run: on another computer, in a container, in the game, or in a process of our own."""

from __future__ import annotations

import os
import shutil
import subprocess
from collections.abc import Iterator
from contextlib import closing, contextmanager
from pathlib import Path
from typing import Any

from .mission import Mission
from .wire import Failed, Record, Wire


class Simulator:
    """Finds a simulation, or starts one that ends with this program.

    `address` is `HOST:PORT` of `drones serve`, or of a game started with `--listen`. Left out, the environment variable
    `HD_SERVER` counts; without that, the program `drones` is started here. It is looked for in `HD_PROGRAM`, where
    `cargo build --release` puts it, and on the path.
    """

    def __init__(self, address: str | None = None):
        self._server: subprocess.Popen | None = None
        address = address or os.environ.get("HD_SERVER") or self._start()
        host, _, port = address.rpartition(":")
        self._at = (host.strip("[]") or "127.0.0.1", int(port))

    def missions(self) -> list[Record]:
        """All missions: `name`, `title` and `brief` in two languages, `level`, and whether it is a `test`."""
        with self._wire() as wire:
            return wire.ask("list")

    def read(self, name: str) -> Record:
        """A mission as it is written. Change it and hand it to `open`."""
        with self._wire() as wire:
            return wire.ask("scenario", name=name)

    def open(self, mission: str | dict, seed: int | None = None) -> Mission:
        """Begins a mission by name or as written out; another `seed` brings other gusts and errors. Time stands still
        between calls. Every mission is independent, so several can run at once from several threads."""
        wire = Wire(*self._at)
        with _closed_on_failure(wire):
            wire.ask("open", scenario=mission, seed=seed)
            return Mission(wire)

    def join(self) -> Mission:
        """Joins the mission somebody plays in the game. Time passes there by itself."""
        wire = Wire(*self._at)
        with _closed_on_failure(wire):
            return Mission(wire, shared=True)

    def close(self) -> None:
        if self._server:
            self._server.stdin.close()
            self._server.wait()
            self._server.stdout.close()
            self._server = None

    def __enter__(self) -> Simulator:
        return self

    def __exit__(self, *_: Any) -> None:
        self.close()

    def _wire(self) -> closing[Wire]:
        return closing(Wire(*self._at))

    def _start(self) -> str:
        program, home = _program()
        # It goes when its input is closed, whatever becomes of us.
        self._server = subprocess.Popen([program, "serve", "0", "--leashed"], cwd=home, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        said = self._server.stdout.readline().split()
        if not said:
            raise Failed(f"{program} did not start")
        return said[-1]


@contextmanager
def _closed_on_failure(wire: Wire) -> Iterator[None]:
    try:
        yield
    except BaseException:
        wire.close()
        raise


def _program() -> tuple[str, Path | None]:
    """The simulator, and the folder to run it in so that it finds its sites."""
    source = Path(__file__).resolve().parents[2]
    source = source if (source / "sites").is_dir() else None
    built = [Path(os.environ.get("CARGO_TARGET_DIR", source / "target")) / "release" / "drones"] if source else []
    for place in [os.environ.get("HD_PROGRAM"), *built, shutil.which("drones")]:
        if place and Path(place).is_file():
            return str(place), None if os.environ.get("HD_SITES") else source
    raise Failed("no simulator: name a server in HD_SERVER or the program in HD_PROGRAM, or build it with `cargo build --release -p hd-cli`")
