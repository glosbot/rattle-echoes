# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A spline curve or surface with fewer points, within a tolerance."""
import math

from judge import Case
from occt import surface_of
from ops.curves import CHORDS, bar, bar_length, built, pnt, told
from ops.curves_fit import farthest

try:
    from OCP.Approx import Approx_Curve3d
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.Geom import Geom_BSplineCurve, Geom_BSplineSurface
    from OCP.GeomAbs import GeomAbs_C2
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
    from OCP.GeomConvert import GeomConvert_ApproxCurve, GeomConvert_ApproxSurface
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TColStd import (TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal)
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def knot_arrays(knots):
    # Each run of equal knots once, in the given order, so that knots that fall reach OpenCascade as they are
    runs = [[knots[0], 0]]
    for v in knots:
        if v == runs[-1][0]:
            runs[-1][1] += 1
        else:
            runs.append([v, 1])
    k, m = TColStd_Array1OfReal(1, len(runs)), TColStd_Array1OfInteger(1, len(runs))
    for i, (v, times) in enumerate(runs):
        k.SetValue(i + 1, float(v))
        m.SetValue(i + 1, times)
    return k, m


def curve_of(p):
    """The curve that is given, after its added knots and raised degree."""
    def make():
        poles, weights = TColgp_Array1OfPnt(1, len(p.points)), TColStd_Array1OfReal(1, len(p.points))
        for i, (point, w) in enumerate(zip(p.points, p.weights)):
            poles.SetValue(i + 1, pnt(point))
            weights.SetValue(i + 1, float(w))
        curve = Geom_BSplineCurve(poles, weights, *knot_arrays(p.knots), p.degree)
        for t in p.added:
            curve.InsertKnot(float(t), 1, 1e-12, True)
        if p.raised:
            curve.IncreaseDegree(p.raised)
        return curve
    return built(make)


def approx_curve(p):
    curve = curve_of(p)
    if p.judge == 'adaptor':
        made = built(lambda: Approx_Curve3d(GeomAdaptor_Curve(curve), p.tol, GeomAbs_C2, 1000, 8))
    else:
        made = built(lambda: GeomConvert_ApproxCurve(curve, p.tol, GeomAbs_C2, 1000, 8))
    return curve, made.Curve()


def curve_occt(p):
    """Tight: the result is the curve itself. Otherwise: no place of either lies farther than the tolerance from the
    other one."""
    old, new = approx_curve(p)
    a, b = old.FirstParameter(), old.LastParameter()
    if p.tol > 1e-6:
        one, two = ([c.Value(a + (b - a) * i / 400) for i in range(401)] for c in (old, new))
        far = max(farthest(new, [[q.X(), q.Y(), q.Z()] for q in one]),
                  farthest(old, [[q.X(), q.Y(), q.Z()] for q in two]))
        return {'inside': float(far <= p.tol)}
    found = told(new)
    for i in range(5):
        q = new.Value(a + (b - a) * i / 4)
        found['at%d' % i] = [q.X(), q.Y(), q.Z()]
    return found


# The given curve in OpenSCAD: de Boor's recursion on the points times their weights. Knots that the case adds and a
# degree that it raises do not change the curve.
BOOR = '''
function span_of(k, d, n, t, i) = i >= n - 1 || t < k[i + 1] ? i : span_of(k, d, n, t, i + 1);
function boor(k, d, t, s, r, row) = r > d ? row[d]
    : boor(k, d, t, s, r + 1, [for (j = [0 : d]) j < r ? row[j] :
        let (i = s - d + j, al = (t - k[i]) / (k[i + d - r + 1] - k[i])) row[j - 1] * (1 - al) + row[j] * al]);
function spline(k, d, c, t) = let (s = span_of(k, d, len(c), t, d)) boor(k, d, t, s, 1, [for (j = [s - d : s]) c[j]]);
'''
CURVE = BOOR + '''
four = [for (j = [0 : len(points) - 1]) let (p = points[j], w = weights[j]) [p[0] * w, p[1] * w, p[2] * w, w]];
function pt(t) = let (h = spline(knots, degree, four, t)) [h[0], h[1], h[2]] / h[3];
'''


