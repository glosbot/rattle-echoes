# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sketch, curves that touch an ellipse or a spline between its ends. That curve is held; what touches it moves."""
from itertools import product
from math import cos, hypot, radians, sin

from judge import Case
from occt import Refused
from OCP.Geom2d import Geom2d_BSplineCurve, Geom2d_Ellipse, Geom2d_Line, Geom2d_OffsetCurve
from OCP.Geom2dAdaptor import Geom2dAdaptor_Curve
from OCP.Geom2dAPI import Geom2dAPI_InterCurveCurve, Geom2dAPI_ProjectPointOnCurve
from OCP.Geom2dGcc import Geom2dGcc_Circ2d2TanRad, Geom2dGcc_QualifiedCurve
from OCP.GccEnt import GccEnt_unqualified
from OCP.TColgp import TColgp_Array1OfPnt2d
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.gp import gp_Ax22d, gp_Dir2d, gp_Pnt2d, gp_Vec2d

NO = 'OpenSCAD has neither splines nor circles that touch something'


def curve(d):
    """An ellipse from centre, angle and radii, or a spline from its poles."""
    if 'radii' in d:
        a = radians(d['angle'])
        return Geom2d_Ellipse(gp_Ax22d(gp_Pnt2d(*d['centre']), gp_Dir2d(cos(a), sin(a)), True), *d['radii'])
    poles, degree, closed = d['poles'], 3, d['closed']
    n = len(poles)
    knots = list(range(n + 1)) if closed else list(range(n - degree + 1))
    times = [1] * (n + 1) if closed else [4] + [1] * (n - degree - 1) + [4]
    points = TColgp_Array1OfPnt2d(1, n)
    for i, p in enumerate(poles):
        points.SetValue(i + 1, gp_Pnt2d(*p))
    ks, ms = TColStd_Array1OfReal(1, len(knots)), TColStd_Array1OfInteger(1, len(knots))
    for i, (k, m) in enumerate(zip(knots, times)):
        ks.SetValue(i + 1, k)
        ms.SetValue(i + 1, m)
    return Geom2d_BSplineCurve(points, ks, ms, degree, bool(closed))


def held(p):
    d = vars(p)
    return curve({'centre': p.middle, 'angle': p.angle, 'radii': p.radii} if 'radii' in d else
                 {'poles': p.poles, 'closed': p.closed})


def line(a, b):
    return Geom2d_Line(gp_Pnt2d(*a), gp_Dir2d(b[0] - a[0], b[1] - a[1]))


def able(c):
    return Geom2dGcc_QualifiedCurve(Geom2dAdaptor_Curve(c), GccEnt_unqualified)


def nearest(circles, p):
    """Of all circles the one to which the drawn one has the shortest way."""
    if not circles:
        raise Refused('there is no such circle')
    way = lambda c: hypot(c[0] - p.at[0], c[1] - p.at[1], c[2] - p.r)
    x, y, r = min(circles, key=way)
    return {'x': x, 'y': y, 'r': r}


def solutions(maker):
    if not maker.IsDone():
        raise Refused('OpenCascade finds no circle')
    found = [maker.ThisSolution(i + 1) for i in range(maker.NbSolutions())]
    return [(c.Location().X(), c.Location().Y(), c.Radius()) for c in found]


def feet(p):
    """All places where a way from the centre meets the curve at a right angle."""
    found = Geom2dAPI_ProjectPointOnCurve(gp_Pnt2d(*p.at), held(p))
    return [found.Point(i + 1) for i in range(found.NbPoints())]


def frame(c, t):
    """A place on the curve, the direction there and the normal to the left."""
    q, d = gp_Pnt2d(), gp_Vec2d()
    c.D1(t, q, d)
    x, y = d.X() / d.Magnitude(), d.Y() / d.Magnitude()
    return (q.X(), q.Y()), (x, y), (-y, x)


def roots(c, f, count=4000):
    """Where a function of the parameter is zero, by halving."""
    a, b = c.FirstParameter(), c.LastParameter()
    ts = [a + (b - a) * i / count for i in range(count + 1)]
    fs = [f(t) for t in ts]
    found = []
    for low, high, one, two in zip(ts, ts[1:], fs, fs[1:]):
        if one * two <= 0:
            for _ in range(60):
                middle = (low + high) / 2
                low, high = (low, middle) if f(middle) * one <= 0 else (middle, high)
            found.append((low + high) / 2)
    return found


