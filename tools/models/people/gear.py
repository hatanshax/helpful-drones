"""Breathing apparatus: full-face mask with valve, hose, air cylinder on a back plate, harness. Fitted to a body in the pose
it was modelled in, so that it hugs the jacket; straps and hose bend with the cloth beneath.
"""
import numpy as np
from scipy.spatial import cKDTree

import pigment as p
import rig
from mesh import band, grid, tube, turned

SIZE = 512
RUBBER, METAL, WEB, PAINT, PLASTIC = (.02, .02, .46, .22), (.54, .02, .96, .22), (0, .255, 1, .495), (.01, .52, .99, .88), (.02, .92, .98, .99)
TORSO = ('Pelvis', 'Spine', 'Spine1', 'Spine2', 'L Clavicle', 'R Clavicle')


class Fitting:
    """Collects the parts and ties them to the wearer: to one bone, or to the cloth beneath."""

    def __init__(self, wearer, skeleton):
        self.skeleton, self.parts = skeleton, []
        main = wearer.joints[np.arange(len(wearer.points)), wearer.weights.argmax(1)]
        torso = np.isin(main, [skeleton[n] for n in TORSO])[wearer.triangles].all(1) & (wearer.matter == wearer.materials.index('body'))
        self.torso = wearer.only(torso)
        self.near = cKDTree(self.torso.points)

    def on(self, bone, *parts):
        for part in parts:
            part.joints = np.tile([self.skeleton[bone], 0, 0, 0], (len(part.points), 1))
        self.parts += parts

    def along(self, *parts):
        for part in parts:
            part.joints, part.weights = self.skin(part.points)
        self.parts += parts

    def skin(self, points):
        _, index = self.near.query(points)
        return self.torso.joints[index], self.torso.weights[index]

    def hold(self, start, ways):
        """Where rays from inside the body leave the jacket."""
        ways = np.asarray(ways, float)
        corner = self.torso.points[self.torso.triangles]
        a, ab, ac = corner[:, 0], corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]
        found = []
        for origin, way in zip(np.broadcast_to(start, ways.shape), ways):
            h = np.cross(way, ac)
            whole = np.einsum('ij,ij->i', ab, h)
            whole = np.where(np.abs(whole) < 1e-12, np.inf, whole)
            q = origin - a
            u = np.einsum('ij,ij->i', q, h) / whole
            r = np.cross(q, ab)
            v, t = r @ way / whole, np.einsum('ij,ij->i', ac, r) / whole
            t = t[(u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)]
            found.append(origin + way * (t.max() if len(t) else np.nan))
        return np.array(found)


def breathing(wearer, skeleton):
    """The whole apparatus for a crew member, as a body of its own."""
    fit = Fitting(wearer, skeleton)
    _mask(fit)
    _cylinder(fit)
    _harness(fit)
    _hose(fit)
    return fit.parts[0].joined(*fit.parts[1:])


def _section(angle, z):
    """The mask's outer line at a height: wide at the eyes, narrower towards chin and forehead."""
    t = (z - 1.662) / 0.055
    front, side = 0.127 - 0.007 * t * t, 0.0815 - 0.005 * t * t
    return np.stack([0.044 + front * np.cos(angle), side * np.sin(angle), np.broadcast_to(z, np.shape(angle))], -1)


def _mask(fit):
    wide = np.radians(np.linspace(-80, 80, 15))
    lens = np.array([_section(wide, z) for z in np.linspace(1.722, 1.606, 5)])
    edge = np.concatenate([lens[0], lens[1:-1, -1], lens[-1, ::-1], lens[-2:0:-1, 0], lens[:1, 0]])
    inner = edge + ([0.035, 0, 1.655] - edge) * np.array([0.30, 0.16, 0.10])
    chin = np.array([_section(wide, 1.606), _section(wide, 1.590) * [0.97, 0.95, 1], _section(wide * 0.95, 1.572) * [0.86, 0.86, 1],
                     _section(wide * 0.9, 1.560) * [0.62, 0.7, 1]])
    ahead = rig.unit([1, 0, -0.22])
    mouth = np.array([0.150, 0, 1.628])
    fit.on('Head', grid(lens, (0, 0, 1, 1), lens * [1, 1, 0], 'lens'), tube(edge, 0.0065, RUBBER, 'gear', 5),
           grid(np.stack([edge, inner]), RUBBER, edge * [1, 1, 0], 'gear', True), grid(chin, RUBBER, chin * [1, 1, 0], 'gear'),
           turned([(0.036, 0), (0.036, 0.018), (0.030, 0.024), (0.030, 0.046), (0.024, 0.052), (0.0, 0.053)], mouth, ahead, RUBBER, 'gear', 14),
           turned([(0.015, 0.0), (0.015, 0.006), (0.0, 0.0065)], mouth + ahead * 0.052, ahead, METAL, 'gear', 10))


