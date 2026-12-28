# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Wire projection: curves thrown square to the faces."""
import os
import sys
from math import cos, hypot, pi, sin, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepOffsetAPI import BRepOffsetAPI_NormalProjection
from OCP.GeomAbs import GeomAbs_C2
from sections_parts import body, measured, wire

X, Z = [1, 0, 0], [0, 0, 1]


def bent(r, far, radius, count=4000):
    """The length of a circle that stands before a cylinder, thrown square onto that: (radius atan(r cos t / far), r sin t)
    in its unrolled skin."""
    t = [2 * pi * i / count for i in range(count)]
    speed = [hypot(radius * far * r * sin(a) / (far ** 2 + (r * cos(a)) ** 2), r * cos(a)) for a in t]
    return 2 * pi * sum(speed) / count


def thrown(p):
    search = BRepOffsetAPI_NormalProjection(body(p.parts))
    search.Add(wire(p.curves))
    search.SetParams(1e-7, 1e-7, GeomAbs_C2, 14, 200)
    search.Compute3d(True)
    search.Build()
    return measured(occt.compound([occt.done(search, 'normal projection')]))


def case(name, why, parts, curves, **more):
    return Case(name, why, dict(parts=parts, curves=curves), occt=thrown,
                no_scad='OpenSCAD has no curves on a body', **more)


BLOCK = [1, 40, 32, 20, -20, -16, 0]
CASES = [
    case('circle_on_block', 'A level circle above a block: on its top and on its bottom, and a line on each side that it '
         'passes.', [BLOCK], [[2, 6, 1, 2, 40, *Z, *X, 0, 360]]),
    case('slanted_circle_on_block', 'A slanted circle above a block: ellipses.', [BLOCK],
         [[2, 6, 1, 2, 40, 0, 1, 2, *X, 0, 360]]),
    case('line_over_the_edge', 'A line that leads over the edge of the block.', [BLOCK], [[1, 0, 0, 25, 30, 4, 32]],
         formula=lambda p: {'length': 2 * sqrt(400 + (8 / 3) ** 2), 'chains': 2}),
    case('line_on_cylinder', 'A slanted line beside a cylinder: it winds a little around it.',
         [[2, 10, 10, 40, 0, 0, 0, *Z]], [[1, 20, -6, 8, 14, 9, 30]]),
    # Over the seam of its cylinder OpenCascade loses most of the curve, so the circle lies on another side
    case('circle_on_cylinder', 'A circle beside a cylinder.', [[2, 10, 10, 40, 0, 0, 0, *Z]],
         [[2, 5, 0, 20, 20, 0, 1, 0, *X, 0, 360]], formula=lambda p: {'length': bent(5, 20, 10), 'chains': 1}),
    case('circle_around_cylinder', 'A wide circle around a cylinder: a circle on it.', [[2, 10, 10, 40, 0, 0, 0, *Z]],
         [[2, 25, 0, 0, 15, *Z, *X, 0, 360]], formula=lambda p: {'length': 20 * pi, 'centre': [0, 0, 15], 'chains': 1}),
    case('line_in_a_bore', 'A line inside of a bore, beside its axis: onto the wall next to it.',
         [BLOCK, [-2, 8, 8, 30, 0, 0, -5, *Z]], [[1, 2, -4, 5, 5, 3, 15]]),
    case('line_on_cone', 'A line beside a cone.', [[2, 10, 5, 40, 0, 0, 0, *Z]], [[1, 20, -6, 10, 15, 7, 25]]),
    case('line_on_ring', 'A line above a ring.', [[4, 20, 5, 0, 0, 0, *Z]], [[1, 30, -6, 10, 25, 7, 8]]),
    case('free_curve_on_ring', 'A free curve around the tube of a ring.', [[4, 20, 5, 0, 0, 0, *Z]],
         [[3, 32, 0, 3, 28, 6, 12, 18, 14, 14, 10, 8, 7]]),
    case('line_on_oval', 'A line beside a cylinder over an ellipse.', [[5, 12, 8, 40, 0, 0, -20]],
         [[1, 20, -6, 1, 14, 9, 8]]),
    case('free_curve_on_free_profile', 'A free curve beside a free face.',
         [[7, 40, -20, 12, -3, 16, 18, -8, 22, -12, 0]], [[3, 20, 16, -8, 12, 26, 0, 2, 22, 2, -8, 30, 10]]),
    case('beside', 'A curve whose feet all lie beside the only face near by.', [BLOCK],
         [[1, 40, 30, 40, 50, 35, 45]]),
    case('far_away', 'Ten metres from the origin.', [[2, 10, 10, 40, 10000, 10000, 0, *Z]],
         [[2, 25, 10000, 10000, 15, *Z, *X, 0, 360]],
         formula=lambda p: {'length': 20 * pi, 'centre': [10000, 10000, 15], 'chains': 1}),
]
