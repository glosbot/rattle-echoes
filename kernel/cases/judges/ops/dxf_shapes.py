# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shapes and formulas for the DXF cases: not a set of cases, it has none.

Curves are built with OpenCascade from the numbers of the cases, areas are worked out by hand.
"""
import math

import numpy as np
from occt import MISSING, extrude

CASES = []

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.Geom import Geom_BSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt


def point(q, z=0.0):
    return gp_Pnt(float(q[0]), float(q[1]), float(z))


def edge_line(a, b):
    return BRepBuilderAPI_MakeEdge(point(a), point(b)).Edge()


def poly(points):
    """The sides of a closed polygon."""
    return [edge_line(a, b) for a, b in zip(points, list(points[1:]) + [points[0]])]


def arc3(a, m, b):
    """The arc from a through m to b."""
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(point(a), point(m), point(b)).Value()).Edge()


def arc(c, r, a0, a1):
    """Counter-clockwise from the angle a0 to a1, in degrees."""
    at = [(c[0] + r * math.cos(math.radians(t)), c[1] + r * math.sin(math.radians(t))) for t in (a0, (a0 + a1) / 2, a1)]
    return arc3(*at)


def axes(c, x):
    return gp_Ax2(point(c), gp_Dir(0, 0, 1), gp_Dir(float(x[0]), float(x[1]), 0))


def circle(c, r):
    return BRepBuilderAPI_MakeEdge(gp_Circ(axes(c, (1, 0)), float(r))).Edge()


def ell_arc(c, major, ratio, t0=0.0, t1=None):
    """Counter-clockwise on the ellipse with the axis `major`, `ratio` as long across, between two parameters."""
    a = math.hypot(*major)
    e = gp_Elips(axes(c, major), a, a * ratio)
    if t1 is None:
        return BRepBuilderAPI_MakeEdge(e).Edge()
    return BRepBuilderAPI_MakeEdge(e, float(t0), float(t1)).Edge()


def spline(poles, knots, degree=3, weights=None):
    """A spline of the numbers: `knots` with each one as often as it counts."""
    values = sorted(set(knots))
    mults = [knots.count(k) for k in values]
    p = TColgp_Array1OfPnt(1, len(poles))
    for i, q in enumerate(poles):
        p.SetValue(i + 1, point(q))
    k = TColStd_Array1OfReal(1, len(values))
    m = TColStd_Array1OfInteger(1, len(values))
    for i, (value, count) in enumerate(zip(values, mults)):
        k.SetValue(i + 1, float(value))
        m.SetValue(i + 1, count)
    if weights is None:
        curve = Geom_BSplineCurve(p, k, m, degree)
    else:
        w = TColStd_Array1OfReal(1, len(weights))
        for i, value in enumerate(weights):
            w.SetValue(i + 1, float(value))
        curve = Geom_BSplineCurve(p, w, k, m, degree)
    return BRepBuilderAPI_MakeEdge(curve).Edge()


def face(edges):
    """The flat face inside of one closed row of edges."""
    wire = BRepBuilderAPI_MakeWire()
    for e in edges:
        wire.Add(e)
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def plate(edges, h):
    return extrude(face(edges), h)


def turned_point(q, degrees, at):
    """A point turned around the origin and moved to `at`."""
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return [at[0] + c * q[0] - s * q[1], at[1] + s * q[0] + c * q[1]]


def polygon_area(points):
    return abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1]))) / 2


def segment(r, turn):
    """The area between an arc of this angle and its chord."""
    return r * r / 2 * (turn - math.sin(turn))


def bulge_middle(a, b, bulge):
    """The point in the middle of an arc: the bulge is the tangent of a quarter of its angle, above 0 counter-clockwise,
    so that the arc lies to the right of the way from a to b."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    return [(a[0] + b[0]) / 2 + dy * bulge / 2, (a[1] + b[1]) / 2 - dx * bulge / 2]


def bulged(corners):
    """The edges of a closed polyline of rows x, y, bulge."""
    out = []
    for (x, y, bulge), (u, v, _b) in zip(corners, corners[1:] + corners[:1]):
        out.append(arc3((x, y), bulge_middle((x, y), (u, v), bulge), (u, v)) if bulge else edge_line((x, y), (u, v)))
    return out


def area_of_bulges(corners):
    """Of a polyline that is walked counter-clockwise: the polygon, and each arc with its chord."""
    area = polygon_area([row[:2] for row in corners])
    for (x, y, bulge), (u, v, _b) in zip(corners, corners[1:] + corners[:1]):
        if bulge:
            chord = math.hypot(u - x, v - y)
            r = chord * (1 + bulge * bulge) / (4 * abs(bulge))
            area += math.copysign(segment(r, 4 * math.atan(abs(bulge))), bulge)
    return area


def de_boor(poles, knots, degree, t):
    """The point and the first derivative of a spline that is no rational one."""
    points = np.array(poles, dtype=float)
    def value(points, knots, degree, t):
        k = max(i for i in range(degree, len(knots) - degree - 1) if knots[i] <= t)
        d = [points[j + k - degree].copy() for j in range(degree + 1)]
        for r in range(1, degree + 1):
            for j in range(degree, r - 1, -1):
                i = j + k - degree
                a = (t - knots[i]) / (knots[i + degree - r + 1] - knots[i])
                d[j] = (1 - a) * d[j - 1] + a * d[j]
        return d[degree]
    lower = [degree * (points[i + 1] - points[i]) / (knots[i + degree + 1] - knots[i + 1])
             for i in range(len(points) - 1)]
    return value(points, knots, degree, t), value(np.array(lower), knots[1:-1], degree - 1, t)


def area_of_spline(poles, knots, degree=3):
    """Between a spline and the line from its end back to its start. Gauss with 6 places is exact for these pieces."""
    where, weight = np.polynomial.legendre.leggauss(6)
    total = 0.0
    spans = sorted(set(knots))
    for a, b in zip(spans, spans[1:]):
        for x, w in zip(where, weight):
            p, d = de_boor(poles, knots, degree, (a + b) / 2 + (b - a) / 2 * x)
            total += w * (b - a) / 2 * (p[0] * d[1] - p[1] * d[0])
    first, last = poles[0], poles[-1]
    total += last[0] * first[1] - last[1] * first[0]
    return abs(total) / 2
