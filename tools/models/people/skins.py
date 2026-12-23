"""What everybody looks like: skin, hair, eyes and clothes, painted over the downloaded maps.

`WARDROBE` maps each person to a recipe; a recipe returns the finished `Maps` of every material by name.
"""
import numpy as np

import gear
import pigment as p
from shape import TRAINERS
from source import RAW

STEM = {'Female_Adult_05': 'f005', 'Female_Adult_11': 'f011', 'Female_Adult_12': 'f012', 'Medical_Female_03': 'f154',
        'Male_Adult_03': 'm004', 'Male_Adult_10': 'm024', 'Male_Adult_14': 'm012', 'Male_Child_01': 'cm001',
        'Fire_Male_01': 'm138', 'Fire_Male_05': 'm136'}

BLACK_HAIR = '#1f1a18'
HAIR_ROUGH = 0.72       # painted and loose hair alike, or the loose shows as patches; if smoother, its edges mirror the sky


class Maps:
    """The maps of one material while they are painted: colour (with alpha for hair), normal, gloss, roughness, metal."""

    def __init__(self, folder=None, part=None, size=p.SIZE):
        if not folder:
            self.color, self.normal = (np.ones((size, size, 3), np.float32) * np.float32(c) for c in ((0, 0, 0), (.5, .5, 1)))
            self.gloss, self.rough, self.metal = np.zeros((3, size, size), np.float32)
            return
        stem = RAW / folder / f'{STEM[folder]}_{part}'
        color = stem.with_name(stem.name + '_color.tga')
        self.color = p.load(color if color.exists() else stem.with_name(stem.name + '_color_blue.tga'))
        self.normal = _optional(stem, 'normal', (0.5, 0.5, 1.0))
        self.gloss = _optional(stem, 'specular', (0, 0, 0)).mean(-1)
        self.rough = np.full(self.gloss.shape, 0.9, np.float32)
        self.metal = np.zeros(self.gloss.shape, np.float32)

    def lab(self):
        return p.to_lab(self.color)

    def dye(self, mask, code, depth=0.8, rough=None, **how):
        self.color[..., :3] = p.dye(self.color, mask, p.tint(code), depth, **how)[..., :3]
        if rough is not None:
            self.rough = p.lay(self.rough, np.float32(rough), mask)

    def heal(self, mask, shift=(0.0, 0.05), grain=1.0):
        self.color[..., :3] = p.heal(self.color[..., :3], mask, shift, grain)
        self.normal = p.lay(self.normal, np.float32((0.5, 0.5, 1.0)), p.blur(mask, 2))

    def print(self, mask, code, rough=0.6):
        self.color[..., :3] = p.lay(self.color[..., :3], p.from_lab(p.tint(code)[None, None]), mask * 0.92)
        self.rough = p.lay(self.rough, np.float32(rough), mask)

    def emboss(self, height, strength):
        self.normal = p.reshape_normal(self.normal, p.relief(height, strength), np.ones(height.shape, np.float32))


def _optional(stem, kind, plain):
    path = stem.with_name(f'{stem.name}_{kind}.tga')
    return p.load(path)[..., :3] if path.exists() else np.ones((p.SIZE, p.SIZE, 1), np.float32) * np.float32(plain)


def _both(mask):
    """The same on the other side; all sheets are laid out symmetrically."""
    return np.maximum(mask, mask[:, ::-1])


def _colorful(lab, low, high):
    return p.ramp(np.hypot(lab[..., 1], lab[..., 2]), low, high)


# --- heads ----------------------------------------------------------------------------------------------------------

_MOUTH_AND_EYE = [(0, .64), (.05, .612), (.1, .612), (.135, .655), (.165, .72), (.215, .8), (.23, .845), (.27, .835), (.36, .9), (.36, 1), (0, 1)]
_BESIDE_BUN = [(0, .62), (.1, .62), (.134, .69), (.134, .822), (.194, .822), (.2, .862), (.262, .87), (.3, .895), (.325, .93), (.335, 1), (0, 1)]
_CHEEKS = ((.36, .31, .44, .37), (.56, .31, .64, .37))
_EYE = (.262, .932)


def head(folder, skin, hair=BLACK_HAIR, like=None, share=0.0, brow=0.2, vary=0.75, lips=0.6, clean=0.0, age=0.0, grey=False, repair=None):
    """A head map with the wanted colour of skin and hair. `like` names a head whose painted face shows through by `share`
    from the height `brow` down; all heads are laid out alike. `clean` evens out soot and blotches, `age` adds lines and
    folds, `grey` is for hair that is lighter than what lies under it.
    """
    maps = Maps(folder, 'head')
    if repair:
        repair(maps)
    inside = _inside(folder)
    face = p.spot(.5, .345, .2, .17, .5) * p.ramp(np.linspace(0, 1, p.SIZE, dtype=np.float32), brow - .02, brow + .03)[:, None]
    if clean:
        maps.color = _even(maps.color, clean)
    if like:
        other = Maps(like, 'head')
        mask = face * share
        maps.color = _mixed(maps.color, other.color, mask)
        maps.normal = p.lay(maps.normal, other.normal, mask)
        maps.gloss = p.lay(maps.gloss, other.gloss, mask)
    if age:
        _aged(maps, age)
    lab = maps.lab()
    strands = (_cropped(lab) if folder == 'Fire_Male_05' else _strands(lab)) * (1 - inside)
    flesh = (1 - inside) * (1 - strands)
    maps.color = p.tone(maps.color, flesh, p.tint(skin), vary, over=_cheeks() * flesh)
    if lips:
        lab = maps.lab()
        mouth = p.spot(.5, .403, .062, .032, .4)
        red = lab[..., 1] - p.tint(skin)[1]
        lab[..., 1] -= np.maximum(red, 0) * (1 - lips) * mouth
        maps.color = p.lay(maps.color, p.from_lab(lab), mouth)
    if grey:
        strands = _greying(maps, strands)
    maps.dye(strands, hair, depth=0.55 if grey else 0.85, scale=60, low=0.25, high=1.9 if grey else 1.7)
    _brows(maps, np.maximum(strands, inside))
    _eyes(maps)
    maps.rough = np.clip(0.80 - 0.62 * np.sqrt(maps.gloss), 0.42, 0.85)
    maps.rough = p.lay(maps.rough, np.float32(HAIR_ROUGH), strands)
    wet = p.spot(*_EYE, .05, .05, .3)
    maps.rough = p.lay(p.lay(maps.rough, np.float32(0.55), inside), np.float32(0.16), wet)
    return maps


