# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A curve made longer up to a point: with the same direction, the same bend, the same change of the bend."""
import math

from judge import Case
from ops.curves import CHORDS, bar, bar_length, built, pnt, refused
from ops.curves_bend import dot, xyz
from ops.curves_offset import SCAD, WAVE, chain, conic, line, piece, spline

try:
    from OCP.Geom import Geom_BezierCurve
    from OCP.gp import gp_Dir, gp_Vec
    from OCP.TColgp import TColgp_Array1OfPnt
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# GeomLib.ExtendCurveToPoint gives its result by changing its argument, which does not reach Python. So OpenCascade gives
# the curve and its derivatives, and draws the new piece, whose polynomial is worked out here: P + T s + r2 s^2 / 2 +
# r3 s^3 / 6 as far as the order asks, by the length s, and one more power that leads to the point.


def by_length(d1, d2, d3):
    """The derivatives by the length: of the unit tangent d1 / |d1| by the rule for a quotient, once and once more."""
    square, half = dot(d1, d1), dot(d1, d2)
    v = math.sqrt(square)
    r2 = [b / square - a * half / square ** 2 for a, b in zip(d1, d2)]
    slope = (dot(d2, d2) + dot(d1, d3)) / square ** 2 - 4 * half ** 2 / square ** 3
    r3 = [(c / square - 3 * b * half / square ** 2 - a * slope) / v for a, b, c in zip(d1, d2, d3)]
    return [a / v for a in d1], r2, r3


def occ(p):
    old = piece(p)
    if not p.at_end:
        old = old.Reversed()
    end = old.LastParameter()
    # At the end of a trimmed piece or of a spline the derivatives are those of the last polynomial
    at, d = xyz(old.Value(end)), [xyz(old.DN(end, k)) for k in (1, 2, 3)]
    gp_Dir(gp_Vec(old.Value(end), pnt(p.point)))
    n, long = p.order + 1, math.dist(at, p.point)
    powers = [at]
    for k, r in enumerate(by_length(*d)[:p.order], 1):
        powers.append([x * long ** k / math.factorial(k) for x in r])
    powers.append([q - sum(row[i] for row in powers) for i, q in enumerate(map(float, p.point))])
    poles = TColgp_Array1OfPnt(1, n + 1)
    for j in range(n + 1):
        poles.SetValue(j + 1, pnt([sum(math.comb(j, k) / math.comb(n, k) * powers[k][i] for k in range(j + 1))
                                   for i in range(3)]))
    new = Geom_BezierCurve(poles)
    if p.result == 'new':
        return chain([new])
    return chain([old, new] if p.at_end else [new.Reversed(), old.Reversed()])


# The same with differences: the bend is asked at three places before the end, 0.0001 of the parameters apart.
DRAW = '''function unit(v) = v / norm(v);
a0 = at_end == 1 ? ends[0] : ends[1];
e = at_end == 1 ? ends[1] : ends[0];
way = e - a0; sg = way > 0 ? 1 : -1; h = abs(way) * 1e-4; te = e - way * 1e-10;
function r2(t) = let (T = unit(c1(t))) (c2(t) - T * (c2(t) * T)) / (c1(t) * c1(t));
P = c0(e); first = unit(c1(te)) * sg; second = r2(te);
third = (3 * second - 4 * r2(te - sg * h) + r2(te - 2 * sg * h)) / (2 * h * norm(c1(te)));
L = norm(point - P);
function known(s) = P + first * s + (order > 1 ? second * (s * s / 2) : [0, 0, 0]) + (order > 2 ? third * (s * s * s / 6) : [0, 0, 0]);
rest = point - known(L);
n = 4000;
old = [for (i = [0 : n]) c0(a0 + way * i / n)];
new = [for (i = [0 : n]) known(L * i / n) + rest * pow(i / n, order + 1)];
'''


