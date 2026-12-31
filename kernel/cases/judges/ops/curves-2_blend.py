# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves that join the ends of two others with the same direction or the same bend."""
import math

import numpy as np
from numpy.polynomial.legendre import leggauss

from judge import Case
from occt import Refused
from ops.curves import bar, bar_length, built, pnt, told
from ops.curves_joined import QUARTER, arc, bezier, chains, line, oval, piece, rational_bezier, spline

try:
    from OCP.GCPnts import GCPnts_UniformAbscissa
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.Precision import Precision
    from OCP.gp import gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# The new curve is a Bezier curve. With the chord L between the ends, the unit direction d and the bend k (to the centre,
# over the radius squared) at an end, and the pull a: C' = a L d, and for the same bend C'' = (a L)^2 k. Both are taken
# from OpenCascade's own derivatives of the two curves, and the control points follow from the end formulas of Bezier.

MANY = 200


def way(curve, count=MANY):
    """`count` places that part a curve into pieces of the same length, as one row of numbers."""
    walk = GeomAdaptor_Curve(curve)
    found = GCPnts_UniformAbscissa(walk, count, 1e-11)
    if not found.IsDone() or found.NbPoints() != count:
        raise RuntimeError('OpenCascade does not part the curve')
    places = [curve.Value(found.Parameter(i + 1)) for i in range(count)]
    return [x for q in places for x in (q.X(), q.Y(), q.Z())]


def leaving(row, at_end):
    """Point, unit direction out of the piece, and bend at one end of it, by OpenCascade."""
    curve = piece(row)
    q, one, two = gp_Pnt(), gp_Vec(), gp_Vec()
    curve.D2(curve.LastParameter() if at_end else curve.FirstParameter(), q, one, two)
    q, one, two = (np.array([v.X(), v.Y(), v.Z()]) for v in (q, one, two))
    speed = np.linalg.norm(one)
    d = one / speed
    return q, d if at_end else -d, (two - d * (two @ d)) / speed**2


def net(p):
    ends = [leaving(row, end) for row, end in zip(p.pieces, p.at_end)]
    far = np.linalg.norm(ends[1][0] - ends[0][0])
    if pnt(ends[0][0]).IsEqual(pnt(ends[1][0]), Precision.Confusion_s()):
        raise Refused('for OpenCascade the two ends are the same point')
    n = 3 + sum(p.bend)
    rows = []
    for (q, d, k), same, pull in zip(ends, p.bend, p.pull):
        one = d * pull * far
        row = [q, q + one / n]
        if same:
            row.append(q + 2 * one / n + k * (pull * far)**2 / (n * (n - 1)))
        rows.append(row)
    return [x.tolist() for x in rows[0] + rows[1][::-1]]


def blended(p):
    points = net(p)
    curve = built(lambda: rational_bezier(points, [1] * len(points)))
    return dict(told(curve), way=way(curve))


def length(points, pieces=64):
    """Of a Bezier curve, by Gauss: 12 places in each of the pieces."""
    points = np.array(points, float)
    steps = np.diff(points, axis=0) * (len(points) - 1)
    places, shares = leggauss(12)
    n = len(steps) - 1
    t = ((np.arange(pieces)[:, None] * 2 + 1 + places) / (2 * pieces)).ravel()
    basis = np.array([math.comb(n, i) * t**i * (1 - t)**(n - i) for i in range(n + 1)])
    return float((np.linalg.norm(basis.T @ steps, axis=1).reshape(pieces, -1) @ shares).sum() / (2 * pieces))


def case(name, why, one, two, bend, pull=(1.0, 1.0), at_end=(1, 0), hand=None, base=(0, 0, 0), size=1, **more):
    """`hand` are the control points worked out by hand: OpenSCAD and the formula take them, without OpenCascade."""
    given = dict(pieces=[one, two], at_end=list(at_end), bend=list(bend), pull=list(pull))
    if hand is None:
        return Case(name, why, given, occt=blended, no_scad='it cannot derive a curve', **more)
    plain = tuple(base) == (0, 0, 0) and size == 1
    row = bezier(hand)
    return Case(name, why, given, occt=blended, scad='mine = %r;\n' % [row] + chains(3000, base, size).replace('r = pieces', 'r = mine'),
                scad_is=bar if plain else bar_length(size), formula=lambda p: {'length': length(hand)}, **more)