def _inside(folder):
    """Teeth, tongue and eyeball, whose colours stay as they are."""
    return p.area(_BESIDE_BUN if folder == 'Female_Adult_11' else _MOUTH_AND_EYE, 1)


def _cheeks():
    return np.maximum(*(p.box(*c, 3) for c in _CHEEKS))


def _mixed(color, other, mask):
    """Another face laid over, brought to the same mean colour first."""
    a, b = p.to_lab(color), p.to_lab(other)
    cheeks = _cheeks()
    return p.lay(color, p.from_lab(b - p.middle(b, cheeks) + p.middle(a, cheeks)), mask)


def _strands(lab):
    """Hair: whatever is very dark, or dark and not reddish, or fair and hardly red, but never in the middle of the face or neck."""
    light, red = p.blur(lab[..., 0], 0.7), p.blur(lab[..., 1], 1.0)
    dark = np.maximum(1 - p.ramp(light, 20, 27), (1 - p.ramp(light, 26, 44)) * (1 - p.ramp(red, 11, 15)))
    fair = (1 - p.ramp(light, 48, 62)) * (1 - p.ramp(red, 9.5, 12.5))
    return np.maximum(dark, fair) * (1 - p.spot(.5, .44, .175, .235, .12)) * (1 - p.box(.32, .54, .68, .7, 4))


def _cropped(lab):
    """The same for a shaven head, where hair and skin mix: one soft cap instead of thousands of dots."""
    cap = np.maximum(p.box(0, 0, 1, .13, 12), _both(p.area([(0, .1), (.3, .1), (.31, .25), (.27, .29), (.2, .3), (.19, .4), (.1, .43), (0, .41)], 14)))
    return cap * (0.35 + 0.65 * (1 - p.ramp(p.blur(lab[..., 0], 5), 20, 46)))


def _brows(maps, spared):
    """Brows, lashes and stray hairs on the skin lose their brown."""
    lab = maps.lab()
    dark = p.ramp(p.blur(lab[..., 0], 9) - lab[..., 0], 4, 15) * (1 - spared) * (1 - p.box(.44, .33, .56, .43, 3))
    lab[..., 1:] *= (1 - 0.6 * dark)[..., None]
    lab[..., 0] *= 1 - 0.2 * dark
    maps.color = p.from_lab(lab)


def _aged(maps, share):
    """Lines, folds and uneven colour of an older face, which is laid out on the same sheet."""
    old = Maps('Male_Adult_03', 'head')
    face = p.spot(.5, .335, .215, .215, .4) * share
    maps.normal = p.reshape_normal(maps.normal, old.normal, face * 0.8)
    maps.color = _mixed(maps.color, old.color, face * 0.22 * (1 - p.box(.36, .225, .64, .30, 5)) * (1 - p.box(.3, .36, .7, .56, 14)))
    lab = maps.lab()
    lab[..., 0] -= face * (9 * p.hollows(old.normal, 1.5) + 5 * p.hollows(old.normal, 5))
    maps.color = p.from_lab(lab)


def _greying(maps, strands):
    """Brows, lashes and nostrils are not hair that turns grey; thin dark hair along the edge is lightened, and where the skin shows
    between the hairs it goes on doing so.
    """
    face = np.maximum(p.spot(.5, .33, .17, .13, .3), p.box(.36, .22, .64, .29, 4))
    lab = maps.lab()
    border = np.clip(p.blur(1 - strands, 14) * 2.5, 0, 1) * p.box(0, .08, 1, .56, 6)
    strands = strands * (1 - face) * (1 - 0.9 * border * p.ramp(p.blur(lab[..., 0], 0.6), 17, 44))
    lab[..., 0] = p.lay(lab[..., 0], 22 * (1 - np.exp(-lab[..., 0] / 16)), strands)
    edge = np.clip(p.blur(strands, 16) * 2.2, 0, 1) * (1 - strands) * (1 - face)
    gap = np.clip(60 - lab[..., 0], 0, 40)
    lab[..., 0] += gap * edge * 0.75
    lab[..., 1:] *= (1 - 0.6 * edge * p.ramp(gap, 5, 25))[..., None]
    brows = p.ramp(38 - lab[..., 0], -10, 14) * p.box(.38, .225, .62, .262, 3)
    lab[..., 0] += brows * 16
    lab[..., 1:] *= (1 - 0.5 * brows)[..., None]
    maps.color = p.from_lab(lab)
    return strands