def curve(name, why, degree, knots, points, weights=None, raised=0, added=(), tol=1e-9, judge='convert', size=1,
          base=None, formula=None, **more):
    given = dict(what='curve', degree=degree, knots=[float(k) for k in knots], points=[list(p) for p in points],
                 weights=[float(w) for w in (weights or [1] * len(points))], raised=raised, added=list(added) or [-1.0],
                 tol=tol, judge=judge)
    if not added:
        given['added'] = [-1.0]

    def occt(p):
        p.added = [t for t in p.added if t >= 0]
        return curve_occt(p)
    seen = {}
    if tol <= 1e-6:
        span = (given['knots'][degree], given['knots'][-degree - 1])
        seen['scad'] = CURVE + CHORDS + 'tell(%r, %r, %s, %s, n=4000);' % (*span, list(base or (0, 0, 0)), size)
        seen['scad_is'] = bar if base is None and size == 1 else bar_length(size)
    else:
        seen['no_scad'] = 'OpenSCAD can neither make a spline near a spline nor project on one'
    plain = weights is None

    # How many points OpenCascade's result has, for a test of its own
    given['their_poles'] = 0
    try:
        p = type('P', (), given)
        p.added = [t for t in given['added'] if t >= 0]
        given['their_poles'] = approx_curve(p)[1].NbPoles()
    except Exception:
        pass

    def told_by_hand(p):
        found = {}
        if p.tol > 1e-6:
            found.update(inside=1)
        if plain:
            found['rational'] = 0
        if formula:
            found.update(formula)
        return found

    def with_rational(p):
        found = occt(p)
        if plain:
            found['rational'] = float(approx_curve(p)[1].IsRational())
        return found
    if tol > 1e-6 or plain or formula:
        seen['formula'] = told_by_hand
    return Case(name, why, given, occt=with_rational, **seen, **more)


# That the result has fewer points is judged by our tests: OpenCascade's approximation is often not the smallest one.

# Surfaces

def surface_given(p):
    def make():
        nu, nv = len(p.points) // p.count_v, p.count_v
        poles, weights = TColgp_Array2OfPnt(1, nu, 1, nv), TColStd_Array2OfReal(1, nu, 1, nv)
        for i in range(nu):
            for j in range(nv):
                poles.SetValue(i + 1, j + 1, pnt(p.points[i * nv + j]))
                weights.SetValue(i + 1, j + 1, float(p.weights[i * nv + j]))
        ku, mu = knot_arrays(p.knots_u)
        kv, mv = knot_arrays(p.knots_v)
        made = Geom_BSplineSurface(poles, weights, ku, kv, mu, mv, p.degree_u, p.degree_v)
        for t in (x for x in p.added_u if x >= 0):
            made.InsertUKnot(float(t), 1, 1e-12, True)
        for t in (x for x in p.added_v if x >= 0):
            made.InsertVKnot(float(t), 1, 1e-12, True)
        if p.raise_u:
            made.IncreaseDegree(p.raise_u, p.raise_v)
        return made
    return built(make)


def at(surface, fu, fv):
    a, b, c, d = surface.Bounds()
    return surface.Value(a + (b - a) * fu, c + (d - c) * fv)


def beside(surface, other, count=24):
    """How far the places of one surface lie from the other one."""
    worst = 0.0
    for i in range(count + 1):
        for j in range(count + 1):
            q = at(surface, i / count, j / count)
            foot = GeomAPI_ProjectPointOnSurf(q, other)
            here = q.Distance(at(other, i / count, j / count))
            worst = max(worst, min(here, foot.LowerDistance()) if foot.NbPoints() else here)
    return worst


