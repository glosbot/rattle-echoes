# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Section curve: where a plane, a cylinder or a ball without an end meets a body, as curves in space."""
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
from OCP.Geom import Geom_CylindricalSurface, Geom_Plane, Geom_SphericalSurface
from OCP.gp import gp_Ax3
from sections_parts import EMPTY, SCAD, body, measured

X, Z = [1, 0, 0], [0, 0, 1]
MAKE = {'plane': lambda at, r: Geom_Plane(at), 'cylinder': Geom_CylindricalSurface, 'ball': Geom_SphericalSurface}


def cross(p):
    surface = MAKE[p.surface](gp_Ax3(occt.frame(p.origin, p.up)), float(p.radius))
    search = BRepAlgoAPI_Section(body(p.parts), surface, False)
    search.Approximation(True)
    search.Build()
    return measured(occt.done(search, 'section'))


def case(name, why, parts, surface, origin, up=Z, radius=0, **more):
    given = dict(parts=parts, surface=surface, origin=origin, up=up, radius=radius)
    # The border of the flat cut, as the side of a plate of 1 mm
    code = SCAD + '''linear_extrude(1) projection(cut = true)
        into(origin, up, cross(up, abs(up[0]) < abs(up[2]) ? [1, 0, 0] : [0, 0, 1])) made(parts);'''
    if surface == 'plane' and 'no_scad' not in more:
        more.update(scad=code, scad_is=lambda m: {'length': m.area - 2 * m.volume})
    elif surface != 'plane':
        more['no_scad'] = 'OpenSCAD has no curves on a round face'
    return Case(name, why, given, occt=cross, **more)


CASES = [
    case('plane_block', 'A plane through a block, aslant.', [[1, 40, 30, 20, 0, 0, 0]], 'plane', [20, 15, 10], [0, 1, 2]),
    case('plane_drilled', 'A plane through a drilled block: an outer line and a circle.',
         [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]], 'plane', [0, 0, 7],
         formula=lambda p: {'length': 140 + 12 * pi, 'chains': 2}),
    case('plane_cylinder', 'A plane along a cylinder: straight lines.', [[2, 10, 10, 30, 0, 0, 0, *Z]], 'plane',
         [5, 0, 0], X,
         no_scad='a plane along the axis meets its facets at other places for each number of them', formula=lambda p: {'length': 60 + 4 * sqrt(75), 'centre': [5, 0, 15], 'chains': 1}),
    case('plane_ring', 'A plane that leans, through a ring.', [[4, 20, 5, 0, 0, 0, *Z]], 'plane', [0, 1, 0], [1, 0, 5]),
    case('plane_vase', 'A plane through a body turned from a free curve.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], 'plane',
         [0, 0, 12], [0, 1, 2]),
    case('cylinder_block', 'A cylinder without ends through a block.', [[1, 40, 30, 20, 0, 0, 0]], 'cylinder',
         [20, 15, 0], [0, 0, 1], 9, formula=lambda p: {'length': 36 * pi, 'centre': [20, 15, 10], 'chains': 2}),
    case('cylinder_corner', 'A cylinder around an upright edge of a block: two arcs and two lines.',
         [[1, 40, 30, 20, 0, 0, 0]], 'cylinder', [0, 0, 0], Z, 9,
         formula=lambda p: {'length': 9 * pi + 40, 'chains': 1}),
    case('cylinder_cone', 'A slanted cylinder without ends through a cone.', [[2, 14, 4, 30, 0, 0, 0, *Z]], 'cylinder',
         [0, 1, 15], [3, 0, 1], 3),
    case('ball_block', 'A ball around a corner of a block: three quarter circles.', [[1, 40, 30, 20, 0, 0, 0]], 'ball',
         [0, 0, 0], Z, 12, formula=lambda p: {'length': 18 * pi, 'centre': [16 / pi] * 3, 'chains': 1}),
    case('ball_ring', 'A ball around a place on a ring.', [[4, 20, 5, 0, 0, 0, *Z]], 'ball', [20, 0, 0], Z, 9),
    case('ball_oval', 'A ball and a cylinder over an ellipse.', [[5, 12, 8, 40, 0, 0, -20]], 'ball', [10, 3, 2], Z, 7),
    case('plane_beside', 'A plane beside the body: nothing.', [[3, 10, 0, 0, 0]], 'plane', [0, 0, 11], no_scad=EMPTY),
]