FOOT = np.array([-0.250, 0, 0.985])      # lower end of the air cylinder, where the valve sits


def _cylinder(fit):
    up = rig.unit([0.045, 0, 1])
    r, length = 0.070, 0.50
    dome = [(r * np.cos(a), length - 0.055 + 0.055 * np.sin(a)) for a in np.radians([0, 25, 50, 75, 90])]
    fit.on('Spine2', turned([(0.030, 0.0), (r * 0.86, 0.014), (r, 0.045), *dome], FOOT, up, PAINT, 'gear', 16),
           turned([(0.0, -0.062), (0.017, -0.062), (0.017, 0.0)], FOOT, up, METAL, 'gear', 10),
           turned([(0.0, -0.050), (0.022, -0.050), (0.022, -0.012), (0.0, -0.012)], FOOT + [0, -0.040, -0.030], (0, -1, 0), RUBBER, 'gear', 10))
    # back plate between jacket and cylinder
    heights = np.linspace(1.03, 1.47, 6)
    back = fit.hold([(0, 0, z) for z in heights], [(-1.0, 0, 0)] * 6)[:, 0] - 0.012
    half = 0.105 - 0.03 * np.linspace(-1, 1, 6) ** 2
    plate = np.stack([np.stack([back + (0.016 if abs(k) > 1 else -0.022), half * np.clip(k, -1, 1), heights], -1) for k in (-1.1, -1, 1, 1.1)], 1)
    fit.on('Spine2', grid(plate, PLASTIC, (-1, 0, 0), 'gear'),
           *(grid(np.stack([row[[0, 3]], row[[1, 2]]]), PLASTIC, way, 'gear') for row, way in ((plate[0], (0, 0, -1)), (plate[-1], (0, 0, 1)))))
    angle = np.radians(np.linspace(-115, 115, 11))
    ring = np.stack([-np.cos(angle), np.sin(angle), 0 * angle], -1)
    for z in (1.12, 1.36):      # clamps
        loop = FOOT + up * (z - FOOT[2]) + ring * (r + 0.004)
        fit.on('Spine2', grid(np.stack([loop + [0, 0, 0.018], loop - [0, 0, 0.018]]), WEB, ring, 'gear'))


def _harness(fit):
    for sign in (1, -1):
        turn = np.radians(np.linspace(190, -32, 17))
        ways = np.stack([np.cos(turn), 0 * turn, np.sin(turn)], -1)
        across = sign * np.interp(np.degrees(turn), [-32, 40, 90, 190], [0.122, 0.128, 0.128, 0.080])
        path = _eased(fit.hold(np.stack([0 * turn - 0.02, across, 0 * turn + 1.30], -1), ways))
        # from the chest round the side to the foot of the plate
        turn = np.radians(np.linspace(38, 158, 11))
        around = np.stack([np.cos(turn), sign * np.sin(turn), 0 * turn], -1)
        lower = _eased(fit.hold(np.stack([0 * turn, 0 * turn, np.linspace(path[-1, 2] + 0.015, 1.085, 11)], -1), around))
        fit.along(band(path + ways * 0.003, ways, 0.052, 0.009, WEB, 'gear'), band(lower + around * 0.003, around, 0.032, 0.006, WEB, 'gear'))
    turn = np.radians(np.linspace(0, 360, 31))
    ways = np.stack([np.cos(turn), np.sin(turn), 0 * turn], -1)
    belt = _eased(fit.hold(np.broadcast_to([0, 0, 1.035], ways.shape), ways), True)
    fit.along(band(belt + ways * 0.004, ways, 0.048, 0.008, WEB, 'gear'))
    front, chest = fit.hold([(0, 0, 1.035), (0, -0.118, 1.235)], [(1.0, 0, 0)] * 2)
    fit.on('Spine', turned([(0.0, 0.0), (0.032, 0.0), (0.032, 0.016), (0.026, 0.020), (0.0, 0.020)], front + [0.008, 0, 0], (1, 0, 0), PLASTIC, 'gear', 4))
    fit.on('Spine1', turned([(0.0, 0.0), (0.030, 0.0), (0.030, 0.020), (0.0, 0.020)], chest + [0.010, 0, 0], (1, 0, 0.12), RUBBER, 'gear', 12),
           turned([(0.024, 0.0), (0.0, 0.0008)], chest + [0.031, 0, 0.0024], (1, 0, 0.12), METAL, 'gear', 12))


