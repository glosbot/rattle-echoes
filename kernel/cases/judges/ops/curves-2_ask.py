# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The length of a drawn curve, its place nearest to a point, and its place after a length."""
import importlib
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.curves import ax2, built, pnt
from ops.curves_joined import chains, spline
from ops.curves_knots import curve_of

try:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeVertex
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.GC import GC_MakeSegment
    from OCP.GCPnts import GCPnts_AbscissaPoint
    from OCP.Geom import Geom_Circle, Geom_Ellipse, Geom_TrimmedCurve
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.gp import gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

curves = importlib.import_module('ops.curves-2_periodic')

# `kind` and the numbers of the drawing:
#   control   points, degree, closed       even knots; an open one is clamped at its ends
#   line      points: start, end
#   arc       points: centre, start, end   counter-clockwise
#   circle    points: centre               radii: r
#   ellipse   points: centre               radii: major along x, minor
# `ask` are the points whose nearest place is wanted, `along` the length after which a place is wanted.


def row_of(points, degree, closed):
    """The control spline as knots and points."""
    n = len(points)
    if closed:
        return curves.unrolled(degree, list(range(n + 1)), points)
    if n <= degree:
        raise Refused('too few points for the degree')
    return [0] * degree + list(range(n - degree + 1)) + [n - degree] * degree, points


def drawn(p):
    if p.kind == 'control':
        knots, points = row_of(p.points, int(p.degree), p.closed)
        return built(lambda: curve_of(int(p.degree), knots, points, []))
    if p.kind == 'line':
        return built(lambda: GC_MakeSegment(pnt(p.points[0]), pnt(p.points[1])).Value())
    place = ax2(p.points[0], (0, 0, 1), (1, 0, 0))
    if p.kind == 'ellipse':
        return built(lambda: Geom_Ellipse(place, float(p.radii[0]), float(p.radii[1])))
    if p.kind == 'circle':
        return built(lambda: Geom_Circle(place, float(p.radii[0])))
    turns = [math.atan2(q[1] - p.points[0][1], q[0] - p.points[0][0]) for q in p.points[1:]]
    return Geom_TrimmedCurve(Geom_Circle(place, math.dist(*p.points[:2])), turns[0], turns[1], True)


def answered(p):
    curve = drawn(p)
    walk = GeomAdaptor_Curve(curve)
    a, b = curve.FirstParameter(), curve.LastParameter()
    # In pieces, as `told` in curves.py measures
    found = {'length': sum(GCPnts_AbscissaPoint.Length_s(walk, a + (b - a) * i / 64, a + (b - a) * (i + 1) / 64, 1e-12)
                           for i in range(64))}
    edge = BRepBuilderAPI_MakeEdge(curve).Edge()
    places, far = [], []
    for q in p.ask:
        near = BRepExtrema_DistShapeShape(BRepBuilderAPI_MakeVertex(pnt(q)).Vertex(), edge)
        if not near.IsDone():
            raise RuntimeError('OpenCascade finds no nearest place')
        spots = {tuple(round(x, 6) for x in (s.X(), s.Y(), s.Z()))
                 for s in (near.PointOnShape2(i + 1) for i in range(near.NbSolution()))}
        if len(spots) > 1:
            raise RuntimeError('the case has several nearest places')
        s = near.PointOnShape2(1)
        places += [s.X(), s.Y(), s.Z()]
        far.append(near.Value())
    q, d = gp_Pnt(), gp_Vec()
    after = GCPnts_AbscissaPoint(1e-11, walk, float(p.along), a)
    walk.D1(after.Parameter(), q, d)
    d.Normalize()
    return dict(found, nearest=places, distance=far, place=[q.X(), q.Y(), q.Z()], way=[d.X(), d.Y(), d.Z()])


def by_hand(p):
    """A second way: the spline by blossoms, its length by Gauss, the nearest place by the golden section."""
    degree = int(p.degree)
    knots, points = row_of(p.points, degree, p.closed)
    points = np.array(points, float)
    first, last = knots[degree], knots[len(points)]

    def derived(t):
        span = max(i for i in range(degree, len(points)) if knots[i] < knots[i + 1] and (knots[i] <= t or i == degree))
        q = curves.blossom(degree, knots, points, span, [t] * degree)
        return q, degree * (curves.blossom(degree, knots, points, span, [t] * (degree - 1) + [t + 1]) - q)
    places, shares = np.polynomial.legendre.leggauss(12)
    length, parts = 0.0, 24 * (last - first)
    for i in range(parts):
        for x, w in zip(places, shares):
            length += w / 48 * np.linalg.norm(derived(first + (2 * i + 1 + x) / 48)[1])
    looks = [first + (last - first) * i / 600 for i in range(601)]
    spots = [derived(t)[0] for t in looks]
    nearest, distance = [], []
    for q in np.array(p.ask, float):
        i = min(range(601), key=lambda i: np.linalg.norm(spots[i] - q))
        a, b = looks[max(i - 1, 0)], looks[min(i + 1, 600)]
        # Halving where the way to the point stands square on the curve; at an end the end itself may be nearest
        slope = lambda t: float((derived(t)[0] - q) @ derived(t)[1])
        if slope(a) < 0 < slope(b):
            for _ in range(60):
                middle = (a + b) / 2
                a, b = (middle, b) if slope(middle) < 0 else (a, middle)
        else:
            a = b = a if slope(a) >= 0 else b
        s = derived((a + b) / 2)[0]
        nearest += s.tolist()
        distance.append(float(np.linalg.norm(s - q)))
    return {'length': float(length), 'nearest': nearest, 'distance': distance}


