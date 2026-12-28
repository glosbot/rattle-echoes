# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Outlines of lines, arcs, ellipses and splines for the cases of the operations revolve_*. No cases are in here.

A piece is a row of numbers, in millimetres and degrees, in the plane of x and y:

    [1, x, y, x, y]                         a line from one point to another
    [2, x, y, r, from, to]                  an arc around (x, y)
    [3, x, y, a, b, turn, from, to]         an elliptical arc; a is the radius along the direction `turn`
    [4, x, y, x, y, ...]                    a Bezier curve
    [5, degree, x, y, x, y, ...]            a clamped spline with even knots

The outline turns about the y axis, from x towards -z, as in revolve.py.
"""
from math import cos, pi, radians, sin

import numpy as np

from occt import MISSING, revolve

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.Geom import Geom_BezierCurve, Geom_BSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pln, gp_Pnt

LINE, ARC, OVAL, BEZIER, SPLINE = 1, 2, 3, 4, 5


def pairs(numbers):
    return list(zip(numbers[::2], numbers[1::2]))


def poles(points):
    found = TColgp_Array1OfPnt(1, len(points))
    for i, (x, y) in enumerate(points):
        found.SetValue(i + 1, gp_Pnt(float(x), float(y), 0))
    return found


def edge(piece):
    kind, rest = piece[0], piece[1:]
    if kind == LINE:
        a, b = pairs(rest)
        return BRepBuilderAPI_MakeEdge(gp_Pnt(*map(float, a), 0), gp_Pnt(*map(float, b), 0)).Edge()
    if kind in (ARC, OVAL):
        x, y, a = rest[:3]
        b, turn = rest[3:5] if kind == OVAL else (a, 0)
        begin, end = rest[-2:]
        turn, begin, end = (radians(t) for t in (turn, begin, end))
        # From the longer radius on, and downwards round the other axis when it runs clockwise.
        if b > a:
            a, b, turn, begin, end = b, a, turn + pi / 2, begin - pi / 2, end - pi / 2
        up = 1 if end > begin else -1
        axes = gp_Ax2(gp_Pnt(x, y, 0), gp_Dir(0, 0, up), gp_Dir(cos(turn), sin(turn), 0))
        curve = gp_Circ(axes, float(a)) if a == b else gp_Elips(axes, float(a), float(b))
        return BRepBuilderAPI_MakeEdge(curve, up * begin, up * end).Edge()
    if kind == BEZIER:
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles(pairs(rest)))).Edge()
    degree, points = int(rest[0]), pairs(rest[1:])
    steps = len(points) - degree
    knots, times = TColStd_Array1OfReal(1, steps + 1), TColStd_Array1OfInteger(1, steps + 1)
    for i in range(steps + 1):
        knots.SetValue(i + 1, float(i))
        times.SetValue(i + 1, degree + 1 if i in (0, steps) else 1)
    return BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(poles(points), knots, times, degree)).Edge()


def wire(pieces):
    maker = BRepBuilderAPI_MakeWire()
    for piece in pieces:
        maker.Add(edge(piece))
    return maker.Wire()


def area(pieces, hole=None):
    maker = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), wire(pieces), True)
    if hole:
        maker.Add(wire(hole))
    return maker.Face()


def turned(p):
    """The area behind `outline`, without `hole`, from the angle `start` on."""
    return at_start(p, revolve(area(p.outline, getattr(p, 'hole', None)), p.angle, axis=(0, 1, 0)))


def turned_wire(p):
    return at_start(p, revolve(wire(p.outline), p.angle, axis=(0, 1, 0)))


def at_start(p, shape, start=None):
    """In place, and with splines for all surfaces: OpenCascade integrates over those of a turn so roughly that a body
    which is round about its axis gets two different moments across it."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
    from occt import turned as turn
    shape = BRepBuilderAPI_NurbsConvert(shape, True).Shape()
    start = getattr(p, 'start', 0) if start is None else start
    return turn(shape, start, axis=(0, 1, 0)) if start else shape


