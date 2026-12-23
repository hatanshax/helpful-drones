"""Tools that turn recorded or posed motion into clips: loops, planted feet, other builds, hands, breath and blinks."""
import numpy as np
from scipy.interpolate import PchipInterpolator

import rig
from rig import Motion, X, Y, Z

RATE = 30
FINGERS = ('0', '1', '2', '3', '4')


def curve(keys, frames, length, loop=False):
    """Eases through values at given seconds, one row per frame; it rests where the values turn."""
    times = np.array(sorted(keys), float)
    values = np.array([np.atleast_1d(np.asarray(keys[t], float)) for t in sorted(keys)])
    if loop:
        times = np.concatenate([times - length, times, times + length])
        values = np.concatenate([values, values, values])
    at = np.linspace(0, length, frames)
    out = PchipInterpolator(times, values)(np.clip(at, times[0], times[-1])) if len(times) > 1 else np.repeat(values, frames, 0)
    return out[:, 0] if out.shape[1] == 1 else out


def wave(frames, cycles, phase=0.0):
    """A sine with whole cycles in the clip, so it closes; the phase is a share of a cycle."""
    return np.sin(2 * np.pi * (cycles * np.linspace(0, 1, frames) + phase))


def frames_of(seconds):
    return int(round(seconds * RATE)) + 1


def blend(a, b, share):
    share = np.broadcast_to(share, len(a))
    return Motion(a.skeleton, rig.mix(a.turn, b.turn, np.repeat(share[:, None], a.turn.shape[1], 1)),
                  a.place + (b.place - a.place) * share[:, None, None])


def window(clip, start, end, seam):
    """Frames start…end as a loop: over the last `seam` frames it glides into what came before the start."""
    n = end - start
    late = np.arange(start, end + 1)
    early = late - n
    share = np.clip((np.arange(n + 1) - (n - seam)) / seam, 0, 1)
    share = share * share * (3 - 2 * share)
    return blend(clip[late], clip[np.maximum(early, 0)], share)


def stay(clip):
    """Takes the journey out of a walk; returns the clip and its ground speed."""
    seconds = (len(clip) - 1) / RATE
    way = clip.hips[-1, 0] - clip.hips[0, 0]
    out = clip.copy()
    out.hips = clip.hips - np.linspace(0, 1, len(clip))[:, None] * np.array([way, 0, 0])
    out.hips = out.hips - np.array([out.hips[:-1, 0].mean(), 0, 0])
    return closed(out), way / seconds


def closed(clip):
    """Spreads the little that is missing between the end and the start of a loop evenly over all of it."""
    share = np.linspace(-0.5, 0.5, len(clip))
    rest = np.array([0, 0, 0, 1.0])
    out = clip.copy()
    for i in range(1, clip.turn.shape[1]):
        missing = rig.mul(rig.inv(clip.turn[-1, i]), clip.turn[0, i])
        missing = missing * (1 if missing[3] >= 0 else -1)
        ahead = rig.mix(rest, missing, np.abs(share))
        out.turn[:, i] = rig.mul(clip.turn[:, i], np.where(share[:, None] < 0, rig.inv(ahead), ahead))
    out.place += (clip.place[0] - clip.place[-1]) * share[:, None, None]
    return out


def resample(clip, frames):
    at = np.linspace(0, len(clip) - 1, frames)
    low = np.minimum(at.astype(int), len(clip) - 2)
    return blend(clip[low], clip[low + 1], at - low)


def knees(clip, limb):
    """Where a knee or elbow points at the moment, seen from the middle of its limb."""
    side, kind = limb.split()
    a, b, c = (('Thigh', 'Calf', 'Foot') if kind == 'Leg' else ('UpperArm', 'Forearm', 'Hand'))
    start, joint, tip = (clip.where(f'{side} {n}')[1] for n in (a, b, c))
    q, _ = clip.where(f'{side} {a}')
    out = joint - (start + tip) / 2
    # nearly straight limbs do not say; their own y does
    return rig.unit(out) * np.clip(np.linalg.norm(out, axis=-1, keepdims=True) * 20, 0, 1) + rig.turn(q, Y) * 0.2


def plant(clip, flat=False):
    """Nails both feet to the places they have in the first frame; `flat` also sets their soles on the ground."""
    pose, s = clip[0], clip.skeleton
    for side in 'LR':
        q, p = pose.where(f'{side} Foot')
        q, p, toe = q[0], p[0], s[f'{side} Toe0']
        if flat:
            ahead = rig.turn(q, Y)
            q, p = sole(np.degrees(np.arctan2(ahead[1], ahead[0]))), np.array([p[0], p[1], s.offset[toe][0]])
            pose.turn[0, toe] = s.rest[toe]
        clip.reach(f'{side} Leg', p, knees(clip, f'{side} Leg'), q)
        clip.turn[:, toe] = pose.turn[0, toe]


def onto(clip, skeleton):
    """The same motion on another build: every bone keeps its direction, hips and feet scale with the legs."""
    out = Motion.rest(skeleton, len(clip))
    out.turn = clip.turn.copy()
    # directions, not local turns, so the rest poses need not agree
    old = clip.skeleton
    leg = sum(skeleton.length(f'L {n}') for n in ('Calf', 'Foot')) + skeleton.offset[skeleton['L Toe0']][0]
    ratio = leg / (sum(old.length(f'L {n}') for n in ('Calf', 'Foot')) + old.offset[old['L Toe0']][0])
    out.hips = clip.hips * ratio
    faces = np.abs(clip.place - old.offset).max((0, 2)) > 1e-5
    faces[:2] = False
    out.place[:, faces] += (clip.place - old.offset)[:, faces]
    for side in 'LR':
        q, p = clip.where(f'{side} Foot')
        out.reach(f'{side} Leg', p * ratio, knees(clip, f'{side} Leg'), q)
    return out