def _even(color, share):
    """Takes blotches of soot off the skin but keeps pores and features."""
    lab = p.to_lab(color)
    skin = (1 - _strands(lab)) * (1 - p.area(_MOUTH_AND_EYE, 1))
    features = np.maximum.reduce([p.spot(.43, .275, .055, .045), p.spot(.57, .275, .055, .045), p.spot(.5, .355, .035, .03), p.spot(.5, .403, .06, .025)])
    skin *= 1 - 0.85 * features
    solid = np.maximum(p.blur(skin, 14), 1e-3)
    wide = np.maximum(p.blur(skin, 110), 1e-3)
    local = np.stack([p.blur(lab[..., i] * skin, 14) / solid for i in range(3)], -1)
    broad = np.stack([p.blur(lab[..., i] * skin, 110) / wide for i in range(3)], -1)
    broad[..., 0] += 5
    return p.lay(color, p.from_lab(lab + (broad - local) * share), skin)


def _eyes(maps):
    """Dark brown irises and less white in the eyes; the woman with brown eyes lends hers."""
    brown = p.load(RAW / 'Female_Adult_11' / 'f011_head_color.tga')
    lab = p.to_lab(brown)
    ball = p.spot(*_EYE, .062, .062, .25)
    iris = p.spot(*_EYE, .0195, .0195, .2)
    lab[..., 0] = np.where(iris > 0.5, lab[..., 0] * 0.62, lab[..., 0] * 0.86)
    lab[..., 1:] *= (1 - 0.25 * iris)[..., None]
    maps.color = p.lay(maps.color, p.from_lab(lab), ball)


def cards(folder, hair=BLACK_HAIR, depth=0.7, lashes=(), thicker=1.6):
    """The loose hair with its alpha; boxes of `lashes` stay black."""
    maps = Maps(folder, 'opacity')
    maps.color = p.bleed(maps.color)
    everything = np.ones(maps.gloss.shape, np.float32)
    keep = np.maximum.reduce([p.box(*b) for b in lashes]) if lashes else 0
    solid = (maps.color[..., 3] > 0.5).astype(np.float32)
    grey = np.maximum(p.light(maps.color[..., :3]) @ np.float32((.2126, .7152, .0722)), .0015)
    mean = (grey * solid).sum() / solid.sum()
    share = np.clip(grey / mean, 0.35, 2.4) ** depth
    base = p.light(p.from_lab(p.tint(hair)[None, None]))
    dyed = p.shown(base * share[..., None])
    maps.color[..., :3] = p.lay(dyed, np.float32((.05, .04, .04)), everything * keep)
    maps.color[..., 3] = np.clip(p.blur(maps.color[..., 3], 0.8) * thicker, 0, 1)
    return maps


# --- repairs before painting ----------------------------------------------------------------------------------------

def _plain_girl(maps):
    """No necklace, ear plugs, star tattoos or golden hair tie."""
    maps.dye(p.box(.932, .74, .99, .915), '#1c1817', 0.5)
    chain = [(0, .59), (.1, .593), (.2, .6), (.27, .612), (.33, .63), (.4, .655), (.45, .669), (.5, .676), (.55, .669), (.6, .655), (.67, .63),
             (.73, .612), (.8, .6), (.9, .593), (1, .59)]
    band = p.area([(u, v - .011) for u, v in chain] + [(u, v + .009) for u, v in chain[::-1]])
    maps.heal(band, (0, .035), 0.6)
    maps.heal(p.spot(.499, .688, .036, .024, .1), (0, .06))
    maps.heal(np.maximum(p.spot(.256, .403, .010, .013, .1), p.spot(.746, .403, .010, .013, .1)), (0, .02), 0.3)
    maps.heal(p.area([(.17, .365), (.205, .365), (.212, .40), (.218, .457), (.2, .46), (.172, .43)]), (.0, .07), 0.6)


def _plain_medic(maps):
    """No hair slide, no turquoise ties."""
    maps.heal(p.area([(.655, .125), (.66, .08), (.672, .035), (.69, .03), (.684, .06), (.674, .125)]), (.04, 0))
    lab = maps.lab()
    maps.heal(p.ramp(-lab[..., 1], 3, 9) * p.box(.5, .68, 1, 1), (.03, .03))


def _dark_crown(maps):
    """Fair fluff on the crown turns into thin dark hair."""
    lab = maps.lab()
    crown = _both(p.spot(.115, .085, .115, .085, .4))
    lab[..., 0] -= crown * 13
    lab[..., 1:] *= (1 - 0.4 * crown)[..., None]
    maps.color = p.from_lab(lab)


def _plain_bun(maps):
    """The yellow hair band turns into a dark one."""
    band = np.maximum.reduce([p.area([(0, 0), (.14, 0), (.14, .05), (.122, .085), (.07, .088), (.03, .108), (0, .103)]),
                              p.area([(.394, 0), (.607, 0), (.603, .02), (.573, .063), (.5, .101), (.427, .063)]),
                              p.area([(.872, 0), (1, 0), (1, .098), (.98, .098), (.95, .083), (.883, .083), (.87, .04)])])
    maps.dye(band, '#191514', 0.8)


# --- bodies ---------------------------------------------------------------------------------------------------------

