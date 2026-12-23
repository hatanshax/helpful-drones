"""Changes to the bodies: a face drawn towards another, a different posture, other shoes, loose hair that shades like a head."""
from dataclasses import replace

import numpy as np
from scipy.spatial import cKDTree

import rig
from mesh import Body, lighter, smooth


def part(body, *names):
    """Only the triangles of these materials."""
    return body.only(np.isin(body.matter, [body.materials.index(n) for n in names if n in body.materials]))


def without(body, name, u0, v0, u1, v1):
    """Drops what a window of a material's sheet shows."""
    inside = ((body.uvs > (u0, v0)) & (body.uvs < (u1, v1))).all((1, 2))
    return body.only(~(inside & (body.matter == body.materials.index(name))))


def larger(body, factor):
    """The same, grown from its middle."""
    middle = (body.points.min(0) + body.points.max(0)) / 2
    return replace(body, points=middle + (body.points - middle) * factor)


def under_helmet(body, hood):
    """Drops the part of the head that a helmet hides; with a `hood` only the face remains."""
    vertex, uv = _sheet(body)
    place = np.full((len(body.points), 2), 0.5)
    place[vertex] = uv
    u, v = np.abs(place[..., 0] - 0.5), place[..., 1]
    hidden = (v < 0.58) & ((u > 0.27) | (v < 0.17)) if hood else (v < 0.13) & (v > 0)
    return body.only(~(hidden[body.triangles].all(1) & (body.matter == body.materials.index('head'))))


def combed(body):
    """Loose hair is flat cards; they take over the normals of the head beneath and face outwards, so both catch light alike.
    The downloads hold every card twice, once for each side; one is enough.
    """
    if 'hair' not in body.materials:
        return body
    body = _single(body, body.materials.index('hair'))
    cards = body.matter == body.materials.index('hair')
    vertex, uv = _sheet(body)
    outside = vertex[~((uv[:, 1] > 0.6) & (uv[:, 0] < 0.36))]       # neither mouth nor eyes
    scalp = smooth(body.points, body.triangles[~cards])
    mine = np.unique(body.triangles[cards])
    far, index = cKDTree(body.points[outside]).query(body.points[mine], 6)
    pull = 1 / (far + 2e-3) ** 2
    normals = np.zeros_like(body.points)
    normals[mine] = rig.unit((scalp[outside][index] * pull[..., None]).sum(1))
    result = Body(body.points, body.joints, body.weights, body.triangles.copy(), body.normals.copy(), body.uvs.copy(), body.matter, body.materials)
    corner = body.points[body.triangles]
    facing = np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0])
    inwards = cards & (np.einsum('ij,ij->i', facing, normals[body.triangles].sum(1)) < 0)
    result.triangles[inwards] = body.triangles[inwards][:, ::-1]
    result.uvs[inwards] = body.uvs[inwards][:, ::-1]
    result.normals[cards] = normals[result.triangles[cards]]
    return result


def backed(body):
    """Hair cards get a back that shades like their front. A material that shows both sides would turn the normals, and with them the
    light, inwards.
    """
    if 'hair' not in body.materials:
        return body
    back = part(body, 'hair')
    back.triangles, back.normals, back.uvs = back.triangles[:, ::-1], back.normals[:, ::-1], back.uvs[:, ::-1]
    return body.joined(back)


def _single(body, matter):
    """Drops triangles that lie exactly on another one of the same material."""
    key = np.round(body.points[body.triangles] * 1e5).astype(int)
    key = np.sort(key[..., 0] * 1_000_003 + key[..., 1] * 10_007 + key[..., 2], 1)
    _, first = np.unique(np.column_stack([key, body.matter]), axis=0, return_index=True)
    keep = np.zeros(len(key), bool)
    keep[first] = True
    return body.only(keep | (body.matter != matter))


# --- shoes ----------------------------------------------------------------------------------------------------------

# where the trainers lie on the sheet they come from, and where on the sheet of the one who gets them (left half; the right mirrors it)
TRAINERS = {'window': (0.145, 0.0, 0.345, 0.295), 'corner': (0.1905, 0.0), 'scale': 0.56}


def _shoes(body):
    low = body.points[body.triangles][..., 2].max(1) < 0.25
    return low & (body.uvs[..., 1].max(1) < 0.4) & (body.matter == body.materials.index('body'))


def reshod(body, donor):
    """Flat trainers instead of pumps, moved to the free place on the body's sheet."""
    under_hem = donor.points[donor.triangles][..., 2].min(1) < 0.09      # what is higher up would poke through the trousers
    shoes = donor.only(_shoes(donor) & under_hem)
    (u0, v0, _, _), (u, v), scale = TRAINERS['window'], TRAINERS['corner'], TRAINERS['scale']
    left = shoes.uvs[..., 0].mean(1) < 0.5
    across = np.where(left[:, None], shoes.uvs[..., 0], 1 - shoes.uvs[..., 0])
    across = u + (across - u0) * scale
    shoes.uvs = np.stack([np.where(left[:, None], across, 1 - across), v + (shoes.uvs[..., 1] - v0) * scale], -1)
    return body.only(~_shoes(body)).joined(shoes)


