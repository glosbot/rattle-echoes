# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The curve at one distance beside a curve."""
import math

from judge import Case
from occt import Refused, length_of
from ops.curves import CHORDS, ax2, bar, bar_length, built, edge, pnt, refused, told

try:
    from OCP.BRepBndLib import BRepBndLib
    from OCP.Bnd import Bnd_Box
    from OCP.GCPnts import GCPnts_AbscissaPoint
    from OCP.Geom import (Geom_BSplineCurve, Geom_Circle, Geom_Ellipse, Geom_Line, Geom_OffsetCurve, Geom_Parabola,
                          Geom_TrimmedCurve)
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.GProp import GProp_GProps
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Dir
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def array(kind, values):
    result = kind(1, len(values))
    for i, v in enumerate(values):
        result.SetValue(i + 1, v)
    return result


def bspline(p):
    knots = sorted(set(p.knots))
    return Geom_BSplineCurve(array(TColgp_Array1OfPnt, [pnt(q) for q in p.points]),
                             array(TColStd_Array1OfReal, [float(w) for w in p.weights]),
                             array(TColStd_Array1OfReal, [float(k) for k in knots]),
                             array(TColStd_Array1OfInteger, [p.knots.count(k) for k in knots]), int(p.degree))


def basis(p):
    """The whole curve of a case. Its parameters are those of our kernel."""
    if p.curve == 'line':
        return Geom_Line(pnt(p.origin), gp_Dir(*map(float, p.direction)))
    if p.curve == 'spline':
        return bspline(p)
    place = ax2(p.centre, p.z, p.x)
    kind = {'circle': Geom_Circle, 'ellipse': Geom_Ellipse, 'parabola': Geom_Parabola}[p.curve]
    return kind(place, *map(float, p.sizes))


def piece(p):
    """The segment of a case, walked from ends[0] to ends[1]."""
    low, high = sorted(map(float, p.ends))
    if p.curve == 'spline':
        curve = bspline(p)
        curve.Segment(low, high)
    else:
        curve = Geom_TrimmedCurve(basis(p), low, high)
    return curve if p.ends[0] < p.ends[1] else curve.Reversed()


def chain(curves, count=5):
    """What `told` gives, for several curves that follow each other."""
    limits, props, lengths = Bnd_Box(), GProp_GProps(pnt([0, 0, 0])), []
    for curve in curves:
        a, b = curve.FirstParameter(), curve.LastParameter()
        BRepBndLib.AddOptimal_s(edge(curve, a, b), limits, False, False)
        before = props.Mass()
        for i in range(64):
            props.Add(length_of(edge(curve, a + (b - a) * i / 64, a + (b - a) * (i + 1) / 64)))
        lengths.append(props.Mass() - before)
    limits.SetGap(0.0)
    middle = props.CentreOfMass()
    found = {'length': props.Mass(), 'centre': [middle.X(), middle.Y(), middle.Z()], 'box': list(limits.Get())}
    for i in range(count):
        way, k = props.Mass() * i / (count - 1), 0
        while k + 1 < len(curves) and way > lengths[k]:
            way, k = way - lengths[k], k + 1
        curve = curves[k]
        a, b = curve.FirstParameter(), curve.LastParameter()
        if i == count - 1:
            t = b
        elif i == 0:
            t = a
        else:
            t = GCPnts_AbscissaPoint(1e-10, GeomAdaptor_Curve(curve), way, a).Parameter()
        q = curve.Value(t)
        found['p%d' % i] = [q.X(), q.Y(), q.Z()]
    return found