def _bare(maps, mask, skin):
    """Skin on hands, feet and chest in the colour of the face."""
    solid = mask * p.ramp(maps.lab()[..., 0], 25, 40)
    maps.color = p.tone(maps.color, mask, p.tint(skin), 0.75, over=solid)
    maps.rough = p.lay(maps.rough, np.float32(0.66), mask)


def _ribs(period, along, mask):
    """Fine knitted ribs as heights."""
    line = np.arange(p.SIZE, dtype=np.float32) / period
    wave = 0.5 + 0.5 * np.cos(2 * np.pi * line)
    return (wave[None, :] if along == 'v' else wave[:, None]) * mask


def _trainers(maps, upper, sock):
    """Paints the trainers that `shape.reshod` puts on into the free corner of the sheet."""
    donor = Maps('Female_Adult_12', 'body')
    lab = donor.lab()
    skin = p.ramp(p.blur(lab[..., 1], 1), 7, 12) * p.ramp(lab[..., 2], 8, 14) * _both(p.box(.15, .22, .3, .3))
    vivid = p.ramp(np.abs(lab[..., 1]), 12, 22) * (1 - skin)
    dark = (1 - p.ramp(lab[..., 0], 22, 40)) * (1 - vivid) * (1 - skin)
    donor.dye(dark, upper, 0.6, 0.8, high=1.6)
    donor.dye(vivid, '#a9a8a4', 0.6, 0.85)
    donor.dye(skin, sock, 0.4, 0.92)
    donor.rough[:] = 0.78
    (u0, v0, u1, v1), (u, v), scale = TRAINERS['window'], TRAINERS['corner'], TRAINERS['scale']
    for kind in ('color', 'normal', 'gloss', 'rough'):
        sheet, piece = getattr(maps, kind), getattr(donor, kind)
        sheet = np.array(sheet)
        for flip in (False, True):      # the right shoe lies mirrored in the other half
            source, target = (x[:, ::-1] if flip else x for x in (piece, sheet))
            p.paste(source, (u0, v0, u1, v1), target, (u, v), scale)
        setattr(maps, kind, sheet)


def jacket(skin, coat, shirt, trousers, shoes, socks, knitted=False):
    """The checked jacket over shirt and jeans, with trainers."""
    maps = Maps('Female_Adult_05', 'body')
    lab = maps.lab()
    hands = _both(p.box(0, 0, .192, .272, 1))
    feet = _both(p.area([(.19, 0), (.302, 0), (.302, .21), (.312, .26), (.29, .295), (.2, .3), (.135, .27), (.186, .16)]))
    legs = _both(p.box(0, .545, .302, 1))
    centre = np.maximum(p.box(.3, 0, .7, .96), p.box(0, .265, 1, .53)) * (1 - feet) * (1 - hands)
    blue = p.ramp(-p.blur(lab[..., 2], 1.5), -1.5, 1.5) * np.maximum(p.box(.455, .4, .555, .72), p.box(.285, .715, .715, .96))
    cloth = centre * (1 - blue)
    if knitted:
        maps.dye(cloth, coat, 0.85, 0.93, plain=2.6, scale=45, low=0.45)
        across = np.maximum(p.box(0, .265, .385, .53, 1), p.box(.615, .265, 1, .53, 1))
        ribs = _ribs(5, 'u', across * cloth) + _ribs(5, 'v', (1 - across) * cloth)
        maps.color = maps.color * (1 - 0.13 * (1 - ribs) * cloth)[..., None]
        maps.emboss(ribs, 0.35)
    else:
        maps.color = _recheck(maps.color, cloth, coat)
        maps.rough = p.lay(maps.rough, np.float32(0.9), cloth)
    maps.dye(blue, shirt, 0.8, 0.88)
    maps.dye(legs, trousers, 0.55 if knitted else 0.8, 0.9, plain=1.5 if knitted else 0, scale=50)
    maps.dye(legs * p.box(0, .583, 1, .616), '#2b2320', 0.8, 0.6)
    _bare(maps, hands, skin)
    _trainers(maps, shoes, socks)
    return maps


def _recheck(color, mask, code):
    """Keeps a woven check but turns its red threads into another colour."""
    lab = p.to_lab(color)
    thread = p.ramp(lab[..., 1], 6, 34)
    target = p.tint(code)
    new = lab.copy()
    new[..., 0] = lab[..., 0] * 0.93 * (1 - thread) + (target[0] + (lab[..., 0] - 58) * 0.7) * thread
    new[..., 1:] = lab[..., 1:] * 0.25 * (1 - thread)[..., None] + target[1:] * thread[..., None]
    return p.lay(color, p.from_lab(new), mask)


