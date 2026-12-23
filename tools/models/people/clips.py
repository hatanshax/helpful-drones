"""The clips. Each function makes one for one build: recorded motion where there is some, posed by hand where there is none.

Measures are metres of the unscaled build; a person's size scales them together with the body. Water is at z 0.
"""
from dataclasses import dataclass

import numpy as np

import rig
import source
from motion import (FLAT, GRIP, LOOSE, OPEN, RATE, Eyes, added, blend, breathe, curl, curve, frames_of, hand, head, onto, plant, resample,
                    sole, stay, trunk, wave, window)
from rig import Motion, X, Y, Z

UP = rig.frame(Z, Y)            # an upright trunk bone: x up, y forward, z left
BACK = rig.frame(-X, Y)         # the same, lying on the back with the feet towards +x


@dataclass
class Clip:
    motion: Motion
    loops: bool = True
    rate: int = 15              # keys per second worth storing
    speed: float = 0.0          # metres per second the ground should pass at

    @property
    def seconds(self):
        return (len(self.motion) - 1) / RATE

    def stored(self):
        """The motion with as many keys as it is worth, how many of them make a second, and whether it loops."""
        keys = int(round(self.seconds * self.rate)) + 1
        return (self.motion if keys == len(self.motion) else resample(self.motion, keys)), (keys - 1) / self.seconds, self.loops


class Kit:
    """What the clips of one build are made from."""

    def __init__(self, build, skeletons, cache):
        self.woman = build == 'f'
        self.build, self.skeletons, self.cache = build, skeletons, cache
        self.skeleton = s = skeletons[build]
        self.thigh, self.calf, self.ankle = s.length('L Calf'), s.length('L Foot'), float(s.offset[s['L Toe0']][0])
        self.arm = s.length('L Forearm') + s.length('L Hand')
        rest = Motion.rest(s)
        self.shoulder = rest.where('L UpperArm')[1][0]
        self.hips = rest.hips[0]
        self.neutral = self.take('f_wave_02' if self.woman else 'm_wave_02')[0]
        self.eyes = Eyes(self.take('f_idle_nervous_01' if self.woman else 'm_idle_nervous_01'))

    def take(self, name):
        clip = source.clip(name, self.skeletons[name[0]], self.cache)
        return clip if name[0] == self.build else onto(clip, self.skeleton)

    def pick(self, woman, man):
        return woman if self.woman else man

    def pose(self, seconds):
        """Rest, held, to be posed."""
        return Motion.rest(self.skeleton, frames_of(seconds))


def mirrored(way):
    return np.asarray(way, float) * np.array([1, -1, 1])


def both(clip, kind, goal, pole, end=None):
    """The same for the left limb and, mirrored, for the right one; `end` gives the pair of orientations."""
    for i, side in enumerate('LR'):
        g, p = (np.asarray(goal, float), np.asarray(pole, float)) if side == 'L' else (mirrored(goal), mirrored(pole))
        clip.reach(f'{side} {kind}', g, p, None if end is None else end[i])


def hands(fingers, palm):
    return hand(fingers, palm), hand(mirrored(fingers), mirrored(palm))


def on_thigh(clip, side, share, lift):
    """Where a wrist is when the hand lies on the thigh, `share` of the way to the knee, and how the hand is turned."""
    hip, knee = clip.where(f'{side} Thigh')[1], clip.where(f'{side} Calf')[1]
    along = rig.unit(knee - hip)
    above = rig.unit(np.cross(along, Y))
    above = above * np.sign(above[:, 2:])
    return hip + (knee - hip) * share + above * lift, hand(along + [0, -0.15 if side == 'L' else 0.15, 0], -above)


# --- on their feet --------------------------------------------------------------------------------------------------

def stand(kit):
    idle = kit.take('m_idle_neutral_01')
    m = window(added(kit.neutral, idle) if kit.woman else idle, 0, 350, 20)
    plant(m, flat=True)
    kit.eyes.blink(m, (0.08, 0.31, 0.47, 0.72, 0.9))
    return Clip(m)