def surface_occt(p):
    old = surface_given(p)
    made = built(lambda: GeomConvert_ApproxSurface(old, p.tol, GeomAbs_C2, GeomAbs_C2, 8, 8, 100, 1))
    if not made.HasResult():
        raise ValueError('no surface')
    new = made.Surface()
    if p.tol > 1e-6:
        return {'inside': float(max(beside(old, new), beside(new, old)) <= p.tol)}
    props = surface_of(BRepBuilderAPI_MakeFace(new, 1e-9).Face())
    middle = props.CentreOfMass()
    found = {'area': props.Mass(), 'centre': [middle.X(), middle.Y(), middle.Z()]}
    for i in range(4):
        for j in range(4):
            q = at(new, i / 3, j / 3)
            found['s%d%d' % (i, j)] = [q.X(), q.Y(), q.Z()]
    return found


# The area of the given surface in OpenSCAD: in each step of the knots, cut in `cuts` parts each way, a rule with five
# places, with derivatives from two places 2e-5 apart. A cube of 1 x 1 x area / size.
SURFACE = BOOR + '''
count_u = len(points) / count_v;
four = [for (i = [0 : count_u - 1]) [for (j = [0 : count_v - 1]) let (p = points[i * count_v + j],
    w = weights[i * count_v + j]) [p[0] * w, p[1] * w, p[2] * w, w]]];
function pt(u, v) = let (h = spline(knots_v, degree_v, [for (j = [0 : count_v - 1])
    spline(knots_u, degree_u, [for (i = [0 : count_u - 1]) four[i][j]], u)], v)) [h[0], h[1], h[2]] / h[3];
e = 1e-5;
function step(u, v) = norm(cross(pt(u + e, v) - pt(u - e, v), pt(u, v + e) - pt(u, v - e))) / (4 * e * e);
places = [-0.906179845938664, -0.538469310105683, 0, 0.538469310105683, 0.906179845938664];
shares = [0.236926885056189, 0.478628670499366, 0.568888888888889, 0.478628670499366, 0.236926885056189];
function sum(v, i=0, s=0) = i == len(v) ? s : sum(v, i + 1, s + v[i]);
function steps(k) = [for (i = [0 : len(k) - 2]) if (k[i + 1] > k[i]) [k[i], k[i + 1]]];
function parts(k) = [for (s = steps(k), c = [0 : cuts - 1])
    let (h = (s[1] - s[0]) / cuts) [s[0] + h * c, s[0] + h * (c + 1)]];
area = sum([for (a = parts(knots_u), b = parts(knots_v))
    (a[1] - a[0]) * (b[1] - b[0]) / 4 * sum([for (i = [0 : 4], j = [0 : 4]) shares[i] * shares[j]
        * step((a[0] + a[1]) / 2 + (a[1] - a[0]) / 2 * places[i],
            (b[0] + b[1]) / 2 + (b[1] - b[0]) / 2 * places[j])])]);
'''


def surface(name, why, degree_u, degree_v, knots_u, knots_v, rows, weights=None, raised=(0, 0), added_u=(), added_v=(),
            tol=1e-9, size=1, cuts=2, formula=None, **more):
    points = [list(p) for row in rows for p in row]
    given = dict(what='surface', degree_u=degree_u, degree_v=degree_v, knots_u=[float(k) for k in knots_u],
                 knots_v=[float(k) for k in knots_v], points=points, count_v=len(rows[0]),
                 weights=[float(w) for row in weights for w in row] if weights else [1.0] * len(points),
                 raise_u=raised[0], raise_v=raised[1], added_u=list(added_u) or [-1.0],
                 added_v=list(added_v) or [-1.0], tol=tol, cuts=cuts)
    seen = {}
    if tol <= 1e-6:
        seen['scad'] = SURFACE + 'cube([area / %r, 1, 1]);' % float(size)
        seen['scad_is'] = lambda m: {'area': m.volume * size}
    else:
        seen['no_scad'] = 'OpenSCAD can neither make a spline surface near another nor project on one'

    given['their_poles'] = 0
    try:
        p = type('P', (), given)
        made = GeomConvert_ApproxSurface(surface_given(p), p.tol, GeomAbs_C2, GeomAbs_C2, 8, 8, 100, 1).Surface()
        given['their_poles'] = made.NbUPoles() * made.NbVPoles()
    except Exception:
        pass

    def told_by_hand(p):
        found = {}
        if p.tol > 1e-6:
            found.update(inside=1)
        if formula:
            found.update(formula)
        return found
    if tol > 1e-6 or formula:
        seen['formula'] = told_by_hand
    return Case(name, why, given, occt=surface_occt, **seen, **more)