def hoodie(skin, coat, trim, leggings, shorts):
    """Hooded jacket, denim shorts, leggings and trainers."""
    maps = Maps('Female_Adult_12', 'body')
    lab = maps.lab()
    green = p.ramp(-lab[..., 1], 8, 18)
    hands = _both(p.box(0, 0, .187, .275, 1)) * (1 - green)
    top = np.maximum(np.maximum(p.box(.322, 0, .678, .82), p.box(.27, .81, .73, 1)), np.maximum(p.box(0, .28, .4, .5), p.box(.6, .28, 1, .5)))
    chest = p.area([(.43, .43), (.465, .425), (.5, .475), (.535, .425), (.57, .43), (.572, .485), (.54, .485), (.5, .553), (.46, .485), (.43, .485)], .6) \
        * p.ramp(lab[..., 0], 25, 40)
    top *= 1 - chest
    print_ = top * _colorful(lab, 9, 14) * (1 - p.box(.485, .52, .515, .82))
    strings = np.maximum(p.area([(.409, .488), (.424, .488), (.441, .6), (.441, .648), (.427, .648), (.409, .57)]),
                         p.area([(.555, .524), (.575, .524), (.592, .628), (.572, .628)]))
    maps.heal(np.maximum(p.ramp(p.blur(print_, 1.5), .06, .2), np.maximum(strings, p.box(.523, .568, .608, .636))) * top, (.0, -.075), 0.8)
    maps.dye(top, coat, 0.5, 0.92, scale=45, high=1.7)
    bands = np.maximum(_both(p.box(.045, .29, .0555, .49)), np.maximum(p.box(.32, .086, .68, .095), p.box(.32, .784, .68, .793)))
    maps.dye(bands * top, trim, 0.4, 0.92)
    legs = _both(p.area([(.05, .766), (.29, .766), (.285, 1), (.08, 1), (.06, .9)])) * p.ramp(p.blur(lab[..., 1], 1), 7, 12)
    ankle = _both(p.area([(.152, .23), (.3, .23), (.3, .3), (.152, .3)])) * p.ramp(p.blur(lab[..., 1], 1), 7, 12) * p.ramp(lab[..., 2], 8, 14)
    maps.dye(np.maximum(legs, ankle), leggings, 0.45, 0.86, plain=2, scale=60)
    denim = _both(p.box(0, .49, .322, .79)) * (1 - legs)
    vivid = denim * p.ramp(lab[..., 1], 6, 12) * p.box(0, .5, 1, .735)
    maps.heal(p.ramp(p.blur(vivid, 1.2), .06, .2), (.03, .03))
    maps.dye(denim, shorts, 0.8, 0.9)
    cuff = _both(p.box(0, .737, .322, .79)) * (1 - legs)
    maps.dye(cuff, '#8b97a3', 0.6, 0.9, plain=4)
    shoes = _both(p.box(.14, 0, .345, .27)) * (1 - hands) * (1 - ankle)
    accent = np.maximum(shoes * p.ramp(np.abs(lab[..., 1]), 12, 22), green * _both(p.box(.14, 0, .345, .27)))
    maps.dye(accent, '#b9b9b6', 0.6, 0.85)
    for mask in (hands, chest):
        _bare(maps, mask, skin)
    maps.rough = p.lay(maps.rough, np.float32(0.7), shoes)
    return maps


def jersey(skin, coat, trousers):
    """Zipped track top with stripes, dark trousers, trainers."""
    maps = Maps('Male_Adult_10', 'body')
    lab = maps.lab()
    red = p.ramp(lab[..., 1], 9, 17)
    hands = _both(p.box(0, .82, .252, 1)) * p.ramp(lab[..., 0], 40, 50)
    pants = _both(p.box(0, 0, .302, .465)) * (1 - red)
    top = np.maximum(p.box(.32, 0, .68, 1), _both(p.box(0, .43, .32, .85)))
    maps.dye(top * red * (1 - hands), coat, 0.9, 0.88)
    under = p.area([(.45, .855), (.55, .855), (.62, 1), (.38, 1)]) * p.ramp(lab[..., 0], 45, 58)
    maps.dye(under, '#c9c9c6', 0.7, 0.9)
    maps.dye(pants * (1 - p.ramp(lab[..., 0], 45, 60)), trousers, 0.9, 0.85)
    trainers = _both(p.area([(.2, .845), (.225, .845), (.232, .72), (.265, .7), (.3, .7), (.324, .74), (.324, .845), (.4, .95), (.4, 1), (.2, 1)])) * (1 - hands)
    maps.color = p.tone(maps.color, trainers * _colorful(lab, 6, 14), np.float32((60, 1, 3)), 0.2)
    maps.rough = p.lay(maps.rough, np.float32(0.7), trainers)
    _bare(maps, hands, skin)
    return maps


def workwear(skin, shirt, trousers):
    """Plain shirt, chinos, belt, leather shoes."""
    maps = Maps('Male_Adult_14', 'body')
    lab = maps.lab()
    hands = _both(p.box(0, .82, .252, 1)) * p.ramp(lab[..., 1], 7, 11) * p.ramp(lab[..., 0], 34, 44)
    shoes = _both(p.area([(.2, .9), (.225, .87), (.224, .735), (.25, .72), (.3, .72), (.316, .745), (.312, .86), (.35, .875), (.425, .97),
                          (.425, 1), (.2, 1)])) * (1 - hands)
    legs = _both(p.box(0, 0, .304, .46)) * (1 - p.box(.249, .405, .751, .46)) * p.ramp(p.blur(lab[..., 2], 1.5), 7, 11)
    belt = _both(p.box(0, .0, .28, .034)) * p.ramp(lab[..., 1] + 0.4 * (40 - lab[..., 0]), 3, 7)
    top = (1 - hands) * (1 - shoes) * (1 - legs)
    maps.dye(top, shirt, 0.9, 0.9)
    maps.dye(legs * (1 - belt), trousers, 0.9, 0.9)
    maps.rough = p.lay(maps.rough, np.float32(0.55), np.maximum(belt, shoes))
    maps.color = maps.color * (1 - 0.25 * shoes)[..., None]
    _bare(maps, hands, skin)
    return maps