# The same curves in OpenSCAD: c0(t), c1(t) and c2(t) are the point and its derivatives. Its angles are in degrees.
FRAME = '''R = 180 / PI;
X = x / norm(x); Z = z / norm(z); Y = cross(Z, X);
'''
ROUND = FRAME + '''function c0(t) = centre + X * (A * cos(t * R)) + Y * (B * sin(t * R));
function c1(t) = Y * (B * cos(t * R)) - X * (A * sin(t * R));
function c2(t) = centre - c0(t);
'''
SCAD = {
    'line': '''function c0(t) = origin + direction / norm(direction) * t;
function c1(t) = direction / norm(direction);
function c2(t) = [0, 0, 0];
''',
    'circle': 'A = sizes[0]; B = sizes[0];\n' + ROUND,
    'ellipse': 'A = sizes[0]; B = sizes[1];\n' + ROUND,
    'parabola': FRAME + '''f = sizes[0];
function c0(t) = centre + X * (t * t / (4 * f)) + Y * t;
function c1(t) = X * (t / (2 * f)) + Y;
function c2(t) = X / (2 * f);
''',
    # de Boor's scheme on the points times their weights; outside of the knots the first and last piece go on
    'spline': '''function span(K, n, p, t, i) = (i < n - 1 && t >= K[i + 1]) ? span(K, n, p, t, i + 1) : i;
function boor(d, K, p, s, t, r) = r > p ? d[0] : boor([for (j = [r : p]) let (i = s - p + j,
    a = (t - K[i]) / (K[i + p + 1 - r] - K[i])) d[j - r] * (1 - a) + d[j - r + 1] * a], K, p, s, t, r + 1);
function ev(P, K, p, t) = let (s = span(K, len(P), p, t, p)) boor([for (j = [0 : p]) P[s - p + j]], K, p, s, t, 1);
function der(P, K, p) = [for (i = [0 : len(P) - 2]) (P[i + 1] - P[i]) * (p / (K[i + p + 1] - K[i + 1]))];
function cut(K) = [for (i = [1 : len(K) - 2]) K[i]];
H = [for (i = [0 : len(points) - 1]) [points[i][0] * weights[i], points[i][1] * weights[i],
    points[i][2] * weights[i], weights[i]]];
H1 = der(H, knots, degree); K1 = cut(knots);
H2 = der(H1, K1, degree - 1); K2 = cut(K1);
function xyz(h) = [h[0], h[1], h[2]];
function w0(t) = ev(H, knots, degree, t)[3];
function w1(t) = ev(H1, K1, degree - 1, t)[3];
function w2(t) = ev(H2, K2, degree - 2, t)[3];
function c0(t) = xyz(ev(H, knots, degree, t)) / w0(t);
function c1(t) = (xyz(ev(H1, K1, degree - 1, t)) - c0(t) * w1(t)) / w0(t);
function c2(t) = (xyz(ev(H2, K2, degree - 2, t)) - c1(t) * (2 * w1(t)) - c0(t) * w2(t)) / w0(t);
''',
}

BESIDE = '''function unit(v) = v / norm(v);
side = ends[1] < ends[0] ? -1 : 1;
function pt(t) = c0(t) + unit(cross(c1(t), normal)) * (side * distance);
'''


def occ(p):
    n = gp_Dir(*map(float, p.normal))
    curve = Geom_OffsetCurve(piece(p), float(p.distance), n)
    return told(curve)


def no(p):
    return built(lambda: occ(p))


def case(name, why, curve, ends, normal, distance, base=(0, 0, 0), size=1, n='$fn', **more):
    scad = SCAD[curve['curve']] + BESIDE + CHORDS + 'tell(ends[0], ends[1], %s, %s, %s);' % (list(base), size, n)
    return Case(name, why, dict(curve, ends=ends, normal=normal, distance=distance), occt=occ, scad=scad,
                scad_is=bar if tuple(base) == (0, 0, 0) and size == 1 else bar_length(size), fn=(192, 384, 768), **more)


def line(origin, direction):
    return dict(curve='line', origin=origin, direction=direction)


def conic(kind, sizes, centre=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0)):
    return dict(curve=kind, centre=list(centre), z=list(z), x=list(x), sizes=sizes)


def spline(degree, knots, points, weights=None):
    return dict(curve='spline', degree=degree, knots=knots, points=points, weights=weights or [1] * len(points))


def turn(a, b, f):
    """By how much the tangent of a parabola turns, counted about its z, when one walks from a to b."""
    return math.atan(a / (2 * f)) - math.atan(b / (2 * f))


def parabola_length(a, b, f):
    def s(t):
        u = t / (2 * f)
        return f * (u * math.hypot(u, 1) + math.asinh(u))
    return abs(s(b) - s(a))


def round_ellipse(a, b):
    """The length of a whole ellipse, by the arithmetic and geometric mean."""
    x, y, total, power = float(a), float(b), (a * a - b * b) / 2, 0.5
    while abs(x - y) > 1e-15 * x:
        total, power = total + power * 2 * ((x - y) / 2) ** 2, power * 2
        x, y = (x + y) / 2, math.sqrt(x * y)
    return 2 * math.pi * (a * a - total) / x


def oval(a, b, d):
    """Of a whole ellipse moved out by d: the length grows by 2 pi d, the box by d."""
    return lambda p: {'length': round_ellipse(a, b) + 2 * math.pi * d, 'centre': [0, 0, 0],
                      'box': [-a - d, -b - d, 0, a + d, b + d, 0]}


WAVE = spline(3, [0, 0, 0, 0, 1, 2, 2, 2, 2], [[0, 0, 0], [4, 8, 0], [10, 9, 0], [15, -5, 0], [22, 1, 0]])
BOW = spline(2, [0, 0, 0, 1, 1, 1], [[0, 0, 0], [6, 9, 0], [12, 0, 0]], [1, 2.5, 1])
SPACE = spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [8, 1, 6], [9, 10, -3], [2, 12, 9]])
FULL = 6.283185307179586