def refused(name, why, degree, knots, points, weights=None, tol=1e-6):
    given = dict(what='refused', degree=degree, knots=[float(k) for k in knots], points=points,
                 weights=[float(w) for w in (weights or [1] * len(points))], raised=0, added=[-1.0], tol=tol,
                 judge='convert')

    def occt(p):
        p.added = []
        return approx_curve(p)[1]
    return Case(name, why, given, occt=occt, no_scad='only OpenCascade can refuse', refused=True)


def clamped(degree, inner, first=0.0, last=None):
    last = (inner[-1] + 1 if inner else first + 1) if last is None else last
    return [first] * (degree + 1) + list(inner) + [last] * (degree + 1)


def wave(count, length=30.0, high=3.0, lift=2.0):
    return [[length * i / (count - 1), high * math.sin(6.0 * i / (count - 1)), lift * math.cos(4.0 * i / (count - 1))]
            for i in range(count)]


BASE = [[0, 0, 0], [3, 8, 1], [9, 10, 4], [15, 2, 2], [20, -3, -1], [27, 4, 0]]
KNOTS = clamped(3, [1.0, 2.0], last=3.0)
FAR = [1e6, -2e6, 5e5]
ARC = dict(degree=2, knots=[0, 0, 0, 1, 1, 1], points=[[10, 0, 0], [10, 10, 0], [0, 10, 0]],
           weights=[1, math.sqrt(0.5), 1])
BUMPS = [[[4 * i, 5 * j, 2 * math.sin(i + 0.7 * j)] for j in range(5)] for i in range(5)]
R, H = 10.0, 7.0
CYLINDER = dict(degree_u=2, degree_v=1, knots_u=[0, 0, 0, 1, 1, 1], knots_v=[0, 0, 1, 1],
                rows=[[[R, 0, 0], [R, 0, H]], [[R, R, 0], [R, R, H]], [[0, R, 0], [0, R, H]]],
                weights=[[1, 1], [math.sqrt(0.5)] * 2, [1, 1]])
W = math.sqrt(0.5)
BALL = dict(degree_u=2, degree_v=2, knots_u=[0, 0, 0, 1, 1, 1], knots_v=[0, 0, 0, 1, 1, 1],
            rows=[[[R, 0, 0], [R, 0, R], [0, 0, R]], [[R, R, 0], [R, R, R], [0, 0, R]],
                  [[0, R, 0], [0, R, R], [0, 0, R]]],
            weights=[[1, W, 1], [W, 0.5, W], [1, W, 1]])


def dense(count_u, count_v, f):
    return [[f(i / (count_u - 1), j / (count_v - 1)) for j in range(count_v)] for i in range(count_u)]


def even(degree, count):
    return clamped(degree, [float(i) for i in range(1, count - degree)], last=float(count - degree))