def schoolboy(skin, shirt, stripe, trousers):
    """Striped long-sleeved shirt, jeans, trainers."""
    maps = Maps('Male_Child_01', 'body')
    lab = maps.lab()
    maps.heal(p.box(.437, .54, .56, .69, 1), (0, -.155), 0.3)
    top = np.maximum(p.box(.32, .01, .68, .86), _both(p.box(0, .43, .315, .845))) * p.ramp(-lab[..., 2], 4, 12)
    top = np.maximum(top, p.box(.44, .53, .56, .70))
    maps.dye(top, shirt, 0.7, 0.9, scale=45)
    v = np.linspace(0, 1, p.SIZE, dtype=np.float32)[:, None]
    lines = p.ramp(np.cos(2 * np.pi * v / .052), .52, .62) * top
    shade = p.light(maps.color).max(-1, keepdims=True) / p.light(p.from_lab(p.tint(shirt)[None, None])).max()
    maps.color = p.lay(maps.color, p.shown(p.light(p.from_lab(p.tint(stripe)[None, None])) * np.clip(shade, .4, 1.5)), lines)
    legs = _both(p.box(0, 0, .304, .465)) * (1 - p.ramp(-p.blur(lab[..., 2], 1.5), 20, 28) * p.box(0, .425, 1, .47))
    maps.dye(legs, trousers, 0.9, 0.92)
    hands = _both(p.box(0, .82, .255, 1)) * p.ramp(lab[..., 1], 7, 11)
    cuff = hands * p.box(0, .82, 1, .874)
    maps.color = p.lay(maps.color, np.clip(maps.color * 1.9, 0, 1), p.blur(cuff * (1 - p.ramp(lab[..., 0], 44, 54)), 1))
    _bare(maps, hands, skin)
    maps.rough = p.lay(maps.rough, np.float32(0.7), _both(p.box(.2, .69, .43, 1)) * (1 - hands))
    return maps


ORANGE, TRIM = '#cf4f19', '#23262c'


def crew(folder):
    """Rescue suit: orange cloth, dark patches at shoulders, elbows and wrists, reflecting stripes, neutral lettering."""
    maps = Maps(folder, 'body')
    lab = maps.lab()
    first = folder == 'Fire_Male_01'
    lining = _both(p.area([(.374, .8), (.5, .8), (.5, 1), (.394, 1), (.394, .912), (.374, .905)]))
    feet = _both(p.area([(.225, .87), (.255, .7), (.335, .7), (.335, .82), (.31, .84), (.4, .9), (.4, 1), (.2, 1)])) * (1 - lining)
    gloves = _both(p.box(0, .845, .238, 1)) * (1 - feet)
    if first:
        words = np.maximum(p.box(.445, .222, .558, .258), p.box(.398, .485, .447, .5015))
        badge = _both(p.area([(.126, .58), (.18, .575), (.18, .62), (.165, .646), (.14, .646), (.126, .615)], 1))
    else:
        words = np.maximum(p.box(.445, .222, .558, .258), p.box(.54, .484, .588, .5005))
        badge = _both(p.area([(.111, .588), (.165, .58), (.165, .62), (.15, .648), (.125, .648), (.111, .62)], 1))
    stripe = p.ramp(maps.gloss, .2, .34)
    rim = p.ramp(lab[..., 2], 30, 42) * p.ramp(lab[..., 0], 45, 60) if first else 0
    stripe = np.maximum(stripe, rim) * (1 - p.box(.2, .84, .8, 1)) * (1 - p.blur(badge, 1.5))
    maps.heal(words, (0, .045), 0.8)
    maps.heal(badge, (0, .07) if not first else (0, -.05), 0.8)
    lab = maps.lab()
    collar = p.box(.45, .33, .55, .415) * p.ramp(lab[..., 0], 48, 60)
    pale = p.ramp(lab[..., 0], 38, 50) * (1 - stripe) * (1 - collar) * (1 - words)
    pale = np.maximum(pale, _both(p.box(0, .775, .262, .868)) * (1 - stripe) * (1 - gloves))
    if first:
        pale = np.maximum.reduce([pale, _both(p.area([(.12, .505), (.187, .505), (.19, .6), (.183, .63), (.155, .641), (.128, .632), (.119, .6)])),
                                  _both(p.area([(.049, .676), (.103, .672), (.122, .69), (.134, .735), (.12, .744), (.08, .741), (.053, .72)]))])
    patch = p.ramp(p.blur(pale, 2), .3, .6)
    cloth = (1 - stripe) * (1 - feet) * (1 - gloves) * (1 - patch) * (1 - collar)
    maps.dye(cloth, ORANGE, 0.62, 0.86, scale=40)
    maps.dye(patch * (1 - stripe), TRIM, 0.6, 0.9, scale=30)
    maps.dye(collar, '#30343c', 0.7, 0.9)
    maps.color = p.lay(maps.color, np.clip(maps.color * 1.05, 0, 1), stripe)
    maps.rough = p.lay(maps.rough, np.float32(0.38), stripe)
    maps.rough = p.lay(maps.rough, np.float32(0.62), feet)
    maps.print(p.letter('救助隊', .5, .271, .125, .042, True, 6), '#22262e')
    maps.print(p.letter('RESCUE', .5, .229, .150, .023, True, 6), '#22262e')
    maps.print(p.letter('救助隊', .423 if first else .564, .4925, .044, .0135, False, 6), '#22262e')
    return maps


