# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Wire projection: curves thrown along a direction or from a point, onto all faces that are met."""
import os
import sys
from math import pi

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepProj import BRepProj_Projection
from OCP.gp import gp_Dir, gp_Pnt
from sections_parts import body, measured, wire

X, Z = [1, 0, 0], [0, 0, 1]
DOWN = [0, 0, -1]


def circle(r, x, y, z, up=Z, along=X, start=0, end=360):
    return [2, r, x, y, z, *up, *along, start, end]


def thrown(p):
    target = gp_Pnt(*map(float, p.look)) if p.from_point else gp_Dir(*map(float, p.look))
    search, found = BRepProj_Projection(wire(p.curves), body(p.parts), target), []
    while search.More():
        found.append(search.Current())
        search.Next()
    return measured(occt.compound(found))


def case(name, why, parts, curves, look, from_point=False, **more):
    given = dict(parts=parts, curves=curves, look=look, from_point=int(from_point))
    return Case(name, why, given, occt=thrown, no_scad='OpenSCAD has no curves on a body', **more)


BLOCK = [1, 40, 32, 20, -20, -16, 0]
CASES = [
    case('circle_on_block', 'A circle above a block: once on its top and once on its bottom.', [BLOCK],
         [circle(6, 1, 2, 40)], DOWN, formula=lambda p: {'length': 24 * pi, 'centre': [1, 2, 10], 'chains': 2}),
    case('circle_aslant_on_block', 'The same in a direction that leans: two circles beside each other.', [BLOCK],
         [circle(6, 1, 2, 40)], [1, 0, -4], formula=lambda p: {'length': 24 * pi, 'centre': [1 + 7.5, 2, 10]}),
    case('over_the_edge', 'A circle that reaches beyond the block: the arc ends at its border, and two lines run down '
         'its side.', [BLOCK],
         [circle(6, 17, 0, 40)], DOWN, formula=lambda p: {'length': 24 * pi - 24 * (pi / 3) + 40, 'chains': 1}),
    case('line_on_steps', 'A line above two steps: a piece on each and lines on the upright faces between.',
         [BLOCK, [1, 20, 30, 20, 0, -15, 10]], [[1, -30, -3, 60, 30, 5, 60]], [0, 0, -1]),
    case('line_on_cylinder', 'A line across a lying cylinder: an ellipse where the plane of the line cuts it.',
         [[2, 10, 10, 40, -20, 0, 0, *X]], [[1, -10, -8, 30, 10, 8, 30]], DOWN),
    case('circle_on_cylinder', 'A circle on a lying cylinder: the curve in which two cylinders cross.',
         [[2, 10, 10, 40, -20, 0, 0, *X]], [circle(4, 0, 0, 30)], DOWN),
    case('circle_beside_cylinder', 'A circle that only half meets the cylinder.', [[2, 10, 10, 40, -20, 0, 0, *X]],
         [circle(4, 0, 9, 30)], DOWN),
    case('circle_on_ball', 'A circle about the axis of a ball: two circles.', [[3, 10, 0, 0, 0]], [circle(4, 0, 0, 30)],
         DOWN, formula=lambda p: {'length': 16 * pi, 'centre': [0, 0, 0], 'chains': 2}),
    case('line_on_cone', 'A line above a cone, beside its axis: hyperbola and bottom.', [[2, 12, 4, 20, 0, 0, 0, *Z]],
         [[1, -20, 3, 40, 20, 3, 40]], DOWN),
    case('line_on_ring', 'A line above a ring: two curves above and two below.', [[4, 20, 5, 0, 0, 0, *Z]],
         [[1, -30, 2, 40, 30, 6, 40]], DOWN),
    case('free_curve_on_block', 'A free curve of space comes flat onto a slanted top.',
         [[6, 30, -10, -20, -15, 20, -15, 20, 15, -20, 15]],
         [[3, -10, -10, 40, 0, 15, 44, 8, -20, 47, 14, 9, 41]], DOWN),
    case('free_curve_on_cylinder', 'A free curve on a lying cylinder.', [[2, 10, 10, 60, -30, 0, 0, *X]],
         [[3, -14, -7, 30, 0, 12, 34, 8, -16, 37, 14, 6, 31]], [0, 0, 1]),
    case('free_curve_on_vase', 'A free curve on a free surface.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]],
         [[3, 40, -4, 6, 42, 6, 12, 40, -5, 18, 41, 5, 25]], [-1, 0, 0]),
    case('lamp_on_block', 'A circle before a lamp: its shadow on top and bottom, larger and larger.', [BLOCK],
         [circle(3, 0, 0, 40)], [0, 0, 50], True,
         formula=lambda p: {'length': 2 * pi * 9 + 2 * pi * 15, 'centre': [0, 0, 20 * 9 / 24], 'chains': 2}),
    case('lamp_on_ball', 'A circle before a lamp that stands on its axis: two circles on the ball.', [[3, 10, 0, 0, 0]],
         [circle(4, 0, 0, 14)], [0, 0, 30], True),
    case('lamp_on_cylinder', 'A line before a lamp beside a cylinder: a part of an ellipse.',
         [[2, 10, 10, 40, 0, 0, -20, *Z]], [[1, 20, -3, -2, 20, 3, 4]], [30, 0, 0], True),
    case('lamp_and_free_curve', 'A free curve before a lamp, on a ball.', [[3, 10, 0, 0, 0]],
         [[3, 3, -3, 16, 1, 4, 17, -2, -5, 18, -3, 2, 16]], [1, 0, 30], True),
    case('lamp_in_a_tube', 'A circle around a lamp in its own plane, inside a tube: a circle on each wall.',
         [[2, 15, 15, 40, 0, 0, -20, *Z], [-2, 10, 10, 60, 0, 0, -30, *Z]], [circle(5, 0, 0, 3)], [0, 0, 3], True,
         formula=lambda p: {'length': 50 * pi, 'centre': [0, 0, 3], 'chains': 2}),
    case('lamp_in_a_box', 'Three quarters of a circle around a lamp in its own plane, inside a square frame: a part '
         'of a square on each wall.',
         [[1, 40, 40, 20, -20, -20, -10], [-1, 24, 24, 40, -12, -12, -20]], [circle(5, 0, 0, 2, start=0, end=270)],
         [0, 0, 2], True, formula=lambda p: {'length': 6 * 12 + 6 * 20, 'chains': 2}),
    case('lamp_beside_the_middle', 'The same tube with the lamp and the circle at other places, and the circle aslant.',
         [[2, 15, 15, 40, 0, 0, -20, *Z], [-2, 10, 10, 60, 0, 0, -30, *Z]], [circle(5, 1, 2, 0, [0.6, 0, 0.8], [0.8, 0, -0.6])],
         [2.6, 0, -1.2], True),
    case('beside', 'A curve that flies past the body leaves nothing.', [BLOCK], [circle(3, 60, 0, 40)], DOWN),
    case('tiny_on_huge', 'A circle of 0.1 mm on a plate of a metre.', [[1, 1000, 1000, 10, 0, 0, 0]],
         [circle(0.05, 500, 500, 40)], DOWN,
         formula=lambda p: {'length': 0.2 * pi, 'centre': [500, 500, 5], 'chains': 2}),
    case('far_away', 'Ten metres from the origin.', [[1, 40, 30, 20, 10000, 10000, 0]],
         [circle(6, 10020, 10015, 40)], DOWN,
         formula=lambda p: {'length': 24 * pi, 'centre': [10020, 10015, 10], 'chains': 2}),
]