def added(pose, clip, share=1.0):
    """What a clip does beyond its first frame, done from another pose."""
    out = pose.held(len(clip))
    for i in range(1, len(clip.skeleton.names)):
        change = rig.mul(rig.inv(clip.turn[:1, i]), clip.turn[:, i])
        out.turn[:, i] = rig.mul(out.turn[:, i], rig.mix(np.array([0, 0, 0, 1.0]), change, np.full(len(clip), share)))
    out.place += (clip.place - clip.place[:1]) * share
    return out


# --- parts of the body ----------------------------------------------------------------------------------------------

def trunk(clip, lean=0.0, twist=0.0, side=0.0, shares=(0.3, 0.35, 0.35)):
    """Bends the spine: `lean` forwards, `twist` to the left, `side` to the left, spread over its three bones."""
    for bone, share in zip(('Spine', 'Spine1', 'Spine2'), shares):
        clip.bend(bone, Z, np.asarray(lean) * share)
        clip.bend(bone, X, np.asarray(twist) * share)
        clip.bend(bone, Y, -np.asarray(side) * share)


def head(clip, lean=0.0, twist=0.0, side=0.0, neck=0.4):
    for bone, share in (('Neck', neck), ('Head', 1 - neck)):
        clip.bend(bone, Z, np.asarray(lean) * share)
        clip.bend(bone, X, np.asarray(twist) * share)
        clip.bend(bone, Y, -np.asarray(side) * share)


def sole(yaw=0.0, heel_up=0.0, roll=0.0):
    """The orientation of a foot: flat, its toes `yaw` degrees to the left, the heel raised about the ankle's left axis."""
    flat = rig.frame(-Z, np.cross(-Z, X))
    return rig.mul(rig.mul(rig.about(Z, yaw), rig.mul(rig.about(Y, heel_up), rig.about(X, roll))), flat)


def hand(fingers, palm):
    """The orientation of a hand whose fingers point one way and whose palm faces another."""
    fingers = rig.unit(fingers)
    return rig.frame(fingers, np.cross(fingers, palm))


def curl(clip, side, bend, spread=0.0, thumb=None):
    """Closes a hand: `bend` gives degrees for the three rows of joints; the thumb goes over the fingers."""
    s = clip.skeleton
    rest = Motion.rest(s)
    palm = rig.turn(rest.where(f'{side} Hand')[0][0], Y)
    pinky = rig.turn(rest.where(f'{side} Hand')[0][0], Z) * (1 if side == 'L' else -1)
    for f in FINGERS:
        for row, joint in enumerate(('', '1', '2')):
            name = f'{side} Finger{f}{joint}'
            q = rest.where(name)[0][0]
            towards, angle = palm, bend[row]
            if f == '0':
                towards = rig.unit(palm * 0.6 + pinky * 0.8)
                angle = (thumb or (bend[0] * 0.35, bend[1] * 0.3, bend[2] * 0.5))[row]
            along = rig.turn(q, X)
            axis = rig.turn(rig.inv(q), rig.unit(np.cross(along, towards)))
            turned = rig.mul(rest.turn[0, s[name]], rig.about(axis, angle))
            if row == 0 and f != '0':
                fan = (int(f) - 2.2) * spread
                turned = rig.mul(turned, rig.about(rig.turn(rig.inv(q), palm), fan * (-1 if side == 'L' else 1)))
            clip.turn[:, s[name]] = turned


GRIP, LOOSE, FLAT, OPEN = (62, 75, 45), (22, 28, 16), (4, 4, 2), (8, 10, 6)


def breathe(clip, cycles, depth=1.0, phase=0.0):
    """The chest opens and the shoulders rise a little, whole breaths in the clip."""
    air = (wave(len(clip), cycles, phase) + 1) / 2 * depth
    clip.bend('Spine1', Z, -0.8 * air)
    clip.bend('Spine2', Z, -1.2 * air)
    clip.bend('Neck', Z, 1.6 * air)
    for side, sign in (('L', 1), ('R', -1)):
        clip.lean(f'{side} Clavicle', X, 1.6 * sign * air)
        clip.lean(f'{side} UpperArm', X, -1.6 * sign * air)


class Eyes:
    """The eyelids: how far they travel is taken from a recorded blink of the same build."""

    def __init__(self, recorded):
        s = recorded.skeleton
        self.lids = {}
        for name in ('REyeBlinkTop', 'LEyeBlinkTop', 'REyeBlinkBottom', 'LEyeBlinkBottom'):
            shift = recorded.place[:, s[name]] - s.offset[s[name]]
            self.lids[name] = shift[np.argmax(np.linalg.norm(shift, axis=1))]

    def close(self, clip, share):
        """1 is shut."""
        for name, way in self.lids.items():
            i = clip.skeleton[name]
            clip.place[:, i] = clip.skeleton.offset[i] + way * np.broadcast_to(share, len(clip))[:, None]

    def blink(self, clip, at, least=0.0):
        """Blinks at the given shares of the clip; a blink takes a fifth of a second."""
        frames = np.arange(len(clip))
        shut = np.full(len(clip), float(least))
        for moment in at:
            off = np.abs(frames - moment * (len(clip) - 1))
            shut = np.maximum(shut, np.clip(1.35 - off / 2.6, 0, 1))
        self.close(clip, shut)