def stand_nervous(kit):
    m = window(kit.take('f_idle_nervous_01'), 924, 1329, 20) if kit.woman else window(kit.take('m_idle_nervous_01'), 596, 927, 20)
    return Clip(m)


def wave_arms(kit):
    m = window(kit.take('f_wave_02'), 64, 118, 10) if kit.woman else window(kit.take('m_wave_02'), 58, 144, 16)
    return Clip(m, rate=30)


def crouch(kit):
    m = window(kit.take('f_crouch_idle'), 0, 298, 20) if kit.woman else window(kit.take('m_crouch_idle'), 0, 206, 20)
    plant(m)
    if kit.woman:       # her recorded hands sink into other people's trousers
        for side, out in (('L', 1), ('R', -1)):
            goal, turned = on_thigh(m, side, 0.42, 0.105)
            m.reach(f'{side} Arm', goal, [-0.5, 1.0 * out, 0.1], turned)
            curl(m, side, LOOSE, spread=3)
    return Clip(m)


def walk(kit):
    m, speed = stay(kit.take('f_walk_neutral_01' if kit.woman else 'm_walk_neutral_01'))
    return Clip(m, rate=30, speed=speed)


def walk_hurt(kit):
    m, speed = stay(kit.take('f_walk_injured'))
    slow = 1.35
    return Clip(resample(m, frames_of((len(m) - 1) / RATE * slow)), rate=30, speed=speed / slow)


def talk(kit):
    m = window(kit.take('m_gestic_talk_neutral_01'), 172, 536, 20)
    plant(m, flat=True)
    return Clip(m)


def run(kit):
    """A jog put together from the usual joint angles of runners; the stance foot keeps to the ground."""
    n = 23
    stride = (n - 1) / RATE
    share = np.linspace(0, 1, n)
    m = kit.pose(stride)
    reach_, ball = kit.thigh + kit.calf, kit.skeleton.offset[kit.skeleton['L Toe0']]
    stance, travel = 0.37, 0.90 * reach_
    speed = travel / (stance * stride)

    def table(values, phase=0.0):
        keys = {k * stride: v for k, v in values.items() if k < 1}
        x = (share + phase) % 1.0
        dense = curve(keys, 401, stride, loop=True)
        return np.interp(x, np.linspace(0, 1, 401), dense)

    m.hips = np.stack([np.zeros(n), 0.012 * np.cos(2 * np.pi * (share - 0.18)), kit.thigh + kit.calf + kit.ankle - 0.075
                       - 0.040 * np.cos(4 * np.pi * (share - 0.185))], -1)
    turning = np.cos(2 * np.pi * share)
    m.orient('Pelvis', rig.mul(rig.about(Z, -7 * turning), rig.mul(rig.about(X, 3 * np.sin(2 * np.pi * (share + 0.07))), rig.mul(rig.about(Y, np.full(n, 9.0)), UP))))
    trunk(m, lean=2, twist=17 * turning)
    head(m, lean=-9, twist=-10 * turning)
    for side, phase in (('L', 0.0), ('R', 0.5)):
        s = (share + phase) % 1.0
        out = 1 if side == 'L' else -1
        thigh = table({0: 29, 0.1: 22, 0.2: 8, 0.3: -8, 0.37: -19, 0.45: -17, 0.55: -1, 0.65: 19, 0.75: 35, 0.85: 41, 0.93: 36}, phase)
        knee = table({0: 17, 0.1: 34, 0.17: 40, 0.27: 32, 0.37: 20, 0.46: 48, 0.55: 82, 0.63: 98, 0.72: 95, 0.82: 68, 0.92: 28}, phase)
        lift = table({0: -5, 0.05: 0, 0.2: 0, 0.29: 22, 0.37: 50, 0.46: 72, 0.56: 84, 0.66: 62, 0.76: 28, 0.86: 4, 0.95: -6}, phase)
        _, hip = m.where(f'{side} Thigh')
        a, b = np.radians(thigh), np.radians(thigh - knee)
        swing = hip + np.stack([kit.thigh * np.sin(a) + kit.calf * np.sin(b), np.zeros(n), -kit.thigh * np.cos(a) - kit.calf * np.cos(b)], -1)
        foot = sole(0.0, lift)
        toe = np.stack([travel * (0.44 - s / stance) + 0.10, np.zeros(n), np.full(n, 0.0)], -1)
        firm = toe - rig.turn(foot, np.array([ball[0], ball[1], 0]))
        ease = np.clip(np.minimum((s + 0.06) / 0.06, (stance + 0.05 - s) / 0.07), 0, 1)
        ease = np.where(s > 0.9, np.clip((s - 0.93) / 0.07, 0, 1), ease)
        ease = ease * ease * (3 - 2 * ease)
        toe_next = np.stack([travel * (0.44 - (s - 1) / stance) + 0.10, np.zeros(n), np.full(n, 0.0)], -1)
        firm = np.where(s[:, None] > 0.9, toe_next - rig.turn(foot, np.array([ball[0], ball[1], 0])), firm)
        goal = swing + (firm - swing) * ease[:, None]
        goal[:, 1] = 0.055 * out
        m.reach(f'{side} Leg', goal, np.array([1.0, 0.10 * out, 0.0]), foot)
        bend_toes = table({0: 0, 0.2: 0, 0.3: 24, 0.37: 40, 0.44: 5, 0.6: -8, 0.85: 8}, phase)
        m.bend(f'{side} Toe0', Z, bend_toes)
        swing_arm = -14 - 34 * np.cos(2 * np.pi * (s - 0.02))
        elbow = 92 - 14 * np.cos(2 * np.pi * (s - 0.05))
        down = np.stack([np.sin(np.radians(swing_arm)), np.full(n, 0.20 * out), -np.cos(np.radians(swing_arm))], -1)
        hinge = np.tile(np.array([0.30, 1.0 * out, 0.0]) * out, (n, 1))
        m.orient(f'{side} UpperArm', rig.frame(down, hinge))
        i = m.skeleton[f'{side} Forearm']
        m.turn[:, i] = rig.about(Z, -elbow)
        m.turn[:, m.skeleton[f'{side} Hand']] = m.skeleton.rest[m.skeleton[f'{side} Hand']]
        curl(m, side, (48, 58, 30))
    return Clip(m, rate=30, speed=speed)


