# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Where a curve bends most and least, and its turning points."""
import math

from judge import Case
from occt import Refused
from ops.curves import built, pnt
from ops.curves_bend import dot, said, say, xyz
from ops.curves_offset import FULL, SCAD, array, bspline, conic, spline

try:
    from OCP.Geom2d import Geom2d_BSplineCurve, Geom2d_Ellipse, Geom2d_Hyperbola, Geom2d_Parabola, Geom2d_TrimmedCurve
    from OCP.Geom2dConvert import Geom2dConvert_BSplineCurveToBezierCurve
    from OCP.Geom2dLProp import Geom2dLProp_CLProps2d, Geom2dLProp_CurAndInf2d
    from OCP.GeomLProp import GeomLProp_CLProps
    from OCP.LProp import LProp_CIType
    from OCP.TColgp import TColgp_Array1OfPnt2d
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Ax22d, gp_Dir2d, gp_Pnt2d
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# Kinds, the same on both sides
MOST, LEAST, TURNING = 1, 2, 3


def unit(v):
    long = math.sqrt(dot(v, v))
    return [x / long for x in v]


def axes(p):
    """Of the plane of a conic: centre, x and y."""
    z, x = unit(p.z), unit(p.x)
    return p.centre, x, [z[1]*x[2] - z[2]*x[1], z[2]*x[0] - z[0]*x[2], z[0]*x[1] - z[1]*x[0]]


def flat_curve(p):
    """The curve in its own plane, and the axes of that plane."""
    if p.curve != 'spline':
        kind = {'ellipse': Geom2d_Ellipse, 'parabola': Geom2d_Parabola, 'hyperbola': Geom2d_Hyperbola}[p.curve]
        return kind(gp_Ax22d(gp_Pnt2d(0, 0), gp_Dir2d(1, 0), gp_Dir2d(0, 1)), *map(float, p.sizes)), axes(p)
    # Seen from its first point, all others lie in one plane parallel to xy
    first = p.points[0]
    knots = sorted(set(p.knots))
    curve = Geom2d_BSplineCurve(
        array(TColgp_Array1OfPnt2d, [gp_Pnt2d(float(q[0] - first[0]), float(q[1] - first[1])) for q in p.points]),
        array(TColStd_Array1OfReal, [float(w) for w in p.weights]),
        array(TColStd_Array1OfReal, [float(k) for k in knots]),
        array(TColStd_Array1OfInteger, [p.knots.count(k) for k in knots]), int(p.degree))
    return curve, (first, [1, 0, 0], [0, 1, 0])


def flat_occ(p):
    """With Geom2dLProp_CurAndInf2d. What it calls the smallest is the smallest radius, so the curve bends most there."""
    curve, (origin, x, y) = flat_curve(p)
    low, high = sorted(map(float, p.ends))
    look = Geom2dLProp_CurAndInf2d()
    # Of an ellipse it is asked for the whole round; a trimmed one that begins below 0 gives it no places
    look.Perform(curve if p.curve in ('spline', 'ellipse') else Geom2d_TrimmedCurve(curve, low, high))
    if not look.IsDone():
        raise Refused('OpenCascade finds no answer')
    kinds = {LProp_CIType.LProp_MinCur: MOST, LProp_CIType.LProp_MaxCur: LEAST, LProp_CIType.LProp_Inflection: TURNING}
    found = []
    for i in range(1, look.NbPoints() + 1):
        t = look.Parameter(i)
        while p.curve == 'ellipse' and t < low - 1e-9:
            t += FULL
        if low + 1e-6 * (high - low) < t < high - 1e-6 * (high - low):
            q = curve.Value(t)
            place = [o + a * q.X() + b * q.Y() for o, a, b in zip(origin, x, y)]
            bend = abs(Geom2dLProp_CLProps2d(curve, t, 2, 1e-12).Curvature())
            found.append((t, kinds[look.Type(i)], place, bend))
    return listed(sorted(found, reverse=p.ends[0] > p.ends[1]))


def listed(found):
    out = {'count': len(found)}
    for i, (_t, kind, place, bend) in enumerate(found):
        out.update({'kind%d' % i: kind, 'p%d' % i: place, 'bend%d' % i: bend})
    return out


