# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Spline surfaces that have no seam, in one direction or in both."""
import importlib
import math

import numpy as np
from numpy.polynomial.legendre import leggauss

from judge import Case
from occt import Refused
from ops.curves import built, pnt
from ops.curves_knots import distinct, reals, whole

try:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.Geom import Geom_BSplineSurface
    from OCP.TColStd import TColStd_Array2OfReal
    from OCP.TColgp import TColgp_Array2OfPnt
    from OCP.gp import gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

curves = importlib.import_module('ops.curves-2_periodic')

# `points` has the point (i, j) of the directions u and v at i * count_v + j. What is compared: the area, 12 x 12 points at
# even parameters, and the volume that the surface shuts in, together with flat covers at z = constant where it is open:
# half the integral of (x, y, 0) * normal, to which such covers add nothing.


def rows(points, count_v):
    return [points[i:i + count_v] for i in range(0, len(points), count_v)]


def count(degree, knots, closed):
    return len(knots) - (1 if closed else degree + 1)


def surface(p):
    nu, nv = count(p.degree_u, p.knots_u, p.closed_u), count(p.degree_v, p.knots_v, p.closed_v)
    if nu * nv != len(p.points) or nv < 1:
        raise Refused('the number of knots does not fit the points')
    poles, weights = TColgp_Array2OfPnt(1, nu, 1, nv), TColStd_Array2OfReal(1, nu, 1, nv)
    for i in range(nu):
        for j in range(nv):
            poles.SetValue(i + 1, j + 1, pnt(p.points[i * nv + j]))
            weights.SetValue(i + 1, j + 1, float(p.weights[i * nv + j]) if p.weights else 1.0)
    (ku, tu), (kv, tv) = distinct(p.knots_u), distinct(p.knots_v)
    if p.closed_u:
        tu[0] = tu[-1]
    if p.closed_v:
        tv[0] = tv[-1]
    return built(lambda: Geom_BSplineSurface(poles, weights, reals(ku), reals(kv), whole(tu), whole(tv), int(p.degree_u),
                                             int(p.degree_v), bool(p.closed_u), bool(p.closed_v)))


def lattice(value, bounds, n=12):
    """n x n places at even parameters. The last ones of a closed direction are the first ones again."""
    a, b, c, d = bounds
    return [x for i in range(n) for j in range(n)
            for x in value(a + (b - a) * i / (n - 1), c + (d - c) * j / (n - 1))]


def shut_in(derived, knots_u, knots_v, pieces=6):
    """The volume, by Gauss between the knots, and the area in the same way."""
    places, shares = leggauss(8)
    def line(knots):
        steps = [(a + (b - a) * i / pieces, (b - a) / pieces) for a, b in zip(knots, knots[1:]) if b > a
                 for i in range(pieces)]
        return [(a + h * (1 + x) / 2, h * w / 2) for a, h in steps for x, w in zip(places, shares)]
    volume = area = 0.0
    for u, wu in line(knots_u):
        for v, wv in line(knots_v):
            q, du, dv = derived(u, v)
            n = np.cross(du, dv)
            volume += wu * wv * (q[0] * n[0] + q[1] * n[1]) / 2
            area += wu * wv * math.sqrt(n @ n)
    return abs(float(volume)), float(area)


def told(face, p):
    def derived(u, v):
        q, du, dv = gp_Pnt(), gp_Vec(), gp_Vec()
        face.D1(u, v, q, du, dv)
        return [np.array([w.X(), w.Y(), w.Z()]) for w in (q, du, dv)]
    ku, kv = sorted(set(p.knots_u)), sorted(set(p.knots_v))
    props = GProp_GProps()
    BRepGProp.SurfaceProperties_s(BRepBuilderAPI_MakeFace(face, 1e-7).Face(), props, 1e-9)
    value = lambda u, v: derived(u, v)[0].tolist()
    return {'area': props.Mass(), 'volume': shut_in(derived, ku, kv)[0],
            'lattice': lattice(value, (ku[0], ku[-1], kv[0], kv[-1]))}


def made(p):
    face = surface(p)
    if p.what == 'closing':
        if face.IsUClosed():
            face.SetUPeriodic()
        if face.IsVClosed():
            face.SetVPeriodic()
        closed = [float(face.IsUPeriodic()), float(face.IsVPeriodic())]
        if p.kinks != 'none':
            closed = [c if k not in p.kinks else kink(face, k, p) for c, k in zip(closed, 'uv')]
        if not any(closed):
            return {'closed': closed}
        return dict(told(face, p), closed=closed)
    return told(face, p)


