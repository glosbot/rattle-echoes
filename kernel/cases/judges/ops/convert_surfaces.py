# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A NURBS surface that is a plane, a cylinder, a cone, a ball or a ring, and one that is none of them."""
import os
import sys
from math import radians, sin, tan

import numpy as np
from OCP.Geom import (Geom_BSplineSurface, Geom_ConicalSurface, Geom_CylindricalSurface, Geom_Plane, Geom_RectangularTrimmedSurface,
                      Geom_SphericalSurface, Geom_ToroidalSurface)
from OCP.GeomConvert import GeomConvert, GeomConvert_SurfToAnaSurf
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from convert_curves import named, xyz  # noqa: E402

from judge import Case  # noqa: E402


def flat(knots):
    places = sorted(set(knots))
    values, counts = TColStd_Array1OfReal(1, len(places)), TColStd_Array1OfInteger(1, len(places))
    for k, at in enumerate(places, 1):
        values.SetValue(k, at)
        counts.SetValue(k, knots.count(at))
    return values, counts


def spline(p):
    n, m = len(p.knots_u) - int(p.degrees[0]) - 1, len(p.knots_v) - int(p.degrees[1]) - 1
    points, weights = TColgp_Array2OfPnt(1, n, 1, m), TColStd_Array2OfReal(1, n, 1, m)
    for k, (x, y, z, w) in enumerate(p.points):
        points.SetValue(k // m + 1, k % m + 1, gp_Pnt(x, y, z))
        weights.SetValue(k // m + 1, k % m + 1, w)
    (u, nu), (v, nv) = flat(p.knots_u), flat(p.knots_v)
    return Geom_BSplineSurface(points, weights, u, v, nu, nv, int(p.degrees[0]), int(p.degrees[1]))


def told(s):
    rows = [[*xyz(s.Pole(i, j)), s.Weight(i, j)] for i in range(1, s.NbUPoles() + 1) for j in range(1, s.NbVPoles() + 1)]
    return dict(degrees=[s.UDegree(), s.VDegree()], knots_u=[s.UKnot(k) for k in range(1, s.NbUKnots() + 1) for _ in range(s.UMultiplicity(k))],
                knots_v=[s.VKnot(k) for k in range(1, s.NbVKnots() + 1) for _ in range(s.VMultiplicity(k))], points=rows)


def piece(surface, u, v, degrees=None):
    """The piece as a spline."""
    s = GeomConvert.SurfaceToBSplineSurface_s(Geom_RectangularTrimmedSurface(surface, *u, *v))
    s.SetUNotPeriodic()
    s.SetVNotPeriodic()
    if degrees:
        s.IncreaseDegree(*degrees)
    return told(s)


def named_shape(kind, at, along, **sizes):
    d = np.array(along, float) / np.linalg.norm(along)
    at = np.array(at, float)
    if kind == 1:
        at = d * np.dot(at, d)
    if kind == 2:
        at = at - d * np.dot(at, d)
    axis = {} if kind == 4 else named('along', abs(d))
    return {'kind': kind, **named('at', at), **axis, **sizes}


def judged(p):
    s = spline(p)
    found = GeomConvert_SurfToAnaSurf(s).ConvertToAnalytical(p.within)
    if isinstance(found, Geom_RectangularTrimmedSurface):
        found = found.BasisSurface()
    if found is None or isinstance(found, Geom_BSplineSurface):
        return {'kind': 0}
    at, along = xyz(found.Position().Location()), xyz(found.Position().Direction())
    if isinstance(found, Geom_Plane):
        return named_shape(1, at, along)
    if isinstance(found, Geom_CylindricalSurface):
        return named_shape(2, at, along, radius=found.Radius())
    if isinstance(found, Geom_ConicalSurface):
        return named_shape(3, xyz(found.Apex()), along, half=abs(found.SemiAngle()))
    if isinstance(found, Geom_SphericalSurface):
        return named_shape(4, at, along, radius=found.Radius())
    return named_shape(5, at, along, radius=found.MajorRadius(), second=found.MinorRadius())


def one(name, why, surface, formula, within=1e-6):
    return Case(name, why, dict(surface, within=within), occt=judged, scad=None, no_scad='it knows no splines', formula=lambda p: formula)


def dent(surface, number, by):
    rows = [list(row) for row in surface['points']]
    rows[number] = [*map(float, np.array(rows[number][:3]) + by), rows[number][3]]
    return dict(surface, points=rows)


Z, SLANTED, AT = (0, 0, 1), (2, -1, 2), (5, 0, -3)
WORLD, LEANS = gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(*Z)), gp_Ax3(gp_Pnt(*AT), gp_Dir(*SLANTED), gp_Dir(1, 2, 0))
FAR = gp_Ax3(gp_Pnt(1e4, 2e4, 0), gp_Dir(*Z))
TURN, HALF = (0, radians(360)), radians(20)
cone_tip = np.array(AT) - np.array(SLANTED) / 3 * 12 / tan(HALF)
UNEVEN = dict(degrees=[2, 2], knots_u=[0.0] * 3 + [1.0] * 3, knots_v=[0.0] * 3 + [1.0] * 3,
              points=[[x + 0.3 * y, y - 0.1 * x, 5.0, 1.0] for x in (0, 7, 30) for y in (0, 3, 20)])

CASES = [
    one('plane', 'Points spread unevenly on a plane.', UNEVEN, named_shape(1, [0, 0, 5], Z)),
    one('plane_leaning', 'A leaning plane of degree 3.', piece(Geom_Plane(LEANS), (0, 30), (-4, 9), (3, 3)), named_shape(1, AT, SLANTED)),
    one('cylinder', 'A whole turn.', piece(Geom_CylindricalSurface(WORLD, 8), TURN, (0, 20)), named_shape(2, [0, 0, 0], Z, radius=8)),
    one('cylinder_piece', 'A leaning piece of degree 4 by 3.', piece(Geom_CylindricalSurface(LEANS, 12), (0.3, 1.4), (-4, 9), (4, 3)), named_shape(2, AT, SLANTED, radius=12)),
    one('cylinder_flat', 'Three degrees of a radius of a metre.', piece(Geom_CylindricalSurface(WORLD, 1000), (0, radians(3)), (0, 50)), named_shape(2, [0, 0, 0], Z, radius=1000)),
    one('cylinder_far', 'Ten metres away.', piece(Geom_CylindricalSurface(FAR, 6), TURN, (0, 10)), named_shape(2, [1e4, 2e4, 0], Z, radius=6)),
    one('cone', 'A piece of a leaning cone.', piece(Geom_ConicalSurface(LEANS, HALF, 12), (0, 2), (0, 15)), named_shape(3, cone_tip, SLANTED, half=HALF)),
    one('cone_with_tip', 'A whole turn up to the tip.', piece(Geom_ConicalSurface(WORLD, -HALF, 10), TURN, (0, 10 / sin(HALF))), named_shape(3, [0, 0, 10 / tan(HALF)], Z, half=HALF)),
    one('ball', 'A whole ball.', piece(Geom_SphericalSurface(WORLD, 7), TURN, (radians(-90), radians(90))), named_shape(4, [0, 0, 0], Z, radius=7)),
    one('ball_piece', 'A small piece of a leaning ball.', piece(Geom_SphericalSurface(LEANS, 40), (0, 0.3), (0.2, 0.5)), named_shape(4, AT, Z, radius=40)),
    one('ring', 'A whole ring.', piece(Geom_ToroidalSurface(WORLD, 20, 5), TURN, TURN), named_shape(5, [0, 0, 0], Z, radius=20, second=5)),
    one('ring_piece', 'The kind of face that a rounding leaves.', piece(Geom_ToroidalSurface(LEANS, 20, 5), (0.2, 1.7), (0, radians(90))), named_shape(5, AT, SLANTED, radius=20, second=5)),
    one('saddle', 'A patch of degree 1 with one corner raised.', dict(degrees=[1, 1], knots_u=[0.0, 0.0, 1.0, 1.0], knots_v=[0.0, 0.0, 1.0, 1.0],
        points=[[0, 0, 0, 1.0], [0, 10, 0, 1.0], [10, 0, 0, 1.0], [10, 10, 4, 1.0]]), {'kind': 0}),
    one('dented_plane', 'The middle raised by 0.01 mm.', dent(UNEVEN, 4, [0, 0, 0.04]), {'kind': 0}),
    one('dented_ball', 'One point of a piece of a ball moved by 0.01 mm.', dent(piece(Geom_SphericalSurface(WORLD, 40), (0, 0.5), (0.2, 0.6)), 4, [0.01, 0, 0]), {'kind': 0}),
]