def control(name, why, points, degree, ask, along, closed=False, base=(0, 0, 0), size=1):
    given = dict(kind='control', points=points, degree=degree, closed=int(closed), radii=[0, 0], ask=ask, along=along)
    knots, all_ = row_of(points, degree, closed)
    row = spline(degree, knots, [list(q) for q in all_])
    scad = 'mine = %r;\n' % [row] + chains(3000, base, size).replace('r = pieces', 'r = mine')
    return Case(name, why, given, occt=answered, scad=scad, scad_is=lambda m: {'length': m.volume * size},
                formula=by_hand)


def simple(name, why, kind, points, ask, along, radii=(0, 0), formula=None):
    given = dict(kind=kind, points=points, degree=1, closed=0, radii=list(radii), ask=ask, along=along)
    return Case(name, why, given, occt=answered, no_scad='it knows neither lengths nor distances of curves',
                formula=formula)


def refused(name, why, kind, points, degree=1, closed=False, radii=(0, 0)):
    given = dict(kind=kind, points=points, degree=degree, closed=int(closed), radii=list(radii), ask=[[0, 0, 0]], along=1)
    return Case(name, why, given, occt=answered, no_scad='only OpenCascade can refuse', refused=True)


def put(points, size=1.0, far=(0, 0, 0)):
    return [[x * size + f for x, f in zip(q, far)] for q in points]


NET = [[0, 0, 0], [12, 30, 0], [40, 28, 0], [48, -10, 0], [75, -6, 0], [90, 20, 0]]
ASK = [[20, 35, 0], [60, -30, 0], [45, 12, 0], [-10, -5, 0], [100, 30, 0], [30, 5, 12]]
SPIKE = [[0, 0, 0], [40, 1, 0], [0, 2, 0], [40, 3, 0]]
CASES = [
    control('degree_1', 'a polygon', NET, 1, ASK[:2], 50),
    control('degree_2', 'a control spline of degree 2', NET, 2, ASK, 50),
    control('degree_3', 'the usual control spline', NET, 3, ASK, 50),
    control('degree_5', 'one polynomial piece', NET, 5, ASK, 50),
    control('closed_3', 'a closed one, which touches none of its points', NET, 3, ASK, 60, closed=True),
    control('closed_5', 'a closed one of degree 5', NET, 5, ASK, 60, closed=True),
    control('in_space', 'points off the plane of the sketch', [[*q[:2], 5 * (-1)**i] for i, q in enumerate(NET)], 3, ASK,
            50),
    control('there_and_back', 'a curve that nearly runs back on itself', SPIKE, 3, [[30, 0, 0], [5, 2.5, 0]], 20),
    control('on_the_curve', 'a point that lies on the curve has the distance 0 at its start', NET, 3, [[0, 0, 0]], 1),
    control('tiny', 'a curve of 0.1 mm', put(NET, 1e-3), 3, put(ASK, 1e-3), 0.05, size=1e-3),
    control('huge', 'a curve of 100 m', put(NET, 1e3), 3, put(ASK, 1e3), 5e4, size=1e3),
    control('far_away', 'ten metres away from the origin', put(NET, 1, (1e4, -1e4, 0)), 3, put(ASK, 1, (1e4, -1e4, 0)), 50,
            base=(1e4, -1e4, 0)),
    simple('line', 'a line, with points beside it and beyond its end', 'line', [[0, 0, 0], [30, 40, 0]],
           [[11, 23, 0], [33, 44, 0], [15, 20, 7]], 10, formula=lambda p: {
               'length': 50.0, 'nearest': [15, 20, 0, 30, 40, 0, 15, 20, 0], 'distance': [5, 5, 7],
               'place': [6, 8, 0], 'way': [0.6, 0.8, 0]}),
    simple('circle', 'a whole circle', 'circle', [[5, 5, 0]], [[23, 29, 0], [8, 9, 0]], 5 * math.pi, (10, 0),
           formula=lambda p: {'length': 20 * math.pi, 'nearest': [11, 13, 0, 11, 13, 0], 'distance': [20, 5],
                              'place': [5, 15, 0], 'way': [-1, 0, 0]}),
    simple('arc', 'a quarter; a point behind it is nearest to an end', 'arc', [[0, 0, 0], [3, 0, 0], [0, 3, 0]],
           [[3, -4, 0], [3, 3, 0]], 1, formula=lambda p: {
               'length': 1.5 * math.pi, 'nearest': [3, 0, 0, *[math.sqrt(4.5)] * 2, 0],
               'distance': [4, math.sqrt(18) - 3]}),
    simple('ellipse', 'a whole ellipse with half axes 5 and 3', 'ellipse', [[0, 0, 0]], [[0.2, 8, 0], [7, 0, 0]], 6, (5, 3)),
    refused('few_points', 'fewer points than the degree needs', 'control', NET[:3], 3),
    refused('no_length', 'a line from a point to itself', 'line', [[1, 1, 0], [1, 1, 0]]),
    refused('no_radius', 'an ellipse with a half axis below 0', 'ellipse', [[0, 0, 0]], radii=(5, -1)),
]
