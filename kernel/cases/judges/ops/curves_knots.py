# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Knots added and taken out, a higher and a lower degree, of spline curves and surfaces."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, bar, bar_length, built, pnt, told

try:
    from OCP.Geom import Geom_BSplineCurve, Geom_BSplineSurface
    from OCP.GeomAbs import GeomAbs_C0, GeomAbs_C1
    from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve, GeomAPI_ProjectPointOnSurf
    from OCP.GeomConvert import GeomConvert_ApproxCurve, GeomConvert_ApproxSurface
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TColStd import (TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal)
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def distinct(knots):
    """The knots once each, and how often each one is there."""
    values, times = [], []
    for k in knots:
        if values and values[-1] == k:
            times[-1] += 1
        else:
            values.append(k)
            times.append(1)
    return values, times


def reals(values):
    a = TColStd_Array1OfReal(1, len(values))
    for i, v in enumerate(values):
        a.SetValue(i + 1, float(v))
    return a


def whole(values):
    a = TColStd_Array1OfInteger(1, len(values))
    for i, v in enumerate(values):
        a.SetValue(i + 1, int(v))
    return a


def curve_of(degree, knots, points, weights):
    """A Geom_BSplineCurve from the numbers of our Spline."""
    if len(knots) != len(points) + degree + 1:
        raise Refused('the number of knots does not fit the points')
    poles = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        poles.SetValue(i + 1, pnt(p))
    values, times = distinct(knots)
    if weights:
        return Geom_BSplineCurve(poles, reals(weights), reals(values), whole(times), degree)
    return Geom_BSplineCurve(poles, reals(values), whole(times), degree)


def flat(curve):
    """Knots, points and weights of a Geom_BSplineCurve or of one way of a surface as we store them."""
    knots = []
    for i in range(1, curve.NbKnots() + 1):
        knots += [curve.Knot(i)] * curve.Multiplicity(i)
    return knots


def numbers(curve):
    """The points and knots, and the weights as parts of the first one."""
    n = curve.NbPoles()
    poles = [curve.Pole(i) for i in range(1, n + 1)]
    found = {'poles': [c for p in poles for c in (p.X(), p.Y(), p.Z())], 'knots': flat(curve)}
    if curve.IsRational():
        found['weights'] = [curve.Weight(i) / curve.Weight(1) for i in range(1, n + 1)]
    return found


def index_of(curve, t):
    for i in range(2, curve.NbKnots()):
        if curve.Knot(i) == t:
            return i
    raise Refused('there is no such knot inside')


def remove(curve, t, times, tolerance):
    i = index_of(curve, t)
    if not curve.RemoveKnot(i, curve.Multiplicity(i) - times, tolerance):
        raise Refused('OpenCascade does not remove the knot')


def clean(curve, tolerance):
    """Takes out every knot that OpenCascade can."""
    again = True
    while again:
        again = False
        for i in range(2, curve.NbKnots()):
            if curve.RemoveKnot(i, curve.Multiplicity(i) - 1, tolerance):
                again = True
                break


def farthest(one, other, count=200):
    """How far points of `one` lie from the curve `other`."""
    a, b = one.FirstParameter(), one.LastParameter()
    most = 0.0
    for i in range(count + 1):
        near = GeomAPI_ProjectPointOnCurve(one.Value(a + (b - a) * i / count), other)
        ends = [one.Value(a + (b - a) * i / count).Distance(other.Value(t))
                for t in (other.FirstParameter(), other.LastParameter())]
        most = max(most, min(([near.LowerDistance()] if near.NbPoints() else []) + ends))
    return most


def changed(p):
    """The curve of a case after its operation; `inserted` are knots that are added first."""
    curve = curve_of(p.degree, p.knots, p.points, p.weights)
    for t in p.inserted:
        curve.InsertKnot(t, 1, 0.0, True)
    if p.what == 'insert':
        if not curve.FirstParameter() <= p.t <= curve.LastParameter():
            raise Refused('the knot lies outside')
        curve.InsertKnot(p.t, p.times, 0.0, True)
    elif p.what == 'remove':
        remove(curve, p.t, p.times, p.tolerance)
    elif p.what == 'clean':
        clean(curve, p.tolerance)
    elif p.what == 'raise':
        curve.IncreaseDegree(p.to)
    return curve