# two level lines around the shell of the white helmet, 22 mm apart, as they run on its sheet
_BAND_TOP = [(0.708, 0.63), (0.695, 0.663), (0.678, 0.719), (0.644, 0.765), (0.6, 0.805), (0.549, 0.835), (0.491, 0.849), (0.432, 0.849),
             (0.374, 0.847), (0.318, 0.831), (0.268, 0.8), (0.227, 0.76), (0.195, 0.714), (0.18, 0.661), (0.167, 0.629)]
_BAND_FOOT = [(0.744, 0.636), (0.73, 0.673), (0.705, 0.732), (0.667, 0.784), (0.619, 0.829), (0.562, 0.861), (0.498, 0.878),
              (0.433, 0.881), (0.368, 0.877), (0.306, 0.857), (0.25, 0.824), (0.204, 0.78), (0.169, 0.728), (0.145, 0.672), (0.132, 0.636)]


def helmet(folder, shell, band=None):
    maps = Maps(folder, 'helmet')
    lab = maps.lab()
    if folder == 'Fire_Male_05':
        maps.heal(p.area([(.405, .855), (.465, .855), (.462, .9), (.44, .925), (.43, .925), (.408, .9)], 1), (.1, .0), 0.5)
        lab = maps.lab()
        body = np.maximum(p.area([(0, .70), (.1, .655), (.23, .635), (.35, .66), (.44, .73), (.52, .655), (.44, .42), (.5, .4), (.56, .355), (.62, .355), (.68, .41),
                                  (.7, .5), (.68, .62), (.76, .67), (.86, .69), (.93, .74), (.8, .9), (.7, 1), (.17, 1), (0, .8)]) * p.ramp(lab[..., 0], 42, 56), 0)
        body = body * (1 - p.spot(.588, .49, .075, .095, .15))
        maps.dye(body, shell, 0.55, 0.36, plain=1.5, scale=60)
        knob = p.spot(.588, .49, .075, .09, .1)
        maps.dye(knob, '#c9c9c4', 0.7, 0.4)
        silver = p.box(0, 0, .6, .125)
        maps.metal = np.maximum(maps.metal, silver * 0.8)
        maps.rough = p.lay(maps.rough, np.float32(0.4), silver)
    else:
        body = p.ramp(lab[..., 2], 24, 40)
        maps.dye(body, shell, 0.6, 0.36, plain=1.2, scale=60)
        silver = p.ramp(lab[..., 0], 42, 55) * (1 - p.ramp(lab[..., 2], 14, 24))
        maps.metal = silver * 0.8
        maps.rough = p.lay(maps.rough, np.float32(0.36), silver)
    if band:
        maps.dye(p.area(_BAND_TOP + _BAND_FOOT[::-1], 0.6), band, 0.5, 0.4)
    return maps


def visor():
    """The face shield: nearly clear, its frame of metal."""
    maps = Maps('Fire_Male_05', 'opacity')
    alpha = maps.color[..., 3]
    glass = 1 - p.ramp(alpha, .6, .9)
    maps.color[..., :3] = p.lay(maps.color[..., :3], np.float32((.50, .53, .55)), glass)
    maps.color[..., 3] = p.lay(alpha, np.clip(alpha * 0.30, 0, 0.16), glass)
    return maps


def paramedic(skin, coat, dark):
    """Ambulance crew: pale jacket and trousers with reflecting stripes."""
    maps = Maps('Medical_Female_03', 'body')
    lab = maps.lab()
    blue = p.ramp(-lab[..., 2], 14, 26)
    badge = p.spot(.574, .5145, .0215, .0285, .1)
    maps.heal(badge, (0, .062), 0.8)
    sleeve = p.box(.822, .505, .886, .583, 3)       # the other sleeve has no badge
    maps.color, maps.normal, maps.gloss = (p.lay(m, m[:, ::-1], sleeve) for m in (maps.color, maps.normal, maps.gloss))
    lab = maps.lab()
    blue = p.ramp(-lab[..., 2], 14, 26)
    maps.heal(p.box(.405, .29, .588, .3225, .5) * (1 - p.ramp(lab[..., 0], 40, 62)), (0, .0), 0.0)
    patch = p.area([(.4, .287), (.592, .284), (.595, .32), (.58, .326), (.4, .333)], .7)
    blue = np.maximum(blue, badge) * (1 - patch)
    hands = _both(p.box(0, .79, .255, 1)) * p.ramp(lab[..., 0], 38, 50) * p.ramp(lab[..., 1], 5, 9)
    legs = _both(p.box(0, 0, .304, .46)) * blue
    maps.dye(blue * (1 - legs), coat, 0.8, 0.86)
    maps.dye(legs, dark, 0.8, 0.88)
    yoke = p.box(.38, .33, .62, .48) * (1 - blue) * (1 - patch)
    maps.dye(yoke, dark, 0.6, 0.9)
    stripe = p.ramp(maps.gloss, .3, .45) * (1 - hands)
    maps.rough = p.lay(maps.rough, np.float32(0.4), stripe)
    maps.color = p.lay(maps.color, np.float32((.86, .86, .84)), patch * 0.85)
    maps.print(p.letter('救急隊', .497, .306, .15, .036, True, 6), '#1d2740')
    _bare(maps, hands, skin)
    return maps


# --- who wears what -------------------------------------------------------------------------------------------------

F_LASH = {'f011': [(.36, .6, .6, .94)], 'f012': [(.15, .84, .42, 1)],
          'f005': [(.45, .09, .53, .145), (.365, .14, .445, .19), (.525, .155, .605, .205), (.785, .225, .875, .285)],
          'f154': [(.8, .6, 1, 1)]}


