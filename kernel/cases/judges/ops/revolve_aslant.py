# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: an outline whose plane does not hold the axis.

The plane of the outline has the origin `at` and the directions `x` and `y`. It turns about the y axis of space, from x
towards -z, from the first of `angles` to the second.
"""
import os
import sys
from math import cos, radians, sin

import numpy as np

sys.path.append(os.path.dirname(__file__))

from judge import Case  # noqa: E402
from occt import Refused, revolve  # noqa: E402
from revolve_outline import ARC, BEZIER, LINE, OVAL, ROUGH, WHY_ROUGH, area, path, polygon, samples, wire  # noqa: E402


def placed(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert, BRepBuilderAPI_Transform
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
    from occt import turned as turn
    n = np.cross(p.x, p.y)
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(gp_Pnt(*map(float, p.at)), gp_Dir(*map(float, n)), gp_Dir(*map(float, p.x))),
                             gp_Ax3())
    face = (wire if hasattr(p, 'sheet') else area)(p.outline)
    face = BRepBuilderAPI_Transform(face, change, True).Shape()
    low, high = p.angles
    shape = BRepBuilderAPI_NurbsConvert(revolve(face, high - low, axis=(0, 1, 0)), True).Shape()
    return turn(shape, low, axis=(0, 1, 0)) if low else shape


def crossing(p):
    raise Refused('the body would run through itself')


def moments(p):
    """Along the outline: a small piece of the area, dA, sweeps n . (axis x place) dA for each radian. Gauss' rule takes
    the sum over the area (Green) and over the turn."""
    x, y, at = (np.array(v, dtype=float) for v in (p.x, p.y, p.at))
    n = np.cross(x, y)
    low, high = (radians(a) for a in p.angles)
    spots, swept = [], []
    nodes, weights = np.polynomial.legendre.leggauss(8)
    for piece in p.outline:
        for q, d in samples(piece):
            # Green: the integral over the area is that of the inner integral along x over dy.
            for t, w in zip(nodes, weights):
                spot = at + x * q[0] * (t + 1) / 2 + y * q[1]
                spots.append(spot)
                swept.append(n @ np.cross([0, 1, 0], spot) * w * q[0] / 2 * d[1])
    spots, swept = np.array(spots), np.array(swept)
    volume, first, second = 0, np.zeros(3), np.zeros((3, 3))
    nodes, weights = np.polynomial.legendre.leggauss(40)
    for t, w in zip(low + (high - low) * (nodes + 1) / 2, weights * (high - low) / 2):
        turned = spots @ np.array([[cos(t), 0, -sin(t)], [0, 1, 0], [sin(t), 0, cos(t)]])
        volume += w * swept.sum()
        first += w * swept @ turned
        second += w * turned.T @ (turned * swept[:, None])
    centre = first / volume
    second = (second / volume - np.outer(centre, centre)) * abs(volume)
    i = np.trace(second) * np.eye(3) - second
    return {'volume': abs(volume), 'centre': list(centre),
            'inertia': [i[0, 0], i[1, 1], i[2, 2], i[0, 1], i[1, 2], i[2, 0]]}


def skin(p):
    """The area without ends: each piece of the outline sweeps its length square to the way."""
    x, y, at = (np.array(v, dtype=float) for v in (p.x, p.y, p.at))
    way = [np.linalg.norm(np.cross(x * d[0] + y * d[1], np.cross([0, 1, 0], at + x * q[0] + y * q[1])))
           for piece in p.outline for q, d in samples(piece)]
    return {'area': sum(way) * radians(p.angles[1] - p.angles[0])}


BLOCK = polygon((0, 0), (4, 0), (4, 3), (0, 3))
LEAN = [cos(radians(30)), 0, sin(radians(30))]


def case(name, why, outline, at, x, y, angles, **more):
    return Case(name, why, dict(outline=outline, at=at, x=x, y=y, angles=angles), **{**dict(
        occt=placed, scad=None, no_scad='it turns only outlines in a plane that holds the axis', formula=moments),
        **more})


CASES = [
    case('beside', 'A plane parallel to the axis, 3 mm beside it: the upright lines leave cylinders.',
         BLOCK, [5, 0, 3], [1, 0, 0], [0, 1, 0], [0, 100]),
    case('beside_slanted', 'A slanted line beside the axis leaves a hyperboloid.',
         polygon((0, 0), (5, 1), (3, 5)), [4, -2, 5], [1, 0, 0], [0, 1, 0], [0, 80]),
    case('turned_plane', 'A plane turned about an upright line: beside the axis, seen under 30 degrees.',
         BLOCK, [6, 0, 0], LEAN, [0, 1, 0], [-20, 60]),
    case('leaning_plane', 'A plane that leans over: every point has its own height and radius.',
         BLOCK, [6, 0, 1], [1, 0, 0], [0, cos(radians(25)), sin(radians(25))], [0, 90]),
    case('leaning_disc', 'A circle in a plane that leans: a bent tube with a round section only there.',
         [[ARC, 0, 0, 2, 0, 360]], [8, 0, 0], [1, 0, 0], [0, cos(radians(40)), sin(radians(40))], [0, 120]),
    case('oval', 'An ellipse in a plane beside the axis.', [[OVAL, 0, 0, 3, 1.5, 20, 0, 360]], [7, 1, 2], [1, 0, 0],
         [0, 1, 0], [0, 75]),
    case('spline', 'A spline in a leaning plane.',
         [[LINE, 0, 0, 5, 0], [BEZIER, 5, 0, 6, 4, 2, 2, 0, 5], [LINE, 0, 5, 0, 0]],
         [5, 0, 1], [1, 0, 0], [0, cos(radians(15)), sin(radians(15))], [0, 60]),
    case('three_quarters', 'More than half a turn.', BLOCK, [6, 0, 2], LEAN, [0, 1, 0], [0, 270],
         wider={'inertia': 2e-4}, wider_why='OpenCascade integrates long turned faces roughly. The formula is exact'),
    case('full', 'A full turn: the ends are gone.', BLOCK, [5, 0, 3], [1, 0, 0], [0, 1, 0], [0, 360],
         wider=ROUGH, wider_why=WHY_ROUGH),
    case('small_and_far', 'An outline of 1 mm, 200 mm away from the axis.',
         polygon((0, 0), (1, 0), (1, 1), (0, 1)), [200, 0, 50], [1, 0, 0], [0, 1, 0], [0, 30]),
    Case('surface', 'An open bent line beside the axis: a hyperboloid and a flat ring, without ends.',
         dict(outline=path((0, 0), (4, 5), (7, 5)), at=[5, 0, 3], x=[1, 0, 0], y=[0, 1, 0], angles=[0, 100], sheet=1),
         occt=placed, scad=None, no_scad='it makes only solids', formula=skin),
    Case('surface_of_an_arc', 'An open arc in a leaning plane.',
         dict(outline=[[ARC, 0, 0, 3, -60, 80]], at=[7, 0, 1], x=[1, 0, 0],
              y=[0, cos(radians(35)), sin(radians(35))], angles=[-30, 45], sheet=1),
         occt=placed, scad=None, no_scad='it makes only solids', formula=skin),
    case('over_the_axis', 'The outline reaches over the line above which the axis stands.', BLOCK, [-2, 0, 3],
         [1, 0, 0], [0, 1, 0], [0, 50], occt=crossing, no_scad=None, formula=None, refused=True),
    case('no_line', 'The axis stands square to the plane.', BLOCK, [5, 2, 0], [1, 0, 0], [0, 0, 1], [0, 50],
         occt=crossing, no_scad=None, formula=None, refused=True),
]