def curve_told(p):
    original = curve_of(p.degree, p.knots, p.points, p.weights)
    if p.what == 'lower':
        if not 1 <= p.to <= p.degree:
            raise Refused('the degree is not between 1 and the old one')
        # Asked for C1 below degree 3 it answers with degree 3
        order = GeomAbs_C1 if p.to >= 3 else GeomAbs_C0
        lower = GeomConvert_ApproxCurve(original, p.tolerance, order, 1000, p.to)
        if not lower.HasResult() or lower.Curve().Degree() > p.to or farthest(lower.Curve(), original) > p.tolerance:
            raise Refused('OpenCascade finds no curve of that degree within the tolerance')
        return dict(told(original), within=1.0, degree=float(lower.Curve().Degree()))
    exact = getattr(p, 'exact', 1)
    if p.what == 'raise' and getattr(p, 'open_ends', 0):
        return dict(told(original), degree=float(p.to))
    result = changed(p)
    # Where the answer only stays within a tolerance, the old curve is what is compared
    found = told(result if exact else original)
    found['degree'] = float(result.Degree())
    if p.what in ('remove', 'clean'):
        if farthest(result, original) > p.tolerance:
            raise Refused('OpenCascade moves the curve farther than the tolerance')
        found['within'] = 1.0
    if exact:
        found.update(numbers(result))
    return found


# de Boor as a recursion over the levels, with homogeneous points. `k` is the step of the knots.
DEBOOR = '''
function homogeneous(i) = len(weights) == 0 ? [points[i][0], points[i][1], points[i][2], 1]
    : [points[i][0] * weights[i], points[i][1] * weights[i], points[i][2] * weights[i], weights[i]];
function level(d, k, t, r) = r > degree ? d[degree] : level([for (j = [0 : degree])
    j < r ? d[j] : let (i = k - degree + j, a = (t - knots[i]) / (knots[i + degree - r + 1] - knots[i]))
        d[j - 1] * (1 - a) + d[j] * a], k, t, r + 1);
function on(k, t) = let (h = level([for (j = [0 : degree]) homogeneous(k - degree + j)], k, t, 1))
    [h[0], h[1], h[2]] / h[3];
steps = [for (k = [degree : len(points) - 1]) if (knots[k] < knots[k + 1]) k];
'''


def scad_curve(base, size):
    chain = 'bar([for (k = steps, i = [0 : $fn]) (on(k, knots[k] + (knots[k + 1] - knots[k]) * i / $fn) - %s) / %s]);'
    return DEBOOR + CHORDS + chain % (list(base), size)


def curve(name, why, what, degree, knots, points, weights=(), base=(0, 0, 0), size=1, fn=(96, 192, 384), **more):
    extra = {k: more.pop(k) for k in ('t', 'times', 'to', 'tolerance', 'exact', 'open_ends') if k in more}
    extra['inserted'] = more.pop('inserted', [])
    plain = tuple(base) == (0, 0, 0) and size == 1
    return Case(name, why, dict(what=what, degree=degree, knots=knots, points=points, weights=list(weights), **extra),
                occt=curve_told, scad=scad_curve(base, size), scad_is=bar if plain else bar_length(size), fn=fn, **more)


def refused(name, why, maker, **given):
    given.setdefault('inserted', [])
    given.setdefault('weights', [])
    return Case(name, why, given, occt=maker, no_scad='only OpenCascade can refuse', refused=True)


# Surfaces. The points lie row after row along u, v runs fastest.

def surface_of(p):
    nu, nv = len(p.knots_u) - p.degree_u - 1, len(p.knots_v) - p.degree_v - 1
    if len(p.points) != nu * nv:
        raise Refused('the number of points does not fit the knots')
    poles, weights = TColgp_Array2OfPnt(1, nu, 1, nv), TColStd_Array2OfReal(1, nu, 1, nv)
    for i in range(nu):
        for j in range(nv):
            poles.SetValue(i + 1, j + 1, pnt(p.points[i * nv + j]))
            weights.SetValue(i + 1, j + 1, float(p.weights[i * nv + j]) if p.weights else 1.0)
    (u, mu), (v, mv) = distinct(p.knots_u), distinct(p.knots_v)
    knots = reals(u), reals(v), whole(mu), whole(mv), p.degree_u, p.degree_v
    if p.weights:
        return Geom_BSplineSurface(poles, weights, *knots)
    return Geom_BSplineSurface(poles, *knots)