# The same pieces as points for OpenSCAD: every piece in a number of steps that doubles with $fn.
SCAD_POINTS = '''
function steps(p) = p[0] == 1 ? 1 : p[0] == 5 ? ((len(p) - 2) / 2 - p[1]) * $fn / 4
    : p[0] == 4 || abs(p[len(p) - 1] - p[len(p) - 2]) < 180 ? $fn / 2 : $fn;
function cast(c, t) = len(c) == 1 ? c[0] : cast([for (i = [0:len(c) - 2]) c[i] * (1 - t) + c[i + 1] * t], t);
function knot(i, d, n) = min(max(i - d, 0), n - d);
function boor(c, d, n, k, r, t) = r > d ? c[0] : boor([for (i = [1:len(c) - 1])
    let (j = k - d + r - 1 + i, a = knot(j, d, n), b = knot(j + d + 1 - r, d, n), s = (t - a) / (b - a))
    c[i - 1] * (1 - s) + c[i] * s], d, n, k, r + 1, t);
function place(p, s) =
    p[0] == 1 ? [p[1], p[2]] * (1 - s) + [p[3], p[4]] * s
    : p[0] == 2 ? let (t = p[4] + (p[5] - p[4]) * s) [p[1] + p[3] * cos(t), p[2] + p[3] * sin(t)]
    : p[0] == 3 ? let (t = p[6] + (p[7] - p[6]) * s, x = p[3] * cos(t), y = p[4] * sin(t))
        [p[1] + x * cos(p[5]) - y * sin(p[5]), p[2] + x * sin(p[5]) + y * cos(p[5])]
    : p[0] == 4 ? cast([for (i = [1:2:len(p) - 1]) [p[i], p[i + 1]]], s)
    : let (d = p[1], n = (len(p) - 2) / 2, t = s * (n - d), k = min(floor(t), n - d - 1) + d)
        boor([for (i = [k - d:k]) [p[2 + 2 * i], p[3 + 2 * i]]], d, n, k, 1, t);
function points(pieces) = [for (p = pieces) let (n = steps(p)) for (i = [0:n - 1]) let (q = place(p, i / n)) [abs(q[0]) < 1e-9 ? 0 : q[0], q[1]]];
'''
# A piece that rounding puts a hair behind the axis would be refused by OpenSCAD, so `points` sets such an x to 0. It cuts
# all corners of a flat outline down to a multiple of 1/65536 mm, always towards 0. So the outline is drawn 256 times as
# large.
# At exactly 135, 140, 165, 195, 220 and 225 degrees OpenSCAD 2025.02 calls its own turn no closed body, with every number of
# facets, as soon as anything is joined to it or cut from it. Of 71 angles from 5 to 355 degrees no other one failed, so a turn
# that goes on to another body is drawn in quarters.
SCAD_QUARTERS = '''
module quarters(low, high) {
    for (a = [low : 90 : high - 1e-9]) rotate([0, 0, a]) rotate_extrude(angle = min(90, high - a)) children();
}
'''
TURN = 'rotate([-90, 0, 0]) %%sscale(1 / 256) rotate_extrude(angle = angle) %s;'
OUTLINE = SCAD_POINTS + TURN % 'polygon(256 * points(outline))'
SCAD, SCAD_START = OUTLINE % '', OUTLINE % 'rotate([0, 0, start]) '
SCAD_HOLE = SCAD_POINTS + (TURN % 'difference() { polygon(256 * points(outline)); polygon(256 * points(hole)); }') % ''


def polygon(*corners):
    """The lines around a polygon."""
    return [[LINE, *a, *b] for a, b in zip(corners, corners[1:] + corners[:1])]


def path(*corners):
    return polygon(*corners)[:-1]


# The third way: Gauss' rule along the outline (Green, Pappus), with nothing of either judge in it.

