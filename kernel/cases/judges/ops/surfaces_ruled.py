# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Ruled: straight lines from one curve to another."""
from math import acos, ceil, cos, pi, radians, sin, sqrt

import numpy as np
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.Geom import Geom_BSplineCurve, Geom_BSplineSurface
from OCP.GeomFill import GeomFill
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal
from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
from OCP.gp import gp_Pnt

from judge import Case

# What all files surfaces*.py share. A curve is a list of numbers, in every program the same:
#   [0, x, y, z, x, y, z, ...]           a Bezier curve with these points; two of them are a line
#   [1, cx, cy, cz, nx, ny, nz, xx, xy, xz, r, from, to]   an arc: centre, axis, direction of the angle 0, radius, degrees
#   [2, x, y, z, w, x, y, z, w, ...]     a Bezier curve with weights
#   [3, x, y, z, x, y, z, ...]           a spline of degree 3 with even knots that begins and ends in its first and last point


def pieces(row):
    """Degree, inner knots with their numbers, points and weights of a curve; the parameter runs from 0 to 1."""
    kind, rest = int(row[0]), row[1:]
    if kind == 1:
        centre, up, along = (np.array(rest[k:k + 3], float) for k in (0, 3, 6))
        r, begin, end = rest[9], radians(rest[10]), radians(rest[11])
        count = max(1, ceil(abs(end - begin) / (pi / 2) - 1e-9))
        half = (end - begin) / (2 * count)
        across = np.cross(up, along)
        points, weights = [], []
        for i in range(2 * count + 1):
            a, w = begin + half * i, cos(half) if i % 2 else 1.0
            points.append(centre + (along * cos(a) + across * sin(a)) * (r / w))
            weights.append(w)
        return 2, [(i / count, 2) for i in range(1, count)], np.array(points), weights
    if kind == 2:
        table = np.array(rest, float).reshape(-1, 4)
        return len(table) - 1, [], table[:, :3], list(table[:, 3])
    points = np.array(rest, float).reshape(-1, 3)
    if kind == 3:
        count = len(points) - 3
        return 3, [(i / count, 1) for i in range(1, count)], points, [1.0] * len(points)
    return len(points) - 1, [], points, [1.0] * len(points)


def reals(values):
    array = TColStd_Array1OfReal(1, len(values))
    for i, value in enumerate(values):
        array.SetValue(i + 1, float(value))
    return array


def whole_numbers(values):
    array = TColStd_Array1OfInteger(1, len(values))
    for i, value in enumerate(values):
        array.SetValue(i + 1, int(value))
    return array


def curve(row):
    """The curve as OpenCascade has it."""
    degree, inner, points, weights = pieces(row)
    poles = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        poles.SetValue(i + 1, gp_Pnt(*map(float, p)))
    knots = [0.0] + [k for k, _ in inner] + [1.0]
    times = [degree + 1] + [n for _, n in inner] + [degree + 1]
    if all(w == 1.0 for w in weights):
        return Geom_BSplineCurve(poles, reals(knots), whole_numbers(times), degree)
    return Geom_BSplineCurve(poles, reals(weights), reals(knots), whole_numbers(times), degree)


def spline_surface(points, degrees, knots, weights=None):
    """A surface of OpenCascade from a net of points; `knots` has two lists of (place, number)."""
    points = np.asarray(points, float)
    nu, nv = points.shape[:2]
    poles, loads = TColgp_Array2OfPnt(1, nu, 1, nv), TColStd_Array2OfReal(1, nu, 1, nv)
    for i in range(nu):
        for j in range(nv):
            poles.SetValue(i + 1, j + 1, gp_Pnt(*map(float, points[i, j])))
            loads.SetValue(i + 1, j + 1, 1.0 if weights is None else float(weights[i][j]))
    lists = [reals([k for k, _ in side]) for side in knots] + [whole_numbers([n for _, n in side]) for side in knots]
    if weights is None:
        return Geom_BSplineSurface(poles, *lists, *degrees)
    return Geom_BSplineSurface(poles, loads, *lists, *degrees)


