"""The skeleton and the arithmetic of posing it: quaternions, forward kinematics, limbs that reach a point.

Everything here is numpy and works on whole clips at once. Quaternions are x, y, z, w. The world is Blender's: x forward,
y left, z up, metres. Every bone of a limb points along its own x; knees and elbows turn about z.
"""
from dataclasses import dataclass

import numpy as np

X, Y, Z = np.eye(3)


# --- quaternions ----------------------------------------------------------------------------------------------------

def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def mul(a, b):
    a, b = np.asarray(a, float), np.asarray(b, float)
    ax, ay, az, aw = np.moveaxis(a, -1, 0)
    bx, by, bz, bw = np.moveaxis(b, -1, 0)
    return np.stack([aw * bx + ax * bw + ay * bz - az * by,
                     aw * by - ax * bz + ay * bw + az * bx,
                     aw * bz + ax * by - ay * bx + az * bw,
                     aw * bw - ax * bx - ay * by - az * bz], -1)


def inv(q):
    return np.asarray(q, float) * np.array([-1.0, -1.0, -1.0, 1.0])


def turn(q, v):
    """Turns vectors by quaternions."""
    q, v = np.asarray(q, float), np.asarray(v, float)
    u, w = q[..., :3], q[..., 3:]
    t = 2 * np.cross(u, v)
    return v + w * t + np.cross(u, t)


def about(axis, degrees):
    """A turn about an axis; the angle may be a number or one value per frame."""
    half = np.radians(np.asarray(degrees, float)) / 2
    axis = np.broadcast_to(unit(axis), half.shape + (3,))
    return np.concatenate([axis * np.sin(half)[..., None], np.cos(half)[..., None]], -1)


def frame(x, z):
    """The orientation whose x axis is `x` and whose z axis is as close to `z` as that allows."""
    x = unit(x)
    y = unit(np.cross(z, x))
    return from_matrix(np.stack([x, y, np.cross(x, y)], -1))


def from_matrix(m):
    m = np.asarray(m, float)
    t = np.stack([m[..., 0, 0] - m[..., 1, 1] - m[..., 2, 2], m[..., 1, 1] - m[..., 0, 0] - m[..., 2, 2],
                  m[..., 2, 2] - m[..., 0, 0] - m[..., 1, 1], m[..., 0, 0] + m[..., 1, 1] + m[..., 2, 2]], -1)
    a, b, c = m[..., 2, 1] - m[..., 1, 2], m[..., 0, 2] - m[..., 2, 0], m[..., 1, 0] - m[..., 0, 1]
    d, e, f = m[..., 1, 0] + m[..., 0, 1], m[..., 0, 2] + m[..., 2, 0], m[..., 2, 1] + m[..., 1, 2]
    s = 1 + t
    options = np.stack([np.stack([s[..., 0], d, e, a], -1), np.stack([d, s[..., 1], f, b], -1),
                        np.stack([e, f, s[..., 2], c], -1), np.stack([a, b, c, s[..., 3]], -1)], -2)
    pick = np.argmax(t, -1)[..., None, None]
    return unit(np.take_along_axis(options, np.broadcast_to(pick, pick.shape[:-1] + (4,)), -2)[..., 0, :])


def to_matrix(q):
    return np.stack([turn(q, np.broadcast_to(a, np.shape(q)[:-1] + (3,))) for a in (X, Y, Z)], -1)


def mix(a, b, t):
    """From `a` to `b`, along the shorter way."""
    a, b = np.broadcast_arrays(np.asarray(a, float), np.asarray(b, float))
    t = np.asarray(t, float)[..., None] if np.ndim(t) else float(t)
    dot = np.sum(a * b, -1, keepdims=True)
    b = np.where(dot < 0, -b, b)
    angle = np.arccos(np.clip(np.abs(dot), -1, 1))
    s = np.sin(angle)
    near = s < 1e-4
    s = np.where(near, 1, s)
    return unit(np.where(near, a * (1 - t) + b * t, (np.sin((1 - t) * angle) * a + np.sin(t * angle) * b) / s))


def vector(q):
    """The turn as axis times degrees."""
    q = np.where(np.asarray(q)[..., 3:] < 0, -np.asarray(q, float), q)
    s = np.linalg.norm(q[..., :3], axis=-1, keepdims=True)
    return q[..., :3] / np.maximum(s, 1e-9) * np.degrees(2 * np.arctan2(s, q[..., 3:]))


def continuous(q):
    """Flips signs so that neighbouring frames never jump to the other half of the sphere."""
    q = np.array(q, float)
    flip = np.cumprod(np.where(np.sum(q[1:] * q[:-1], -1) < 0, -1.0, 1.0), 0)
    q[1:] *= flip[..., None]
    return q


# --- skeleton -------------------------------------------------------------------------------------------------------

@dataclass(frozen=True)
class Skeleton:
    names: tuple          # parents before children; the first is the root on the ground, the second the hips
    parent: np.ndarray    # -1 for the root
    offset: np.ndarray    # joint position in its parent's frame, metres
    rest: np.ndarray      # local rotation the mesh was modelled in

    def __getitem__(self, name):
        return self.names.index('Bip01 ' + name)

    def scaled(self, factor):
        return Skeleton(self.names, self.parent, self.offset * factor, self.rest)

    def length(self, name):
        return float(np.linalg.norm(self.offset[self[name]]))


