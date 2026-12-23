"""Flies with ArduPilot's own firmware. Needs pymavlink, and ARDUPILOT naming the folder with `arducopter` and `ardurover`."""

import math
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1]))

from helpful_drones import Simulator  # noqa: E402
from helpful_drones.ardupilot import PARAMS, Firmware  # noqa: E402
from helpful_drones.telemetry import Telemetry  # noqa: E402

try:
    from pymavlink import mavutil
    from pymavlink.dialects.v20 import ardupilotmega as mav
except ImportError:
    mavutil = None

SPEED = 8.0


class Elsewhere:
    """A quadrotor in Canberra, as far as we are concerned a real one: ArduPilot with the physics built into it."""

    address, second = "tcp:127.0.0.1:5760", "tcp:127.0.0.1:5762"

    def __init__(self):
        self._files = tempfile.TemporaryDirectory()
        defaults = f"{PARAMS / 'common.parm'},{PARAMS / 'quad.parm'}"
        command = [Path(os.environ["ARDUPILOT"]) / "arducopter", "--model", "x", "--home", "-35.363261,149.165230,584,90", "--defaults", defaults, "--speedup", str(SPEED)]
        self._process = subprocess.Popen(command, cwd=self._files.name, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def close(self):
        self._process.kill()
        self._process.wait()
        self._files.cleanup()


class Pilot:
    """A ground station's end of the line. The mission runs on a thread of its own, or the firmware would stand still."""

    def __init__(self, mission, unit, firmware):
        self.mission, self.unit = mission, unit
        self.also = lambda: None
        self._leave = threading.Event()
        self._clock = threading.Thread(target=self._run)
        self._clock.start()
        self._link = mavutil.mavlink_connection(firmware.address, retries=60)
        self._link.wait_heartbeat(timeout=60)

    def _run(self):
        for _ in self.mission.live(speed=SPEED, every=0.02):
            self.also()
            if self._leave.is_set():
                return

    def close(self):
        self._leave.set()
        self._clock.join()
        self._link.close()

    def until(self, there, seconds):
        end = self.mission.time + seconds
        while not there():
            if self.mission.time > end:
                return False
            self._link.recv_match(blocking=True, timeout=0.05)
        return True

    def ask(self, command, *params):
        self._link.mav.command_long_send(1, 1, command, 0, *params, *[0] * (7 - len(params)))
        answer = self._link.recv_match(type="COMMAND_ACK", condition=f"COMMAND_ACK.command == {command}", blocking=True, timeout=10)
        return answer is not None and answer.result == mav.MAV_RESULT_ACCEPTED

    def arm(self):
        # It wants to be sure of its position first, which takes the better part of a minute.
        for _ in range(60):
            self.mode("GUIDED")
            if self.ask(mav.MAV_CMD_COMPONENT_ARM_DISARM, 1):
                return True
            self.until(lambda: False, 2)
        return False

    def mode(self, name):
        self._link.set_mode(self._link.mode_mapping()[name])

    def go(self, east, north, up):
        """From where the firmware began."""
        flags = mav.POSITION_TARGET_TYPEMASK_VX_IGNORE | mav.POSITION_TARGET_TYPEMASK_VY_IGNORE | mav.POSITION_TARGET_TYPEMASK_VZ_IGNORE
        flags |= mav.POSITION_TARGET_TYPEMASK_AX_IGNORE | mav.POSITION_TARGET_TYPEMASK_AY_IGNORE | mav.POSITION_TARGET_TYPEMASK_AZ_IGNORE
        flags |= mav.POSITION_TARGET_TYPEMASK_YAW_IGNORE | mav.POSITION_TARGET_TYPEMASK_YAW_RATE_IGNORE
        self._link.mav.set_position_target_local_ned_send(0, 1, 1, mav.MAV_FRAME_LOCAL_NED, flags, north, east, -up, *[0] * 8)


@unittest.skipUnless(mavutil and "ARDUPILOT" in os.environ, "needs pymavlink, and ARDUPILOT naming the folder with the firmware")
class RealFirmware(unittest.TestCase):
    def open(self, scenario, name):
        sim = Simulator()
        self.addCleanup(sim.close)
        mission = sim.open(scenario)
        self.addCleanup(mission.close)
        return mission, mission[name]

    def control(self, scenario, name):
        mission, unit = self.open(scenario, name)
        firmware = Firmware(unit, os.environ["ARDUPILOT"], speed=SPEED)
        self.addCleanup(firmware.close)
        pilot = Pilot(mission, unit, firmware)
        self.addCleanup(pilot.close)
        self.assertTrue(pilot.arm())
        return pilot, unit.state.at

    def off(self, pilot, x, y):
        at = pilot.unit.state.at
        return math.hypot(at[0] - x, at[1] - y)

    def fly(self, scenario, name):
        pilot, (x, y, z) = self.control(scenario, name)
        self.assertTrue(pilot.ask(mav.MAV_CMD_NAV_TAKEOFF, 0, 0, 0, 0, 0, 0, 15))
        self.assertTrue(pilot.until(lambda: pilot.unit.state.at[2] - z > 14, 30))
        pilot.go(20, 30, 20)
        self.assertTrue(pilot.until(lambda: self.off(pilot, x + 20, y + 30) < 1, 30))
        pilot.until(lambda: False, 5)
        self.assertLess(self.off(pilot, x + 20, y + 30), 1)
        pilot.mode("RTL")
        self.assertTrue(pilot.until(lambda: not pilot.unit.state.flying, 120))
        self.assertLess(self.off(pilot, x, y), 1.5)
        self.assertIsNone(pilot.unit.state.harm)

    def test_a_stand_in(self):
        mission, unit = self.open("minase/quake", "tobi")
        real = Elsewhere()
        self.addCleanup(real.close)
        pilot = Pilot(mission, unit, real)
        twin = Telemetry(unit, real.second, here=True)
        self.addCleanup(twin.close)
        self.addCleanup(pilot.close)
        pilot.also = twin.update
        self.assertTrue(pilot.arm())
        x, y, z = unit.state.at
        self.assertTrue(pilot.ask(mav.MAV_CMD_NAV_TAKEOFF, 0, 0, 0, 0, 0, 0, 15))
        self.assertTrue(pilot.until(lambda: unit.state.flying and unit.state.at[2] - z > 14, 30))
        pilot.go(20, 30, 20)
        self.assertTrue(pilot.until(lambda: self.off(pilot, x + 20, y + 30) < 1, 30))
        self.assertLess(unit.state.charge, 1)

    def drive(self, scenario, name, goals, near):
        pilot, (x, y, _) = self.control(scenario, name)
        for east, north in goals:
            pilot.go(east, north, 0)
            self.assertTrue(pilot.until(lambda: self.off(pilot, x + east, y + north) < near, 60), f"{east} {north}")
        self.assertIsNone(pilot.unit.state.harm)

    def test_tobi(self):
        self.fly("minase/quake", "tobi")

    def test_tsubame(self):
        self.fly("field/start", "tsubame")

    def test_mogura(self):
        self.drive("minase/quake", "mogura", [(0, 9), (10, 9), (2, 12)], 1)

    def test_kawauso(self):
        self.drive("field/boat", "kawauso", [(-12, -12), (-32, -17), (-8, -9)], 2.5)


if __name__ == "__main__":
    unittest.main()
