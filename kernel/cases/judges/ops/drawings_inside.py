# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Views: the area inside of the visible lines is that of the projection of OpenSCAD."""
import os
import sys
from math import asin, pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
from drawings_lines import BLOCK, FRONT, ISO, TOP, X, Y, Z
from judge import Case
from sections_parts import SCAD

AREA = SCAD + 'linear_extrude(1) projection() into([0, 0, 0], up, along) made(parts);'
R = 3 ** 0.5


def case(name, why, parts, look, **more):
    return Case(name, why, dict(parts=parts, up=look[0], along=look[1], eye=0), scad=AREA,
                scad_is=lambda m: {'inside': m.volume}, no_occt='OpenCascade gives lines, not what they enclose', **more)


def hull(big, small, height):
    """Around both rims of a cone in isometric view: two circles and their tangents, pressed together by sqrt(3)."""
    apart = height * sqrt(2)
    a = asin((big - small) / apart)
    round_ = (pi / 2 + a) * big ** 2 + (pi / 2 - a) * small ** 2
    return (round_ + (big + small) * sqrt(apart ** 2 - (big - small) ** 2)) / R


CASES = [
    case('block_iso', 'A block: a hexagon.', [BLOCK], ISO, formula=lambda p: {'inside': (1200 + 800 + 600) / R}),
    case('step_top', 'A step on a plate from above.', [BLOCK, [1, 10, 12, 8, 5, 6, 20]], TOP,
         formula=lambda p: {'inside': 1200}),
    case('cylinder_aslant', 'A cylinder from aslant above.', [[2, 8, 8, 20, 0, 0, 0, *Z]], ISO,
         formula=lambda p: {'inside': 64 * pi / R + 320 * (2 / 3) ** 0.5}),
    case('cone_aslant', 'A blunt cone from aslant.', [[2, 12, 4, 20, 0, 0, 0, *Z]], ISO,
         formula=lambda p: {'inside': hull(12, 4, 20)},
         wider={'inside': 3e-2}, wider_why='the tangents to both rims move from facet to facet, so OpenSCAD comes no nearer'),
    case('ball', 'A ball.', [[3, 10, 1, 2, 3]], ISO, formula=lambda p: {'inside': 100 * pi}),
    case('two_posts', 'Two posts on a plate.',
         [[1, 60, 40, 5, -30, -20, 0], [2, 8, 8, 30, -5, -8, 0, *Z], [2, 8, 8, 40, 5, 8, 0, *Z]], FRONT,
         formula=lambda p: {'inside': 60 * 5 + 16 * 35 + 10 * 25}),
    case('pipe_cross', 'A pipe through a thicker one.', [[2, 10, 10, 40, 0, 0, -20, *Z], [2, 6, 6, 40, -20, 0, 0, *X]],
         ([1, -2, 1], [2, 1, 0])),
    case('free_profile', 'A free profile from aslant.', [[7, 10, -20, 12, -3, 16, 18, -8, 22, -12, 0]], ISO),
    case('wedge', 'A prism over a triangle.', [[6, 12, 0, 0, 0, 30, 4, 11, 22]], ([-1, -3, 2], [3, -1, 0])),
    case('two_blocks', 'A small block before a large one.', [BLOCK, [0], [1, 10, 5, 30, 15, -20, -5]], FRONT,
         formula=lambda p: {'inside': 40 * 20 + 10 * 10}),
    case('ball_behind_block', 'A ball half behind a block.', [BLOCK, [0], [3, 12, 40, 60, 14]], FRONT),
    case('far_away', 'A bored block ten metres away.',
         [[1, 40, 30, 20, 10000, 10000, 0], [-2, 5, 5, 30, 10020, 10015, -5, *Z]], FRONT,
         formula=lambda p: {'inside': 800}),
]
