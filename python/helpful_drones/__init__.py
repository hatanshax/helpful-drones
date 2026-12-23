"""Fly, drive and steer the rescue vehicles of the Helpful Drones simulation.

    from helpful_drones import Simulator

    with Simulator() as sim, sim.open("field/start") as mission:
        tsubame = mission["tsubame"]
        tsubame.check()
        tsubame.take_off(height=20)
        mission.wait(lambda: tsubame.state.height > 19)
        print(mission.truth().people)

Lengths are in metres (x east, y north, z up), angles in radians, times in seconds of the simulation. Fields that hold a
compass bearing say so; those are in degrees.
"""

from .mission import Mission, Unit
from .simulator import Simulator
from .wire import Failed, Record, Refused

__all__ = ["Failed", "Mission", "Record", "Refused", "Simulator", "Unit"]