def face(surface, bounds=None):
    """The whole surface, or the part between two u and two v."""
    if bounds is None:
        made = BRepBuilderAPI_MakeFace(surface, 1e-7)
    else:
        made = BRepBuilderAPI_MakeFace(surface, *map(float, bounds), 1e-7)
    if not made.IsDone():
        raise ValueError('OpenCascade makes no face of it')
    return made.Face()


def at(row, t):
    """A point of a curve, `t` from 0 to 1. Without OpenCascade, for the formulas."""
    p = weighted(row, t)
    return p[:3] / p[3]


def weighted(row, t):
    """The point times its weight, and the weight, by de Boor's rule."""
    degree, inner, points, weights = pieces(row)
    knots = [0.0] * (degree + 1) + [k for k, n in inner for _ in range(n)] + [1.0] * (degree + 1)
    span = max(i for i in range(degree, len(points)) if knots[i] <= t or i == degree)
    net = [np.append(points[i] * weights[i], weights[i]) for i in range(span - degree, span + 1)]
    for r in range(1, degree + 1):
        for j in range(degree, r - 1, -1):
            low, high = knots[j + span - degree], knots[j + 1 + span - r]
            share = (t - low) / (high - low)
            net[j] = net[j - 1] * (1 - share) + net[j] * share
    return net[degree]


def exactly(function, degrees, inner=((), ())):
    """The surface of OpenCascade that is equal to a function of (u, v), when the function is a spline with these degrees and
    inner knots. The function gives three numbers, or four: the point times its weight, and the weight. It is asked at as
    many places as the net has points, and the equations for the net are solved."""
    knots = [[(0.0, d + 1), *map(tuple, k), (1.0, d + 1)] for d, k in zip(degrees, inner)]
    matrices, places = [], []
    for d, side in zip(degrees, knots):
        flat = np.repeat([k for k, _ in side], [n for _, n in side])
        count = len(flat) - d - 1
        place = [flat[i + 1:i + d + 1].mean() for i in range(count)]
        # Where a knot counts as often as the degree, one place falls on it; that is right
        matrices.append(np.linalg.inv(np.array([[basis(flat, d, i, t) for i in range(count)] for t in place])))
        places.append(place)
    given = np.array([[function(u, v) for v in places[1]] for u in places[0]], float)
    net = np.einsum('ai,bj,ijk->abk', *matrices, given)
    if net.shape[2] == 3:
        return spline_surface(net, degrees, knots)
    return spline_surface(net[:, :, :3] / net[:, :, 3:], degrees, knots, net[:, :, 3])


def basis(knots, degree, i, t):
    """The share of point i, by Cox and de Boor."""
    if degree == 0:
        last = t == knots[-1] and knots[i] < knots[i + 1] == t
        return 1.0 if knots[i] <= t < knots[i + 1] or last else 0.0
    low, high = knots[i + degree] - knots[i], knots[i + degree + 1] - knots[i + 1]
    one = (t - knots[i]) / low * basis(knots, degree - 1, i, t) if low > 0 else 0.0
    two = (knots[i + degree + 1] - t) / high * basis(knots, degree - 1, i + 1, t) if high > 0 else 0.0
    return one + two


def rim(rows, way, steps=4000):
    """How long the curves look along `way`, each step times its length across it: the area of the rim of a plate."""
    total = 0.0
    for row in rows:
        line = np.array([at(row, k / steps) for k in range(steps + 1)])
        # Two sums, of which the finer one counts a third more, take away the first error
        long = [np.linalg.norm(np.cross(np.diff(line[::s], axis=0), way), axis=1).sum() for s in (2, 1)]
        total += long[1] + (long[1] - long[0]) / 3
    return total