def kink(face, which, p):
    """Whether OpenCascade can take the knot at the seam out once, within the limit. If not, there is a kink."""
    face = face.Copy()
    if which == 'u':
        face.SetUOrigin(2)
        index, degree = face.LastUKnotIndex() - 1, p.degree_u
        return float(face.RemoveUKnot(index, degree - 1, float(p.limit)))
    face.SetVOrigin(2)
    index, degree = face.LastVKnotIndex() - 1, p.degree_v
    return float(face.RemoveVKnot(index, degree - 1, float(p.limit)))


class Shape:
    """A second way without either judge: the surface by blossoms, and its derivatives."""

    def __init__(self, degrees, knots, closed, points, weights):
        self.degrees, self.closed = degrees, closed
        counts = [count(d, k, c) for d, k, c in zip(degrees, knots, closed)]
        net = np.array(curves.four(points, weights)).reshape(*counts, 4)
        flats = []
        for axis in (0, 1):
            if closed[axis]:
                flat, order = curves.unrolled(degrees[axis], knots[axis], list(range(counts[axis])))
                net = net.take(order, axis)
            else:
                flat = knots[axis]
            flats.append(flat)
        self.net, self.flats, self.knots = net, flats, knots

    def span(self, axis, t):
        flat, last = self.flats[axis], self.net.shape[axis]
        return max(i for i in range(self.degrees[axis], last)
                   if flat[i] < flat[i + 1] and (flat[i] <= t or i == self.degrees[axis]))

    def derived(self, u, v):
        (p, q), (fu, fv) = self.degrees, self.flats
        su, sv = self.span(0, u), self.span(1, v)
        def value(us, vs):
            line = {i: curves.blossom(q, fv, self.net[i], sv, vs) for i in range(su - p, su + 1)}
            return curves.blossom(p, fu, line, su, us)
        at = value([u] * p, [v] * q)
        du = p * (value([u] * (p - 1) + [u + 1], [v] * q) - at)
        dv = q * (value([u] * p, [v] * (q - 1) + [v + 1]) - at)
        place = at[:3] / at[3]
        return place, (du[:3] - place * du[3]) / at[3], (dv[:3] - place * dv[3]) / at[3]

    def formula(self):
        volume, area = shut_in(self.derived, *self.knots, pieces=4)
        bounds = [t for k in self.knots for t in (k[0], k[-1])]
        return {'volume': volume, 'area': area, 'lattice': lattice(lambda u, v: self.derived(u, v)[0].tolist(), bounds)}


# For OpenSCAD: $fn x $fn facets. `net` holds x w, y w, z w, w; the first direction goes around, the second one too or it
# ends in two flat covers. Between the steps the shares of the points are worked out once for each parameter.
FACETS = '''
function B(U, k, i, p, t) = p == 0 ? (i == k ? 1 : 0) :
    (U[i + p] > U[i] ? (t - U[i]) / (U[i + p] - U[i]) * B(U, k, i, p - 1, t) : 0)
    + (U[i + p + 1] > U[i + 1] ? (U[i + p + 1] - t) / (U[i + p + 1] - U[i + 1]) * B(U, k, i + 1, p - 1, t) : 0);
function add(v, i = 0) = i == len(v) - 1 ? v[i] : v[i] + add(v, i + 1);
function span(U, p, n, t) = max([for (i = [p : n - 1]) if (U[i] < U[i + 1] && (U[i] <= t || i == p)) i]);
function shares(U, p, n, t) = let (k = span(U, p, n, t)) [for (i = [k - p : k]) [i, B(U, k, i, p, t)]];
function even(U, p, n, i, m) = U[p] + (U[n] - U[p]) * i / m;
module skin(net, U, V, p, q, round_v, size) {
    nu = len(net); nv = len(net[0]); m = $fn; rings = round_v ? m : m + 1;
    su = [for (i = [0 : m - 1]) shares(U, p, nu, even(U, p, nu, i, m))];
    sv = [for (j = [0 : rings - 1]) shares(V, q, nv, even(V, q, nv, j, m))];
    pts = [for (j = [0 : rings - 1]) let (row = [for (i = [0 : nu - 1]) add([for (s = sv[j]) net[i][s[0]] * s[1]])])
        for (i = [0 : m - 1]) let (h = add([for (s = su[i]) row[s[0]] * s[1]])) [h[0], h[1], h[2]] / h[3] / size];
    at = function (i, j) (j % rings) * m + i % m;
    // Around a wall the first direction runs the other way than across a ring
    a = round_v ? 1 : 0; b = 1 - a;
    polyhedron(pts, concat(
        [for (j = [0 : m - 1], i = [0 : m - 1]) each
            [[at(i + b, j), at(i + a, j), at(i + a, j + 1)], [at(i + b, j), at(i + a, j + 1), at(i + b, j + 1)]]],
        round_v ? [] : [[for (i = [0 : m - 1]) i], [for (i = [m - 1 : -1 : 0]) (rings - 1) * m + i]]), convexity=10);
}
'''


