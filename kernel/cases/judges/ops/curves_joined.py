# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Several curves joined into one spline."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, ax2, bar, bar_length, built, pnt, told, value
from ops.curves_knots import curve_of

try:
    from OCP.GC import GC_MakeArcOfCircle, GC_MakeArcOfEllipse, GC_MakeSegment
    from OCP.Geom import Geom_BezierCurve
    from OCP.GeomConvert import GeomConvert_CompCurveToBSplineCurve
    from OCP.gp import gp_Elips
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing


# A piece is a row of numbers: its kind, 1 when it is walked backwards, and what the kind needs.
def line(a, b, back=0):
    return [0, back, *a, *b]


def arc(a, b, c, back=0):
    return [1, back, *a, *b, *c]


def bezier(points, weights=None, back=0):
    weights = weights or [1] * len(points)
    return [2, back] + [x for p, w in zip(points, weights) for x in (*p, w)]


def spline(degree, knots, points, weights=None, back=0):
    weights = weights or [1] * len(points)
    return [3, back, degree, len(knots), *knots] + [x for p, w in zip(points, weights) for x in (*p, w)]


def oval(centre, z, x, major, minor, start, end, back=0):
    """A piece of an ellipse from one angle to another, in radians."""
    return [4, back, *centre, *z, *x, major, minor, start, end]


def conic(start, apex, end, rho, back=0):
    return [5, back, *start, *apex, *end, rho]


def fours(numbers):
    return [numbers[i:i + 3] for i in range(0, len(numbers), 4)], numbers[3::4]


def rational_bezier(points, weights):
    poles, w = TColgp_Array1OfPnt(1, len(points)), TColStd_Array1OfReal(1, len(points))
    for i, (p, weight) in enumerate(zip(points, weights)):
        poles.SetValue(i + 1, pnt(p))
        w.SetValue(i + 1, float(weight))
    return Geom_BezierCurve(poles, w)


def piece(row):
    kind, back, d = int(row[0]), int(row[1]), list(row[2:])
    if kind == 0:
        curve = value(GC_MakeSegment(pnt(d[0:3]), pnt(d[3:6])))
    elif kind == 1:
        curve = value(GC_MakeArcOfCircle(pnt(d[0:3]), pnt(d[3:6]), pnt(d[6:9])))
    elif kind == 2:
        curve = rational_bezier(*fours(d))
    elif kind == 3:
        degree, count = int(d[0]), int(d[1])
        points, weights = fours(d[2 + count:])
        curve = curve_of(degree, d[2:2 + count], points, weights if len(set(weights)) > 1 else [])
    elif kind == 4:
        ellipse = gp_Elips(ax2(d[0:3], d[3:6], d[6:9]), d[9], d[10])
        curve = value(GC_MakeArcOfEllipse(ellipse, d[11], d[12], True))
    else:
        rho = d[9]
        curve = rational_bezier([d[0:3], d[3:6], d[6:9]], [1, rho / (1 - rho), 1])
    return curve.Reversed() if back else curve


def ends(curve):
    return [curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())]


def joined(p):
    curves = [built(lambda: piece(row)) for row in p.pieces]
    maker = built(lambda: GeomConvert_CompCurveToBSplineCurve(curves[0]))
    for i, curve in enumerate(curves[1:]):
        if not maker.Add(curve, p.gap, True):
            raise Refused('OpenCascade does not add curve %d: it is too far away' % (i + 1))
    whole = maker.BSplineCurve()
    if len(curves) > 1:
        # The result runs from the first curve to the last one, as ours does. OpenCascade keeps the way of the first.
        a, b = ends(curves[0]), ends(curves[1])
        free = max(a, key=lambda q: min(q.Distance(r) for r in b))
        far = [whole.Value(t).Distance(free) for t in (whole.FirstParameter(), whole.LastParameter())]
        if far[1] < far[0] - 1e-6:
            whole.Reverse()
    return whole


def joined_told(p):
    whole = joined(p)
    return dict(told(whole), degree=float(whole.Degree()))