def spline_at(degree, points, t):
    """A clamped spline with even knots and its derivative, by de Boor's rule."""
    count = len(points)
    knots = [0] * degree + list(range(count - degree + 1)) + [count - degree] * degree
    k = min(int(t), count - degree - 1) + degree
    level = [np.array(points[i], dtype=float) for i in range(k - degree, k + 1)]
    for r in range(1, degree + 1):
        if r == degree:
            slope = degree * (level[1] - level[0]) / (knots[k + 1] - knots[k])
        level = [level[i - 1] + (level[i] - level[i - 1]) * (t - knots[k - degree + r - 1 + i])
                 / (knots[k + i] - knots[k - degree + r - 1 + i]) for i in range(1, len(level))]
    return level[0], slope


def samples(piece):
    """Points along a piece, the way that belongs to each, as a vector."""
    kind, rest = piece[0], piece[1:]
    if kind == BEZIER:
        kind, rest = SPLINE, [len(rest) // 2 - 1, *rest]
    if kind == LINE:
        a, b = (np.array(p, dtype=float) for p in pairs(rest))
        at, ends = (lambda t: (a + (b - a) * t, b - a)), [0, 1]
    elif kind == SPLINE:
        degree, points = int(rest[0]), pairs(rest[1:])
        at, ends = (lambda t: spline_at(degree, points, t)), np.arange(0, len(points) - degree + 0.01, 0.125)
    else:
        x, y, a = rest[:3]
        b, turn = rest[3:5] if kind == OVAL else (a, 0)
        c, s = cos(radians(turn)), sin(radians(turn))

        def at(t):
            p, q = a * cos(t), b * sin(t)
            u, v = -a * sin(t), b * cos(t)
            return np.array([x + p * c - q * s, y + p * s + q * c]), np.array([u * c - v * s, u * s + v * c])
        ends = np.linspace(radians(rest[-2]), radians(rest[-1]), 33)
    nodes, weights = np.polynomial.legendre.leggauss(20)
    for low, high in zip(ends[:-1], ends[1:]):
        for t, w in zip(nodes, weights):
            p, d = at((low + high) / 2 + (high - low) / 2 * t)
            yield p, d * w * (high - low) / 2


def flat_moments(pieces):
    """The integrals of r^i h^j over the area inside, for the pairs (i, j) that a turn needs."""
    found = {}
    for i, j in ((0, 0), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (3, 0)):
        found[i, j] = sum(p[0] ** (i + 1) / (i + 1) * p[1] ** j * d[1] for q in pieces for p, d in samples(q))
    return {k: v * (1 if found[0, 0] > 0 else -1) for k, v in found.items()}


def skin(pieces, angle):
    return angle * sum(p[0] * np.hypot(*d) for q in pieces for p, d in samples(q))


def by_hand(p):
    """Volume, area, centre and moments of inertia of the turned area."""
    angle, start, hole = radians(p.angle), radians(getattr(p, 'start', 0)), getattr(p, 'hole', None)
    m = flat_moments(p.outline)
    if hole:
        m = {k: m[k] - v for k, v in flat_moments(hole).items()}
    end = start + angle
    c, s = sin(end) - sin(start), cos(start) - cos(end)
    cc, ss = angle / 2 + (sin(2 * end) - sin(2 * start)) / 4, angle / 2 - (sin(2 * end) - sin(2 * start)) / 4
    cs = (sin(end) ** 2 - sin(start) ** 2) / 2
    volume = angle * m[1, 0]
    at = np.array([m[2, 0] * c, angle * m[1, 1], -m[2, 0] * s]) / volume
    around = np.array([[m[3, 0] * cc, m[2, 1] * c, -m[3, 0] * cs], [m[2, 1] * c, angle * m[1, 2], -m[2, 1] * s],
                       [-m[3, 0] * cs, -m[2, 1] * s, m[3, 0] * ss]]) - volume * np.outer(at, at)
    i = np.trace(around) * np.eye(3) - around
    return {'volume': volume,
            'area': skin(p.outline + (hole or []), angle) + (0 if p.angle == 360 else 2 * m[0, 0]),
            'centre': list(at), 'inertia': [i[0, 0], i[1, 1], i[2, 2], i[0, 1], i[1, 2], i[2, 0]]}


ROUGH = {'inertia': 1e-2}
WHY_ROUGH = 'OpenCascade integrates flat discs roughly: a body round about its axis gets two moments across it. The formula is exact'