def free(p):
    """Centre and radius both move. The circles that touch at a place q with the normal n have the centre q + r n, for r
    on either side. Of these the nearest one is known, and the best place is looked for along the whole curve. It lies
    where a way from the drawn centre meets the curve at a right angle, or where the circle bends like the curve."""
    c = held(p)

    def best(t, side):
        q, _, n = frame(c, t)
        r = (((p.at[0] - q[0]) * n[0] + (p.at[1] - q[1]) * n[1]) * side + p.r) / 2
        return max(r, 0), (q[0] + side * r * n[0], q[1] + side * r * n[1])

    def way(t, side):
        r, m = best(t, side)
        return hypot(m[0] - p.at[0], m[1] - p.at[1], r - p.r)

    a, b, count, circles = c.FirstParameter(), c.LastParameter(), 4000, []
    for side in (1, -1):
        ways = [way(a + (b - a) * i / count, side) for i in range(count + 1)]
        i = ways.index(min(ways))
        low, high = a + (b - a) * max(i - 1, 0) / count, a + (b - a) * min(i + 1, count) / count
        # The way is flat at the best place, its slope is not.
        h = (b - a) * 1e-6
        slope = lambda t: way(min(t + h, b), side) ** 2 - way(max(t - h, a), side) ** 2
        for _ in range(60):
            middle = (low + high) / 2
            low, high = (low, middle) if slope(middle) > 0 else (middle, high)
        r, m = best((low + high) / 2, side)
        circles.append((*m, r))
    return nearest(circles, p)


def pinned(p):
    """The centre is held."""
    return nearest([(*p.at, q.Distance(gp_Pnt2d(*p.at))) for q in feet(p)], p)


def rolls(p):
    """The radius is held, and the centre stays on a line: where that crosses the curves beside this one."""
    circles = []
    for side in (p.r, -p.r):
        found = Geom2dAPI_InterCurveCurve(Geom2d_OffsetCurve(held(p), side), line(*p.rail), 1e-9)
        places = [found.Point(i + 1) for i in range(found.NbPoints())]
        circles += [(q.X(), q.Y(), p.r) for q in places]
    return nearest(circles, p)


def between(p):
    """The radius is held, and the circle also touches a line."""
    return nearest(solutions(Geom2dGcc_Circ2d2TanRad(able(held(p)), able(line(*p.rail)), p.r, 1e-10)), p)


def three(p):
    """It touches the curve and two lines. OpenCascade's own search (Geom2dGcc_Circ2d3Tan) looks near places that have to
    be given and still leaves out the nearest circle, so the circles are found along the curve: the one that touches a
    place of it and the first line is known, and has to touch the second one."""
    c, circles = held(p), []

    def beside(ends, at):
        (ax, ay), (bx, by) = ends
        size = hypot(bx - ax, by - ay)
        m = (-(by - ay) / size, (bx - ax) / size)
        return m, m[0] * (at[0] - ax) + m[1] * (at[1] - ay)

    for side, one, two in product((1, -1), repeat=3):
        def circle(t):
            q, _, n = frame(c, t)
            m, off = beside(p.rail, q)
            r = off / (one - side * (m[0] * n[0] + m[1] * n[1]))
            return q[0] + side * r * n[0], q[1] + side * r * n[1], r

        def miss(t):
            x, y, r = circle(t)
            return beside(p.wall, (x, y))[1] - two * r

        circles += [circle(t) for t in roots(c, miss) if abs(miss(t)) < 1e-9 and circle(t)[2] > 0]
    return nearest(circles, p)


def tangent_line(p):
    """A line that turns around a point until it touches the curve: where its drawn end goes. OpenCascade's own search
    for such lines (Geom2dGcc_Lin2d2Tan) leaves out some, so they are found by its derivatives along the curve."""
    c, (x, y) = held(p), p.pivot
    out = (p.at[0] - x, p.at[1] - y)

    def turn(t):
        q, d, _ = frame(c, t)
        return (q[0] - x) * d[1] - (q[1] - y) * d[0]

    ways = []
    for t in roots(c, turn):
        # The end goes straight down to the line.
        _, d, _ = frame(c, t)
        ahead, off = out[0] * d[0] + out[1] * d[1], out[0] * d[1] - out[1] * d[0]
        ways.append((abs(off), x + ahead * d[0], y + ahead * d[1]))
    if not ways:
        raise Refused('there is no such line')
    off, x, y = min(ways)
    return {'x': x, 'y': y, 'way': off}