def surface_numbers(s):
    nu, nv = s.NbUPoles(), s.NbVPoles()
    poles = [s.Pole(i, j) for i in range(1, nu + 1) for j in range(1, nv + 1)]
    u = [k for i in range(1, s.NbUKnots() + 1) for k in [s.UKnot(i)] * s.UMultiplicity(i)]
    v = [k for i in range(1, s.NbVKnots() + 1) for k in [s.VKnot(i)] * s.VMultiplicity(i)]
    found = {'poles': [c for p in poles for c in (p.X(), p.Y(), p.Z())], 'knots_u': u, 'knots_v': v}
    if s.IsURational() or s.IsVRational():
        found['weights'] = [s.Weight(i, j) / s.Weight(1, 1) for i in range(1, nu + 1) for j in range(1, nv + 1)]
    return found


GRID = 7


def grid_told(s, knots_u, knots_v, degree_u, degree_v):
    """The points at 7 x 7 even parameters, and the length and centre of the line through them in this order."""
    u0, u1 = knots_u[degree_u], knots_u[-degree_u - 1]
    v0, v1 = knots_v[degree_v], knots_v[-degree_v - 1]
    spots = [s.Value(u0 + (u1 - u0) * i / (GRID - 1), v0 + (v1 - v0) * j / (GRID - 1))
             for i in range(GRID) for j in range(GRID)]
    spots = [[q.X(), q.Y(), q.Z()] for q in spots]
    length, centre = 0.0, [0.0, 0.0, 0.0]
    for a, b in zip(spots, spots[1:]):
        step = math.dist(a, b)
        length += step
        centre = [c + (x + y) / 2 * step for c, x, y in zip(centre, a, b)]
    return {'length': length, 'centre': [c / length for c in centre], 'grid': [c for q in spots for c in q]}


def surface_clean(s, tolerance):
    again = True
    while again:
        again = False
        for i in range(2, s.NbUKnots()):
            if s.RemoveUKnot(i, s.UMultiplicity(i) - 1, tolerance):
                again = True
                break
        for i in range(2, s.NbVKnots()):
            if s.RemoveVKnot(i, s.VMultiplicity(i) - 1, tolerance):
                again = True
                break


def surface_told(p):
    original = surface_of(p)
    result = surface_of(p)
    for t in p.inserted_u:
        result.InsertUKnot(t, 1, 0.0, True)
    for t in p.inserted_v:
        result.InsertVKnot(t, 1, 0.0, True)
    spans = p.knots_u, p.knots_v, p.degree_u, p.degree_v
    if p.what == 'insert_u':
        result.InsertUKnot(p.t, p.times, 0.0, True)
    elif p.what == 'insert_v':
        result.InsertVKnot(p.t, p.times, 0.0, True)
    elif p.what == 'raise':
        result.IncreaseDegree(p.to_u, p.to_v)
    elif p.what == 'clean':
        surface_clean(result, p.tolerance)
    elif p.what == 'lower':
        if not (1 <= p.to_u <= p.degree_u and 1 <= p.to_v <= p.degree_v):
            raise Refused('the degrees are not between 1 and the old ones')
        lower = GeomConvert_ApproxSurface(original, p.tolerance, GeomAbs_C1, GeomAbs_C1, p.to_u, p.to_v, 100, 0)
        if not lower.HasResult():
            raise Refused('OpenCascade finds no surface of these degrees within the tolerance')
        found = lower.Surface()
        for i in range(21):
            for j in range(21):
                q = found.Value(p.knots_u[0] + (p.knots_u[-1] - p.knots_u[0]) * i / 20,
                                p.knots_v[0] + (p.knots_v[-1] - p.knots_v[0]) * j / 20)
                if GeomAPI_ProjectPointOnSurf(q, original).LowerDistance() > p.tolerance:
                    raise Refused('OpenCascade does not stay within the tolerance')
        return dict(grid_told(original, *spans), within=1.0)
    found = grid_told(result, *spans)
    if p.what == 'clean':
        found['within'] = 1.0
    found.update(surface_numbers(result))
    return found