def _elder():
    skin, grey = '#c09c83', '#827e7a'
    face = head('Female_Adult_11', skin, grey, grey=True, age=0.85, repair=_plain_bun, vary=0.75, lips=0.3)
    return {'body': jacket(skin, '#84717f', '#cfc8ba', '#36343a', '#6f6257', '#7b7874', knitted=True), 'head': face,
            'hair': cards('Female_Adult_11', '#827e7a', lashes=F_LASH['f011'])}


def _girl():
    skin = '#cba68e'
    return {'body': hoodie(skin, '#bdb8ad', '#3c4660', '#26272b', '#34435a'),
            'head': head('Female_Adult_12', skin, like='Female_Adult_11', share=0.6, brow=.275, repair=_plain_girl),
            'hair': cards('Female_Adult_12', lashes=F_LASH['f012'])}


def _woman():
    skin = '#c39c82'
    return {'body': jacket(skin, '#5c2b33', '#d6d2c8', '#3b4452', '#33405a', '#c9c7c2'),
            'head': head('Female_Adult_05', skin, '#2b2624', like='Female_Adult_11', share=0.45, lips=0.5),
            'hair': cards('Female_Adult_05', '#2b2624', lashes=F_LASH['f005'])}


def _man():
    skin = '#b68e73'
    return {'body': workwear(skin, '#8fa0ae', '#8b7c62'), 'head': head('Male_Adult_14', skin, '#2a2624', like='Male_Adult_10', share=0.45, vary=0.65, repair=_dark_crown)}


def _younger_man():
    skin = '#b89173'
    return {'body': jersey(skin, '#22304d', '#34353a'), 'head': head('Male_Adult_10', skin, vary=0.75), 'hair': cards('Male_Adult_10')}


def _child():
    skin = '#cda68c'
    return {'body': schoolboy(skin, '#d9a52b', '#e4e0d2', '#6d7f90'), 'head': head('Male_Child_01', skin, like='Female_Adult_11', share=0.45, lips=0.7)}


def _rescuer(folder, hat, shell, band=None):
    skin = '#ad866a'
    looks = {'body': crew(folder), 'helmet': helmet(hat, shell, band),
             'head': head(folder, skin, like='Male_Adult_10', share=0.55, clean=0.75, vary=0.7)}
    return {**looks, 'visor': visor()} if folder == hat == 'Fire_Male_05' else looks


def _masked():
    return {**_rescuer('Fire_Male_01', 'Fire_Male_01', '#d8a322'), 'gear': gear.paint(Maps(size=gear.SIZE))}


def _medic():
    skin = '#c7a289'
    return {'body': paramedic(skin, '#8fa3b5', '#2c374b'),
            'head': head('Medical_Female_03', skin, like='Female_Adult_11', share=0.55, repair=_plain_medic, lips=0.5),
            'hair': cards('Medical_Female_03', lashes=F_LASH['f154'])}


WARDROBE = {'elder_f': _elder, 'woman_a': _girl, 'woman_b': _woman, 'man_a': _man, 'man_b': _younger_man, 'child': _child,
            'rescuer_a': lambda: _rescuer('Fire_Male_05', 'Fire_Male_05', '#dcdcd6'),
            'rescuer_b': lambda: _rescuer('Fire_Male_01', 'Fire_Male_05', '#d9d9d3', '#c23a1c'),
            'masked': _masked, 'medic': _medic}


CLEAR = {'lens': gear.LENS, 'hair': {'cutoff': 0.38, 'rough': HAIR_ROUGH, 'metal': 0.0},
         'visor': {'blend': True, 'both_sides': True, 'rough': 0.12, 'metal': 0.0}}


# --- files ----------------------------------------------------------------------------------------------------------

def publish(person, maps, uvs, out):
    """Writes the maps of a person into the folder and returns the glTF materials. `uvs` are the triangles each uses."""
    looks = {}
    for part, m in maps.items():
        stem, used = person if part == person else f'{person}_{part}', p.cover(uvs[part], size=len(m.color))
        clear = m.color.shape[-1] == 4
        occlusion = np.clip(1 - 0.5 * p.hollows(m.normal, 2) - 0.6 * p.hollows(m.normal, 7), 0.35, 1)
        files = {'color': m.color if clear else p.extend(m.color, used), 'arm': p.extend(np.stack([occlusion, m.rough, m.metal], -1), used)}
        if not clear:
            files['normal'] = p.extend(m.normal, used)
        names = {kind: f'{stem}{"" if kind == "color" else "_" + kind}.{"webp" if clear and kind == "color" else "jpg"}' for kind in files}
        if clear:
            del files['arm'], names['arm']
        for kind, picture in files.items():
            p.save(picture, out / names[kind], 92 if kind == 'normal' else 88)
        looks[part] = {**names, **CLEAR.get(part, {})}
    return looks


def distant(person, maps, uvs, parts, out, side=512):
    """One small picture for the mesh seen from afar: the colour maps side by side. Returns its material."""
    tiles = [p.shrunk(p.extend(maps[part].color[..., :3], p.cover(uvs[part], size=len(maps[part].color))), side) for part in parts]
    p.save(np.concatenate(tiles, 1), out / f'{person}_far.jpg', 88)
    return {'color': f'{person}_far.jpg', 'rough': 0.85, 'metal': 0.0}