# For OpenSCAD: `on(row, u)` is the point of a piece at the share u of its parameters.
PIECES = '''
function at(r, i) = [r[i], r[i + 1], r[i + 2]];
function hom(r, i) = [r[i] * r[i + 3], r[i + 1] * r[i + 3], r[i + 2] * r[i + 3], r[i + 3]];
function flat(h) = [h[0], h[1], h[2]] / h[3];
// de Boor over the levels
function level(d, U, p, k, t, l) = l > p ? d[p] : level([for (j = [0 : p])
    j < l ? d[j] : let (i = k - p + j, a = (t - U[i]) / (U[i + p - l + 1] - U[i])) d[j - 1] * (1 - a) + d[j] * a],
    U, p, k, t, l + 1);
function step(U, p, n, t, k) = k >= n - 1 || t < U[k + 1] ? k : step(U, p, n, t, k + 1);
function spline_at(r, u) = let (p = r[2], m = r[3], U = [for (i = [0 : m - 1]) r[4 + i]], n = m - p - 1,
    t = U[p] + (U[n] - U[p]) * u, k = step(U, p, n, t, p))
    flat(level([for (j = [0 : p]) hom(r, 4 + m + 4 * (k - p + j))], U, p, k, t, 1));
function bez(h, u) = len(h) == 1 ? h[0] : bez([for (i = [0 : len(h) - 2]) h[i] * (1 - u) + h[i + 1] * u], u);
function bezier_at(r, u) = flat(bez([for (i = [0 : (len(r) - 2) / 4 - 1]) hom(r, 2 + 4 * i)], u));
function arc_at(r, u) = let (a = at(r, 2), b = at(r, 5), c = at(r, 8), p = b - a, q = c - a, w = cross(p, q),
    o = a + (cross(w, p) * (q * q) + cross(q, w) * (p * p)) / (2 * (w * w)), x = a - o, y = cross(w / norm(w), x),
    t = atan2((c - o) * y, (c - o) * x), end = t <= 0 ? t + 360 : t) o + x * cos(end * u) + y * sin(end * u);
function oval_at(r, u) = let (o = at(r, 2), z = at(r, 5) / norm(at(r, 5)), x0 = at(r, 8),
    x1 = x0 - z * (x0 * z), x = x1 / norm(x1), y = cross(z, x),
    t = (r[13] + (r[14] - r[13]) * u) * 180 / PI) o + x * r[11] * cos(t) + y * r[12] * sin(t);
function conic_at(r, u) = let (w = r[11] / (1 - r[11]))
    flat(bez([concat(at(r, 2), 1), concat(at(r, 5) * w, w), concat(at(r, 8), 1)], u));
function on(r, u) = r[0] == 0 ? at(r, 2) * (1 - u) + at(r, 5) * u : r[0] == 1 ? arc_at(r, u)
    : r[0] == 2 ? bezier_at(r, u) : r[0] == 3 ? spline_at(r, u) : r[0] == 4 ? oval_at(r, u) : conic_at(r, u);
'''


def chains(n, base=(0, 0, 0), size=1):
    """A bar as long as `n` chords of every piece together, with its middle in the middle of them. The way from the end
    of one row to the start of the next is no part of it."""
    return PIECES + CHORDS + '''
function spot(r, i) = (on(r, i / %d) - %s) / %s;
l = [for (r = pieces, i = [0 : %d]) far(spot(r, i), spot(r, i + 1))];
m = [for (r = pieces, i = [0 : %d]) (spot(r, i) + spot(r, i + 1)) / 2 * far(spot(r, i), spot(r, i + 1))];
function add(v, i=0, s=[0, 0, 0]) = i == len(v) ? s : add(v, i + 1, s + v[i]);
translate(add(m) / total(l)) cube([total(l), 1, 1], center=true);''' % (n, list(base), size, n - 1, n - 1)


def case(name, why, pieces, gap=1e-7, base=(0, 0, 0), size=1, n=3000, **more):
    plain = tuple(base) == (0, 0, 0) and size == 1
    return Case(name, why, dict(pieces=pieces, gap=gap), occt=None if 'no_occt' in more else joined_told,
                scad=chains(n, base, size), scad_is=bar if plain else bar_length(size), **more)


def refused(name, why, pieces, gap=1e-7):
    return Case(name, why, dict(pieces=pieces, gap=gap), occt=joined, no_scad='only OpenCascade can refuse',
                refused=True)


R = math.sqrt(0.5)
UP = [0, 0, 1]
QUARTER = bezier([[5, 0, 0], [5, 5, 0], [0, 5, 0]], [1, R, 1])