def refused(name, why, one, two, bend=(1, 1), pull=(1.0, 1.0), at_end=(1, 0)):
    given = dict(pieces=[one, two], at_end=list(at_end), bend=list(bend), pull=list(pull))
    return Case(name, why, given, occt=blended, no_scad='only OpenCascade can refuse', refused=True)


G1, G2, MIXED = (0, 0), (1, 1), (0, 1)
LEFT = line([-10, 0, 0], [0, 0, 0])
RIGHT = line([20, 10, 0], [30, 10, 0])
S = math.hypot(20, 10)
# A half circle of radius 5 around the origin, from (0, -5) over (5, 0) to (0, 5), where it runs to the left
HALF = arc([0, -5, 0], [5, 0, 0], [0, 5, 0])
# Radius 8 around (-20, -3), from (-20, 5) on: it begins to the left and bends down
NEXT = arc([-20, 5, 0], [-28, -3, 0], [-20, -11, 0])
WAVE = spline(3, [0, 0, 0, 0, 1, 2, 2, 2, 2], [[0, 0, 0], [5, 8, 0], [12, 4, 3], [18, -2, 6], [25, 3, 4]])
BACK = spline(3, [0, 0, 0, 0, 1.5, 2, 2, 2, 2], [[45, 10, 0], [50, 4, 2], [58, 9, 5], [64, 12, 2], [70, 6, 0]])


def circles(size=1.0, far=(0, 0, 0)):
    """The two arcs above, larger or smaller and elsewhere, and the control points between them by hand. The chord is
    20; the first radius is 5 and the second 8, both with the centre below."""
    def put(q):
        return [x * size + f for x, f in zip(q, far)]
    one = arc(*(put(q) for q in ([0, -5, 0], [5, 0, 0], [0, 5, 0])))
    two = arc(*(put(q) for q in ([-20, 5, 0], [-28, -3, 0], [-20, -11, 0])))
    hand = [[0, 5, 0], [-4, 5, 0], [-8, 5 - 400 / 5 / 20, 0], [-12, 5 - 400 / 8 / 20, 0], [-16, 5, 0], [-20, 5, 0]]
    return one, two, [put(q) for q in hand]