def facets(shape, size):
    net, (U, V), (p, q) = shape.net, shape.flats, shape.degrees
    skin = 'skin(%r, %r, %r, %d, %d, %s, %r);' % (net.tolist(), list(U), list(V), p, q,
                                                  'true' if shape.closed[1] else 'false', size)
    return FACETS + skin


def case(name, why, degrees, knots, closed, points, weights=(), size=1.0, **more):
    given = dict(what='round', degree_u=degrees[0], degree_v=degrees[1], knots_u=knots[0], knots_v=knots[1],
                 closed_u=int(closed[0]), closed_v=int(closed[1]), points=points, weights=list(weights))
    shape = Shape(degrees, knots, closed, points, list(weights))
    return Case(name, why, given, occt=made, scad=facets(shape, size),
                scad_is=lambda m: {'volume': m.volume * size**3}, formula=lambda p: shape.formula(), **more)


def ended(name, why, degrees, knots, closed, points, weights=(), limit=1e-6, **more):
    """The same surface is given with two ends in every direction, and has to be found closed."""
    shape = Shape(degrees, knots, closed, points, list(weights))
    counts = [count(d, k, c) for d, k, c in zip(degrees, knots, closed)]
    net, own = np.array(curves.four(points, list(weights))).reshape(*counts, 4), list(knots)
    for axis in (0, 1):
        if closed[axis]:
            lines = [curves.clamped(degrees[axis], knots[axis], list(line)) for line in np.moveaxis(net, axis, 0)
                     .reshape(counts[axis], -1, 4).transpose(1, 0, 2)]
            own[axis] = lines[0][0]
            rest = net.shape[1 - axis]
            fresh = np.array([line for _, line in lines]).reshape(rest, -1, 4)
            net = fresh.transpose(1, 0, 2) if axis == 0 else fresh
    places, shares = curves.split(net.reshape(-1, 4))
    given = dict(what='closing', degree_u=degrees[0], degree_v=degrees[1], knots_u=own[0], knots_v=own[1], closed_u=0,
                 closed_v=0, points=places, weights=shares if weights else [], limit=limit, kinks='none')
    return Case(name, why, given, occt=made, scad=facets(shape, 1.0),
                scad_is=lambda m: {'volume': m.volume}, formula=lambda p: shape.formula(), **more)


def kinked(name, why, kinks, degrees, knots, points, limit=1e-6):
    given = dict(what='closing', degree_u=degrees[0], degree_v=degrees[1], knots_u=knots[0], knots_v=knots[1], closed_u=0,
                 closed_v=0, points=points, weights=[], limit=limit, kinks=kinks)
    return Case(name, why, given, occt=made, no_scad='it has no word for a kink')


def refused(name, why, degrees, knots, closed, points, weights=()):
    given = dict(what='round', degree_u=degrees[0], degree_v=degrees[1], knots_u=knots[0], knots_v=knots[1],
                 closed_u=int(closed[0]), closed_v=int(closed[1]), points=points, weights=list(weights))
    return Case(name, why, given, occt=made, no_scad='only OpenCascade can refuse', refused=True)


def tube(rings, around=7, wave=0.15):
    """Points around z, ring by ring in v: (radius, height), with a wave around. They stand by u first."""
    return [[r * (1 + wave * math.cos(2 * a)) * math.cos(a), r * (1 + wave * math.sin(3 * a)) * math.sin(a), z]
            for a in (2 * math.pi * i / around for i in range(around)) for r, z in rings]


def ring(major, minor, around=8, across=6, wave=0.0, far=(0, 0, 0)):
    """Points around a ring: u goes across the tube, v along the ring."""
    found = []
    for i in range(across):
        b = 2 * math.pi * i / across
        for j in range(around):
            a = 2 * math.pi * j / around
            r = major * (1 + wave * math.cos(3 * a)) + minor * math.cos(b)
            q = [r * math.cos(a), r * math.sin(a), minor * math.sin(b) + wave * 20 * math.sin(2 * a)]
            found.append([x + f for x, f in zip(q, far)])
    return found


# A torus in exact form: quarters of a circle, with the share R at every second point
R = math.sqrt(0.5)
QUARTERS = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)]
SEAMED = [0, 1, 1, 2, 2, 3, 3, 4, 4]


def torus(major, minor):
    points, weights = [], []
    for i, (c, s) in enumerate(QUARTERS):
        for j, (x, y) in enumerate(QUARTERS):
            points.append([(major + minor * c) * x, (major + minor * c) * y, minor * s])
            weights.append((R if i % 2 else 1.0) * (R if j % 2 else 1.0))
    return points, weights