@dataclass
class Motion:
    """Local rotations and joint offsets, one row per frame. The hips' offset is their place above the origin."""
    skeleton: Skeleton
    turn: np.ndarray      # frames, bones, 4
    place: np.ndarray     # frames, bones, 3

    @staticmethod
    def rest(skeleton, frames=1):
        return Motion(skeleton, np.repeat(skeleton.rest[None], frames, 0), np.repeat(skeleton.offset[None], frames, 0))

    def __len__(self):
        return len(self.turn)

    def __getitem__(self, frames):
        """Some of the frames; a single number gives a clip of one frame."""
        if np.ndim(frames) == 0 and not isinstance(frames, slice):
            frames = [frames]
        return Motion(self.skeleton, self.turn[frames].copy(), self.place[frames].copy())

    def copy(self):
        return self[:]

    def held(self, frames):
        """The first frame, kept for a while."""
        return Motion(self.skeleton, np.repeat(self.turn[:1], frames, 0), np.repeat(self.place[:1], frames, 0))

    @property
    def hips(self):
        return self.place[:, 1]

    @hips.setter
    def hips(self, value):
        self.place[:, 1] = value

    def world(self):
        """Orientation and place of every bone in the world."""
        s = self.skeleton
        turns, places = np.empty_like(self.turn), np.empty_like(self.place)
        for i, p in enumerate(s.parent):
            if p < 0:
                turns[:, i], places[:, i] = self.turn[:, i], self.place[:, i]
            else:
                turns[:, i] = mul(turns[:, p], self.turn[:, i])
                places[:, i] = places[:, p] + turn(turns[:, p], self.place[:, i])
        return turns, places

    # --- posing -----------------------------------------------------------------------------------------------------

    def where(self, name):
        i, s = self.skeleton[name], self.skeleton
        chain = []
        while i >= 0:
            chain.append(i)
            i = s.parent[i]
        q, p = np.tile([0.0, 0, 0, 1], (len(self), 1)), np.zeros((len(self), 3))
        for i in reversed(chain):
            p = p + turn(q, self.place[:, i])
            q = mul(q, self.turn[:, i])
        return q, p

    def orient(self, name, world):
        """Gives a bone a world orientation; what hangs on it follows."""
        i = self.skeleton[name]
        above, _ = self.where(self.skeleton.names[self.skeleton.parent[i]][6:]) if self.skeleton.parent[i] > 0 else (
            np.tile([0.0, 0, 0, 1], (len(self), 1)), None)
        self.turn[:, i] = mul(inv(above), world)

    def lean(self, name, axis, degrees):
        """Turns a bone, with all that hangs on it, about a world axis through its joint."""
        q, _ = self.where(name)
        self.orient(name, mul(about(axis, np.broadcast_to(degrees, len(self))), q))

    def bend(self, name, axis, degrees):
        """Turns a bone about one of its own axes."""
        i = self.skeleton[name]
        self.turn[:, i] = mul(self.turn[:, i], about(axis, np.broadcast_to(degrees, len(self))))

    def reach(self, limb, goal, pole, end=None, twist=0.5):
        """Lets a limb reach a point: `limb` is 'L Leg', 'R Arm' and so on, `goal` the ankle's or wrist's place, `pole` the
        direction the knee or elbow points in, `end` the orientation of the foot or hand (kept as it was if omitted).
        """
        side, kind = limb.split()
        upper, lower, last = (f'{side} {n}' for n in (('Thigh', 'Calf', 'Foot') if kind == 'Leg' else ('UpperArm', 'Forearm', 'Hand')))
        s = self.skeleton
        a, b = s.length(lower), s.length(last)
        kept = self.where(last)[0] if end is None else np.broadcast_to(end, (len(self), 4))
        _, start = self.where(upper)
        way = np.broadcast_to(goal, start.shape) - start
        far = np.linalg.norm(way, axis=-1, keepdims=True)
        near = np.maximum(soft_reach(far, a + b), 1.05 * abs(a - b))
        way = unit(way)
        pole = np.broadcast_to(np.asarray(pole, float), start.shape)
        out = unit(pole - way * np.sum(pole * way, -1, keepdims=True))
        along = (a * a - b * b + near * near) / (2 * near)
        joint = start + way * along + out * np.sqrt(np.maximum(a * a - along * along, 0))
        tip = start + way * near
        # both knees and elbows point along their own y and fold about their own z
        hinge = np.cross(way, out)
        self.orient(upper, frame(joint - start, hinge))
        self.orient(lower, frame(tip - joint, hinge))
        if kind == 'Arm' and twist:
            # the forearm takes its share of the hand's roll, or the wrist would wring like a wet cloth
            roll = mul(inv(self.where(lower)[0]), kept)
            ease = s.rest[s[last]]
            angle = np.degrees(2 * (np.arctan2(roll[:, 0], roll[:, 3]) - np.arctan2(ease[0], ease[3])))
            self.bend(lower, X, twist * ((angle + 180) % 360 - 180))
        self.orient(last, kept)
        return tip


def soft_reach(far, full):
    """Keeps a limb from snapping straight: the last few centimetres are only ever approached."""
    soft = 0.03 * full
    knee = full - soft
    over = np.maximum(far - knee, 0)
    return np.where(far > knee, knee + soft * (1 - np.exp(-over / soft)), far) - 1e-5