# OpenSCAD: the same curves as functions, and a thin plate from the sheet to its copy, moved by `way`. Its surface is
# twice the sheet and the rim.
LIBRARY = '''
function part(r, i, n) = [for (k = [0 : n - 1]) r[1 + i * n + k]];
function casteljau(p, t) = len(p) == 1 ? p[0] : casteljau([for (i = [0 : len(p) - 2]) p[i] * (1 - t) + p[i + 1] * t], t);
function plain(q) = [q[0], q[1], q[2]] / q[3];
function corner(r, a, w) = let (c = [r[1], r[2], r[3]], n = [r[4], r[5], r[6]], x = [r[7], r[8], r[9]],
    p = c + (x * cos(a) + cross(n, x) * sin(a)) * r[10] / w) [p[0] * w, p[1] * w, p[2] * w, w];
function arc(r, t) = plain(arc4(r, t));
function arc4(r, t) = let (count = max(1, ceil(abs(r[12] - r[11]) / 90 - 1e-7)), i = min(count - 1, floor(t * count + 1e-9)),
    half = (r[12] - r[11]) / (2 * count), a = r[11] + 2 * half * i)
    casteljau([corner(r, a, 1), corner(r, a + half, cos(half)), corner(r, a + 2 * half, 1)], t * count - i);
function boor(k, i, n, t) = n == 0 ? ((k[i] <= t && t < k[i + 1]) ? 1 : 0)
    : (k[i + n] > k[i] ? (t - k[i]) / (k[i + n] - k[i]) * boor(k, i, n - 1, t) : 0)
    + (k[i + n + 1] > k[i + 1] ? (k[i + n + 1] - t) / (k[i + n + 1] - k[i + 1]) * boor(k, i + 1, n - 1, t) : 0);
function sum3(list, i = 0) = i == len(list) - 1 ? list[i] : list[i] + sum3(list, i + 1);
function spline3(r, t) = let (n = (len(r) - 1) / 3, k = [for (i = [0 : n + 3]) max(0, min(n - 3, i - 3)) / (n - 3)])
    t >= 1 ? part(r, n - 1, 3) : sum3([for (i = [0 : n - 1]) part(r, i, 3) * boor(k, i, 3, t)]);
function at4(r, t) = r[0] == 1 ? arc4(r, t) : let (p = at(r, t)) [p[0], p[1], p[2], 1];
function at(r, t) = r[0] == 0 ? casteljau([for (i = [0 : (len(r) - 1) / 3 - 1]) part(r, i, 3)], t)
    : r[0] == 1 ? arc(r, t)
    : r[0] == 2 ? plain(casteljau([for (i = [0 : (len(r) - 1) / 4 - 1]) let (q = part(r, i, 4)) [q[0] * q[3], q[1] * q[3], q[2] * q[3], q[3]]], t))
    : spline3(r, t);
module plate(s, way) {
  nu = len(s) - 1; nv = len(s[0]) - 1; m = (nu + 1) * (nv + 1);
  function n(i, j) = i * (nv + 1) + j;
  points = [for (row = s) for (p = row) p];
  polyhedron(concat(points, [for (p = points) p + way]), concat(
    [for (i = [0 : nu - 1]) for (j = [0 : nv - 1]) for (f = [[n(i, j), n(i + 1, j), n(i + 1, j + 1)], [n(i, j), n(i + 1, j + 1), n(i, j + 1)]]) f],
    [for (i = [0 : nu - 1]) for (j = [0 : nv - 1]) for (f = [[n(i, j), n(i + 1, j + 1), n(i + 1, j)], [n(i, j), n(i, j + 1), n(i + 1, j + 1)]]) [f[0] + m, f[1] + m, f[2] + m]],
    [for (i = [0 : nu - 1]) for (e = [[n(i + 1, 0), n(i, 0)], [n(i, nv), n(i + 1, nv)]]) for (f = [[e[0], e[1], e[1] + m], [e[0], e[1] + m, e[0] + m]]) f],
    [for (j = [0 : nv - 1]) for (e = [[n(0, j), n(0, j + 1)], [n(nu, j + 1), n(nu, j)]]) for (f = [[e[0], e[1], e[1] + m], [e[0], e[1] + m, e[0] + m]]) f]));
}
'''
THIN = 0.01


