# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Section view: the flat areas with holes that a plane cuts out of a body."""
import os
import sys
from math import log, pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.gp import gp_Pln
from sections_parts import EMPTY, SCAD, body, faceted, flat, plate, sheets, size

X, Z = [1, 0, 0], [0, 0, 1]
HOUSING = [[1, 60, 40, 30, -30, -20, 0], [-1, 52, 32, 26, -26, -16, 4], [2, 9, 9, 30, 0, 0, 4, *Z],
           [-2, 5, 5, 40, 0, 0, -2, *Z], [-2, 4, 4, 80, -40, 0, 20, *X]]
VASE = [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]]


def cut(p):
    far = 5000.0
    pln = gp_Pln(occt.frame(p.origin, p.up, p.along).Location(), occt.frame(p.origin, p.up).Direction())
    sheet = BRepBuilderAPI_MakeFace(pln, -far, far, -far, far).Face()
    return sheets(flat(occt.common(sheet, body(p.parts)), p.origin, p.up, p.along))


SECTION = SCAD + '''linear_extrude(1) projection(cut = true) into(origin, up, along) made(parts);'''


def hyperbola(r):
    """The integral of 4 sqrt(r² - 9)."""
    root = sqrt(r * r - 9)
    return 2 * (r * root - 9 * log(r + root))


def case(name, why, parts, origin, up, along, **more):
    more.setdefault('scad', SECTION)
    means = more.pop('means', plate if all(abs(part[0]) in (1, 6) for part in parts) else faceted)
    return Case(name, why, dict(parts=parts, origin=origin, up=up, along=along), occt=cut, scad_is=means, **more)


CASES = [
    case('block', 'A block cut level: a rectangle.', [[1, 40, 30, 20, 0, 0, 0]], [0, 0, 7], Z, X,
         formula=lambda p: {'area': 1200, 'border': 140, 'centre': [20, 15, 0]}),
    case('block_through_corner_region', 'A cube cut square to its long diagonal through the middle: a regular hexagon.',
         [[1, 20, 20, 20, 0, 0, 0]], [10, 10, 10], [1, 1, 1], [1, -1, 0],
         formula=lambda p: {'area': 3 * sqrt(3) / 2 * 200, 'border': 6 * sqrt(200)}),
    case('housing_upright', 'A housing with a post, a bore and a cross hole, cut along its axis: areas inside of areas.',
         HOUSING, [0, 0.5, 0], [0, -1, 0], X, fn=(96, 192, 384)),
    case('housing_level', 'The same level through the cross hole: arcs and lines in one border.',
         HOUSING, [0, 0, 21], Z, X, fn=(96, 192, 384)),
    case('cylinder_aslant', 'A cylinder cut aslant: a whole ellipse.', [[2, 10, 10, 60, 0, 0, -30, *Z]],
         [0, 0, 3], [0, 1, 2], X,
         formula=lambda p: {'area': pi * 100 * sqrt(5) / 2, 'centre': [0, 0, 0]}),
    case('cone_parabola', 'A cone cut along one of its lines: a parabola and the line on the bottom.',
         [[2, 10, 0, 10, 0, 0, 0, *Z]], [5, 0, 0], [1, 0, 1], [0, 1, 0],
         # A parabola covers two thirds of the box around it: 2 sqrt(75) wide and 7.5 sqrt(2) high
         formula=lambda p: {'area': 2 / 3 * 2 * sqrt(75) * 7.5 * sqrt(2)}),
    case('cone_hyperbola', 'A cone cut beside its axis: a hyperbola.', [[2, 12, 0, 24, 0, 0, 0, *Z]],
         [0, 3, 0], [0, -1, 0], X, means=size, formula=lambda p: {'area': hyperbola(12) - hyperbola(3)}),
    case('ball', 'A ball beside its middle: a circle.', [[3, 10, 1, 2, 3]], [1, 2, 9], [1, 2, 3], [3, 0, -1],
         formula=lambda p: {'area': pi * (100 - (6 * 3) ** 2 / 14), 'border': 2 * pi * sqrt(100 - 324 / 14)}),
    case('ring_across', 'A ring cut through its axis: two circles.', [[4, 20, 5, 0, 0, 0, *Z]], [0, 0, 0], [0, 1, 0], X,
         formula=lambda p: {'area': 50 * pi, 'border': 20 * pi, 'areas': 2, 'holes': 0}),
    case('ring_aslant', 'A ring cut by a plane that leans: a curve without a name.', [[4, 20, 5, 0, 0, 0, *Z]],
         [2, 0, 1], [1, 0, 6], [0, 1, 0]),
    case('ring_level', 'A ring cut level above its middle: an area with a hole.', [[4, 20, 5, 0, 0, 0, *Z]],
         [0, 0, 2.5], Z, X, formula=lambda p: {'area': pi * 80 * sqrt(25 - 2.5 ** 2), 'areas': 1, 'holes': 1}),
    case('ring_just_below_top', 'A ring cut just below its top: a very thin band.', [[4, 20, 5, 0, 0, 0, *Z]],
         [0, 0, 4.999], Z, X, no_scad='a strip of 0.2 mm needs far more facets than it can take', scad=None,
         formula=lambda p: {'area': pi * 4 * 20 * sqrt(25 - 4.999 ** 2)}),
    case('oval_cylinder', 'A cylinder over an ellipse cut aslant: a spline surface whose cut is an ellipse.',
         [[5, 10, 6, 40, 0, 0, -20]], [0, 0, 1], [1, 0, 3], [0, 1, 0],
         formula=lambda p: {'area': pi * 60 * sqrt(10) / 3}),
    case('free_profile_aslant', 'A free profile cut aslant.', [[7, 40, -20, 12, -3, 16, 18, -8, 22, -12, 0]],
         [0, 0, 2], [1, 1, 4], X),
    case('vase_upright', 'A body turned from a free curve, cut beside its axis.', VASE, [0, 4, 0], [0, -1, 0], X,
         scad=None, no_scad='a plane beside the axis meets its facets at other places for each number of them'),
    case('vase_through_axis', 'The same cut through its axis: the curve itself.', VASE, [0, 0, 0], [0, -1, 0], X),
    case('vase_aslant', 'The same cut aslant.', VASE, [0, 0, 14], [1, 0, 3], [0, 1, 0]),
    case('above', 'A plane that passes above the body cuts nothing.', [[1, 40, 30, 20, 0, 0, 0]], [0, 0, 21], Z, X,
         scad=None, no_scad=EMPTY),
    case('far_away', 'A drilled block ten metres from the origin: digits must not get lost.',
         [[1, 40, 30, 20, 10000, -10000, 5000], [-2, 6, 6, 30, 10020, -9985, 4995, *Z]], [10000, -10000, 5011], Z, X,
         formula=lambda p: {'area': 1200 - 36 * pi, 'border': 140 + 12 * pi, 'centre': [20, 15, 0]}),
    case('tiny_hole_in_huge_plate', 'A hole of 0.02 mm in a plate of two metres: it must not be lost.',
         [[1, 2000, 1000, 10, 0, 0, 0], [-2, 0.01, 0.01, 20, 700, 300, -5, *Z]], [0, 0, 5], Z, X,
         no_scad='with facets the hole is right, but its share of the area is below what the limit sees', scad=None,
         formula=lambda p: {'area': 2e6 - pi * 1e-4, 'border': 6000 + 0.02 * pi, 'holes': 1}),
]