CASES = [
    curve('knots_come_out', 'A cubic with knots that were put in: they all go again.', 3, KNOTS, BASE,
          added=[0.25, 0.5, 1.5, 1.5, 2.75]),
    curve('raised_degree', 'The same cubic written with degree 6.', 3, KNOTS, BASE, raised=6),
    curve('raised_and_cut', 'Degree 5 and knots in between.', 3, KNOTS, BASE, added=[0.7, 1.3, 2.2], raised=5,
          judge='adaptor'),
    curve('far_away', 'The same a kilometre away.', 3, KNOTS, [[a + b for a, b in zip(p, FAR)] for p in BASE],
          added=[0.5, 1.5, 2.5], base=FAR),
    curve('tiny', 'The same a thousandth as large.', 3, KNOTS, [[c / 1000 for c in p] for p in BASE],
          added=[0.5, 1.5, 2.5], tol=1e-10, size=0.001),
    curve('many_on_a_line', 'Thirty points of degree 1 on one line: two are left.', 1, even(1, 30),
          [[i, 2 * i, -i] for i in range(30)], formula={'length': 29 * math.sqrt(6)}),
    curve('corner_stays', 'Degree 1 with one corner and points between: three are left.', 1, even(1, 11),
          [[i, 0, 0] for i in range(6)] + [[5, i, 0] for i in range(1, 6)], formula={'length': 10}),
    curve('rational_arc', 'A quarter circle with weights, with added knots and degree 4.', added=[0.2, 0.5, 0.8],
          raised=4, formula={'length': 5 * math.pi}, **ARC),
    curve('dense_wave', 'A cubic with 200 points on a wave, within 0.001.', 3, even(3, 200), wave(200), tol=1e-3),
    curve('dense_wave_rough', 'The same within 0.1.', 3, even(3, 200), wave(200), tol=0.1),
    curve('high_degree', 'Degree 7 with 40 points: a cubic does with less.', 7, even(7, 40), wave(40), tol=1e-2,
          judge='adaptor'),
    curve('wider_than_the_shape', 'A tolerance as large as the whole curve.', 3, even(3, 50), wave(50, 1, 0.1, 0.1),
          tol=5),
    surface('bumps_refined', 'A surface with knots put in and degrees raised to 5 and 4.', 3, 3,
            clamped(3, [1.0], last=2.0), clamped(3, [1.0], last=2.0), BUMPS, added_u=[0.5, 1.5], added_v=[0.3],
            raised=(5, 4), size=10),
    surface('flat_many_points', 'A plane rectangle given by 12 by 9 points.', 1, 1, even(1, 12), even(1, 9),
            dense(12, 9, lambda u, v: [22 * u, 8 * v, 1]), size=10, cuts=1, formula={'area': 176}),
    surface('cylinder_quarter', 'A quarter of a cylinder, rational, with added knots.', added_u=[0.3, 0.6],
            added_v=[0.5], raised=(4, 2), size=10, formula={'area': R * H * math.pi / 2}, **CYLINDER),
    surface('ball_eighth', 'An eighth of a sphere with a pole, with added knots.', added_u=[0.5], added_v=[0.25, 0.75],
            size=10, cuts=4, formula={'area': math.pi * R * R / 2}, **BALL),
    surface('dense_surface', 'A smooth surface given by 40 by 30 points, within 0.01.', 3, 3, even(3, 40),
            even(3, 30), dense(40, 30, lambda u, v: [30 * u, 20 * v, 3 * math.sin(3 * u) * math.cos(2 * v)]),
            tol=0.01),
    surface('dense_high_degree', 'Degrees 5 and 5 with 20 by 20 points, within 0.05.', 5, 5, even(5, 20), even(5, 20),
            dense(20, 20, lambda u, v: [20 * u, 20 * v, 2 * math.sin(4 * u + 2 * v)]), tol=0.05),
    refused('falling_knots', 'Knots that fall are no spline.', 2, [0, 0, 0, 2, 1, 3, 3, 3],
            [[0, 0, 0], [1, 1, 0], [2, 0, 0], [3, 1, 0], [4, 0, 0]]),
    refused('zero_weight', 'A weight that is not above 0.', 2, [0, 0, 0, 1, 1, 1], [[0, 0, 0], [1, 1, 0], [2, 0, 0]],
            weights=[1, 0, 1]),
    refused('too_few_points', 'Fewer points than the degree needs.', 3, [0, 0, 0, 0, 1, 1, 1, 1],
            [[0, 0, 0], [1, 1, 0]]),
]