# --- on the ground --------------------------------------------------------------------------------------------------

def sit(kit):
    m = kit.pose(9)
    n = len(m)
    m.hips = [0, 0, kit.pick(0.086, 0.068)]
    look = curve({0: 0, 1.2: 0, 2.0: 24, 3.4: 26, 4.4: -4, 5.4: -26, 7.0: -22, 8.0: 0}, n, 9, loop=True)
    up = curve({0: 2, 1.4: 0, 2.2: -12, 3.4: -14, 4.4: 2, 5.6: -8, 7.0: -5, 8.0: 4}, n, 9, loop=True)
    m.orient('Pelvis', rig.mul(rig.about(Y, np.full(n, -20.0) + 1.0 * wave(n, 2)), UP))
    trunk(m, lean=34 + 1.2 * wave(n, 2, 0.2), twist=look * 0.18)
    head(m, lean=-16 + up, twist=look * 0.8)
    breathe(m, 3)
    foot = 0.52 * (kit.thigh + kit.calf)
    for side, out in (('L', 1), ('R', -1)):
        m.reach(f'{side} Leg', [foot + 0.02 * out, 0.115 * out, kit.ankle], [0.3, 0.12 * out, 1], sole(7 * out))
    knee = m.where('L Calf')[1][0]
    front = knee[0] + 0.15
    m.reach('L Arm', [front, 0.075, knee[2] - 0.11], [-0.3, 1, -0.55], hand([0.1, -1, -0.25], [-1, -0.1, 0.1]))
    m.reach('R Arm', [front + 0.045, -0.065, knee[2] - 0.15], [-0.3, -1, -0.55], hand([0.05, 1, -0.1], [-1, 0.05, 0.1]))
    for side in 'LR':
        curl(m, side, (30, 34, 20))
    kit.eyes.blink(m, (0.05, 0.2, 0.42, 0.58, 0.83))
    return Clip(m)


