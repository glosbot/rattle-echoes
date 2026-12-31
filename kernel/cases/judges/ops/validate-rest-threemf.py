# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""3MF: what comes back from the file that was written. Flat bodies only, so that the triangles of the file are the body."""
import math

from judge import Case
from occt import box, compound, cut, moved, turned

# One block twice: where it was made, and turned about an axis through the origin and then moved.
TWICE = 'cube(size); translate(at) rotate(a=angle, v=axis) cube(size);'


def twice(p):
    return compound([box(p.size), moved(turned(box(p.size), p.angle, tuple(p.axis)), p.at)])


def turn(v, angle, axis):
    """Rodrigues: v turned by the angle about the axis."""
    n = math.sqrt(sum(a * a for a in axis))
    k = [a / n for a in axis]
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    dot = sum(a * b for a, b in zip(k, v))
    cross = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]]
    return [v[i] * c + cross[i] * s + k[i] * dot * (1 - c) for i in range(3)]


def formula(p):
    a, b, c = p.size
    half = [a / 2, b / 2, c / 2]
    there = [x + y for x, y in zip(turn(half, p.angle, p.axis), p.at)]
    corners = [[i * a, j * b, k * c] for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    all_ = corners + [[x + y for x, y in zip(turn(q, p.angle, p.axis), p.at)] for q in corners]
    return dict(volume=2 * a * b * c, area=4 * (a * b + b * c + c * a),
                centre=[(half[i] + there[i]) / 2 for i in range(3)],
                box=[min(q[i] for q in all_) for i in range(3)] + [max(q[i] for q in all_) for i in range(3)],
                bodies=2)


CASES = [
    Case('turned_use', 'One body used twice, the second time turned about z and moved: the order of the twelve numbers.',
         dict(size=[20, 10, 5], at=[35, 4, 2], angle=30, axis=[0, 0, 1]), occt=twice, scad=TWICE, formula=formula),
    Case('skew_use', 'The same about a skew axis: all nine numbers of the turn differ.',
         dict(size=[12, 8, 3], at=[30, -20, 15], angle=73, axis=[1, 2, 3]), occt=twice, scad=None,
         no_scad='OpenSCAD counts the rounded corners of a skew block as faces that are not flat', formula=formula),
    Case('far_and_small', 'A block of 0.5 mm far from the origin: six decimals must hold it.',
         dict(size=[0.5, 0.3, 0.2], at=[5000, -3000, 2000], angle=10, axis=[0, 1, 0]),
         occt=twice, scad=None,
         no_scad='OpenSCAD computes curved and far places with less exactness than the limit of the centre', formula=formula),
    Case('frame', 'A plate with a square hole: the mesh with a hole through it.',
         dict(size=[40, 30, 6], hole=[10, 8, 8], at=[5, 7, -1]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }',
         formula=lambda p: dict(volume=40 * 30 * 6 - 10 * 8 * 6,
                                area=2 * (40 * 30 - 80) + 2 * 6 * (40 + 30) + 2 * 6 * (10 + 8), bodies=1)),
]