def space_occ(p):
    """OpenCascade has the search only in a plane. In space its curvature is asked at many places and between them."""
    curve = bspline(p)
    low, high = map(float, p.ends)

    def bend(t):
        return GeomLProp_CLProps(curve, t, 2, 1e-12).Curvature()
    n = 2000
    places = [low + (high - low) * i / n for i in range(n + 1)]
    values = [bend(t) for t in places]
    found = []
    for i in range(1, n):
        for kind, sign in ((MOST, 1), (LEAST, -1)):
            if sign * values[i] > sign * values[i - 1] and sign * values[i] >= sign * values[i + 1]:
                a, b = places[i - 1], places[i + 1]
                for _ in range(80):
                    third = (b - a) / 3
                    if sign * bend(a + third) < sign * bend(b - third):
                        a += third
                    else:
                        b -= third
                found.append((a, kind, xyz(curve.Value(a)), bend(a)))
    return listed(found)


# The curvature of c0 at many places; where it is larger or smaller than on both sides, or turns to the other side, the
# place is made exact by thirds or by halves.
SEEK = '''low = min(ends); high = max(ends); m = 1500;
function bow(t) = cross(c1(t), c2(t)) / pow(norm(c1(t)), 3);
T = [for (i = [0 : m]) low + (high - low) * (i + 0.37) / (m + 0.9)];
K = [for (t = T) bow(t)];
function thirds(a, b, s, k = 0) = k == 70 ? (a + b) / 2 : let (h = (b - a) / 3)
    s * norm(bow(a + h)) < s * norm(bow(b - h)) ? thirds(a + h, b, s, k + 1) : thirds(a, b - h, s, k + 1);
function halves(a, b, v, k = 0) = k == 60 ? (a + b) / 2 : let (h = (a + b) / 2)
    bow(h) * v > 0 ? halves(h, b, v, k + 1) : halves(a, h, v, k + 1);
turns = [for (i = [0 : m - 1]) if (K[i] * K[i + 1] < 0) [halves(T[i], T[i + 1], K[i]), 3]];
function peak(i, s) = s * norm(K[i]) > s * norm(K[i - 1]) && s * norm(K[i]) >= s * norm(K[i + 1]);
most = [for (i = [1 : m - 1]) if (peak(i, 1)) [thirds(T[i - 1], T[i + 1], 1), 1]];
least = [for (i = [1 : m - 1]) if (peak(i, -1) && K[i - 1] * K[i] > 0 && K[i] * K[i + 1] > 0)
    [thirds(T[i - 1], T[i + 1], -1), 2]];
function sorted(v) = len(v) < 2 ? v : let (q = v[0][0]) concat(sorted([for (e = v) if (e[0] < q) e]),
    [v[0]], sorted([for (e = v) if (e[0] > q) e]));
up = sorted(concat(turns, most, least));
F = ends[0] < ends[1] ? up : [for (i = [1 : len(up)]) up[len(up) - i]];
count = [len(F)];
module out(place, bend) say(concat(count, [for (f = F) each concat([f[1]], (c0(f[0]) - base) * place,
    [f[1] == 3 ? 0 : norm(bow(f[0])) * bend])]));
'''
MORE = dict(SCAD, hyperbola='''X = x / norm(x); Z = z / norm(z); Y = cross(Z, X);
function ch(t) = (exp(t) + exp(-t)) / 2; function sh(t) = (exp(t) - exp(-t)) / 2;
function c0(t) = centre + X * (sizes[0] * ch(t)) + Y * (sizes[1] * sh(t));
function c1(t) = X * (sizes[0] * sh(t)) + Y * (sizes[1] * ch(t));
function c2(t) = c0(t) - centre;
''')


def read(place, bend, base):
    def result(m):
        found = said([('count', 1, 1)])(m)
        parts = [('count', 1, 1)]
        for i in range(round(found['count'][0])):
            parts += [('kind%d' % i, 1, 1), ('p%d' % i, 3, place), ('bend%d' % i, 1, bend)]
        found = said(parts)(m)
        for name in found:
            if name[0] == 'p':
                found[name] = [a + b for a, b in zip(found[name], base)]
        return found
    return result


def case(name, why, curve, ends, base=(0, 0, 0), place=100, bend=1000, occt=flat_occ, **more):
    scad = MORE[curve['curve']] + say([]).split('say(concat')[0] + 'base = %s;\n' % list(base) + SEEK
    scad += 'out(%s, %s);' % (place, bend)
    return Case(name, why, dict(curve, ends=ends), occt=occt, scad=scad, scad_is=read(place, bend, base), **more)


def places(*found):
    """Kind, place and curvature of each."""
    return lambda p: listed([(0, *one) for one in found])


def tips(a, b):
    """Of an ellipse walked from just before its first long end."""
    return places((MOST, [a, 0, 0], a / b ** 2), (LEAST, [0, b, 0], b / a ** 2), (MOST, [-a, 0, 0], a / b ** 2),
                  (LEAST, [0, -b, 0], b / a ** 2))