def _lying(kit, seconds):
    m = kit.pose(seconds)
    m.hips = [0, 0, kit.pick(0.140, 0.116)]
    m.orient('Pelvis', BACK)
    return m


def lie(kit):
    m = _lying(kit, 8)
    n = len(m)
    air = (wave(n, 2) + 1) / 2
    trunk(m, lean=kit.pick(0.0, -1.0) + 0.6 * air)
    m.bend('Spine2', Z, -1.2 * air)
    head(m, lean=kit.pick(-1.0, -9.0), twist=9 + 5 * wave(n, 1, 0.1))
    low = kit.ankle * 0.86
    span = kit.thigh + kit.calf
    m.reach('L Leg', [span * 0.985, 0.17, low], [0.15, 0.55, 1], rig.mul(rig.about(X, -34), rig.mul(rig.about(Y, -78), sole())))
    m.reach('R Leg', [span * 0.955, -0.15, low], [0.15, -0.75, 1], rig.mul(rig.about(X, 42), rig.mul(rig.about(Y, -80), sole())))
    m.reach('L Arm', np.stack([np.full(n, -0.11), np.full(n, 0.105), kit.pick(0.283, 0.290) + 0.010 * air], -1), [0.25, 1, -0.75],
            hand([0.30, -1, -0.06], [0.0, -0.08, -1]))
    m.reach('R Arm', [0.055, -kit.pick(0.235, 0.255), 0.052], [0, -1, 0.15], hand([1, -0.02, -0.06], [0.0, 1, 0.35]))      # close enough for a stretcher
    curl(m, 'L', LOOSE, spread=3)
    curl(m, 'R', (26, 34, 20))
    kit.eyes.blink(m, (0.12, 0.34, 0.61, 0.86), least=0.25)
    return Clip(m)


def lie_still(kit):
    m = _lying(kit, 6)
    n = len(m)
    air = (wave(n, 1) + 1) / 2
    trunk(m, lean=kit.pick(0.0, -1.0) + 0.2 * air)
    m.bend('Spine2', Z, -0.45 * air)
    head(m, lean=kit.pick(-1.0, -8.0), twist=-38, side=-5)
    low = kit.ankle * 0.86
    span = kit.thigh + kit.calf
    m.reach('L Leg', [span * 0.93, 0.185, low], [0.1, 1.3, 0.8], rig.mul(rig.about(X, -50), rig.mul(rig.about(Y, -76), sole())))
    m.reach('R Leg', [span * 0.985, -0.13, low], [0.15, -0.6, 1], rig.mul(rig.about(X, 40), rig.mul(rig.about(Y, -80), sole())))
    m.reach('L Arm', [0.030, kit.pick(0.240, 0.262), 0.045], [0, 1, 0.12], hand([1, 0.10, -0.05], [0.0, -0.25, 1]))
    m.reach('R Arm', [0.055, -kit.pick(0.232, 0.252), 0.050], [0, -1, 0.12], hand([1, 0.02, -0.06], [0.0, 0.5, 0.85]))
    curl(m, 'L', (30, 40, 24))
    curl(m, 'R', (24, 36, 22))
    kit.eyes.close(m, 1.0)
    return Clip(m)