def plate(text, rims, up=(0, 0, 1), thin=THIN, **more):
    """The words for OpenSCAD: `text` defines s(u, v), `rims` are the curves around the sheet, `up` leads out of it."""
    way = np.array(up, float) * thin
    program = LIBRARY + text + '''
steps = $fn;
plate([for (i = [0 : steps]) [for (j = [0 : steps]) s(i / steps, j / steps)]], %s);''' % list(map(float, way))
    around = rim(rims, way)
    return dict(scad=program, scad_is=lambda m: {'area': (m.area - around) / 2}, **{'fn': (24, 48, 96), **more})


def ruled(p):
    return face(GeomFill.Surface_s(curve(p.curves[0]), curve(p.curves[1])))


def ring(z, r, begin=0, end=360, centre=(0, 0)):
    return [1, *centre, z, 0, 0, 1, 1, 0, 0, r, begin, end]


def line(a, b):
    return [0, *a, *b]


BETWEEN = 'function s(u, v) = at(curves[0], u) * (1 - v) + at(curves[1], u) * v;'


def rims(curves):
    ends = [line(at(curves[0], t), at(curves[1], t)) for t in (0.0, 1.0)]
    return [*curves, *(e for e in ends if np.linalg.norm(np.subtract(e[1:4], e[4:])) > 1e-9)]


def case(name, why, curves, up=(0, 0, 1), formula=None, **more):
    given = dict(curves=curves, **more.pop('given', {}))
    judge = {} if 'no_scad' in more else plate(BETWEEN, rims(curves), up, **{k: more.pop(k) for k in ('fn', 'thin') if k in more})
    return Case(name, why, given, occt=more.pop('occt', ruled), formula=formula, **judge, **more)


STANDS = 'the sheet stands upright and closes in itself, and a thin plate of it has no simple area'


def waist(r, high, turn):
    """The area between two equal circles whose angles are `turn` degrees apart: one integral up the straight lines."""
    x, w = np.polynomial.legendre.leggauss(60)
    phi, total = radians(turn), 0.0
    up = np.array([r * (cos(phi) - 1), r * sin(phi), high])
    for v, share in zip((x + 1) / 2, w / 2):
        round_ = np.array([-v * sin(phi), 1 - v + v * cos(phi), 0]) * r
        total += share * np.linalg.norm(np.cross(round_, up))
    return 2 * pi * total


def to_point(row, tip):
    """A surface whose second side is one point, with the weights of the first."""
    degree, inner, points, weights = pieces(row)
    net = np.array([[p, tip] for p in points])
    knots = [[(0, degree + 1), *inner, (1, degree + 1)], [(0, 2), (1, 2)]]
    return face(spline_surface(net, (degree, 1), knots, [[w, w] for w in weights]))


def area_of(sheet, n=40, parts=1):
    """The area of s(u, v) from 0 to 1 by Gauss' rule, with the derivatives from differences. `parts` is into how many even
    pieces both directions are divided, so that no inner knot lies in a piece."""
    x, w = np.polynomial.legendre.leggauss(n)
    x = np.concatenate([(k + (x + 1) / 2) / parts for k in range(parts)])
    w, h = np.tile(w / 2 / parts, parts), 1e-5
    total = 0.0
    for a, one in zip(x, w):
        for b, two in zip(x, w):
            du = (sheet(a + h, b) - sheet(a - h, b)) / (2 * h)
            dv = (sheet(a, b + h) - sheet(a, b - h)) / (2 * h)
            total += one * two * np.linalg.norm(np.cross(du, dv))
    return float(total)


def between(curves):
    return lambda u, v: at(curves[0], u) * (1 - v) + at(curves[1], u) * v