SURFACE = '''
function h(i) = len(weights) == 0 ? [points[i][0], points[i][1], points[i][2], 1]
    : [points[i][0] * weights[i], points[i][1] * weights[i], points[i][2] * weights[i], weights[i]];
function level(d, U, p, k, t, r) = r > p ? d[p] : level([for (j = [0 : p])
    j < r ? d[j] : let (i = k - p + j, a = (t - U[i]) / (U[i + p - r + 1] - U[i])) d[j - 1] * (1 - a) + d[j] * a],
    U, p, k, t, r + 1);
function step(U, p, t, k) = k >= len(U) - p - 2 || t < U[k + 1] ? k : step(U, p, t, k + 1);
nv = len(knots_v) - degree_v - 1;
function across(i, k, v) = level([for (j = [0 : degree_v]) h(i * nv + k - degree_v + j)], knots_v, degree_v, k, v, 1);
function on(u, v) = let (a = step(knots_u, degree_u, u, degree_u), b = step(knots_v, degree_v, v, degree_v),
    q = level([for (i = [0 : degree_u]) across(a - degree_u + i, b, v)], knots_u, degree_u, a, u, 1))
    [q[0], q[1], q[2]] / q[3];
u0 = knots_u[degree_u]; u1 = knots_u[len(knots_u) - degree_u - 1];
v0 = knots_v[degree_v]; v1 = knots_v[len(knots_v) - degree_v - 1];
''' + CHORDS + 'bar([for (i = [0 : 6], j = [0 : 6]) on(u0 + (u1 - u0) * i / 6, v0 + (v1 - v0) * j / 6)]);'


def surface(name, why, what, degree_u, degree_v, knots_u, knots_v, points, weights=(), **more):
    extra = {k: more.pop(k) for k in ('t', 'times', 'to_u', 'to_v', 'tolerance') if k in more}
    extra['inserted_u'], extra['inserted_v'] = more.pop('inserted_u', []), more.pop('inserted_v', [])
    given = dict(what=what, degree_u=degree_u, degree_v=degree_v, knots_u=knots_u, knots_v=knots_v, points=points,
                 weights=list(weights), **extra)
    return Case(name, why, given, occt=surface_told, scad=SURFACE, scad_is=bar, **more)


def clamped(degree, inner=(), a=0.0, b=1.0):
    return [a] * (degree + 1) + list(inner) + [b] * (degree + 1)


R = math.sqrt(0.5)
ARCH = [[0, 0, 0], [4, 8, 0], [12, 0, 0]]
WAVE = [[0, 0, 0], [2, 5, 1], [6, 6, -2], [9, -1, 0], [13, 1, 4], [15, 7, 2], [19, 3, 0]]
HALF_CIRCLE = [[5, 0, 0], [5, 5, 0], [0, 5, 0], [-5, 5, 0], [-5, 0, 0]]
HALF_WEIGHTS = [1, R, 1, R, 1]
QUINTIC = [[0, 0, 0], [1, 6, 0], [5, 9, 3], [9, -4, 2], [12, 3, -1], [15, 4, 0]]

PATCH = [[i * 4, j * 3, [[0, 1, 0, 0], [2, 5, 4, 1], [1, 3, 6, 0], [0, 2, 1, -1], [1, 0, 2, 0]][i][j]]
         for i in range(5) for j in range(4)]
# A quarter of a cylinder of radius 6, height 10, in the plane of x and y
TUBE = [[6 * x, 6 * y, z] for x, y in ((1, 0), (1, 1), (0, 1)) for z in (0, 10)]
TUBE_WEIGHTS = [1, 1, R, R, 1, 1]