def kneel(kit):
    """On both knees, the hands at work half a metre in front."""
    m = kit.pose(5)
    n = len(m)
    knee, toe_up = kit.pick(0.044, 0.052), 64.0
    foot = sole(0.0, toe_up)
    ball = kit.skeleton.offset[kit.skeleton['L Toe0']]
    rise = -rig.turn(foot, np.array([ball[0], ball[1], 0]))        # ankle above the ball of the foot
    shin = np.sqrt(kit.calf ** 2 - (rise[2] - knee) ** 2)
    stroke = wave(n, 4)
    effort = wave(n, 4, 0.12)
    ahead = 0.215
    height = knee + np.sqrt(kit.thigh ** 2 - ahead ** 2)
    sway = 0.018 * stroke
    m.hips = np.stack([sway, 0.008 * wave(n, 2), height - 0.006 * effort], -1)
    m.orient('Pelvis', rig.mul(rig.about(Y, 30 + 2.0 * effort), UP))
    trunk(m, lean=kit.pick(40, 30) + 4.0 * effort, twist=-5 + 5 * stroke, side=2 * wave(n, 2))
    head(m, lean=kit.pick(-8, 0) - 4 * effort, twist=3 - 3 * stroke)
    for side, out in (('L', 1), ('R', -1)):
        y = 0.135 * out
        m.reach(f'{side} Leg', [ahead - shin, y, rise[2]], [1, 0.05 * out, -0.35], foot)
        m.bend(f'{side} Toe0', Z, toe_up - 4)
    work = np.stack([0.50 + 0.055 * stroke, np.zeros(n), 0.145 + 0.022 * wave(n, 4, 0.25)], -1)
    m.reach('R Arm', work + [0.0, -0.075, 0.03], [-0.6, -1, 0.1], hand([0.75, 0.35, -0.55], [-0.35, 0.75, -0.35]))
    m.reach('L Arm', work * [0.55, 1, 0.4] + [0.27, 0.10, 0.075], [-0.5, 1, 0.1], hand([0.75, -0.45, -0.5], [-0.35, -0.75, -0.35]))
    for side in 'LR':
        curl(m, side, GRIP)
    kit.eyes.blink(m, (0.2, 0.7))
    return Clip(m)


def carry(kit):
    """One of two stretcher bearers: a short, soft walk; the hands stay where the poles are."""
    m, speed = stay(kit.take('f_walk_neutral_01' if kit.woman else 'm_walk_neutral_01'))
    short = 0.78
    plain = m.copy()
    steady = Motion(m.skeleton, m.turn.copy(), m.place.copy())
    level = plain.held(len(m))
    for i in range(1, len(m.skeleton.names)):
        q = m.turn[:, i]
        middle = rig.unit(np.sum(q * np.sign(np.sum(q * q[:1], -1, keepdims=True)), 0))
        level.turn[:, i] = middle
    level.place = m.place
    upper = [m.skeleton[b] for b in ('Spine', 'Spine1', 'Spine2', 'Neck', 'Head', 'L Clavicle', 'R Clavicle')]
    calm = blend(level, plain, 0.45)
    steady.turn[:, upper] = calm.turn[:, upper]
    m = steady
    for side, out in (('L', 1), ('R', -1)):
        q, p = plain.where(f'{side} Foot')
        m.reach(f'{side} Leg', p * [short, 1, 1] + [0, 0.012 * out, 0], [1, 0.08 * out, 0.0], q)
    trunk(m, lean=3)
    head(m, lean=-2)
    for side, out in (('L', 1), ('R', -1)):
        m.lean(f'{side} Clavicle', X, -4 * out)
        grip = [0.02, 0.325 * out, kit.pick(0.865, 0.862)]
        m.reach(f'{side} Arm', grip, [-1, 0.45 * out, 0], hand([0.18, 0.0, -1], [0.0, -out, 0.0]))
        curl(m, side, GRIP)
    slow = 1.08
    return Clip(resample(m, frames_of((len(m) - 1) / RATE * slow)), rate=30, speed=speed * short / slow)


def sit_boat(kit):
    m = kit.pose(6)
    n = len(m)
    roll = 2.2 * wave(n, 2) + 0.8 * wave(n, 3, 0.3)
    nod = 1.6 * wave(n, 2, 0.3)
    m.hips = [0, 0, kit.pick(0.086, 0.068)]
    m.orient('Pelvis', rig.mul(rig.about(X, 0.5 * roll), rig.mul(rig.about(Y, -16 + 0.5 * nod), UP)))
    trunk(m, lean=30 + nod, side=0.9 * roll)
    head(m, lean=-14 - nod, twist=curve({0: 0, 1.5: 10, 3.0: 2, 4.4: -12, 5.4: -3}, n, 6, loop=True), side=-0.8 * roll)
    breathe(m, 2)
    foot = 0.50 * (kit.thigh + kit.calf)
    for side, out in (('L', 1), ('R', -1)):
        m.reach(f'{side} Leg', [foot, 0.125 * out, kit.ankle], [0.3, 0.16 * out, 1], sole(8 * out))
        m.reach(f'{side} Arm', [0.055, 0.285 * out, 0.105], [-1, 0.6 * out, 0], hand([0.25, 0.25 * out, -1], [0.1, -out, -0.25]))
        curl(m, side, GRIP)
    kit.eyes.blink(m, (0.15, 0.5, 0.8))
    return Clip(m)


