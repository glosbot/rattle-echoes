# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Distances from a body: how far points are from its skin, below 0 inside of it."""
import math

from judge import Case
from ops.analysis_help import shape, signed, skin

NO_SCAD = 'OpenSCAD has no distances'


def numbers(p):
    body = shape(p.shape, p.size)
    faces = skin(body)
    return {'d%d' % i: signed(body, faces, point) for i, point in enumerate(p.points)}


def case(name, why, word, size, points, formula=None):
    return Case(name, why, dict(shape=word, size=size, points=[list(map(float, p)) for p in points]),
                occt=numbers, no_scad=NO_SCAD, formula=formula)


CASES = [
    case('box', 'Around a block: beside a face, an edge and a corner, and inside.', 'box', [10.0, 20.0, 30.0],
         [(12, 5, 5), (12, 22, 5), (13, 24, 30.5), (5, 10, 15), (0.001, 5, 5), (-0.001, 5, 5)],
         formula=lambda p: {'d0': 2.0, 'd1': math.sqrt(8), 'd3': -5.0, 'd4': -0.001, 'd5': 0.001}),
    case('knife', 'Around the sharp edge of a blade the sign has to be right.', 'wedge', [30.0, 4.0, 10.0],
         [(-1, 0, 5), (1, 0.001, 5), (1, -0.001, 5), (5, 0.3, 5), (29, 1, 5)]),
    case('sphere', 'A ball from outside, inside and at its middle.', 'sphere', [10.0],
         [(0, 0, 0), (2, 3, 6), (0, 0, 14)], formula=lambda p: {'d0': -10.0, 'd1': -3.0, 'd2': 4.0}),
    case('ring', 'A ring: on its axis, in its tube and beside it.', 'torus', [10.0, 3.0],
         [(0, 0, 0), (10, 0, 0), (9, 1, 2), (20, -5, 4), (0, 0, 9)],
         formula=lambda p: {'d0': 7.0, 'd1': -3.0}),
    case('cone_tip', 'Above and beside the tip of a cone.', 'cone', [6.0, 0.0, 8.0],
         [(0, 0, 11), (0.1, 0, 8.5), (0, 0, 2), (3, 0, 4)], formula=lambda p: {'d0': 3.0, 'd2': -2.0}),
    case('tube', 'In the bore, in the wall and outside of a tube off its axis.', 'tube', [10.0, 6.0, 2.0, 40.0],
         [(2, 0, 20), (-7, 0, 20), (15, 0, 20), (9, 0, 20), (2, 0, -3)]),
    case('elliptical_rod', 'Around an elliptical wall the nearest place is not along a ray from the axis.', 'ellipse',
         [10.0, 4.0, 40.0], [(13, 0, 15), (0, 0, 15), (7, 5, 20), (3, 2, 20), (11, 3, 41)],
         formula=lambda p: {'d0': 3.0, 'd1': -4.0}),
    case('l_corner', 'Beside the hollow corner of an L two faces are as near.', 'lshape', [40.0, 30.0, 5.0, 20.0],
         [(8, 8, 10), (6, 6, 10), (4, 4, 10), (41, -1, 10), (20, 2.5, 10)]),
    case('drilled', 'In the hole, in the plate and above the rim of a drilled plate.', 'drilled',
         [40.0, 30.0, 10.0, 20.0, 15.0, 5.0], [(20, 15, 5), (26, 15, 5), (20, 21, 11), (27, 15, 10.5)],
         formula=lambda p: {'d0': 5.0, 'd1': -1.0}),
    case('rounded_step', 'Beside a rounding the nearest place is on the arc.', 'step', [4.0],
         [(22, 10, 27), (18, 10, 23), (21, 10, 11), (15, 10, 26)]),
    case('spheroid', 'Around a turned ellipse.', 'spheroid', [8.0, 5.0],
         [(0, 0, 9), (9, 0, 0), (6, 4, 4), (1, 2, 1)]),
    case('hollow_cube', 'In the wall and in the hollow of a cube with a ball cut out.', 'cubeball', [10.0, 5.0],
         [(0, 0, 0), (7, 0, 0), (7, 7, 7), (12, 0, 0)], formula=lambda p: {'d0': 5.0, 'd1': -2.0, 'd3': 2.0}),
]