ONE, TWO, SIX = circles()
CASES = [
    case('one_line', 'a gap in a straight line: the blend is the line itself', LEFT, line([20, 0, 0], [30, 0, 0]), G2,
         hand=[[4 * i, 0, 0] for i in range(6)]),
    case('one_line_direction', 'the same with the direction alone', LEFT, line([20, 0, 0], [30, 0, 0]), G1,
         hand=[[0, 0, 0], [20 / 3, 0, 0], [40 / 3, 0, 0], [20, 0, 0]]),
    case('step', 'two lines side by side make an S without a bend at its ends', LEFT, RIGHT, G2,
         hand=[[0, 0, 0], [S / 5, 0, 0], [2 * S / 5, 0, 0], [20 - 2 * S / 5, 10, 0], [20 - S / 5, 10, 0], [20, 10, 0]]),
    case('step_direction', 'the same with the direction alone: the bend jumps', LEFT, RIGHT, G1,
         hand=[[0, 0, 0], [S / 3, 0, 0], [20 - S / 3, 10, 0], [20, 10, 0]]),
    case('step_pulled', 'with different pulls at the two ends', LEFT, RIGHT, G2, pull=(0.5, 1.6),
         hand=[[0, 0, 0], [S / 10, 0, 0], [S / 5, 0, 0], [20 - 3.2 * S / 5, 10, 0], [20 - 1.6 * S / 5, 10, 0],
               [20, 10, 0]]),
    case('corner', 'a corner of two lines that is rounded', LEFT, line([15, 15, 0], [15, 40, 0]), G2, pull=(1.2, 1.2),
         hand=[[0, 0, 0], [0.24 * 15 * math.sqrt(2), 0, 0], [0.48 * 15 * math.sqrt(2), 0, 0],
               [15, 15 - 0.48 * 15 * math.sqrt(2), 0], [15, 15 - 0.24 * 15 * math.sqrt(2), 0], [15, 15, 0]]),
    case('line_to_circle', 'straight at one end, bent with radius 8 at the other', line([10, 5, 0], [0, 5, 0]), NEXT, G2,
         hand=[[0, 5, 0], [-4, 5, 0], [-8, 5, 0], [-12, 5 - 400 / 8 / 20, 0], [-16, 5, 0], [-20, 5, 0]]),
    case('line_to_circle_mixed', 'the direction at the line and the bend at the circle: degree 4',
         line([10, 5, 0], [0, 5, 0]), NEXT, MIXED,
         hand=[[0, 5, 0], [-5, 5, 0], [-10, 5 - 400 / 8 / 12, 0], [-15, 5, 0], [-20, 5, 0]]),
    case('circle_to_circle', 'both ends bend, with different radii', ONE, TWO, G2, hand=SIX),
    case('circle_to_circle_direction', 'the same with the direction alone', HALF, NEXT, G1,
         hand=[[0, 5, 0], [-20 / 3, 5, 0], [-40 / 3, 5, 0], [-20, 5, 0]]),
    case('from_starts', 'both curves are left at their starts', arc([0, 5, 0], [5, 0, 0], [0, -5, 0]), NEXT, G2,
         at_end=(0, 0), hand=SIX),
    case('piece_backwards', 'a piece that runs backwards ends where it begins', arc([0, 5, 0], [5, 0, 0], [0, -5, 0], 1),
         NEXT, G2, hand=SIX),
    case('ellipse_to_parabola', 'an ellipse at an angle of 1 and a rational curve', oval([0, 0, 0], [0, 0, 1], [1, 0, 0],
         10, 4, 0.2, 1.0), bezier([[-15, 12, 0], [-20, 15, 0], [-25, 12, 0]], [1, 2, 1]), G2),
    case('splines', 'two free curves in space', WAVE, BACK, G2),
    case('splines_direction', 'the same with the direction alone', WAVE, BACK, G1),
    case('splines_mixed', 'the direction at the first, the bend at the second', WAVE, BACK, MIXED, pull=(0.8, 1.3)),
    case('out_of_plane', 'a line along x and a line along z that do not meet', LEFT, line([10, 10, 10], [10, 10, 30]),
         G2, hand=[[0, 0, 0], [math.sqrt(12), 0, 0], [2 * math.sqrt(12), 0, 0], [10, 10, 10 - 2 * math.sqrt(12)],
                   [10, 10, 10 - math.sqrt(12)], [10, 10, 10]]),
    case('rational_quarter', 'a quarter circle as a rational curve bends like a circle', line([5, -20, 0], [5, -10, 0]),
         QUARTER, G2, hand=[[5, -10, 0], [5, -8, 0], [5, -6, 0], [5 - 100 / 5 / 20, -4, 0], [5, -2, 0], [5, 0, 0]]),
    case('tiny', 'everything a thousandth of its size', *circles(1e-3)[:2], G2, hand=circles(1e-3)[2], size=1e-3),
    case('huge', 'everything a thousand times larger', *circles(1e3)[:2], G2, hand=circles(1e3)[2], size=1e3),
    case('far_away', 'ten metres away from the origin', *circles(1.0, (1e4, -1e4, 5e3))[:2], G2,
         hand=circles(1.0, (1e4, -1e4, 5e3))[2], base=(1e4, -1e4, 5e3)),
    case('narrow_gap', 'a gap of 0.01 mm in a line', LEFT, line([0.01, 0, 0], [5, 0, 0]), G2,
         hand=[[0.002 * i, 0, 0] for i in range(6)], size=1e-2),
    refused('touching', 'the two ends lie in one place', LEFT, line([0, 0, 0], [10, 5, 0])),
    refused('touching_direction', 'the same with the direction alone', HALF, line([0, 5, 0], [-10, 5, 0]), G1),
]