# --- in the water ---------------------------------------------------------------------------------------------------

def _afloat(kit, seconds, sunk):
    """Upright in the water, the shoulder joints `sunk` metres above the surface."""
    m = kit.pose(seconds)
    m.hips = [0, 0, sunk - (kit.shoulder[2] - kit.hips[2])]
    return m


def _tread(kit, m, cycles, wide=0.16, deep=0.62, swing=0.17):
    """The legs pedal under water."""
    n = len(m)
    hips = m.hips
    span = kit.thigh + kit.calf
    for side, out, phase in (('L', 1, 0.0), ('R', -1, 0.5)):
        turn_ = 2 * np.pi * (np.linspace(0, 1, n) * cycles + phase)
        goal = np.stack([hips[:, 0] + 0.10 + swing * np.cos(turn_), np.full(n, wide * out), hips[:, 2] - span * deep + 0.12 * np.sin(turn_)], -1)
        m.reach(f'{side} Leg', goal, [1, 0.45 * out, 0.1], sole(12 * out, 28 + 16 * np.sin(turn_ + 0.8)))


def float_(kit):
    m = _afloat(kit, 6.4, 0.015)
    n = len(m)
    bob = wave(n, 4)
    m.hips = m.hips + np.stack([0.012 * wave(n, 2, 0.2), 0.012 * wave(n, 1, 0.1), 0.016 * bob], -1)
    m.orient('Pelvis', rig.mul(rig.about(X, 2.0 * wave(n, 2)), rig.mul(rig.about(Y, 10 + 2 * wave(n, 4, 0.2)), UP)))
    trunk(m, lean=4)
    look = curve({0: 0, 1.6: 16, 3.0: 12, 4.6: -18, 5.6: -8}, n, 6.4, loop=True)
    head(m, lean=-22 - 3 * bob, twist=look)
    _tread(kit, m, 4)
    for side, out, phase in (('L', 1, 0.0), ('R', -1, 0.06)):
        t = 2 * np.pi * (np.linspace(0, 1, n) * 4 + phase)
        goal = np.stack([0.30 - 0.05 * np.cos(2 * t), out * (0.36 + 0.13 * np.sin(t)), -0.115 + 0.030 * np.cos(t)], -1)
        tilt = 28 * np.cos(t)
        palm = np.stack([np.zeros(n), np.sin(np.radians(tilt)) * out, -np.cos(np.radians(tilt))], -1)
        m.reach(f'{side} Arm', goal, [-0.5, 0.8 * out, -0.9], hand(np.tile([0.85, 0.35 * out, 0.0], (n, 1)), palm))
        curl(m, side, OPEN)
    kit.eyes.blink(m, (0.1, 0.33, 0.55, 0.78))
    return Clip(m)


BUOY = 0.50     # metres from anybody's origin to the middle of the ring, whatever their size


def float_buoy(kit):
    m = _afloat(kit, 6, 0.055)
    n = len(m)
    bob = wave(n, 2)
    m.hips = m.hips + np.stack([kit.pick(-0.15, -0.21) + 0.010 * wave(n, 2, 0.25), np.zeros(n), 0.012 * bob], -1)
    m.orient('Pelvis', rig.mul(rig.about(X, 1.5 * wave(n, 1)), rig.mul(rig.about(Y, 14 + 1.5 * bob), UP)))
    trunk(m, lean=12)
    look = curve({0: 0, 1.4: 14, 2.8: 4, 4.4: -16, 5.4: -4}, n, 6, loop=True)
    head(m, lean=-26 - 2 * bob, twist=look)
    _tread(kit, m, 3, wide=0.12, deep=0.80, swing=0.13)
    for side, out in (('L', 1), ('R', -1)):
        m.reach(f'{side} Arm', [0.35, 0.31 * out, 0.150], [-0.2, 1.0 * out, 0.0], hand([0.62, -0.62 * out, -0.34], [-0.2, -0.35 * out, -0.9]))
        curl(m, side, (30, 34, 18), spread=2)
    kit.eyes.blink(m, (0.1, 0.4, 0.66, 0.9))
    return Clip(m)