CROSS = [line((0, 0, 0), (20, 0, 6)), line((0, 15, 5), (20, 15, 0))]
WAVES = [[0, 0, 0, 0, 10, -4, 8, 20, 4, -6, 30, 0, 3], [0, 0, 20, 2, 15, 26, 9, 30, 20, 0]]
APART = [[3, 0, 0, 0, 5, 3, 4, 12, -2, 6, 20, 1, 0, 26, 0, 3, 30, 2, 5], line((0, 25, 8), (30, 25, 1))]
FAR = [[r[0], *[x + (10000, -20000, 5000)[k % 3] for k, x in enumerate(r[1:])]] for r in WAVES]
UNEVEN = [[0, 0, 0, 0, 0, 0, 0, 10, 0, 0], line((0, 5, 0), (10, 5, 0))]


def lens(r, chord, high):
    """The area between a flat arc and its chord."""
    half = acos((r - high) / r)
    return r * r * (half - sin(half) * cos(half))


CASES = [
    case('tube', 'Between two equal circles: a cylinder that closes in itself; its seam must not become an edge.',
         [ring(0, 8), ring(25, 8)], no_scad=STANDS, formula=lambda p: {'area': 2 * pi * 8 * 25, 'faces': 1}),
    case('funnel', 'Between two unlike circles: a cone.', [ring(0, 12), ring(10, 4)], no_scad=STANDS,
         formula=lambda p: {'area': pi * 16 * sqrt(164), 'faces': 1}),
    case('washer', 'Two circles in one plane: a flat ring.', [ring(3, 12), ring(3, 5)],
         formula=lambda p: {'area': pi * (144 - 25), 'centre': [0, 0, 3]}),
    case('turned_rings', 'The upper circle begins 60 degrees later: a waist (hyperboloid), no cylinder.',
         [ring(0, 10), ring(20, 10, 60, 420)], no_scad=STANDS,
         formula=lambda p: {'area': waist(10, 20, 60)}),
    case('saddle', 'Between two lines that do not meet: every point lies on two straight lines.', CROSS,
         formula=lambda p: {'area': area_of(between(p.curves))}),
    case('waves', 'Curves of unlike degree: 3 and 2 have to be brought to one degree.', WAVES,
         formula=lambda p: {'area': area_of(between(p.curves))}),
    case('knots', 'One side has inner knots, the other is a line.', APART),
    case('arc_and_line', 'An arc over its own chord: weights on one side only, and two corners in one point each.',
         [[1, 0, 0, 0, 0, 0, 1, 1, 0, 0, 10, 20, 160], line([10 * cos(radians(20)), 10 * sin(radians(20)), 0],
                                                          [10 * cos(radians(160)), 10 * sin(radians(160)), 0])],
         formula=lambda p: {'area': lens(10, 0, 10 - 10 * sin(radians(20)))}),
    case('triangle', 'Both curves begin in the same point: the sheet has three sides.',
         [[0, 0, 0, 0, 10, 0, 5, 20, 0, 0], [0, 0, 0, 0, 8, 8, 0, 12, 16, 2]]),
    case('to_a_point', 'A quarter of a slanted cone: the other side is a point.',
         [ring(0, 10, 10, 100), line((3, 2, 12), (3, 2, 12))],
         occt=lambda p: to_point(p.curves[0], p.curves[1][1:4])),
    case('far_away', 'The curves of `waves` 23 metres away: the digits must suffice.', FAR,
         no_scad='its files keep six digits: 23 metres away they say nothing below 0.1 mm',
         formula=lambda p: {'area': area_of(between(WAVES))}),
    case('tiny_on_huge', 'From a side of 0.02 mm to one of half a metre.',
         [line((0, 0, 0), (0.02, 0, 0)), [0, 0, 300, 0, 250, 310, 30, 500, 300, 0]]),
    case('even_lengths', 'A line whose parameter runs unevenly, joined at the same shares of the length: a flat square.',
         UNEVEN, given=dict(pairing='length'), no_scad='it is a flat square; the formula says all',
         occt=lambda p: face(GeomFill.Surface_s(curve(line((0, 0, 0), (10, 0, 0))), curve(p.curves[1]))),
         formula=lambda p: {'area': 50, 'centre': [5, 2.5, 0], 'edges': 4}),
]
