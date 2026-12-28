# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Section curve: the curves in which two bodies cross."""
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
from sections_parts import body, measured

X, Y, Z = [1, 0, 0], [0, 1, 0], [0, 0, 1]
WHY = 'OpenSCAD has no curves where bodies cross'


def cross(p):
    search = BRepAlgoAPI_Section(body(p.one), body(p.two), False)
    search.Approximation(True)
    search.ComputePCurveOn1(False)
    search.Build()
    return measured(occt.done(search, 'section'))


def case(name, why, one, two, **more):
    return Case(name, why, dict(one=one, two=two), occt=cross, no_scad=WHY, **more)


def ring(length, at, **more):
    return lambda p: {'length': length, 'centre': at, **more}


CASES = [
    case('blocks', 'Two blocks that overlap at a corner: six lines around.', [[1, 20, 20, 20, 0, 0, 0]],
         [[1, 20, 20, 20, 10, 12, 14]], formula=lambda p: {'length': 2 * (10 + 8 + 6), 'chains': 1}),
    case('post_through_plate', 'A post right through a plate: two circles.', [[1, 40, 30, 10, 0, 0, 0]],
         [[2, 6, 6, 30, 20, 15, -10, *Z]], formula=ring(24 * pi, [20, 15, 5], chains=2)),
    case('post_aslant', 'A slanted post through a plate: two ellipses.', [[1, 80, 60, 10, -40, -30, 0]],
         [[2, 6, 6, 60, -15, 0, -25, 1, 0, 2]]),
    case('two_cylinders', 'A thin cylinder across a thick one: two curves of degree four.',
         [[2, 10, 10, 40, 0, 0, -20, *Z]], [[2, 6, 6, 40, -20, 0, 0, *X]]),
    case('equal_cylinders', 'Two equal cylinders that cross at right angles: two ellipses that cross each other.',
         [[2, 10, 10, 40, 0, 0, -20, *Z]], [[2, 10, 10, 40, -20, 0, 0, *X]],
         formula=lambda p: {'centre': [0, 0, 0], 'chains': 1}),
    case('cylinder_and_cone', 'A cylinder across a cone beside its axis.', [[2, 14, 4, 30, 0, 0, 0, *Z]],
         [[2, 3, 3, 40, -20, 2, 12, *X]]),
    case('two_balls', 'Two balls: one circle.', [[3, 10, 0, 0, 0]], [[3, 8, 9, 0, 0]],
         formula=ring(2 * pi * sqrt(100 - (117 / 18) ** 2), [117 / 18, 0, 0], chains=1)),
    case('ball_and_ring', 'A ball that bites into a ring.', [[4, 20, 5, 0, 0, 0, *Z]], [[3, 7, 20, 3, 4]]),
    case('ring_and_block', 'A block that cuts a ring aslant and leaves through its hole.',
         [[4, 20, 5, 0, 0, 0, *Z]], [[1, 60, 18, 6, 4, -9, -2]]),
    case('oval_and_cylinder', 'A cylinder across one over an ellipse: a spline surface.', [[5, 12, 8, 40, 0, 0, -20]],
         [[2, 5, 5, 60, 0, -30, 1, *Y]]),
    case('vase_and_post', 'A post across a body turned from a free curve.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]],
         [[2, 4, 4, 60, -30, 1, 14, *X]]),
    case('free_and_block', 'A free profile and a block.', [[7, 40, -20, 12, -3, 16, 18, -8, 22, -12, 0]],
         [[1, 30, 30, 10, 0, 0, -5]]),
    case('drilled_and_ball', 'A ball over the edge of a bored hole: the curve goes over several faces.',
         [[1, 40, 40, 20, -20, -20, 0], [-2, 6, 6, 30, 0, 0, -5, *Z]], [[3, 9, 5, 1, 19]]),
    case('apart', 'Two bodies that do not touch have no curve in common.', [[1, 10, 10, 10, 0, 0, 0]],
         [[3, 4, 20, 20, 20]]),
    case('one_inside', 'A body wholly inside another one: the skins do not cross.', [[1, 30, 30, 30, 0, 0, 0]],
         [[3, 4, 15, 15, 15]]),
    case('tiny_on_huge', 'A pin of 0.1 mm on a plate of a metre.', [[1, 1000, 1000, 10, 0, 0, 0]],
         [[2, 0.05, 0.05, 1, 500, 500, 9.5, *Z]], formula=ring(0.1 * pi, [500, 500, 10], chains=1)),
    case('far_away', 'Two balls ten metres from the origin.', [[3, 10, 10000, 10000, 0]], [[3, 8, 10009, 10000, 0]],
         formula=ring(2 * pi * sqrt(100 - (117 / 18) ** 2), [10000 + 117 / 18, 10000, 0], chains=1)),
    case('block_on_block', 'A block stands on another one: the border of the area that they share.',
         [[1, 40, 40, 10, 0, 0, 0]], [[1, 10, 12, 10, 5, 6, 10]],
         formula=lambda p: {'length': 44, 'centre': [10, 12, 10], 'chains': 1}),
]