POST = 0.31     # how far in front of a person the middle of the post is, which may be 20 cm thick
DEPTH = 1.02    # how deep the water is in which one stands to hold on


def cling(kit):
    m = kit.pose(6)
    n = len(m)
    pull = wave(n, 2)
    m.hips = np.stack([-0.005 + 0.012 * pull, 0.018 * wave(n, 1), kit.hips[2] - 0.050 - DEPTH + 0.006 * wave(n, 2, 0.25)], -1)
    m.orient('Pelvis', rig.mul(rig.about(X, 1.5 * wave(n, 1, 0.1)), rig.mul(rig.about(Y, 2 + 1.0 * pull), UP)))
    look = curve({0: 0, 1.5: 0, 2.4: 26, 3.6: 26, 4.6: 4}, n, 6, loop=True)
    trunk(m, lean=2, twist=5)
    head(m, lean=-1 - 0.2 * look, twist=-34 + look)
    breathe(m, 2)
    for side, out in (('L', 1), ('R', -1)):
        m.reach(f'{side} Leg', [-0.10 + 0.13 * out, 0.15 * out, kit.ankle - DEPTH], [1, 0.12 * out, 0], sole(9 * out))
    chest = kit.shoulder[2] - DEPTH - 0.10
    m.reach('L Arm', [POST + 0.140, 0.055, chest - 0.01], [-0.25, 1, -0.35], hand([-0.10, -1, 0.10], [-1, 0.10, 0.0]))
    m.reach('R Arm', [POST + 0.150, -0.045, chest - 0.12], [-0.25, -1, -0.35], hand([-0.12, 1, 0.12], [-1, -0.12, 0.0]))
    for side in 'LR':
        curl(m, side, (26, 30, 18), spread=2)
    kit.eyes.blink(m, (0.08, 0.3, 0.52, 0.77))
    return Clip(m)


SIDE, DECK = 0.32, 0.23     # how far the boat's edge is in front of the swimmer, and its deck above the water


