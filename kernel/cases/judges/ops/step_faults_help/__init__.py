# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Splines and their numbers for the cases of step-faults.

A closed spline is a uniform cubic B-spline over `poles` (periodic), an open one is clamped with uniform inner knots.
The test builds the same curve from the same poles.
"""
from math import pi

import numpy as np

from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell
from OCP.Geom import Geom_BezierCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Vec

from occt import Refused


def pieces(poles, closed):
    """The curve as Bezier pieces of degree 3."""
    p = [np.array(x, dtype=float) for x in poles]
    if closed:
        n = len(p)
        out = []
        for i in range(n):
            a, b, c, d = (p[(i + k - 1) % n] for k in range(4))
            out.append([(a + 4 * b + c) / 6, (2 * b + c) / 3, (b + 2 * c) / 3, (b + 4 * c + d) / 6])
        return out
    return [clamped_piece(p, i) for i in range(len(p) - 3)]


def knots_open(count):
    inner = count - 4
    return [0.0] * 4 + [float(i) for i in range(1, inner + 1)] + [float(inner + 1)] * 4


def clamped_piece(p, i):
    """Piece i of the clamped spline as Bezier points, by knot insertion."""
    knots = knots_open(len(p))
    a, b = knots[i + 3], knots[i + 4]

    def blossom(u, v, w):
        q = [p[i + k] for k in range(4)]
        for r, t in enumerate((u, v, w), 1):
            for k in range(3, r - 1, -1):
                j = i + k
                alpha = (t - knots[j]) / (knots[j + 4 - r] - knots[j])
                q[k] = (1 - alpha) * q[k - 1] + alpha * q[k]
        return q[3]
    return [blossom(a, a, a), blossom(a, a, b), blossom(a, b, b), blossom(b, b, b)]


def gauss(poles, closed, f):
    """The sum of f(point, derivative) dt over all pieces."""
    x, w = np.polynomial.legendre.leggauss(40)
    total = 0.0
    for b in pieces(poles, closed):
        for t, g in zip((x + 1) / 2, w / 2):
            s = 1 - t
            point = b[0] * s ** 3 + b[1] * 3 * s * s * t + b[2] * 3 * s * t * t + b[3] * t ** 3
            way = 3 * ((b[1] - b[0]) * s * s + (b[2] - b[1]) * 2 * s * t + (b[3] - b[2]) * t * t)
            total += g * f(point, way)
    return total


def length(poles, closed):
    return float(gauss(poles, closed, lambda p, d: np.linalg.norm(d)))


def inside_area(poles):
    """The area inside a closed spline in the plane of x and y."""
    return abs(float(gauss(poles, True, lambda p, d: (p[0] * d[1] - p[1] * d[0]) / 2)))


def wire(poles, closed):
    """The same curve for OpenCascade, one Bezier edge for each piece. It integrates a periodic spline roughly (the
    volume of a prism over one came out 0.28 % off), and Bezier pieces to the last digits."""
    maker = BRepBuilderAPI_MakeWire()
    for b in pieces(poles, closed):
        array = TColgp_Array1OfPnt(1, 4)
        for i, q in enumerate(b):
            array.SetValue(i + 1, gp_Pnt(*map(float, q)))
        maker.Add(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(array)).Edge())
    return maker.Wire()


def area_face(poles):
    return BRepBuilderAPI_MakeFace(wire(poles, True), True).Face()


def area_above(poles):
    """The area of the part with y >= 0 inside a closed spline that crosses the line y = 0 twice."""
    total = 0.0
    x, w = np.polynomial.legendre.leggauss(40)
    for b in pieces(poles, True):
        ys = [q[1] for q in b]
        cubic = [-ys[0] + 3 * ys[1] - 3 * ys[2] + ys[3], 3 * ys[0] - 6 * ys[1] + 3 * ys[2], 3 * (ys[1] - ys[0]), ys[0]]
        cuts = [0.0, 1.0] + [float(r.real) for r in np.roots(cubic) if abs(r.imag) < 1e-12 and 0 < r.real < 1]
        cuts.sort()
        for t0, t1 in zip(cuts, cuts[1:]):
            for g, h in zip(x, w):
                t = t0 + (t1 - t0) * (g + 1) / 2
                s = 1 - t
                p = b[0] * s ** 3 + b[1] * 3 * s * s * t + b[2] * 3 * s * t * t + b[3] * t ** 3
                d = 3 * ((b[1] - b[0]) * s * s + (b[2] - b[1]) * 2 * s * t + (b[3] - b[2]) * t * t)
                if np.polyval(cubic, (t0 + t1) / 2) > 0:
                    total += h * (t1 - t0) / 2 * (p[0] * d[1] - p[1] * d[0]) / 2
    return abs(float(total))


def pipe(spine, radius):
    """A solid round wire of the radius along a wire."""
    from OCP.BRepAdaptor import BRepAdaptor_CompCurve
    c = BRepAdaptor_CompCurve(spine)
    at, way = gp_Pnt(), gp_Vec()
    c.D1(c.FirstParameter(), at, way)
    ring = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(at, gp_Dir(way)), float(radius))).Edge()
    maker = BRepOffsetAPI_MakePipeShell(spine)
    maker.SetMode(True)
    maker.SetTolerance(1e-9, 1e-9, 1e-9)
    maker.SetMaxSegments(2000)
    maker.SetMaxDegree(11)
    maker.Add(BRepBuilderAPI_MakeWire(ring).Wire())
    maker.Build()
    if not (maker.IsDone() and maker.MakeSolid()):
        raise Refused('pipe: OpenCascade does not finish')
    return maker.Shape()


# The same in OpenSCAD: a polyhedron of rings. `pt(t)` is the curve, `way(t)` its direction, t from 0 to `last`.
TUBE = '''
function seg(t) = min(floor(t), count - 1);
function bez(b, s) = b[0]*pow(1-s,3) + b[1]*3*s*pow(1-s,2) + b[2]*3*s*s*(1-s) + b[3]*pow(s,3);
function der(b, s) = 3*((b[1]-b[0])*pow(1-s,2) + (b[2]-b[1])*2*s*(1-s) + (b[3]-b[2])*s*s);
function pt(t) = bez(bezier[seg(t)], t - seg(t));
function way(t) = der(bezier[seg(t)], t - seg(t));
function unit(v) = v / norm(v);
'''

RINGS = '''
m = $fn;
up = [0, 0, 1];
function one(t, j) = let(d = unit(way(t)), a = unit(cross(up, d)), b = cross(d, a), f = 360 * j / m)
    pt(t) + r * (cos(f) * a + sin(f) * b);
points = [for (i = [0 : n - 1], j = [0 : m - 1]) one(i * count / (closed ? n : n - 1), j)];
function at(i, j) = (i % n) * m + j % m;
sides = [for (i = [0 : n - (closed ? 1 : 2)], j = [0 : m - 1])
    [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]];
ends = closed ? [] : [[for (j = [0 : m - 1]) at(0, j)], [for (j = [m - 1 : -1 : 0]) at(n - 1, j)]];
polyhedron(points, concat(sides, ends), 10);
'''


def scad_tube(poles, closed, radius, per=2):
    """A wire along the spline as one polyhedron. `$fn` corners around and `per * $fn` rings along each piece."""
    b = [[[float(x) for x in q] for q in piece] for piece in pieces(poles, closed)]
    head = 'bezier = %s;\ncount = %d;\nclosed = %s;\nr = %r;\nn = count * %d * $fn;\n' % (
        b, len(b), 'true' if closed else 'false', float(radius), per)
    return head + TUBE + RINGS


def scad_area(poles, height, inside='polygon(outline);'):
    """A prism over a closed spline, a polygon with `$fn` corners on each piece."""
    b = [[[float(x) for x in q[:2]] for q in piece] for piece in pieces(poles, True)]
    return ('bezier = %s;\n' % b +
            'function bez(b, s) = b[0]*pow(1-s,3) + b[1]*3*s*pow(1-s,2) + b[2]*3*s*s*(1-s) + b[3]*pow(s,3);\n'
            + 'outline = [for (i = [0 : %d], j = [0 : $fn - 1]) bez(bezier[i], j / $fn)];\n' % (len(b) - 1)
            + 'linear_extrude(%r) %s' % (float(height), inside))