S_SHAPE = spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [10, 10, 0], [20, -10, 0], [30, 0, 0]])
CUBE = spline(3, [0, 0, 0, 0, 2, 2, 2, 2], [[-1, -1, 0], [-1 / 3, 1, 0], [1 / 3, -1, 0], [1, 1, 0]])
# y = x^3 bends most where 45 x^4 = 1
TOP = 45 ** -0.25
TOP_BEND = 6 * TOP / (1 + 9 * TOP ** 4) ** 1.5
TWISTED = spline(3, [-1] * 4 + [1.5] * 4, [[-1, 1, -1], [-1 / 6, -2 / 3, 1.5], [2 / 3, -0.25, -2.25],
                                           [1.5, 2.25, 3.375]])

CASES = [
    case('ellipse', 'The four ends of its axes.', conic('ellipse', [10, 4]), [-0.3, FULL - 0.3], formula=tips(10, 4)),
    case('ellipse_backwards', 'Walked backwards, the places come in the other order.', conic('ellipse', [10, 6]),
         [4, 1], formula=places((MOST, [-10, 0, 0], 10 / 36), (LEAST, [0, 6, 0], 6 / 100))),
    case('ellipse_tilted', 'In a tilted plane.', conic('ellipse', [7, 3], [1, 2, 3], [1, 2, 2], [2, 1, -2]), [1, 6]),
    case('ellipse_nearly_a_circle', 'The axes differ by a thousandth.', conic('ellipse', [10, 9.99]),
         [-0.3, FULL - 0.3], formula=tips(10, 9.99)),
    case('ellipse_thin', 'Fifty times as long as wide.', conic('ellipse', [50, 1]), [-0.3, FULL - 0.3],
         bend=100, formula=tips(50, 1)),
    case('ellipse_far_away', 'A tiny ellipse 100 m away.', conic('ellipse', [0.2, 0.1], [1e5, -1e5, 0]), [1, 6],
         base=[1e5, -1e5, 0], place=10000, bend=100),
    case('parabola', 'Its tip.', conic('parabola', [3]), [-5, 8], formula=places((MOST, [0, 0, 0], 1 / 6))),
    case('parabola_arm', 'An arm bends less and less: no special place.', conic('parabola', [3]), [2, 9],
         formula=places()),
    case('hyperbola', 'Its tip.', conic('hyperbola', [4, 3]), [-1, 1.5], formula=places((MOST, [4, 0, 0], 4 / 9))),
    case('cube', 'y = x^3 has a turning point and bends most on both sides of it.', CUBE, [0, 2],
         formula=places((MOST, [-TOP, -TOP ** 3, 0], TOP_BEND), (TURNING, [0, 0, 0], 0),
                        (MOST, [TOP, TOP ** 3, 0], TOP_BEND))),
    case('s_shape', 'A turning point in the middle.', S_SHAPE, [0, 1]),
    case('quintic', 'A curve of degree 5 with several of each kind.',
         spline(5, [0] * 6 + [1] * 6, [[0, 0, 0], [5, 20, 0], [15, -30, 0], [20, 40, 0], [30, -10, 0], [40, 5, 0]]),
         [0, 1]),
    case('with_weights', 'A cubic with unlike weights.',
         spline(3, [0] * 4 + [1] * 4, [[0, 0, 0], [5, 20, 0], [25, 20, 0], [30, 0, 0]], [1, 3, 2, 1]), [0, 1]),
    case('smooth_spline', 'A spline of degree 5 with an inner knot.',
         spline(5, [0] * 6 + [1] + [2] * 6, [[0, 0, 0], [8, 15, 0], [16, -20, 0], [24, 25, 0], [32, -5, 0], [40, 9, 0],
                                             [50, 0, 0]]), [0, 2]),
    case('straight', 'A straight spline has none.', spline(3, [0] * 4 + [1] * 4, [[0, 0, 0], [1, 2, 0], [2, 4, 0],
                                                                               [5, 10, 0]]), [0, 1], formula=places()),
    case('twisted_cube', '(t, t^2, t^3) in space bends most at 0, with 2.', TWISTED, [-1, 1.5], occt=space_occ,
         formula=places((MOST, [0, 0, 0], 2))),
    case('in_space', 'A cubic in space.',
         spline(3, [0] * 4 + [1] * 4, [[0, 0, 0], [12, 1, 6], [9, 14, -8], [2, 12, 9]]), [0, 1], occt=space_occ),
]