def climb(kit):
    """From the water over a low side: a kick, up on straight arms, one knee on deck, the other, and down on the heels."""
    m = kit.pose(3)
    n = len(m)

    def key(values):
        return curve(values, n, 3)

    reach_up = kit.shoulder[2] - kit.hips[2]
    m.hips = key({0: [0.02, 0, 0.0 - reach_up], 0.35: [0.0, 0, -0.10 - reach_up], 0.85: [0.10, 0, -0.10], 1.25: [0.24, 0.02, 0.20], 1.7: [0.40, 0.05, 0.46],
                  2.15: [0.60, 0.02, 0.60], 2.55: [0.69, 0, 0.52], 3.0: [0.71, 0, 0.445]})
    m.orient('Pelvis', rig.mul(rig.about(Z, key({0: 0, 1.2: 4, 1.7: 14, 2.2: -4, 3: 0})), rig.mul(
        rig.about(Y, key({0: 8, 0.35: 4, 0.85: 24, 1.25: 52, 1.7: 66, 2.15: 58, 2.55: 34, 3: 8})), UP)))
    trunk(m, lean=key({0: 4, 0.35: 2, 0.85: 10, 1.25: 14, 1.7: 16, 2.15: 14, 2.55: 16, 3: 12}))
    head(m, lean=key({0: -14, 0.35: -18, 0.85: -22, 1.25: -34, 1.7: -30, 2.15: -20, 2.55: -14, 3: -8}))
    kneeling = sole(0.0, 88)
    span = kit.thigh + kit.calf
    hips = m.hips
    free = {'L': key({0: [0.02, 0.12, -0.72 * span], 0.35: [0.12, 0.13, -0.60 * span], 0.85: [-0.20, 0.12, -0.92 * span], 1.25: [-0.42, 0.12, -0.80 * span],
                      1.7: [-0.62, 0.12, -0.50 * span], 2.15: [-0.40, 0.14, -0.42 * span]}),
            'R': key({0: [0.10, -0.12, -0.66 * span], 0.35: [-0.02, -0.13, -0.78 * span], 0.85: [-0.26, -0.13, -0.90 * span], 1.25: [-0.30, -0.24, -0.50 * span]})}
    kneel_x = {'L': 0.98, 'R': 0.96}
    for side, out, start, end in (('R', -1, 1.2, 1.7), ('L', 1, 1.75, 2.35)):
        on_deck = np.array([kneel_x[side] - np.sqrt(kit.calf ** 2 - 0.02 ** 2), 0.13 * out, DECK + 0.085])
        at = np.linspace(0, 3, n)
        share = np.clip((at - start) / (end - start), 0, 1)
        share = share * share * (3 - 2 * share)
        goal = hips + free[side]
        lifted = 0.12 * np.sin(np.pi * share)
        goal = goal + (on_deck - goal) * share[:, None] + np.stack([np.zeros(n), 0.10 * out * np.sin(np.pi * share), lifted], -1)
        swim = sole(5.0 * out, key({0: 30, 0.35: 20, 0.85: 60, 1.25: 75, 3: 80}))
        m.reach(f'{side} Leg', goal, np.stack([np.full(n, 1.0), np.full(n, 0.25 * out) + 0.9 * out * np.sin(np.pi * share), np.full(n, -0.5)], -1),
                rig.mix(swim, np.broadcast_to(kneeling, swim.shape), share))
    rest = np.clip((np.linspace(0, 3, n) - 2.35) / 0.6, 0, 1)
    rest = rest * rest * (3 - 2 * rest)
    for side, out in (('L', 1), ('R', -1)):
        goal = key({0: [0.40, 0.23 * out, DECK + 0.045], 0.85: [0.42, 0.24 * out, DECK + 0.055], 1.45: [0.44, 0.25 * out, DECK + 0.055],
                    1.85: [0.86, 0.24 * out, DECK + 0.060], 2.3: [0.98, 0.20 * out, DECK + 0.065]})
        at_last, laid = on_thigh(m, side, 0.27, 0.095)
        turned = rig.mix(np.broadcast_to(hand([1.0, -0.25 * out, 0.02], [0.0, 0.0, -1.0]), (n, 4)), laid, rest)
        m.reach(f'{side} Arm', goal + (at_last - goal) * rest[:, None], [-0.8, 0.7 * out, 0.25], turned)
        curl(m, side, FLAT, spread=4)
    relaxed = m.copy()
    for side in 'LR':
        curl(relaxed, side, LOOSE, spread=3)
    m = blend(m, relaxed, rest)
    kit.eyes.blink(m, (0.15, 0.75))
    return Clip(m, loops=False, rate=30)


CLIPS = {'stand': stand, 'stand_nervous': stand_nervous, 'wave': wave_arms, 'sit': sit, 'crouch': crouch, 'lie': lie, 'lie_still': lie_still,
         'float': float_, 'float_buoy': float_buoy, 'cling': cling, 'walk': walk, 'walk_hurt': walk_hurt, 'run': run, 'kneel': kneel,
         'carry': carry, 'sit_boat': sit_boat, 'climb': climb, 'talk': talk}

# where the things belong that the people hold on to; all but the buoy scale with the person
AROUND = {'buoy': BUOY, 'post': POST, 'depth': DEPTH, 'side': SIDE, 'deck': DECK}


def make(build, skeletons, cache, names=None):
    """The clips of one build, all or some; `skeletons` are those of both builds, `cache` keeps what was read."""
    kit = Kit(build, skeletons, cache)
    return {name: maker(kit) for name, maker in CLIPS.items() if not names or name in names}