CASES = [
    case('two_lines_at_a_corner', 'A corner keeps its knot.', [line([0, 0, 0], [6, 0, 0]), line([6, 0, 0], [6, 8, 0])],
         n=2, formula=lambda p: {'length': 14, 'box': [0, 0, 0, 6, 8, 0]}),
    case('line_arc_line', 'Smooth joints: a slot end in one curve.',
         [line([0, 0, 0], [10, 0, 0]), arc([10, 0, 0], [13, 3, 0], [10, 6, 0]), line([10, 6, 0], [0, 6, 0])],
         formula=lambda p: {'length': 20 + 3 * math.pi}),
    case('second_runs_backwards', 'The second curve is given the other way round and is turned.',
         [line([0, 0, 0], [4, 2, 1]), line([7, 9, 3], [4, 2, 1])], n=2,
         formula=lambda p: {'length': math.sqrt(21) + math.sqrt(62)}),
    case('first_runs_backwards', 'The first curve has to be turned to meet the second one.',
         [arc([0, 5, 0], [-5, 0, 0], [0, -5, 0]), line([0, 5, 0], [8, 5, 0])],
         formula=lambda p: {'length': 5 * math.pi + 8}),
    case('degrees_one_to_five', 'Lines, a parabola, a cubic and a quintic in space.',
         [line([0, 0, 0], [3, 0, 0]), bezier([[3, 0, 0], [6, 0, 0], [8, 3, 1]]),
          bezier([[8, 3, 1], [10, 6, 2], [9, 9, 4], [6, 10, 4]]),
          bezier([[6, 10, 4], [3, 11, 4], [1, 13, 6], [0, 9, 7], [-2, 8, 5], [-3, 5, 2]])]),
    case('rational_quarters_to_a_circle', 'Four quarters with weights close to a whole circle.',
         [QUARTER, bezier([[0, 5, 0], [-5, 5, 0], [-5, 0, 0]], [1, R, 1]),
          bezier([[-5, 0, 0], [-5, -5, 0], [0, -5, 0]], [1, R, 1]),
          bezier([[0, -5, 0], [5, -5, 0], [5, 0, 0]], [1, R, 1])],
         formula=lambda p: {'length': 10 * math.pi, 'centre': [0, 0, 0], 'box': [-5, -5, 0, 5, 5, 0]}),
    case('unlike_weights_at_the_joint', 'The same quarter with weights times seven, then a polynomial curve.',
         [bezier([[5, 0, 0], [5, 5, 0], [0, 5, 0]], [7, 7 * R, 7]), bezier([[0, 5, 0], [-4, 5, 0], [-6, 2, 3]])]),
    case('conics', 'A piece below and one above a parabola.',
         [conic([0, 0, 0], [2, 6, 0], [8, 6, 0], 0.3), conic([8, 6, 0], [14, 6, 0], [15, 0, 2], 0.75)]),
    case('ellipse_and_line', 'A quarter of a tilted ellipse, then its tangent.',
         [oval([1, 2, 3], [0, -0.6, 0.8], [1, 0, 0], 7, 3, 0.0, math.pi / 2), line([1, 4.4, 4.8], [-6, 4.4, 4.8])]),
    case('long_arc_first', 'An arc of 300 degrees, walked backwards, then a spline with inner knots.',
         [arc([5, 0, 0], [-5, 0, 0], [2.5, -5 * math.sqrt(0.75), 0], back=1),
          spline(3, [0, 0, 0, 0, 1, 2.5, 2.5, 4, 4, 4, 4],
                 [[5, 0, 0], [5, 3, 1], [8, 5, 0], [10, 2, -1], [12, 4, 0], [13, 8, 2], [16, 8, 0]])]),
    case('unlike_parameters', 'One curve runs over 0 to 1000, the next over a thousandth.',
         [spline(2, [0, 0, 0, 1000, 1000, 1000], [[0, 0, 0], [4, 6, 0], [9, 2, 0]]),
          spline(2, [5, 5, 5, 5.001, 5.001, 5.001], [[9, 2, 0], [14, -2, 0], [18, 3, 2]])]),
    case('gap_below_the_limit', 'The ends are a hundred-thousandth apart and meet.',
         [line([0, 0, 0], [10, 0, 0]), line([10, 1e-5, 0], [10, 10, 0])], gap=1e-4, n=2),
    case('one_curve_alone', 'A single arc becomes a spline.', [arc([5, 0, 0], [0, 5, 0], [-5, 0, 0])],
         formula=lambda p: {'length': 5 * math.pi}),
    case('short_on_long', 'A curve of a thousandth of a millimetre behind one of a metre.',
         [line([0, 0, 0], [1000, 0, 0]), line([1000, 0, 0], [1000, 0.001, 0])], base=[0, 0, 0], size=100, n=2),
    case('far_away', 'A kilometre away.',
         [line([1e6, 1e6, 0], [1000004, 1000000, 0]), arc([1000004, 1000000, 0], [1000006, 1000002, 0],
                                                          [1000004, 1000004, 0])],
         base=[1e6, 1e6, 0]),
    case('first_backwards_before_a_closed_pair', 'Two parabolas with the same ends and a tail; the first is backwards.',
         [bezier([[-5, 0, 0], [0, 8, 0], [5, 0, 0]]), bezier([[-5, 0, 0], [0, -8, 0], [5, 0, 0]]),
          line([5, 0, 0], [9, 0, 0])],
         # A chain exists: the first parabola from (5, 0) back to (-5, 0), the second one, the tail
         no_occt='OpenCascade keeps the way of the first curve and then does not add the third one'),
    refused('gap_above_the_limit', 'The ends are farther apart than allowed.',
            [line([0, 0, 0], [10, 0, 0]), line([10, 0.01, 0], [10, 10, 0])], gap=0.001),
    refused('curves_apart', 'Two curves that do not meet at all.',
            [line([0, 0, 0], [10, 0, 0]), arc([20, 0, 0], [25, 5, 0], [30, 0, 0])]),
    refused('no_length', 'A line from a point to itself.',
            [line([0, 0, 0], [10, 0, 0]), line([10, 0, 0], [10, 0, 0])]),
]