# --- faces ----------------------------------------------------------------------------------------------------------

def _face(uv):
    """1 in the middle of the face as laid out on the head's sheet, 0 at the ears, the crown and the throat."""
    far = np.hypot((uv[:, 0] - 0.5) / 0.215, (uv[:, 1] - 0.345) / 0.215)
    share = np.clip((1 - far) / 0.5, 0, 1)
    return share * share * (3 - 2 * share)


def _sheet(body):
    """Vertices of the head with their place on the sheet."""
    head = body.matter == body.materials.index('head')
    vertex, first = np.unique(body.triangles[head], return_index=True)
    return vertex, body.uvs[head].reshape(-1, 2)[first]


def face(body, like, share):
    """Draws the face towards another one of the same build. All heads are laid out alike, so what lies at the same place on
    the sheet is the same place on the face. Lashes, teeth and loose hair follow the skin next to them; the eyes stay.
    """
    vertex, uv = _sheet(body)
    weight = _face(uv) * share
    near = weight > 0
    delta = np.zeros_like(body.points)
    delta[vertex[near]] = (_at(like, uv[near]) - body.points[vertex[near]]) * weight[near, None]
    skin = vertex[near]
    eyes = vertex[(uv[:, 0] > 0.2) & (uv[:, 0] < 0.36) & (uv[:, 1] > 0.83)]
    rest = np.setdiff1d(np.arange(len(body.points)), np.concatenate([skin, eyes, vertex[~near & (uv[:, 1] < 0.62)]]))
    far, index = cKDTree(body.points[skin]).query(body.points[rest], 5)
    pull = 1 / (far + 1e-4) ** 2
    follow = (delta[skin][index] * pull[..., None]).sum(1) / pull.sum(1, keepdims=True)
    delta[rest] = follow * np.clip(1.6 - far[:, :1] / 0.025, 0, 1)
    return body.moved(body.points + delta)


def _at(body, uv):
    """The points that belong to places on the head's sheet."""
    head = np.flatnonzero(body.matter == body.materials.index('head'))
    sheet, corners = body.uvs[head], body.points[body.triangles[head]]
    _, options = cKDTree(sheet.mean(1)).query(uv, 24)
    best, found = np.full(len(uv), np.inf), np.zeros((len(uv), 3))
    for k in range(options.shape[1]):
        t = options[:, k]
        a, ab, ac = sheet[t, 0], sheet[t, 1] - sheet[t, 0], sheet[t, 2] - sheet[t, 0]
        whole = ab[:, 0] * ac[:, 1] - ab[:, 1] * ac[:, 0]
        whole = np.where(np.abs(whole) < 1e-12, 1e-12, whole)
        d = uv - a
        b = (d[:, 0] * ac[:, 1] - d[:, 1] * ac[:, 0]) / whole
        c = (ab[:, 0] * d[:, 1] - ab[:, 1] * d[:, 0]) / whole
        shares = np.stack([1 - b - c, b, c], -1)
        outside = np.maximum(-shares, 0).max(1)
        better = outside < best - 1e-9
        shares = np.clip(shares, 0, 1)
        shares /= shares.sum(1, keepdims=True)
        found[better] = np.einsum('ij,ijk->ik', shares, corners[t])[better]
        best[better] = outside[better]
    return found


# --- posture --------------------------------------------------------------------------------------------------------

def posture(body, skeleton, shifts):
    """Moves joints against their parents, given in the parent's own axes. Clips only turn bones, so the change stays in all
    of them. Returns the body and its own skeleton.
    """
    offset = skeleton.offset.copy()
    for name, shift in shifts.items():
        offset[skeleton[name]] += shift
    own = rig.Skeleton(skeleton.names, skeleton.parent, offset, skeleton.rest)
    delta = rig.Motion.rest(own).world()[1][0] - rig.Motion.rest(skeleton).world()[1][0]
    return body.moved(body.points + (delta[body.joints] * body.weights[..., None]).sum(1)), own


# --- from afar ------------------------------------------------------------------------------------------------------

FAR = {'body': 780, 'head': 340, 'hair': 200, 'helmet': 240, 'gear': 260}       # triangles for each kind of matter


def distant(body):
    """The person for the distance: few triangles and one material. Its uvs expect the sheets of the parts, whose names are returned
    as well, side by side in one picture. Needs Blender.
    """
    parts = [name for name in FAR if name in body.materials]
    whole = without(body, 'head', 0, 0.6, 0.2, 1)       # nobody sees the teeth from there
    pieces = [lighter(part(whole, name), FAR[name]) for name in parts]
    for i, piece in enumerate(pieces):
        piece.uvs = (piece.uvs + (i, 0)) / (len(parts), 1)
        piece.matter[:], piece.materials = 0, ['far']
    return pieces[0].joined(*pieces[1:]), parts
