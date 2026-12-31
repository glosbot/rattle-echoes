# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Closed splines that have no seam: one round of knots and points."""
import importlib
import math

import numpy as np
from numpy.polynomial.legendre import leggauss

from judge import Case
from occt import Refused
from ops.curves import bar, bar_length, built, pnt, told
from ops.curves_joined import chains, spline
from ops.curves_knots import curve_of, distinct, reals, whole

try:
    from OCP.Geom import Geom_BSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt
except ImportError:
    pass        # occt.py says that OpenCascade is missing

way = importlib.import_module('ops.curves-2_blend').way

# Our round has one knot more than points; point i counts from knot i - degree to knot i + 1, over the seam as well.


def unrolled(degree, knots, points):
    """The same curve as an ordinary spline that begins and ends in the middle of its knots."""
    n, period = len(points), knots[-1] - knots[0]
    at = lambda i: knots[i % n] + period * (i // n)
    return [at(i) for i in range(-degree, n + degree + 1)], [points[i % n] for i in range(n + degree)]


def four(points, weights):
    return [np.array([*(x * w for x in q), w]) for q, w in zip(points, weights or [1.0] * len(points))]


def blossom(degree, flat, net, span, places):
    """The value of the polynomial of one step for a list of `degree` places (L. Ramshaw, 1989)."""
    d = [net[span - degree + j] for j in range(degree + 1)]
    for level in range(1, degree + 1):
        for j in range(degree, level - 1, -1):
            i = span - degree + j
            a = (places[level - 1] - flat[i]) / (flat[i + degree - level + 1] - flat[i])
            d[j] = d[j - 1] * (1 - a) + d[j] * a
    return d[degree]


def clamped(degree, knots, net):
    """The round as a spline that begins and ends in a point of its own: its knots and its points of any size."""
    flat, all_ = unrolled(degree, knots, net)
    inner = [k for k in knots if knots[0] < k < knots[-1]]
    own = [knots[0]] * (degree + 1) + inner + [knots[-1]] * (degree + 1)
    result = []
    for j in range(len(own) - degree - 1):
        k = next(k for k in range(j, j + degree + 1) if own[k] < own[k + 1])
        span = max(i for i in range(degree, len(all_)) if flat[i] <= own[k] and flat[i] < flat[i + 1])
        result.append(blossom(degree, flat, all_, span, own[j + 1:j + degree + 1]))
    return own, result


def split(net):
    """Points and weights from homogeneous numbers."""
    return [(q[:3] / q[3]).tolist() for q in net], [float(q[3]) for q in net]


def closed(p):
    """The curve as OpenCascade's own periodic one. Its first knot counts as often as the last one."""
    if len(p.knots) != len(p.points) + 1:
        raise Refused('the number of knots does not fit the points')
    values, times = distinct(p.knots)
    times[0] = times[-1]
    poles = TColgp_Array1OfPnt(1, len(p.points))
    for i, q in enumerate(p.points):
        poles.SetValue(i + 1, pnt(q))
    weights = p.weights or [1.0] * len(p.points)
    return built(lambda: Geom_BSplineCurve(poles, reals(weights), reals(values), whole(times), int(p.degree), True, True))


def round_told(p):
    curve = closed(p)
    if p.begin != 0:
        curve.SetOrigin(float(p.begin), 1e-12)
    found = dict(told(curve), way=way(curve))
    curve.SetNotPeriodic()
    found['poles'] = float(curve.NbPoles())
    return found


def closing(p):
    """A closed spline with two ends, made periodic. Then OpenCascade takes the knot at the seam out as often as the
    curve allows it within the limit. `closed` is 0 when it stays as often there as the degree: that is a kink."""
    curve = curve_of(p.degree, p.knots, p.points, p.weights)
    built(curve.SetPeriodic)
    # Knots are taken out only between others, so the curve gets another beginning
    period, seam = curve.Period(), curve.FirstParameter()
    curve.SetOrigin(2)
    index = curve.LastUKnotIndex() - 1
    if abs(curve.Knot(index) - seam - period) > 1e-9:
        raise RuntimeError('the seam is not where it was looked for')
    times = curve.Multiplicity(index)
    while times > 1 and curve.RemoveKnot(index, times - 1, float(p.limit)):
        times -= 1
    if times == p.degree:
        return {'closed': 0.0}
    curve.SetOrigin(seam, 1e-12)
    return dict(told(curve), way=way(curve), closed=1.0, smooth=float(p.degree - times))


def length(row, pieces=40):
    """By Gauss over the steps between the knots, with values of Cox and de Boor."""
    degree, knots, points, weights = row
    flat, net = unrolled(degree, knots, four(points, weights))
    places, shares = leggauss(12)
    total = 0.0
    for a, b in zip(knots, knots[1:]):
        if a == b:
            continue
        span = max(i for i in range(degree, len(net)) if flat[i] <= a and flat[i] < flat[i + 1])
        half = (b - a) / pieces / 2
        for i in range(pieces):
            for x, share in zip(places, shares):
                t = a + half * (2 * i + 1 + x)
                q = blossom(degree, flat, net, span, [t] * degree)
                # The derivative is degree times the difference of two blossoms, a unit apart
                d = degree * (blossom(degree, flat, net, span, [t] * (degree - 1) + [t + 1]) - q)
                total += half * share * np.linalg.norm((d[:3] - q[:3] / q[3] * d[3]) / q[3])
    return {'length': float(total)}


def drawn(degree, knots, points, weights, base, size, n):
    if knots[-1] == knots[-2]:
        # `step` of the drawing finds no step before a knot that ends the row twice
        own, net = clamped(degree, knots, four(points, weights))
        row = spline(degree, own, *split(net))
    else:
        flat, net = unrolled(degree, knots, list(zip(points, weights or [1.0] * len(points))))
        row = spline(degree, flat, [q for q, _ in net], [w for _, w in net])
    return 'mine = %r;\n' % [row] + chains(n, base, size).replace('r = pieces', 'r = mine')


def judges(degree, knots, points, weights, base=(0, 0, 0), size=1, n=3000):
    plain = tuple(base) == (0, 0, 0) and size == 1
    return dict(scad=drawn(degree, knots, points, weights, base, size, n), scad_is=bar if plain else bar_length(size),
                formula=lambda p: length((degree, knots, points, weights)))


def case(name, why, degree, knots, points, weights=(), begin=0, no_occt=None, **more):
    given = dict(what='round', degree=degree, knots=knots, points=points, weights=list(weights), begin=begin)
    return Case(name, why, given, occt=None if no_occt else round_told, no_occt=no_occt,
                **judges(degree, knots, points, list(weights), **more))


def ended(name, why, degree, knots, points, weights=(), limit=1e-6, more_knots=(), **more):
    """The same curve is given with two ends, and has to be found closed."""
    own, net = clamped(degree, knots, four(points, list(weights)))
    places, shares = split(net)
    given = dict(what='closing', degree=degree, knots=own, points=places, weights=shares if weights else [],
                 limit=limit)
    return Case(name, why, given, occt=closing, **judges(degree, knots, points, list(weights), **more))


def kinked(name, why, degree, knots, points, limit=1e-6):
    return Case(name, why, dict(what='closing', degree=degree, knots=knots, points=points, weights=[], limit=limit),
                occt=closing, no_scad='it has no word for a kink')


def refused(name, why, degree, knots, points, weights=()):
    given = dict(what='round', degree=degree, knots=knots, points=points, weights=list(weights), begin=0)
    return Case(name, why, given, occt=round_told, no_scad='only OpenCascade can refuse', refused=True)


FREE = [[20, 0, 0], [14, 12, 0], [0, 9, 0], [-13, 15, 0], [-20, 0, 0], [-8, -14, 0], [9, -11, 0]]
HIGH = [[20, 0, 3], [14, 12, -2], [0, 9, 5], [-13, 15, 0], [-20, 0, 4], [-8, -14, -3], [9, -11, 1]]
EVEN = [0, 1, 2, 3, 4, 5, 6, 7]
RAGGED = [0, 0.4, 2, 2.5, 4, 5.5, 6, 8]
SHARES = [1, 2, 0.5, 1, 3, 1, 0.7]
R = math.sqrt(0.5)
# A whole circle of radius 10 in four quarters: every second point is a corner of the square around it, with the share R.
# Every knot stands twice, that of the seam at the end.
SQUARE = [[10, 0, 0], [10, 10, 0], [0, 10, 0], [-10, 10, 0], [-10, 0, 0], [-10, -10, 0], [0, -10, 0], [10, -10, 0]]
DROP = [[0, 0, 0], [30, 5, 0], [28, 25, 0], [-28, 25, 0], [-30, 5, 0], [0, 0, 0]]


def put(points, size, far=(0, 0, 0)):
    return [[x * size + f for x, f in zip(q, far)] for q in points]


CASES = [
    case('degree_1', 'a closed polygon', 1, EVEN, FREE, n=2100),
    case('degree_2', 'even knots, the direction goes through everywhere', 2, EVEN, FREE),
    case('degree_3', 'even knots, the bend goes through everywhere', 3, EVEN, FREE),
    case('degree_5', 'even knots, smooth up to the fourth derivative', 5, EVEN, FREE),
    case('in_space', 'uneven knots and heights', 3, RAGGED, HIGH),
    case('weights', 'uneven knots and different shares', 3, RAGGED, HIGH, SHARES),
    case('weights_degree_5', 'the same of degree 5', 5, RAGGED, HIGH, SHARES),
    case('three_points', 'as few points as degree 3 has', 3, [0, 1, 2, 3], FREE[:3]),
    case('two_points', 'fewer points than the degree: they come back several times', 3, [0, 1, 3],
         [[10, 0, 0], [-10, 0, 4]], no_occt='its box and SetNotPeriodic read beyond the end of so few points and stop'),
    case('double_knot', 'one knot inside counts twice', 3, [0, 1, 2, 2, 4, 5, 6, 7], FREE),
    case('double_seam', 'the knot at the seam counts twice', 3, [0, 1, 2, 3, 4, 5, 6, 6], FREE),
    case('other_beginning', 'the same curve begins at another knot', 3, RAGGED, HIGH, SHARES, begin=2.5),
    case('begins_between', 'and between two knots', 3, RAGGED, HIGH, SHARES, begin=3.1),
    case('tiny', 'a curve of 0.04 mm', 3, EVEN, put(FREE, 1e-3), size=1e-3),
    case('huge', 'a curve of 40 m', 3, EVEN, put(FREE, 1e3), size=1e3),
    case('far_away', 'ten metres away from the origin', 3, RAGGED, put(HIGH, 1, (1e4, -1e4, 5e3)),
         base=(1e4, -1e4, 5e3)),
    ended('from_ends_2', 'a spline of degree 2 with two ends that is smooth where they meet', 2, EVEN, FREE),
    ended('from_ends_3', 'the same of degree 3', 3, RAGGED, HIGH),
    ended('from_ends_5', 'the same of degree 5', 5, RAGGED, HIGH),
    ended('from_ends_weights', 'the same with shares', 3, RAGGED, HIGH, SHARES),
    ended('from_ends_double', 'the direction goes through the seam, the bend jumps', 3, [0, 1, 2, 3, 4, 5, 6, 6], FREE),
    ended('from_ends_tiny', 'a small one', 3, EVEN, put(FREE, 1e-2), limit=1e-9, size=1e-2),
    kinked('drop', 'a drop with a tip at the seam is closed, but not without a seam', 3, [0, 0, 0, 0, 1, 2, 3, 3, 3, 3],
           DROP),
    kinked('drop_degree_2', 'the same of degree 2', 2, [0, 0, 0, 1, 2, 3, 4, 4, 4], DROP),
    refused('knots_missing', 'one knot too few', 3, EVEN[:-1], FREE),
    refused('knots_fall', 'a knot below the one before', 3, [0, 1, 3, 2, 4, 5, 6, 7], FREE),
    refused('weight_zero', 'a share of 0', 3, EVEN, FREE, [1, 1, 0, 1, 1, 1, 1]),
    refused('knot_too_often', 'a knot that counts more often than the degree tears the curve', 2,
            [0, 1, 2, 2, 2, 5, 6, 7], FREE),
]
