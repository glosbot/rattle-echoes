# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Helping planes beside a plane, turned around a line, through three points and across a path."""
from math import cos, radians, sin
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import occt  # noqa: E402
from helpers_planes import NO_SCAD, dirn, of_plane, of_pln, pnt, rot, unit, v  # noqa: E402
from judge import Case  # noqa: E402
from OCP.BRepAdaptor import BRepAdaptor_CompCurve  # noqa: E402
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire  # noqa: E402
from OCP.gce import gce_MakePln  # noqa: E402
from OCP.GCPnts import GCPnts_AbscissaPoint  # noqa: E402
from OCP.gp import gp_Ax1, gp_Ax2, gp_Circ, gp_Dir, gp_Pln, gp_Pnt, gp_Trsf, gp_Vec  # noqa: E402


def pln(p):
    return gp_Pln(pnt(p.plane[:3]), dirn(p.plane[3:]))


def beside(name, why, plane, distance):
    def occ(p):
        found = pln(p)
        found.Translate(gp_Vec(found.Axis().Direction()).Multiplied(p.distance))
        return of_pln(found)
    return Case(name, why, dict(what='beside', plane=plane, distance=distance), occt=occ, no_scad=NO_SCAD,
                formula=lambda p: of_plane(v(p.plane[:3]) + unit(v(p.plane[3:])) * p.distance, p.plane[3:]))


def around(name, why, plane, axis, angle):
    def occ(p):
        turn = gp_Trsf()
        turn.SetRotation(gp_Ax1(pnt(p.axis[:3]), dirn(p.axis[3:])), radians(p.angle))
        return of_pln(pln(p).Transformed(turn))

    def by_hand(p):
        turn, origin = rot(p.angle, p.axis[3:]), v(p.axis[:3])
        return of_plane(origin + turn(v(p.plane[:3]) - origin), turn(p.plane[3:]))
    return Case(name, why, dict(what='turned', plane=plane, axis=axis, angle=angle), occt=occ, no_scad=NO_SCAD,
                formula=by_hand)


def through(name, why, points, refused=False):
    def occ(p):
        found = gce_MakePln(*[pnt(q) for q in p.points])
        if not found.IsDone():
            raise occt.Refused('three points on one line settle no plane')
        return of_pln(found.Value())
    given = dict(what='through', points=points)
    if refused:
        return Case(name, why, given, occt=occ, refused=True)
    return Case(name, why, given, occt=occ, no_scad=NO_SCAD,
                formula=lambda p: of_plane(p.points[0], np.cross(v(p.points[1]) - v(p.points[0]),
                                                                 v(p.points[2]) - v(p.points[0]))))


# A path: `first` along x from the origin, then a bend of `radius` by `bend` degrees towards z

def across(name, why, distance, bend=60.0):
    def occ(p):
        turn = radians(p.bend)
        circle = gp_Circ(gp_Ax2(gp_Pnt(p.first, 0, p.radius), gp_Dir(0, -1, 0), gp_Dir(0, 0, -1)), p.radius)
        edges = [BRepBuilderAPI_MakeEdge(gp_Pnt(0, 0, 0), gp_Pnt(p.first, 0, 0)).Edge(),
                 BRepBuilderAPI_MakeEdge(circle, 0.0, turn).Edge()]
        curve = BRepAdaptor_CompCurve(BRepBuilderAPI_MakeWire(*edges).Wire())
        at, way = gp_Pnt(), gp_Vec()
        curve.D1(GCPnts_AbscissaPoint(curve, p.distance, curve.FirstParameter()).Parameter(), at, way)
        return of_pln(gp_Pln(at, gp_Dir(way)))

    def by_hand(p):
        a = max(p.distance - p.first, 0.0) / p.radius
        at = [min(p.distance, p.first) + p.radius * sin(a), 0, p.radius * (1 - cos(a))]
        return of_plane(at, [cos(a), 0, sin(a)])
    return Case(name, why, dict(what='across', first=30.0, radius=40.0, bend=bend, distance=distance), occt=occ,
                no_scad=NO_SCAD, formula=by_hand)


CASES = [
    beside('beside_level', 'A plane over a level one.', [1, 2, 3, 0, 0, 1], 7.5),
    beside('beside_aslant_below', 'A plane behind an aslant one, 5 m away.', [5000, -300, 40, 1, 2, -2], -12.25),
    around('turned_quarter', 'A plane turned by 90 degrees around the x axis.', [0, 0, 5, 0, 0, 1],
           [0, 2, 0, 1, 0, 0], 90.0),
    around('turned_aslant', 'A turn of 35 degrees around a slanted line beside the plane.', [4, 5, 6, 1, 1, 3],
           [10, 0, -3, 2, -1, 2], 35.0),
    around('turned_back', 'The same way backwards, 5 m away.', [5004, 5, 6, 1, 1, 3], [5010, 0, -3, 2, -1, 2], -125.0),
    through('through_axes', 'A point on each axis.', [[10, 0, 0], [0, 20, 0], [0, 0, 30]]),
    through('through_far', 'Three near points 5 m away.', [[5000, 5000, 0], [5001, 5000, 0.5], [5000, 5003, 0.25]]),
    through('through_a_line', 'Three points on one line.', [[0, 0, 0], [1, 2, 3], [3, 6, 9]], refused=True),
    across('across_line', 'On the straight piece of the path.', 12.0),
    across('across_joint', 'Where the line becomes the bend.', 30.0),
    across('across_bend', 'In the bend.', 30.0 + 40.0 * 0.5),
]
