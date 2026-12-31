# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Scaled unevenly, sheared, mirrored: the body after an affine change, whose volume grows by the determinant.

`matrix` has three rows, the fourth column is the move, as `multmatrix` of OpenSCAD takes it. A case with `factors`
instead asks for a factor along each axis, which have to be above 0. The lists of the part are those of `deform_help`.
"""
import math

import numpy as np

from judge import Case
from occt import Refused, done
from ops.deform_help import finer, part_module, solid

pi = math.pi


def changed(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform
    from OCP.gp import gp_GTrsf, gp_Mat, gp_XYZ
    if hasattr(p, 'factors'):
        if min(p.factors) <= 0:
            raise Refused('a factor of 0 or less')
        m = np.diag(np.array(p.factors, float))
        move = np.zeros(3)
    else:
        m, move = np.array(p.matrix, float)[:, :3], np.array(p.matrix, float)[:, 3]
    if abs(np.linalg.det(m)) <= 1e-12 * max(np.linalg.norm(m, axis=0)) ** 3:
        raise Refused('a matrix that makes the body flat')
    change = gp_GTrsf(gp_Mat(*(float(v) for v in m.ravel())), gp_XYZ(*map(float, move)))
    return finer(done(BRepBuilderAPI_GTransform(solid(p), change, True), 'change'))


def matrix(x=(1, 0, 0), y=(0, 1, 0), z=(0, 0, 1), move=(0, 0, 0)):
    """Rows of a matrix from the places of the three axes and of the origin."""
    return [[float(x[i]), float(y[i]), float(z[i]), float(move[i])] for i in range(3)]


def diag(a, b, c):
    return matrix((a, 0, 0), (0, b, 0), (0, 0, c))


def case(name, why, part, m, volume, counts=None, centre=None, **more):
    given = dict(part, matrix=m)
    a = np.array(m, float)
    more.setdefault('scad', None if 'no_scad' in more else part_module(given) + 'multmatrix(matrix) part();')

    def formula(p):
        found = dict(counts or {}, volume=volume * abs(np.linalg.det(a[:, :3])))
        if centre is not None:
            found['centre'] = list(a[:, :3] @ np.array(centre, float) + a[:, 3])
        return found
    return Case(name, why, given, occt=changed, formula=formula, **more)


# Uneven, sheared and turned at once
SKEW = matrix((1.7, 0.2, -0.3), (0.4, 0.8, 0.1), (-0.2, 0.5, 2.3), (3, -4, 5))
C, S = math.cos(math.radians(30)), math.sin(math.radians(30))
BLOCK = [[0, 0, 0, 40, 30, 10]]
HOLE = [[20, 15, -1, 0, 0, 1, 6, 6, 12]]
DRILLED = dict(boxes=BLOCK, no_cones=HOLE)
V = 12000 - 360 * pi
FLAT = dict(faces=6, edges=12)
HOLED = dict(faces=7, edges=14)
CASES = [
    case('sheared_block', 'A shear keeps the volume and leans the walls.', dict(boxes=[[0, 0, 0, 10, 20, 30]]),
         matrix(y=(0.3, 1, 0), z=(0.2, -0.4, 1)), 6000, FLAT, [5, 10, 15]),
    case('skewed_plate', 'Uneven, sheared and turned at once: the round hole is a slanted ellipse.', DRILLED, SKEW, V,
         HOLED, [20, 15, 5]),
    case('mirrored', 'A negative determinant turns the triangles around, and the inside has to stay inside.', DRILLED,
         matrix((-1.5, 0, 0), (0.25, 1, 0), (0, 0, 0.5), (1, 2, 3)), V, HOLED, [20, 15, 5]),
    case('turned_and_stretched', 'A turn after a factor along x: an outline with a notch.',
         dict(outline=[[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]], height=8),
         matrix((2 * C, 2 * S, 0), (-S, C, 0), (0, 0, 1), (5, -7, 2)), (300 + 150) * 8, dict(faces=8, edges=18)),
    case('round_to_oval', 'A cylinder across which the axes grow unevenly: its circles become ellipses.',
         dict(cones=[[1, 2, 3, 0, 0, 1, 3, 3, 10]]), diag(2, 1, 1), 90 * pi, dict(faces=3, edges=2), [1, 2, 8]),
    case('round_stays_round', 'The same factor across the axis: it stays a cylinder.',
         dict(cones=[[1, 2, 3, 0, 0, 1, 3, 3, 10]]), diag(2, 2, 5), 90 * pi, dict(faces=3, edges=2), [1, 2, 8]),
    case('cone_uneven', 'A cone with an uneven section.', dict(cones=[[0, 0, 0, 0, 0, 1, 6, 2, 9]]),
         diag(1, 2.5, 0.8), pi * 3 * (36 + 12 + 4), dict(faces=3, edges=2)),
    case('leaning_cone', 'A shear along the axis: no cone of revolution any more, and its end faces stay circles.',
         dict(cones=[[0, 0, 0, 0, 0, 1, 6, 0, 9]]), matrix(z=(0.5, 0.25, 1)), 108 * pi, dict(faces=2, edges=1)),
    case('ball_to_ellipsoid', 'A ball becomes an ellipsoid with three different axes.', dict(balls=[[2, 1, 0, 3]]),
         diag(2, 1, 0.5), 36 * pi, dict(faces=1), [2, 1, 0], scad='multmatrix(matrix) translate([2, 1, 0]) sphere(3);'),
    case('ring_sheared', 'A ring that is sheared and pressed: no torus any more.', dict(rings=[[0, 0, 0, 0, 0, 1, 8, 2]]),
         matrix((1, 0, 0), (math.tan(math.radians(15)), 1.4, 0), (0, 0, 0.7)), 64 * pi * pi, dict(faces=1), [0, 0, 0]),
    case('holes_and_a_knob', 'A plate with a hole and half a ball on it: every face kind at once.',
         dict(boxes=[[-20, -10, 0, 40, 20, 6]], balls=[[9, 0, 6, 5]], no_cones=[[-8, 0, -1, 0, 0, 1, 4, 4, 8]]),
         diag(1, 2, 0.5), 4800 - 96 * pi + 250 * pi / 3, None),
    case('tiny_on_huge', 'A hole of 2 mm in a plate of nearly a metre, stretched unevenly.',
         dict(boxes=[[0, 0, 0, 900, 800, 5]], no_cones=[[20, 20, -1, 0, 0, 1, 1, 1, 7]]), diag(1.02, 0.99, 2),
         3600000 - 5 * pi, HOLED, no_scad='the facets of the small hole change so little that the body is taken for flat'),
    case('far_away', 'Ten metres from the origin.', dict(boxes=[[10000, -8000, 6000, 40, 30, 10]],
         no_cones=[[10020, -7985, 5999, 0, 0, 1, 6, 6, 12]]), diag(1.5, 1, 0.5), V, HOLED, [10020, -7985, 6005],
         no_scad='OpenSCAD writes places with six digits, which leaves 0.1 mm there'),
    case('very_thin', 'Pressed to a hundredth of a millimetre.', dict(boxes=BLOCK), diag(1, 1, 0.001), 12000, FLAT,
         [20, 15, 5]),
    case('large_and_small', 'A factor of 100 beside one of 0.01.', DRILLED, diag(100, 1, 0.01), V, HOLED, [20, 15, 5]),
    case('a_hair', 'A change by one part in a hundred thousand.', DRILLED,
         matrix((1.00001, 0, 0), (0.00001, 1, 0), (0, 0, 1)), V, HOLED, [20, 15, 5]),
    Case('pressed_flat', 'A column of zeros.', dict(boxes=BLOCK, matrix=diag(1, 1, 0)), occt=changed, refused=True),
    Case('two_alike', 'Two axes go to the same place.',
         dict(boxes=BLOCK, matrix=matrix((1, 1, 1), (1, 1, 1))), occt=changed, refused=True),
    Case('factor_below_zero', 'A factor along an axis is above 0; a mirror is another change.',
         dict(boxes=BLOCK, factors=[1, -1, 1]), occt=changed, refused=True),
    Case('factor_zero', 'A factor of 0.', dict(boxes=BLOCK, factors=[1, 0, 1]), occt=changed, refused=True),
]