CASES = [
    curve('insert_in_a_bezier', 'One knot in the middle of a parabola: the corners are the halfway points.', 'insert',
          2, clamped(2), ARCH, t=0.5, times=1,
          formula=lambda p: {'poles': [0, 0, 0, 2, 4, 0, 8, 4, 0, 12, 0, 0], 'knots': [0, 0, 0, 0.5, 1, 1, 1]}),
    curve('insert_as_often_as_the_degree', 'The new knot then carries a point of the curve.', 'insert', 3,
          clamped(3, [1.0, 2.0, 3.0], 0.0, 4.0), WAVE, t=1.5, times=3),
    curve('insert_at_a_knot_with_weights', 'A half circle of two quarters gets its middle knot once more.', 'insert',
          2, [0, 0, 0, 1, 1, 2, 2, 2], HALF_CIRCLE, HALF_WEIGHTS, t=0.5, times=2,
          formula=lambda p: {'length': 5 * math.pi}),
    curve('insert_without_clamps', 'The knots run on beyond the ends.', 'insert', 3, list(range(11)), WAVE,
          t=4.5, times=1),
    curve('insert_far_away', 'A small curve a kilometre away.', 'insert', 3, clamped(3, [0.3, 0.55, 0.8]),
          [[1e6 + x, 1e6 + y, z] for x, y, z in WAVE], base=[1e6, 1e6, 0], t=0.45, times=2),
    curve('insert_beside_a_knot', 'A knot a billionth beside another one.', 'insert', 3,
          clamped(3, [1.0, 2.0, 3.0], 0.0, 4.0), WAVE, t=2.000000001, times=1),

    curve('take_out_one_knot', 'The parabola cut in two is one piece again.', 'remove', 2, clamped(2, [0.5]),
          [[0, 0, 0], [2, 4, 0], [8, 4, 0], [12, 0, 0]], t=0.5, times=1, tolerance=1e-7,
          formula=lambda p: {'poles': [0, 0, 0, 4, 8, 0, 12, 0, 0], 'knots': [0, 0, 0, 1, 1, 1]}),
    curve('take_out_inserted', 'Three equal knots are put in and two of them taken out.', 'remove', 3,
          clamped(3, [1.0, 2.0, 3.0], 0.0, 4.0), WAVE, inserted=[1.5, 1.5, 1.5], t=1.5, times=2, tolerance=1e-7),
    curve('take_out_with_weights', 'A parabola with weights cut in two is one piece again.', 'remove', 2,
          clamped(2, [0.5]), [[0, 0, 0], [8 / 3, 16 / 3, 0], [20 / 3, 16 / 3, 0], [12, 0, 0]], [1, 1.5, 1.5, 1],
          t=0.5, times=1, tolerance=1e-7,
          formula=lambda p: {'poles': [0, 0, 0, 4, 8, 0, 12, 0, 0], 'knots': [0, 0, 0, 1, 1, 1],
                             'weights': [1, 2, 1]}),
    curve('take_out_nearly', 'The knot goes only within a tolerance: one corner lies a ten-millionth beside.',
          'remove', 2, clamped(2, [0.5]), [[0, 0, 0], [2, 4, 0], [8, 4.000001, 0], [12, 0, 0]], t=0.5, times=1,
          tolerance=1e-5, exact=0),
    curve('clean_a_straight_line', 'Corners evenly on one line, degree 1: two points are left.', 'clean', 1,
          clamped(1, [1.0, 2.0, 3.0], 0.0, 4.0), [[3 * i, 2 * i, i] for i in range(5)], tolerance=1e-7,
          formula=lambda p: {'poles': [0, 0, 0, 12, 8, 4], 'length': 4 * math.sqrt(14)}),
    curve('clean_after_inserting', 'Six added knots all go, the true ones stay.', 'clean', 3,
          clamped(3, [1.0, 2.0], 0.0, 3.0), WAVE[:6], inserted=[0.5, 1.5, 1.5, 2.25, 2.25, 2.25], tolerance=1e-7),
    curve('raise_a_parabola', 'Degree 2 to 3: the middle corners lie two thirds of the way.', 'raise', 2, clamped(2),
          ARCH, to=3, formula=lambda p: {'poles': [0, 0, 0, 8 / 3, 16 / 3, 0, 20 / 3, 16 / 3, 0, 12, 0, 0]}),
    curve('raise_with_weights', 'A half circle of degree 5 is still a half circle.', 'raise', 2,
          [0, 0, 0, 1, 1, 2, 2, 2], HALF_CIRCLE, HALF_WEIGHTS, to=5, formula=lambda p: {'length': 5 * math.pi}),
    curve('raise_uneven_knots', 'Degree 3 to 6 with a double knot and uneven steps, in space.', 'raise', 3,
          clamped(3, [0.1, 0.7, 0.7], 0.0, 5.0), WAVE, to=6),
    # IncreaseDegree of OpenCascade changes such a curve: from [2, 7] and 26.005 mm long to [3, 9] and 41.050 mm.
    # So OpenCascade is only asked about the old curve, which a higher degree has to keep.
    curve('raise_without_clamps', 'The knots run on beyond the ends; only the shape is compared.', 'raise', 2,
          list(range(10)), WAVE, to=4, open_ends=1, exact=0),
    curve('lower_a_quintic', 'Degree 5 to 3 within a hundred-thousandth: more knots are needed.', 'lower', 5,
          clamped(5), QUINTIC, to=3, tolerance=1e-5),
    curve('lower_what_was_raised', 'A parabola written as a cubic comes back as degree 2.', 'lower', 3, clamped(3),
          [[0, 0, 0], [8 / 3, 16 / 3, 0], [20 / 3, 16 / 3, 0], [12, 0, 0]], to=2, tolerance=1e-6),
    curve('lower_with_weights', 'A half circle with weights, degree 2 to 2 on the lower side: 3 to 2.', 'lower', 3,
          [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2],
          [[5, 0, 0], [5, 10 * R / (1 + 2 * R), 0], [10 * R / (1 + 2 * R), 5, 0], [0, 5, 0],
           [-10 * R / (1 + 2 * R), 5, 0], [-5, 10 * R / (1 + 2 * R), 0], [-5, 0, 0]],
          [1, (1 + 2 * R) / 3, (1 + 2 * R) / 3, 1, (1 + 2 * R) / 3, (1 + 2 * R) / 3, 1], to=2, tolerance=1e-4,
          formula=lambda p: {'length': 5 * math.pi}),

    surface('surface_knot_along_u', 'One knot more along u, twice.', 'insert_u', 3, 2, clamped(3, [0.5]),
            clamped(2, [0.4]), PATCH, t=0.3, times=2),
    surface('surface_knot_along_v', 'A knot along v of a quarter cylinder with weights.', 'insert_v', 2, 1, clamped(2),
            clamped(1), TUBE, TUBE_WEIGHTS, t=0.25, times=1),
    surface('surface_raised', 'Degrees 2 and 1 to 4 and 3 of a quarter cylinder.', 'raise', 2, 1, clamped(2),
            clamped(1), TUBE, TUBE_WEIGHTS, to_u=4, to_v=3),
    surface('surface_cleaned', 'Added knots along both ways go again.', 'clean', 2, 2, clamped(2, [0.3, 0.6]),
            clamped(2, [0.5]), PATCH, inserted_u=[0.45, 0.45], inserted_v=[0.2, 0.8], tolerance=1e-7),
    surface('surface_lowered', 'Degrees 4 and 3 to 3 and 3 within a ten-thousandth.', 'lower', 4, 3, clamped(4),
            clamped(3), PATCH, to_u=3, to_v=3, tolerance=1e-4),

    refused('knot_that_holds_the_shape', 'Without this knot the curve would move by millimetres.',
            lambda p: remove(curve_of(p.degree, p.knots, p.points, []), p.t, 1, p.tolerance),
            what='remove', degree=2, knots=clamped(2, [0.5]), points=[[0, 0, 0], [2, 4, 0], [8, -4, 0], [12, 0, 0]],
            t=0.5, times=1, tolerance=1e-3),
    refused('joint_of_quarters', 'With weights the two quarters of a circle do not make one piece.',
            lambda p: remove(curve_of(p.degree, p.knots, p.points, p.weights), p.t, 1, p.tolerance),
            what='remove', degree=2, knots=[0, 0, 0, 1, 1, 2, 2, 2], points=HALF_CIRCLE, weights=HALF_WEIGHTS,
            t=1.0, times=1, tolerance=1e-7),
    refused('degree_nought', 'No curve has the degree 0.', curve_told, what='lower', degree=2, knots=clamped(2),
            points=ARCH, weights=[], to=0, tolerance=1.0),
    refused('knots_do_not_fit', 'One knot too few for these points.',
            lambda p: built(lambda: curve_of(p.degree, p.knots, p.points, [])),
            what='clean', degree=2, knots=[0, 0, 0, 1, 1],
            points=ARCH, tolerance=1e-3),
    refused('weight_below_nought', 'A weight below 0.',
            lambda p: built(lambda: curve_of(p.degree, p.knots, p.points, p.weights)),
            what='clean', degree=2, knots=clamped(2),
            points=ARCH, weights=[1, -1, 1], tolerance=1e-3),
]