def case(name, why, curve, ends, point, order, result='whole', at_end=1, base=(0, 0, 0), **more):
    scad = SCAD[curve['curve']] + DRAW + CHORDS
    scad += 'bar([for (q = result == "new" ? new : concat(old, new)) q - %s]);' % list(base)
    near = tuple(base) == (0, 0, 0)
    return Case(name, why, dict(curve, ends=ends, at_end=at_end, point=point, order=order, result=result), occt=occ,
                scad=scad, scad_is=bar if near else bar_length(), fn=(8, 16, 32), **more)


def no(p):
    return built(lambda: occ(p))


def bow(a, b, c):
    """The length of the parabola with these three control points, by the closed form of the integral."""
    def length(_p):
        u = [2 * (y - x) for x, y in zip(a, b)]
        w = [2 * (x - 2 * y + z) for x, y, z in zip(a, b, c)]
        ww, uw, uu = dot(w, w), dot(u, w), dot(u, u)
        rest = uu / ww - (uw / ww) ** 2

        def f(x):
            return (x * math.sqrt(x * x + rest) + rest * math.log(x + math.sqrt(x * x + rest))) / 2
        return {'length': math.sqrt(ww) * (f(1 + uw / ww) - f(uw / ww))}
    return length


CIRCLE = conic('circle', [5])
SPACE = spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [8, 1, 6], [9, 10, -3], [2, 12, 9]])
BOW = spline(2, [0, 0, 0, 1, 1, 1], [[0, 0, 0], [6, 9, 0], [12, 0, 0]], [1, 2.5, 1])

CASES = [
    case('line_straight_on', 'The point lies on the line itself.', line([0, 0, 0], [1, 2, 2]), [0, 6], [5, 10, 10], 1,
         formula=lambda p: {'length': 15, 'centre': [2.5, 5, 5]}),
    case('line_to_a_point_beside', 'A parabola that leaves along the line.', line([0, 0, 0], [1, 0, 0]), [0, 5],
         [11, 8, 0], 1, 'new', formula=bow([5, 0, 0], [10, 0, 0], [11, 8, 0])),
    case('line_with_bend', 'With the bend of the line, which is none.', line([0, 0, 0], [1, 0, 0]), [0, 5],
         [11, 8, 3], 2, 'new'),
    case('arc_direction', 'Only the direction of an arc.', CIRCLE, [0, 1.5], [-6, 7, 0], 1),
    case('arc_bend', 'Direction and bend of an arc.', CIRCLE, [0, 1.5], [-6, 7, 0], 2),
    case('arc_change_of_bend', 'Also the change of the bend, out of the plane.', CIRCLE, [0, 1.5], [-6, 7, 2], 3,
         'new'),
    case('ellipse_at_its_start', 'The other end, with a speed that changes.',
         conic('ellipse', [10, 4], [1, 2, 3], [1, 2, 2], [2, 1, -2]), [0.4, 2], [12, 6, -9], 3, at_end=0),
    case('parabola_backwards', 'Walked backwards.', conic('parabola', [2]), [6, -1], [3, -8, 0], 3),
    case('spline_bend', 'The last polynomial of a spline gives the bend.', WAVE, [0, 2], [28, 8, 0], 2),
    case('spline_change_of_bend', 'And its change.', WAVE, [0, 2], [28, 8, 4], 3, 'new'),
    case('spline_at_its_start', 'At the start.', WAVE, [0, 2], [-5, -3, 1], 3, at_end=0),
    case('space_curve', 'A curve that is twisted.', SPACE, [0, 1], [-4, 9, 14], 3),
    case('with_weights', 'A curve with weights.', BOW, [0, 1], [14, -9, 0], 3),
    case('very_near', 'A point 0.01 mm further on.', CIRCLE, [0, 1], [2.693, 4.2128, 0], 2),
    case('far_away', 'A hundred metres from the origin.', conic('circle', [5], [1e5, -1e5, 0]), [0, 1.5],
         [99994, -99993, 0], 2, base=[1e5, -1e5, 0]),
    refused('point_is_the_end', 'The curve ends there already.', no, **line([0, 0, 0], [1, 0, 0]), ends=[0, 5],
            at_end=1, point=[5, 0, 0], order=1, result='new'),
]
