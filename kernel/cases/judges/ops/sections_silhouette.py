# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Silhouette: the curves on round and free faces where the look only touches them."""
import os
import sys
from math import atan2, cos, pi, sin, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from judge import Case
from sections_parts import body, measured, outlines

X, Z = [1, 0, 0], [0, 0, 1]
WHY = 'OpenSCAD has facets and no curves on round faces'


def touched(p):
    return measured(outlines(body(p.parts), p.look, p.eye))


def case(name, why, parts, look, eye=None, **more):
    given = dict(parts=parts, look=look, from_point=int(eye is not None), eye=eye or [0, 0, 0])

    def ask(p):
        p.eye = p.eye if p.from_point else None
        return touched(p)
    return Case(name, why, given, occt=ask, no_scad=WHY, **more)


def ring(major, minor, tilt, count=20000):
    """The length of the two contours of a ring around z, seen along a direction `tilt` from the axis in the plane of x and z: there
    the normal (cos u cos v, sin u cos v, sin v) is square to the look."""
    u = np.linspace(0, 2 * pi, count, endpoint=False)
    length = 0.0
    for side in (0, pi):
        v = np.arctan2(-np.cos(u) * sin(tilt), cos(tilt)) + side
        dv = sin(tilt) * np.sin(u) * cos(tilt) / (
            cos(tilt) ** 2 + (np.cos(u) * sin(tilt)) ** 2)
        out = major + minor * np.cos(v)
        length += float(np.sqrt(out ** 2 + (minor * dv) ** 2).mean()) * 2 * pi
    return length



CASES = [
    case('cylinder', 'A cylinder from the side: two lines.', [[2, 5, 5, 20, 1, 2, 0, *Z]], [1, 0, 0],
         formula=lambda p: {'length': 40, 'centre': [1, 2, 10], 'chains': 2}),
    case('cylinder_aslant', 'A cylinder from aslant above: still two lines, turned with the look.',
         [[2, 5, 5, 20, 0, 0, 0, *Z]], [1, 2, -3], formula=lambda p: {'length': 40, 'chains': 2}),
    case('cylinder_along_axis', 'A cylinder seen along its axis: the look runs along the whole face and touches it '
         'nowhere alone.', [[2, 5, 5, 20, 0, 0, 0, *Z]], [0, 0, -1]),
    case('cone', 'A blunt cone from the side.', [[2, 10, 4, 15, 0, 0, 0, *Z]], [0, 1, 0],
         formula=lambda p: {'length': 2 * sqrt(261), 'chains': 2}),
    case('cone_from_above', 'A cone seen from so steep that its whole side looks up: no curve.',
         [[2, 10, 4, 5, 0, 0, 0, *Z]], [1, 0, -4]),
    case('ball', 'A ball: a great circle.', [[3, 10, 1, 2, 3]], [1, 2, 3],
         formula=lambda p: {'length': 20 * pi, 'centre': [1, 2, 3], 'chains': 1}),
    case('ball_from_point', 'A ball from near by: a smaller circle, nearer to the eye.', [[3, 10, 0, 0, 0]],
         [0, 0, -1], [0, 0, 26], formula=lambda p: {'length': 20 * pi * 24 / 26, 'centre': [0, 0, 100 / 26]}),
    case('cylinder_from_point', 'A cylinder from near by: two lines, closer together.', [[2, 5, 5, 20, 0, 0, -10, *Z]],
         [-1, 0, 0], [13, 0, 2], formula=lambda p: {'length': 40, 'centre': [25 / 13, 0, 0], 'chains': 2}),
    case('cone_from_point', 'A cone from near by.', [[2, 10, 4, 15, 0, 0, 0, *Z]], [-1, 0, 0], [40, 0, 5]),
    case('ring', 'A ring from aslant: an outer and an inner curve.', [[4, 20, 5, 0, 0, 0, *Z]], [1, 0, 2],
         formula=lambda p: {'length': ring(20, 5, atan2(1, 2)), 'centre': [0, 0, 0], 'chains': 2}),
    case('ring_flat', 'A ring seen nearly in its plane.', [[4, 20, 5, 0, 0, 0, *Z]], [5, 0, 1],
         formula=lambda p: {'length': ring(20, 5, atan2(5, 1)), 'centre': [0, 0, 0]}),
    case('ring_along_axis', 'A ring seen along its axis: two circles.', [[4, 20, 5, 0, 0, 0, *Z]], [0, 0, -1],
         formula=lambda p: {'length': 80 * pi, 'centre': [0, 0, 0], 'chains': 2}),
    case('vase', 'A body turned from a free curve, from aslant.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], [2, 0, -1]),
    case('oval', 'A cylinder over an ellipse: two lines on a spline surface.', [[5, 12, 8, 20, 0, 0, 0]], [1, 1, 0.5],
         formula=lambda p: {'length': 40, 'centre': [0, 0, 10], 'chains': 2}),
    case('free_profile', 'A free profile: lines wherever its border runs along the look.',
         [[7, 40, -20, 12, -3, 16, 18, -8, 22, -12, 0]], [0, 1, 0.2]),
    case('drilled', 'A block with a bore, seen across the bore: lines inside of the hole.',
         [[1, 40, 30, 20, -20, -15, 0], [-2, 6, 6, 30, 0, 0, -5, *Z]], [1, 0, 0],
         formula=lambda p: {'length': 40, 'centre': [0, 0, 10], 'chains': 2}),
    case('block', 'A block has only flat faces: no curve.', [[1, 40, 30, 20, 0, 0, 0]], [1, 2, 3]),
    case('far_away', 'A ball ten metres from the origin.', [[3, 10, 10000, -10000, 5000]], [1, 0, 0],
         formula=lambda p: {'length': 20 * pi, 'centre': [10000, -10000, 5000]}),
]