def _eased(path, closed=False):
    """Takes out the bumps of pockets and seams; gaps are bridged."""
    path = np.array(path)
    known = ~np.isnan(path[:, 0])
    steps = np.arange(len(path))
    path = np.stack([np.interp(steps, steps[known], path[known, i]) for i in range(3)], -1)
    for _ in range(3):
        wide = np.concatenate([path[-2:-1], path, path[1:2]]) if closed else np.concatenate([path[:1], path, path[-1:]])
        path = np.maximum(np.abs(path), np.abs(wide[:-2] + 2 * wide[1:-1] + wide[2:]) / 4) * np.sign(path)
    return path


def _hose(fit):
    """From the foot of the cylinder over the left shoulder to the valve; towards the mask the head takes over from the jacket."""
    stops = np.array([[-0.205, 0.060, 1.075], [-0.200, 0.105, 1.20], [-0.180, 0.130, 1.36], [-0.120, 0.132, 1.485], [-0.030, 0.128, 1.552], [0.060, 0.125, 1.520],
                      [0.140, 0.110, 1.470], [0.190, 0.075, 1.500], [0.200, 0.030, 1.560], [0.180, 0.004, 1.606]])
    path = _spline(stops, 30)
    joints, weights = fit.skin(path)
    share = np.clip((np.arange(30) - 18) / 8, 0, 1)
    share = share * share * (3 - 2 * share)
    order = np.argsort(-weights, 1)[:, :3]
    joints, weights = np.take_along_axis(joints, order, 1), np.take_along_axis(weights, order, 1)
    weights = weights / weights.sum(1, keepdims=True) * (1 - share[:, None])
    hose = tube(path, 0.0105, RUBBER, 'gear', 7)
    hose.joints = np.repeat(np.column_stack([joints, np.full(30, fit.skeleton['Head'])]), 8, 0)
    hose.weights = np.repeat(np.column_stack([weights, share]), 8, 0)
    fit.parts.append(hose)


def _spline(stops, count):
    t = np.linspace(0, len(stops) - 1, count)
    i = np.minimum(t.astype(int), len(stops) - 2)
    f = (t - i)[:, None]
    padded = np.concatenate([[2 * stops[0] - stops[1]], stops, [2 * stops[-1] - stops[-2]]])
    a, b, c, d = (padded[i + k] for k in range(4))
    return 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f ** 2 + (3 * b - a - 3 * c + d) * f ** 3)


def paint(maps):
    """Fills blank maps with the sheet of the apparatus."""
    n = SIZE
    grain = p.blur(np.random.default_rng(4).random((n, n), np.float32), 0.8) - 0.5
    y, x = (np.mgrid[0:n, 0:n] + 0.5) / n

    def fill(top, bottom, code, rough, metal=0.0, left=0.0, right=1.0):
        mask = ((y >= top) & (y < bottom) & (x >= left) & (x < right)).astype(np.float32)
        maps.color = p.lay(maps.color, p.from_lab(p.tint(code)[None, None]) * (1 + 0.25 * grain[..., None]), mask)
        maps.rough = p.lay(maps.rough, np.float32(rough), mask)
        maps.metal = p.lay(maps.metal, np.float32(metal), mask)

    fill(0, .25, '#1b1c1e', .72)
    fill(0, .25, '#b9bbbd', .34, 1.0, .5)
    fill(.25, .50, '#232529', .92)
    fill(.355, .395, '#b8bbb6', .45)                     # reflecting line along the straps
    fill(.50, .90, '#d4a21d', .36)
    fill(.50, .545, '#2b2d30', .6)
    fill(.655, .75, '#d9d9d2', .42)
    fill(.67, .735, '#2a2f38', .5, 0, .30, .46)
    fill(.67, .735, '#2a2f38', .5, 0, .80, .96)
    fill(.90, 1, '#26282b', .62)
    return maps


LENS = {'tint': (.05, .06, .065, .34), 'rough': .06, 'metal': 0.0, 'blend': True, 'both_sides': True}
