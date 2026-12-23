"""Who the people are: the downloads they are made of, their height, and what is changed about their bodies."""
from dataclasses import dataclass, field

import numpy as np

import gear
import shape


@dataclass(frozen=True)
class Person:
    build: str                                      # 'f' or 'm': whose skeleton and clips
    body: str                                       # download that brings the clothes
    height: float                                   # from the ground to the crown, without helmet, metres
    head: str = ''                                  # download that brings the head, if it is another
    like: str = ''                                  # face that this one is drawn towards ...
    share: float = 0.0                              # ... and how far
    posture: dict = field(default_factory=dict)     # joints moved against their parents: up, forward, left
    helmet: str = ''                                # download that brings the helmet, if it is another
    masked: bool = False                            # wears breathing apparatus


REFERENCE = {'f': 'Female_Adult_11', 'm': 'Male_Adult_10'}      # their skeletons are the ones the clips are made for


CAST = {
    'elder_f': Person('f', 'Female_Adult_05', 1.49, head='Female_Adult_11', posture={
        'Neck': (-0.014, 0.034, 0), 'Head': (0.0, 0.010, 0), 'L Clavicle': (-0.008, 0.012, 0), 'R Clavicle': (-0.008, 0.012, 0)}),
    'woman_a': Person('f', 'Female_Adult_12', 1.58, like='Female_Adult_11', share=0.5),
    'woman_b': Person('f', 'Female_Adult_05', 1.57, like='Female_Adult_11', share=0.3),
    'man_a': Person('m', 'Male_Adult_14', 1.68, like='Male_Adult_10', share=0.4),
    'man_b': Person('m', 'Male_Adult_10', 1.72),
    'child': Person('m', 'Male_Child_01', 1.22),
    'rescuer_a': Person('m', 'Fire_Male_05', 1.73, like='Male_Adult_10', share=0.5),
    'rescuer_b': Person('m', 'Fire_Male_01', 1.73, like='Male_Adult_10', share=0.5, helmet='Fire_Male_05'),
    'masked': Person('m', 'Fire_Male_01', 1.73, like='Male_Adult_10', share=0.5, masked=True),
    'medic': Person('f', 'Medical_Female_03', 1.61, like='Female_Adult_11', share=0.45),
}


def crown(body):
    """Height of the top of the head."""
    return float(shape.part(body, 'head').points[:, 2].max())


def assemble(person, load):
    """Body in true size, skeleton as the clips know it, and the size the skeleton has to take; `load` reads a download."""
    body, skeleton = load(person.body)
    if person.body == 'Female_Adult_05':
        body = shape.reshod(body, load('Female_Adult_12')[0])
        body = shape.without(body, 'opacity', 0.47, 0.72, 0.97, 0.845)     # a strand across her eye
    if person.helmet:
        helmet = shape.larger(shape.part(load(person.helmet)[0], 'helmet'), 1.04)       # made for a slimmer head, his hair would poke through
        body = shape.part(body, 'body', 'head').joined(helmet)
    if person.head:
        body = shape.part(load(person.head)[0], 'head', 'opacity').joined(shape.part(body, 'body'))
    if person.body == 'Female_Adult_12':
        body = shape.without(body, 'head', 0.28, 0.775, 0.44, 0.925)        # the ring in her lip
    if person.like:
        body = shape.face(body, load(person.like)[0], person.share)
    if person.posture:
        body, skeleton = shape.posture(body, skeleton, {n: np.array(s, float) for n, s in person.posture.items()})
    see_through = 'visor' if 'helmet' in body.materials else 'hair'
    body.materials = [see_through if m == 'opacity' else m for m in body.materials]
    body = shape.combed(body)
    size = person.height / crown(body)
    if 'helmet' in body.materials:
        body = shape.under_helmet(body, hood=person.body == 'Fire_Male_01' and not person.helmet)
    if person.masked:
        body = shape.without(body, 'head', 0, 0.6, 0.2, 1)      # nobody sees the teeth behind the valve
        body = body.joined(gear.breathing(body, skeleton))
    body.points = body.points * size
    small = skeleton.length('L Foot') / load(REFERENCE[person.build])[1].length('L Foot')       # the child: a man's bones, only shorter
    return body, skeleton.scaled(1 / small), size * small
