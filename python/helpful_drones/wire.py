"""One connection to a simulation: a JSON object per line each way."""

from __future__ import annotations

import json
import socket
from typing import Any


class Record(dict):
    """A JSON object whose fields can be read and set as attributes."""

    __setattr__ = dict.__setitem__

    def __getattr__(self, name: str) -> Any:
        try:
            return self[name]
        except KeyError:
            raise AttributeError(name) from None


class Failed(Exception):
    """The simulation could not do what it was asked."""


class Refused(Failed):
    """An order was turned down. `why` is a word such as `low_battery`, `more` whatever comes with it."""

    def __init__(self, order: dict, refusal: Record):
        self.order, self.why, self.more = order, refusal.why, refusal
        rest = {k: v for k, v in refusal.items() if k != "why" and v is not None}
        super().__init__(f"{order['do']}: {self.why}" + (f" {rest}" if rest else ""))


class Wire:
    def __init__(self, host: str, port: int):
        self.host = host
        self._socket = socket.create_connection((host, port), 10)
        self._socket.settimeout(None)
        self._socket.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self._file = self._socket.makefile("rwb")

    def ask(self, what: str, **more: Any) -> Any:
        self._file.write(json.dumps({"do": what, **more}).encode() + b"\n")
        self._file.flush()
        line = self._file.readline()
        if not line:
            raise Failed("the simulation has hung up")
        answer = json.loads(line, object_hook=Record)
        if "error" in answer:
            raise Failed(answer.error)
        return answer.ok

    def close(self) -> None:
        self._file.close()
        self._socket.close()