CASES = [
    case('line_in_the_plane', 'A line moves to the right of the walk.', line([1, 2, 0], [3, 4, 0]), [0, 10], [0, 0,
        1], 2,
         formula=lambda p: {'length': 10, 'centre': [1 + 3 + 1.6, 2 + 4 - 1.2, 0]}),
    case('line_in_space', 'An oblique line with an oblique normal, to the left.', line([1, 2, 3], [2, -1, 2]), [-4, 8],
         [1, 1, 3], -5, formula=lambda p: {'length': 12}),
    case('circle_outwards', 'A circle walked to the left grows.', conic('circle', [5]), [0, FULL], [0, 0, 1], 2,
         formula=lambda p: {'length': 14 * math.pi, 'centre': [0, 0, 0], 'box': [-7, -7, 0, 7, 7, 0]}),
    case('circle_inwards_tilted', 'A tilted circle far from the origin shrinks to nearly nothing.',
         conic('circle', [5], [3, -2, 7], [1, 2, 2], [2, 1, -2]), [0, FULL], [1, 2, 2], -4.9,
         formula=lambda p: {'length': 0.2 * math.pi, 'centre': [3, -2, 7]}),
    case('arc_walked_backwards', 'Walked against its direction, the right side is the inner one.', conic('circle', [6]),
         [2.5, 0.5], [0, 0, 1], 1.5, formula=lambda p: {'length': 9}),
    case('circle_other_normal', 'The normal is not the axis of the circle: the result is no circle.',
         conic('circle', [10]), [0, 4], [0, 0.6, 0.8], 3),
    case('ellipse_outwards', 'Beside an ellipse lies no ellipse.', conic('ellipse', [10, 6]), [0, FULL], [0, 0, 1], 3,
         formula=oval(10, 6, 3)),
    case('ellipse_inwards', 'Inwards by less than the smallest radius of bend.', conic('ellipse', [10, 6]), [0, FULL],
         [0, 0, 1], -2, formula=oval(10, 6, -2)),
    case('ellipse_near_the_cusp', 'The smallest radius is 1.6, the distance 1.59.', conic('ellipse', [10, 4]), [0,
        FULL],
         [0, 0, 1], -1.59, formula=oval(10, 4, -1.59)),
    case('ellipse_far_away', 'A kilometre away.', conic('ellipse', [8, 5], [1e6, -1e6, 0]), [0.5, 4], [0, 0, 1], 1,
         base=[1e6, -1e6, 0]),
    case('parabola_piece', 'Inside of a parabola, over its tip.', conic('parabola', [4]), [-10, 6], [0, 0, 1], 3,
         formula=lambda p: {'length': parabola_length(-10, 6, 4) + 3 * turn(-10, 6, 4)}),
    case('parabola_backwards', 'A tilted parabola walked backwards.',
         conic('parabola', [2], [1, 2, 3], [1, 2, 2], [2, 1, -2]), [7, -1], [1, 2, 2], 5,
         formula=lambda p: {'length': parabola_length(7, -1, 2) + 5 * turn(7, -1, 2)}),
    case('spline_with_inflection', 'A cubic spline that bends both ways.', WAVE, [0, 2], [0, 0, 1], 1),
    case('spline_piece', 'A part of the spline, walked backwards, to the left.', WAVE, [1.7, 0.3], [0, 0, 1], -1.2),
    case('rational_spline', 'A conic with a heavy middle point.', BOW, [0, 1], [0, 0, 1], 1.5),
    case('space_curve', 'A curve in space keeps the distance square to it and to the normal.', SPACE, [0, 1], [0, 0,
        1], 2),
    case('tiny_on_huge', 'A circle of 1 km radius moved by 0.01 mm.', conic('circle', [1e6]), [0, 1], [0, 0, 1], 0.01,
         size=1e4, n=4000, formula=lambda p: {'length': 1e6 + 0.01}),
    refused('corner', 'A curve with a corner has no curve beside it there.', no,
            **spline(1, [0, 0, 1, 2, 2], [[0, 0, 0], [5, 0, 0], [5, 5, 0]]), ends=[0, 2], normal=[0, 0, 1], distance=1),
    refused('along_the_normal', 'A line along the normal has no side.', no, **line([0, 0, 0], [0, 0, 1]), ends=[0, 5],
            normal=[0, 0, 1], distance=1),
    refused('no_normal', 'A normal of length 0.', no, **conic('circle', [5]), ends=[0, 1], normal=[0, 0, 0],
        distance=1),
]