def even(n):
    return list(range(n + 1))


VASE = [(12, 0), (16, 8), (7, 18), (10, 28), (13, 34)]
OPEN = [0, 0, 0, 0, 1, 2, 2, 2, 2]
UNEVEN = [0, 1, 1.5, 3, 4, 4.7, 6, 7]
WEIGHTS = [1 + (3 * i % 5) / 4 for i in range(35)]
TORUS = torus(20, 6)
# A wall with the outline of a drop: its tip stands at the seam
TIP = [[x * s, y * s, z] for x, y in [(0, 0), (30, 5), (28, 25), (-28, 25), (-30, 5), (0, 0)]
       for s, z in [(1, 0), (0.8, 10), (1.1, 20), (0.9, 30)]]
# The same outline carried around an axis, so that the other direction goes on smoothly
HOOP = curves.clamped(3, even(8), [np.array([math.cos(math.pi * i / 4), math.sin(math.pi * i / 4), 0, 1.0])
                                  for i in range(8)])
LOOP = [[float((40 + x / 3) * h[0]), float((40 + x / 3) * h[1]), y / 3]
        for x, y in [(0, 0), (30, 5), (28, 25), (-28, 25), (-30, 5), (0, 0)] for h in HOOP[1]]
END3 = [0, 0, 0, 0, 1, 2, 3, 3, 3, 3]
CASES = [
    case('vase', 'a wall that is closed around and ends above and below', (3, 3), (even(7), OPEN), (True, False),
         tube(VASE)),
    case('vase_uneven', 'uneven knots around', (3, 3), (UNEVEN, OPEN), (True, False), tube(VASE)),
    case('vase_weights', 'and different shares', (3, 3), (UNEVEN, OPEN), (True, False), tube(VASE), WEIGHTS),
    case('degree_2_1', 'low degrees: smooth around, straight upwards', (2, 1), (even(7), [0, 0, 1, 1]), (True, False),
         tube([(12, 0), (6, 20)])),
    case('degree_5_2', 'a high degree around', (5, 2), (even(7), [0, 0, 0, 1, 1, 1]), (True, False),
         tube([(12, 0), (20, 10), (6, 20)])),
    case('ring', 'closed in both directions', (3, 3), (even(6), even(8)), (True, True), ring(25, 8)),
    case('ring_waved', 'a ring that is no body of revolution', (3, 3), (even(6), even(8)), (True, True),
         ring(25, 8, wave=0.12)),
    case('ring_degrees', 'degree 2 across and 5 along', (2, 5), (even(6), even(8)), (True, True),
         ring(25, 8, wave=0.12)),
    case('torus', 'an exact torus from quarters of circles: 4 pi^2 R r and 2 pi^2 R r^2', (2, 2), (SEAMED, SEAMED),
         (True, True), *TORUS),
    case('tiny', 'a ring of 0.06 mm', (3, 3), (even(6), even(8)), (True, True),
         [[x / 1000 for x in q] for q in ring(25, 8)], size=1e-3),
    case('huge', 'a ring of 60 m', (3, 3), (even(6), even(8)), (True, True),
         [[x * 1000 for x in q] for q in ring(25, 8)], size=1e3),
    ended('from_ends_vase', 'a wall with a seam that is smooth across it', (3, 3), (UNEVEN, OPEN), (True, False),
          tube(VASE)),
    ended('from_ends_weights', 'the same with shares', (3, 3), (UNEVEN, OPEN), (True, False), tube(VASE), WEIGHTS),
    ended('from_ends_ring', 'a ring with two seams', (3, 3), (even(6), even(8)), (True, True), ring(25, 8, wave=0.12)),
    ended('from_ends_torus', 'the exact torus with two seams', (2, 2), (SEAMED, SEAMED), (True, True), *TORUS),
    kinked('drop', 'a wall with a sharp edge at the seam stays as it is', 'u', (3, 3), (END3, [0] * 4 + [1] * 4), TIP),
    kinked('drop_around', 'a sharp edge at one seam, and the other seam is smooth', 'u', (3, 3), (END3, HOOP[0]), LOOP),
    refused('knots_missing', 'one knot too few around', (3, 3), (even(6), OPEN), (True, False), tube(VASE)),
    refused('knots_fall', 'a knot below the one before', (3, 3), ([0, 1, 3, 2, 4, 5, 6, 7], OPEN), (True, False),
            tube(VASE)),
    refused('weight_zero', 'a share of 0', (3, 3), (even(7), OPEN), (True, False), tube(VASE), [0] + [1] * 34),
]