WAVE = dict(what='spline', poles=[[0, 0], [8, 12], [17, -9], [26, 14], [35, 1]], closed=0)
RING = dict(what='spline', poles=[[20, 0], [11, 14], [-9, 13], [-21, 1], [-10, -12], [12, -13]], closed=1)
OVAL = dict(what='ellipse', middle=[3, 4], angle=25, radii=[15, 6])


def case(name, why, how, held, formula=None, **given):
    return Case(name, why, dict(how=how.__name__, **held, **given), occt=how, no_scad=NO, formula=formula)


CASES = [
    case('free_at_an_ellipse', 'A circle beside an ellipse: centre and radius share the way.', free, OVAL,
         at=[12, 24], r=7),
    case('free_at_a_spline', 'A circle beside an open spline touches it between its ends.', free, WAVE,
         at=[14, 14], r=6),
    case('free_at_a_ring', 'The same outside a closed spline.', free, RING, at=[-24, 14], r=8),
    case('free_inside_a_ring', 'A circle inside a closed spline touches it from inside.', free, RING, at=[4, 2], r=6),
    case('through_a_spline', 'A circle that crosses the spline draws back until it only touches.', free, WAVE,
         at=[15, 8], r=8),
    case('pinned_on_the_axis', 'The centre is held on the first axis of an upright ellipse: the radius is known.',
         pinned, dict(what='ellipse', middle=[0, 0], angle=0, radii=[15, 6]), at=[25, 0], r=8,
         formula=lambda p: {'x': 25, 'y': 0, 'r': 10}),
    case('pinned_at_a_spline', 'The centre is held and the radius goes to the nearest of several values.',
         pinned, WAVE, at=[18, 16], r=11),
    case('pinned_far_side', 'The circle was drawn around the ellipse: it touches the far side from outside.',
         pinned, OVAL, at=[6, 5], r=17),
    case('rolls_on_a_spline', 'A circle of fixed radius sinks along a line until it touches the spline.',
         rolls, WAVE, at=[17, 14], r=4, rail=[[17, 0], [17, 30]]),
    case('rolls_in_an_ellipse', 'The same inside an ellipse, on a slanted line through its centre.',
         rolls, OVAL, at=[9, 7.5], r=3, rail=[[3, 4], [11, 9]]),
    case('tiny_on_huge', 'A circle of a hundredth of a millimetre on an ellipse of fifteen metres.', rolls,
         dict(what='ellipse', middle=[0, 0], angle=0, radii=[15000, 6000]), at=[0, 6000.02], r=0.01, rail=[[0, 0], [0, 9000]],
         formula=lambda p: {'x': 0, 'y': 6000.01, 'r': 0.01}),
    case('far_away', 'Ten metres from the origin.', free,
         dict(what='spline', poles=[[x + 10000, y - 7000] for x, y in WAVE['poles']], closed=0), at=[10014, -6986], r=6),
    case('between_spline_and_line', 'A circle of fixed radius touches a spline and a line.', between, WAVE,
         at=[15, 9], r=4, rail=[[0, 12], [30, 13]]),
    case('between_ellipse_and_line', 'The same between an ellipse and a line.', between, OVAL,
         at=[14, 20], r=5, rail=[[25, -10], [24, 30]]),
    case('three_touches', 'A circle that touches a spline and two lines.', three, WAVE,
         at=[17, 9], r=5, rail=[[0, 15], [30, 15.5]], wall=[[24, 0], [23, 20]]),
    case('line_at_a_spline', 'A line through a point turns until it touches the spline.', tangent_line, WAVE,
         pivot=[-5, 14], at=[30, 9]),
    case('line_at_an_ellipse', 'The same at an ellipse.', tangent_line, OVAL, pivot=[-20, 14], at=[20, 19]),
    case('line_at_a_ring', 'The same at a closed spline.', tangent_line, RING, pivot=[-30, 20], at=[25, 18]),
    Case('no_place', 'Everything is held and nothing touches: that is a contradiction.',
         dict(how='rolls', **OVAL, at=[3, 40], r=5, rail=[[-9, 40], [20, 41]]), occt=rolls, refused=True),
]
