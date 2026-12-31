# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweeps, pipes and springs that were refused, ended the program or took minutes."""
# A path is a list of pieces: [1, a, b] a line, [2, a, m, b] an arc through three points (as in `sweeps/parts.py`),
# [5, closed, x, y, z, ...] the curve of degree 3 through points, [6, r, pitch, turns] a right-handed helix around z,
# [7, start, apex, end, rho] a conic, [8, d, x, y, z, ...] the curve at the distance d beside an open curve through
# points (normal z). The curves are computed here: the parameter is the length of the straight ways between the points,
# the curve bends evenly in them, and an open end runs as the cubic through the four points next to it.
#
# A thread of two starts is judged in `threads_cut.py` (trapezoid_two_starts and others), so there is none here.
from math import pi, tau, cos, sin, radians, hypot

import numpy as np

import occt
from judge import Case
from ops import threads_coil as coil
from ops import threads_spring
from ops.threads_rod import spline as fitted

if not occt.MISSING:
    from OCP.BRep import BRep_Builder
    from OCP.TopoDS import TopoDS_Shell
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                    BRepBuilderAPI_Sewing)
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.Geom import Geom_BezierCurve, Geom_BSplineCurve, Geom_BSplineSurface
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array1OfReal, TColStd_Array2OfReal
    from OCP.TopAbs import TopAbs_SHELL
    from ops.sweeps import parts

Z = np.array([0.0, 0, 1])
GAUSS = np.polynomial.legendre.leggauss(24)


def quadrature(function, a, b, pieces=8):
    total = 0
    for k in range(pieces):
        low, high = a + (b - a) * k / pieces, a + (b - a) * (k + 1) / pieces
        for x, w in zip(*GAUSS):
            total = total + w * (high - low) / 2 * function((low + high) / 2 + (high - low) / 2 * x)
    return total


def unit(v):
    return v / np.linalg.norm(v)


# Curves: each has `cuts` (parameters where it has to be taken in pieces) and gives place and derivative

class Through:
    def __init__(self, points, closed):
        p = np.array(points, dtype=float).reshape(-1, 3)
        p = np.vstack([p, p[:1]]) if closed else p
        h = np.linalg.norm(np.diff(p, axis=0), axis=1)
        t = np.concatenate([[0], np.cumsum(h)])
        d = np.diff(p, axis=0) / h[:, None]
        n = len(p) - 1 if closed else len(p)
        a, b = np.zeros((n, n)), np.zeros((n, 3))
        for i in range(n):
            if closed or 0 < i < n - 1:
                before, after = h[i - 1], h[i % len(h)]
                a[i, (i - 1) % n] += after
                a[i, i] += 2 * (before + after)
                a[i, (i + 1) % n] += before
                b[i] = 3 * (after * d[i - 1] + before * d[i % len(d)])
            else:
                four = range(4) if i == 0 else range(n - 4, n)
                a[i, i] = 1
                b[i] = sum(p[k] * slope(t[list(four)], list(four).index(k), t[i]) for k in four)
        m = np.linalg.solve(a, b)
        m = np.vstack([m, m[:1]]) if closed else m
        self.closed, self.cuts = closed, [float(x) for x in t]
        self.spans = [np.array([p[i], p[i] + m[i] * h[i] / 3, p[i + 1] - m[i + 1] * h[i] / 3, p[i + 1]])
                      for i in range(len(h))]

    def __call__(self, t):
        i = min(max(int(np.searchsorted(self.cuts, t, side='right')) - 1, 0), len(self.spans) - 1)
        h = self.cuts[i + 1] - self.cuts[i]
        u, q = (t - self.cuts[i]) / h, self.spans[i]
        v = 1 - u
        place = q[0] * v ** 3 + 3 * q[1] * v * v * u + 3 * q[2] * v * u * u + q[3] * u ** 3
        way = 3 * ((q[1] - q[0]) * v * v + 2 * (q[2] - q[1]) * v * u + (q[3] - q[2]) * u * u) / h
        return place, way

    def bend(self, t):
        i = min(max(int(np.searchsorted(self.cuts, t, side='right')) - 1, 0), len(self.spans) - 1)
        h = self.cuts[i + 1] - self.cuts[i]
        u, q = (t - self.cuts[i]) / h, self.spans[i]
        return 6 * ((q[2] - 2 * q[1] + q[0]) * (1 - u) + (q[3] - 2 * q[2] + q[1]) * u) / h / h

    def edge(self):
        """One edge with the curve exactly."""
        poles = [self.spans[0][0]] + [q for span in self.spans for q in span[1:]]
        array = TColgp_Array1OfPnt(1, len(poles))
        for i, q in enumerate(poles, 1):
            array.SetValue(i, coil.point(q))
        mults = [4] + [3] * (len(self.spans) - 1) + [4]
        return BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(array, coil.reals(self.cuts), coil.whole_numbers(mults),
                                                         3)).Edge()


def slope(nodes, k, at):
    """The derivative at `at` of the polynomial that is 1 at node k and 0 at the others."""
    others = [x for j, x in enumerate(nodes) if j != k]
    total = 0.0
    for skip in range(len(others)):
        term = 1.0
        for j, x in enumerate(others):
            term *= 1.0 if j == skip else at - x
        total += term
    return total / np.prod([nodes[k] - x for x in others])


class Helix:
    closed = False

    def __init__(self, r, pitch, turns):
        self.r, self.rise, self.cuts = r, pitch / tau, [0.0, tau * turns]

    def __call__(self, t):
        return (np.array([self.r * cos(t), self.r * sin(t), self.rise * t]),
                np.array([-self.r * sin(t), self.r * cos(t), self.rise]))

    def edge(self):
        return coil.curve_edge(lambda t: self(t)[0], *self.cuts)


class Conic:
    closed, cuts = False, [0.0, 1.0]

    def __init__(self, row):
        self.p = np.array(row[:9], dtype=float).reshape(3, 3)
        rho = row[9]
        self.w = np.array([1, rho / (1 - rho), 1])

    def __call__(self, t):
        b = np.array([(1 - t) ** 2, 2 * t * (1 - t), t * t]) * self.w
        d = np.array([2 * t - 2, 2 - 4 * t, 2 * t]) * self.w
        place = b @ self.p / b.sum()
        return place, (d @ self.p - place * d.sum()) / b.sum()

    def edge(self):
        poles, weights = TColgp_Array1OfPnt(1, 3), TColStd_Array1OfReal(1, 3)
        for i in range(3):
            poles.SetValue(i + 1, coil.point(self.p[i]))
            weights.SetValue(i + 1, float(self.w[i]))
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles, weights)).Edge()


class Beside:
    closed = False

    def __init__(self, distance, base):
        self.d, self.base, self.cuts = distance, base, base.cuts

    def __call__(self, t):
        # Just inside the span, so that both sides of a knot give their own third derivative (which is not used)
        place, way = self.base(t)
        bend = self.base.bend(t)
        n, turn = np.cross(way, Z), np.cross(bend, Z)
        out = unit(n)
        return place + self.d * out, way + self.d * (turn - out * (out @ turn)) / np.linalg.norm(n)

    def edge(self):
        return coil.curve_edge(lambda t: self(t)[0], *self.cuts)


class Straight:
    closed, cuts = False, [0.0, 1.0]

    def __init__(self, row):
        self.a, self.b = np.array(row[:3], dtype=float), np.array(row[3:], dtype=float)

    def __call__(self, t):
        return self.a + (self.b - self.a) * t, self.b - self.a

    def edge(self):
        return parts.edge([1, *self.a, *self.b])


class Arc:
    closed, cuts = False, [0.0, 1.0]

    def __init__(self, row):
        self.row = row
        self.a = np.array(row[:3], dtype=float)
        a, m, b = np.array(row, dtype=float).reshape(3, 3)
        u, v = m - a, b - a
        w = np.cross(u, v)
        self.middle = a + (np.cross(w, u) * (v @ v) + np.cross(v, w) * (u @ u)) / (2 * w @ w)
        self.axis = unit(w)
        f, e = a - self.middle, b - self.middle
        self.angle = np.arctan2(self.axis @ np.cross(f, e), f @ e) % tau

    def __call__(self, t):
        f, k, q = self.a - self.middle, self.axis, self.angle * t
        g = f * cos(q) + np.cross(k, f) * sin(q)
        return self.middle + g, np.cross(k, g) * self.angle

    def edge(self):
        return parts.edge([2, *self.row])


def curve(piece):
    kind, rest = piece[0], piece[1:]
    if kind == 1:
        return Straight(rest)
    if kind == 2:
        return Arc(rest)
    if kind == 5:
        return Through(rest[1:], rest[0])
    if kind == 6:
        return Helix(*rest)
    if kind == 7:
        return Conic(rest)
    return Beside(rest[0], Through(rest[1:], False))


def length(path):
    total = 0.0
    for c in map(curve, path):
        total += sum(quadrature(lambda t: np.linalg.norm(c(t)[1]), a, b, 16) for a, b in zip(c.cuts, c.cuts[1:]))
    return float(total)


# OpenSCAD: rings of points joined to one polyhedron

def polyhedron(rows, closed, inner=None):
    """`rows`: rings with the same number of points, in walking order, each ring counter-clockwise seen from ahead."""
    n, m = len(rows[0]), len(rows)
    points = [p for r in rows for p in r] + ([p for r in inner for p in r] if inner else [])
    faces = []

    def quad(a, b, c, d):
        faces.append([a, b, c])
        faces.append([a, c, d])

    skins = [(0, False)] + ([(n * m, True)] if inner else [])
    for base, hole in skins:
        for k in range(m if closed else m - 1):
            for i in range(n):
                a, b = base + k * n + i, base + k * n + (i + 1) % n
                c, d = base + (k + 1) % m * n + (i + 1) % n, base + (k + 1) % m * n + i
                quad(*((a, d, c, b) if hole else (a, b, c, d)))
    if not closed:
        for k, first in ((0, True), (m - 1, False)):
            if inner:
                for i in range(n):
                    a, b = k * n + i, k * n + (i + 1) % n
                    c, d = n * m + b, n * m + a
                    quad(*((a, d, c, b) if first else (a, b, c, d)))
            else:
                faces.append([k * n + i for i in (range(n - 1, -1, -1) if first else range(n))])
    text = ', '.join('[%r, %r, %r]' % tuple(map(float, p)) for p in points)
    return 'polyhedron(points = [%s], faces = %s, convexity = 8);' % (text, [list(f)[::-1] for f in faces])


def by_fn(fn, make):
    """One text with the body for each number of facets."""
    return '\n'.join('if ($fn == %d) %s' % (n, make(n)) for n in fn)


def extremes(c, a, b):
    """Where the direction of a curve has no part along one of the axes."""
    found = []
    ts = np.linspace(a, b, 65)
    ways = [c(t)[1] for t in ts]
    for axis in range(3):
        for i in range(64):
            if ways[i][axis] * ways[i + 1][axis] < 0:
                low, high = ts[i], ts[i + 1]
                for _ in range(60):
                    middle = (low + high) / 2
                    low, high = (middle, high) if c(middle)[1][axis] * ways[i][axis] > 0 else (low, middle)
                found.append((low + high) / 2)
    return found


def round_rows(path, radius, n, per_piece):
    """Circles across a smooth path. They turn as little as possible; on a closed one the rest is spread evenly."""
    places = []
    for c in map(curve, path):
        # Cut where the box is met, so that rings lie there; each part is divided into a multiple of the same number
        stops = sorted({*c.cuts, *(t for a, b in zip(c.cuts, c.cuts[1:]) for t in extremes(c, a, b))})
        stops = [t for k, t in enumerate(stops) if not k or t - stops[k - 1] > 1e-6]
        for a, b in zip(stops, stops[1:]):
            count = max(1, int(np.ceil(per_piece(c, a, b) * 24))) * n // 24
            places += [c(a + (b - a) * k / count) for k in range(count)]
    last = curve(path[-1])
    closed = last.closed or np.linalg.norm(last(last.cuts[-1])[0] - curve(path[0])(curve(path[0]).cuts[0])[0]) < 1e-9
    if not closed:
        places.append(last(last.cuts[-1]))
    t0 = unit(places[0][1])
    x = unit(np.cross(t0, Z if abs(t0[2]) < 0.9 else np.array([1.0, 0, 0])))
    frames, old = [(places[0][0], x, t0)], t0
    for place, way in places[1:] + ([places[0]] if closed else []):
        t = unit(way)
        k, c = np.cross(old, t), old @ t
        x = x * c + np.cross(k, x) + k * (k @ x) / (1 + c)
        x, old = unit(x - t * (x @ t)), t
        frames.append((place, x, t))
    lag = 0.0
    if closed:
        _, x_end, t = frames.pop()
        x_start = frames[0][1]
        lag = np.arctan2(t @ np.cross(x_end, x_start), x_end @ x_start)
    rows = []
    for k, (place, x, t) in enumerate(frames):
        y, turn = np.cross(t, x), lag * k / len(frames)
        angles = [turn + tau * i / n for i in range(n)]
        # Where an axis lies in the plane of the ring, a corner points along it, so that the box is met
        for axis in np.eye(3):
            if abs(axis @ t) < 1e-6 or not closed and k in (0, len(frames) - 1):
                if abs(axis @ t) < 1 - 1e-9:
                    for side in (axis, -axis):
                        w = np.arctan2(side @ y, side @ x)
                        i = min(range(n), key=lambda i: abs((angles[i] - w + pi) % tau - pi))
                        angles[i] += (w - angles[i] + pi) % tau - pi
        rows.append([place + radius * (cos(w) * x + sin(w) * y) for w in angles])
    return rows, closed


def per_turn(c, a, b):
    """So many times the facets of a circle go along a piece: by how far its direction turns."""
    ways = [unit(c(a + (b - a) * k / 16)[1]) for k in range(17)]
    turned = sum(np.arccos(np.clip(u @ v, -1, 1)) for u, v in zip(ways, ways[1:]))
    return max(turned / tau * 1.5, 0.1)


def round_scad(path, size, wall, fn):
    def make(n):
        rows, closed = round_rows(path, size / 2, n, per_turn)
        inner = round_rows(path, size / 2 - wall, n, per_turn)[0] if wall else None
        return polyhedron(rows, closed, inner)
    return lambda: by_fn(fn, make)


# OpenCascade: a circle swept along the exact curve as one surface for each piece. Which way the circle is turned on
# the way does not change a round pipe, so it stands across a fixed direction.

CIRCLE = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1), (1, 0)]
ROUND_WEIGHTS = [2 ** -0.5 if k % 2 else 1.0 for k in range(9)]


def joined(function, cuts):
    """A quintic spline that agrees with `function`, fitted piece by piece between the cuts."""
    knots, mults, poles = [], [], []
    for low, high in zip(cuts, cuts[1:]):
        k, m, q = fitted(function, low, high)
        if knots:
            mults[-1], k, m, q = 5, k[1:], m[1:], q[1:]
        knots, mults, poles = knots + list(k), mults + list(m), poles + list(q)
    return knots, mults, poles


def moving(poles, cuts, across, weights):
    """The surface whose section at t has the poles `poles(t)`; `across` = (degree, knots, mults) of the section."""
    count = len(weights)
    knots, mults, net = joined(lambda t: np.concatenate(poles(t)), cuts)
    degree, uknots, umults = across
    points, w = TColgp_Array2OfPnt(1, count, 1, len(net)), TColStd_Array2OfReal(1, count, 1, len(net))
    for j, row in enumerate(net, 1):
        for i in range(count):
            points.SetValue(i + 1, j, coil.point(row[3 * i:3 * i + 3]))
            w.SetValue(i + 1, j, float(weights[i]))
    surface = Geom_BSplineSurface(points, w, coil.reals(uknots), coil.reals(knots), coil.whole_numbers(umults),
                                  coil.whole_numbers(mults), degree, 5)
    return BRepBuilderAPI_MakeFace(surface, 1e-7).Face()


def beside_of(c, ref):
    def at(t):
        place, way = c(t)
        t_ = unit(way)
        x = unit(np.cross(t_, ref))
        return place, x, np.cross(t_, x)
    return at


def round_pipe(path, size, wall):
    curves = [curve(piece) for piece in path]
    ways = [unit(c(t)[1]) for c in curves for a, b in zip(c.cuts, c.cuts[1:]) for t in np.linspace(a, b, 9)]
    ref = max((np.array(r, dtype=float) / np.linalg.norm(r) for r in ([0, 0, 1], [1, 0, 0], [1, 2, 3], [3, -1, 1])),
              key=lambda r: min(np.linalg.norm(np.cross(w, r)) for w in ways))
    closed = np.linalg.norm(curves[-1](curves[-1].cuts[-1])[0] - curves[0](curves[0].cuts[0])[0]) < 1e-9

    def tube(radius):
        walls, caps = [], []
        for c in curves:
            frame = beside_of(c, ref)

            def poles(t, frame=frame):
                place, x, y = frame(t)
                return [place + radius * (u * x + v * y) for u, v in CIRCLE]
            walls.append(moving(poles, c.cuts, (2, [0, 1, 2, 3, 4], [3, 2, 2, 2, 3]), ROUND_WEIGHTS))
        if not closed:
            for c, t in ((curves[0], curves[0].cuts[0]), (curves[-1], curves[-1].cuts[-1])):
                place, way = c(t)
                caps.append(occt.disc(radius, place, unit(way)))
        return sewn(walls + caps)
    bodies = [tube(r) for r in [size / 2] + ([size / 2 - wall] if wall else [])]
    return occt.cut(*bodies) if wall else bodies[0]


def disc_formula(path, size, wall, closed=False):
    long, inside = length(path), size - 2 * wall if wall else 0.0
    section = pi / 4 * (size ** 2 - inside ** 2)
    skin = pi * (size + inside) * long
    return {'volume': section * long, 'area': skin + (0 if closed else 2 * section), 'bodies': 1}


def rounded_pipe(name, why, path, size, wall=0.0, closed=False, fn=(24, 48, 96), **more):
    given = dict(op='pipe', path=path, size=size, wall=wall, corners='cut')
    return Case(name, why, given, occt=lambda p: round_pipe(p.path, p.size, p.wall),
                scad=round_scad(path, size, wall, fn), fn=fn,
                formula=lambda p: disc_formula(p.path, p.size, p.wall, closed), **more)


# Surfaces that are swept: the poles of a section move, each along its own way

def straight(a, b):
    """A side of the section between two corners that move with t."""
    return moving(lambda t: [a(t), b(t)], a.range, (1, [0, 1], [2, 2]), [1, 1])


def sewn(faces):
    if len(faces) == 1:             # closed both ways: nothing to sew
        shell, builder = TopoDS_Shell(), BRep_Builder()
        builder.MakeShell(shell)
        builder.Add(shell, faces[0])
        return coil.outwards(BRepBuilderAPI_MakeSolid(shell).Solid())
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sewing.Add(f)
    sewing.Perform()
    shells = occt.parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise occt.Refused('the faces do not close up')
    return coil.outwards(BRepBuilderAPI_MakeSolid(shells[0]).Solid())


def traced(function, low, high):
    function.range = (low, high)
    return function


# Spline with a section that keeps its direction

def translated(c, a, b):
    """The curve moved along the line from a to b, as one exact surface. OpenCascade measures a prism of a spline of
    several pieces up to 2 % wrong, but not this."""
    poles = [c.spans[0][0]] + [q for span in c.spans for q in span[1:]]
    net = TColgp_Array2OfPnt(1, len(poles), 1, 2)
    for i, q in enumerate(poles, 1):
        net.SetValue(i, 1, coil.point(q + a))
        net.SetValue(i, 2, coil.point(q + b))
    mults = [4] + [3] * (len(c.spans) - 1) + [4]
    surface = Geom_BSplineSurface(net, coil.reals(c.cuts), coil.reals([0, 1]), coil.whole_numbers(mults),
                                  coil.whole_numbers([2, 2]), 3, 1)
    return BRepBuilderAPI_MakeFace(surface, 1e-7).Face()


def sheet_occt(p):
    low, high = p.rings[0][2], p.rings[0][4]
    return translated(Through(p.path[0][2:], 0), np.array([0, 0, low]), np.array([0, 0, high]))


def sheet_scad(p_path, height, thick, fn):
    def make(n):
        c = Through(p_path[0][2:], 0)
        left, right = [], []
        for a, b in zip(c.cuts, c.cuts[1:]):
            for k in range(n):
                place, way = c(a + (b - a) * k / n)
                out = unit(np.cross(way, Z))[:2] * thick / 2
                left.append(place[:2] + out)
                right.append(place[:2] - out)
        place, way = c(c.cuts[-1])
        out = unit(np.cross(way, Z))[:2] * thick / 2
        loop = left + [place[:2] + out, place[:2] - out] + right[::-1]
        return 'linear_extrude(%r) polygon(%s);' % (float(height), [[float(x), float(y)] for x, y in loop])
    return lambda: by_fn(fn, make)


def square_of(p):
    """The corners of the outline in space: its plane has the normal x."""
    row = p.rings[0]
    return [np.array([0.0, row[i], row[i + 1]]) for i in range(1, len(row), 2)]


def kept_occt(p):
    c, corners = Through(p.path[0][2:], 0), square_of(p)
    faces = [translated(c, a, b) for a, b in zip(corners, corners[1:] + corners[:1])]
    for t in (c.cuts[0], c.cuts[-1]):
        faces.append(occt.polygon([c(t)[0] + q for q in corners]))
    return sewn(faces)


def kept_scad(p_path, rings, fn):
    def make(n):
        c = Through(p_path[0][2:], 0)
        ts = [a + (b - a) * k / n for a, b in zip(c.cuts, c.cuts[1:]) for k in range(n)] + [c.cuts[-1]]
        corners = square_of(type('', (), {'rings': rings}))
        # Seen from +x, the corners go round counter-clockwise
        return polyhedron([[c(t)[0] + q for q in corners] for t in ts], False)
    return lambda: by_fn(fn, make)


def kept_formula(p):
    """Every cut across x is the square, moved: the volume is its area times the way along x (Cavalieri)."""
    c, corners = Through(p.path[0][2:], 0), square_of(p)
    side = corners[1][1] - corners[0][1]
    pairs = list(zip(c.cuts, c.cuts[1:]))
    deep = c(c.cuts[-1])[0][0] - c(c.cuts[0])[0][0]
    moment = sum(quadrature(lambda t: c(t)[0] * c(t)[1][0], a, b) for a, b in pairs)
    return {'volume': side ** 2 * deep, 'centre': list(moment / deep), 'bodies': 1, 'faces': 6, 'edges': 12}


# A tapered octagon along a line, a kink and an arc

def mast_of(p):
    row = p.rings[0]
    flat = [(row[i], row[i + 1]) for i in range(1, len(row), 2)]
    line, arc = Straight(p.path[0][1:]), Arc(p.path[1][1:])
    first = float(np.linalg.norm(line.b - line.a))
    radius = float(np.linalg.norm(arc.a - arc.middle))
    whole = first + radius * arc.angle
    return flat, line, arc, first, radius, whole


def mast_occt(p):
    flat, line, arc, first, radius, whole = mast_of(p)
    way = unit(line.b - line.a)
    new_way = unit(arc(0)[1])
    axis = unit(np.cross(way, new_way))
    bend = np.arccos(way @ new_way)

    def size(u):
        return 1 + (p.scale - 1) * u / whole

    def spun(v, angle):
        return v * cos(angle) + np.cross(axis, v) * sin(angle) + axis * (axis @ v) * (1 - cos(angle))

    def octagon(centre, x, z, u):
        y = np.cross(z, x)
        return parts.ring([0] + [c * size(u) for q in flat for c in q], [*centre, *z, *x])

    x0 = np.array([1.0, 0, 0])
    x1 = spun(x0, bend)
    run = parts.through([octagon(line.a, x0, way, 0), octagon(line.b, x0, way, first)])
    reach = 12.0
    one = parts.through([octagon(line.b, x0, way, first), octagon(line.b + way * reach, x0, way, first + reach)])
    two = parts.through([octagon(line.b - new_way * reach, x1, new_way, first - reach),
                         octagon(line.b, x1, new_way, first)])
    wedge = occt.common(one, two)

    def corner(k):
        def at(t):
            x = spun(x1, t)
            y = np.cross(spun(new_way, t), x)
            centre = arc(t / arc.angle)[0]
            return centre + (flat[k][0] * x + flat[k][1] * y) * size(first + radius * t)
        return traced(at, 0.0, float(arc.angle))

    traces = [corner(k) for k in range(len(flat))]
    walls = [straight(traces[k], traces[(k + 1) % len(flat)]) for k in range(len(flat))]
    caps = [occt.polygon([c(t) for c in traces]) for t in (0.0, float(arc.angle))]
    return occt.join(run, wedge, sewn(walls + caps))


# A square that turns by a quarter on its way around a circle

def ring_frame(p, t):
    """The point of the path at the angle t and the two axes of the outline there; the twist is evenly spread."""
    r = p.path[0][1]
    out = np.array([cos(t), sin(t), 0.0])
    ahead = np.array([-sin(t), cos(t), 0.0])
    x, y = -out, Z
    a = radians(p.twist) * t / tau
    # Right-handed around the way ahead: clockwise for somebody who looks along the path
    turned = [v * cos(a) + np.cross(ahead, v) * sin(a) for v in (x, y)]
    return r * out, turned[0], turned[1]


def ring_point(p, t, u, v):
    centre, x, y = ring_frame(p, t)
    return centre + x * u + y * v


def square_corners(p):
    row = p.rings[0]
    return [(row[i], row[i + 1]) for i in range(1, len(row), 2)]


def ring_occt(p):
    walls = []
    corners = square_corners(p)
    for low, high in ((0.0, pi), (pi, tau)):
        traces = [traced((lambda t, q=q: ring_point(p, t, *q)), low, high) for q in corners]
        walls += [straight(traces[k], traces[(k + 1) % 4]) for k in range(4)]
    return sewn(walls)


def ring_scad(path, rings, twist, fn):
    p = type('', (), {'path': path, 'rings': rings, 'twist': twist})

    def make(n):
        corners = np.array(square_corners(p))
        k = n // 8
        loop = [a + (b - a) * i / k for a, b in zip(corners, np.roll(corners, -1, axis=0)) for i in range(k)]
        # Rings also where a corner reaches farthest along x or y, so that the box is met
        stops = [0.0, tau]
        for u, v in corners:
            class Trace:
                def __call__(self, t, u=u, v=v):
                    h = 1e-6
                    return (ring_point(p, t, u, v), (ring_point(p, t + h, u, v) - ring_point(p, t - h, u, v)) / (2 * h))
            stops += extremes(Trace(), 0.0, tau)[:]
        stops = sorted(stops)
        stops = [t for k, t in enumerate(stops) if not k or t - stops[k - 1] > 1e-4]
        ts = []
        for a, b in zip(stops, stops[1:]):
            share = max(1, int(np.ceil((b - a) / tau * 96))) * n // 24
            ts += [a + (b - a) * k / share for k in range(share)]
        rows = [[ring_point(p, t, *q) for q in loop] for t in ts]
        # After one round the outline is back turned by the twist: corner i meets corner i - a quarter
        m, size = len(rows), len(loop)
        shift = int(round(twist / 90)) * k
        rows_points = [q for r in rows for q in r]
        faces = []
        for j in range(m):
            for i in range(size):
                def at(jj, ii):
                    if jj < m:
                        return jj * size + ii % size
                    return (ii + shift) % size
                a, b, c, d = at(j, i), at(j, i + 1), at(j + 1, i + 1), at(j + 1, i)
                middle = len(rows_points)
                rows_points.append(sum(rows_points[x] for x in (a, b, c, d)) / 4)
                faces += [[a, b, middle], [b, c, middle], [c, d, middle], [d, a, middle]]
        text = ', '.join('[%r, %r, %r]' % tuple(map(float, q)) for q in rows_points)
        return 'polyhedron(points = [%s], faces = %s, convexity = 8);' % (text, [f[::-1] for f in faces])
    return lambda: by_fn(fn, make)


def ring_formula(p):
    r = p.path[0][1]
    corners = np.array(square_corners(p))
    side = float(np.linalg.norm(corners[1] - corners[0]))

    def skin(a, b):
        def along(t):
            def across(s):
                u, v = a + (b - a) * s
                h = 1e-5
                dt = (ring_point(p, t + h, u, v) - ring_point(p, t - h, u, v)) / (2 * h)
                _, x, y = ring_frame(p, t)
                return np.linalg.norm(np.cross(dt, x * (b - a)[0] + y * (b - a)[1]))
            return quadrature(across, 0, 1, 1)
        return quadrature(along, 0, tau, 4)
    area = sum(skin(a, b) for a, b in zip(corners, np.roll(corners, -1, axis=0)))
    return {'volume': side ** 2 * tau * r, 'area': float(area), 'bodies': 1}


# Five arcs that turn on a straight way

def rational_arc(a, m, b):
    """Poles and weights of the arc from a through m to b as a curve of degree 2; below half a turn."""
    arc = Arc([*a, *m, *b])
    half = arc.angle / 2
    middle_point = arc(0.5)[0]
    apex = arc.middle + (middle_point - arc.middle) / cos(half)
    return [np.array(a, dtype=float), apex, np.array(b, dtype=float)], [1, cos(half), 1]


def petals(p):
    """The five arcs of the outline in the plane z = 0."""
    at = lambda r, angle: np.array([r * cos(angle), r * sin(angle), 0.0])
    step = tau / int(p.count)
    return [(at(p.valley, i * step), at(p.tip, (i + 0.5) * step), at(p.valley, (i + 1) * step))
            for i in range(int(p.count))]


def turned_up(p, q, z):
    a = radians(p.twist) * z / p.height
    return np.array([q[0] * cos(a) - q[1] * sin(a), q[0] * sin(a) + q[1] * cos(a), z])


def petals_occt(p):
    faces = []
    for a, m, b in petals(p):
        poles, weights = rational_arc(a, m, b)
        faces.append(moving(lambda z: [turned_up(p, q, z) for q in poles], [0.0, float(p.height)],
                            (2, [0, 1], [3, 3]), weights))
    for z in (0.0, float(p.height)):
        edges = [BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*(coil.point(turned_up(p, q, z)) for q in three)).Value())
                 .Edge() for three in petals(p)]
        faces.append(BRepBuilderAPI_MakeFace(parts.wire(edges), True).Face())
    return sewn(faces)


def petals_scad(given, fn):
    p = type('', (), given)

    def make(n):
        loop = []
        for a, m, b in petals(p):
            arc = Arc([*a, *m, *b])
            loop += [arc(k / (n // 2))[0] for k in range(n // 2)]
        rows = [[turned_up(p, q, p.height * j / n) for q in loop] for j in range(n + 1)]
        return polyhedron(rows, False)
    return lambda: by_fn(fn, make)


def petals_formula(p):
    """Every cut across z is the outline, turned: volume = area of the outline x height. The skin is the same at all
    heights, so its area is the height times one integral around the outline."""
    rate = radians(p.twist) / p.height
    section, skin = 0.0, 0.0
    for a, m, b in petals(p):
        arc = Arc([*a, *m, *b])
        section += quadrature(lambda t: np.cross(arc(t)[0], arc(t)[1])[2] / 2, 0, 1)
        skin += quadrature(lambda t: np.linalg.norm(np.cross(rate * np.cross(Z, arc(t)[0]) + Z, arc(t)[1])), 0, 1)
    return {'volume': float(section * p.height), 'area': float(skin * p.height + 2 * section), 'bodies': 1}


# Paths

def through(points, closed):
    return [5, int(closed), *[c for q in points for c in q]]


def on_circle(r, angle):
    return [r * cos(radians(angle)), r * sin(radians(angle)), 0.0]


def clean(v):
    return [0.0 if abs(x) < 1e-12 else float(x) for x in v]


def curl(lean_up, lean_side=0.0):
    """An arc of 270 degrees with the radius 14, then a line of 30 that leaves at a corner."""
    end = clean(on_circle(14, 270))
    way = [cos(radians(lean_up)) * cos(radians(lean_side)), sin(radians(lean_side)) * cos(radians(lean_up)),
           sin(radians(lean_up))]
    far = clean([end[i] + 30 * way[i] for i in range(3)])
    return [[2, *clean(on_circle(14, 0)), *clean(on_circle(14, 135)), *end], [1, *end, *far]]


def curl_case(name, why, path, wall, corners, fn=(24, 48, 96)):
    given = dict(op='pipe', path=path, size=6.0, wall=wall, corners=corners)
    rings = [[1, 3.0, 0, 0]] + ([[1, 3.0 - wall, 0, 0]] if wall else [])
    place = [14, 0, 0, 0, 1, 0, 1, 0, 0]
    if corners == 'cut':
        build = lambda p: parts.corners_by_hand(p.path, rings, place)
    else:
        build = lambda p: parts.pipe(p.path, rings, place, parts.ROUND)
    scad = None
    if not occt.MISSING:
        scad = parts.scad(path, rings, place, mode=2, tip=1 if corners == 'cut' else 2)
    return Case(name, why, given, occt=build, scad=scad, no_scad=None if scad else 'OpenCascade is missing', fn=fn)


MAST_TOP = [0.0, 0.0, 90.0]


def mast_path():
    way = np.array([1, 0, 1]) / 2 ** 0.5
    to = np.array([1, 0, -1]) / 2 ** 0.5
    centre = np.array(MAST_TOP) + 22 * to

    def at(angle):
        return clean(centre - to * 22 * cos(radians(angle)) + way * 22 * sin(radians(angle)))
    return [[1, 0, 0, 0, *MAST_TOP], [2, *at(0), *at(58.5), *at(117)]]


def octagon(wide):
    r = wide / 2 / cos(pi / 8)
    return [0] + [c for i in range(8) for c in (r * cos((i + 0.5) * tau / 8), r * sin((i + 0.5) * tau / 8))]


def square(side):
    h = side / 2
    return [0, -h, -h, h, -h, h, h, -h, h]


def mast_case():
    path, rings = mast_path(), [octagon(9)]
    given = dict(op='sweep', path=path, rings=rings, place=[0, 0, 0, 0, 0, 1, 1, 0, 0], twist=0.0, scale=0.5, kept=0,
                 solid=1, corners='cut')
    scad = None if occt.MISSING else parts.scad(path, rings, given['place'], 0.0, 0.5, mode=2, tip=1)
    return Case('mast_shrinking', 'An octagon that shrinks to half: a line, a kink of 45 degrees and an arc.', given,
                occt=mast_occt, scad=scad, no_scad=None if scad else 'OpenCascade is missing', fn=(24, 48, 96))


def ring_case(name, why, radius, side):
    # Two halves of a circle
    path = [[2, radius, 0, 0, 0, radius, 0, -radius, 0, 0], [2, -radius, 0, 0, 0, -radius, 0, radius, 0, 0]]
    given = dict(op='sweep', path=path, rings=[square(side)], place=[radius, 0, 0, 0, 1, 0, -1, 0, 0], twist=90.0,
                 scale=1.0, kept=0, solid=1, corners='cut')
    fn = (24, 48, 96)
    mine = lambda p: type('', (), {'path': [[0, radius]], 'rings': p.rings, 'twist': p.twist})
    return Case(name, why, given, occt=lambda p: ring_occt(mine(p)),
                scad=ring_scad([[0, radius]], [square(side)], 90.0, fn), fn=fn, formula=lambda p: ring_formula(mine(p)))


def petals_case():
    shape = dict(count=5, tip=18.0, valley=14.0, height=48.0, twist=75.0)
    given = dict(op='sweep', path=[[1, 0, 0, 0, 0, 0, shape['height']]], place=[0, 0, 0, 0, 0, 1, 1, 0, 0],
                 scale=1.0, kept=0, solid=1, corners='cut', **shape)
    fn = (24, 48, 96)
    return Case('five_arcs_twisted', 'Five arcs that turn by 75 degrees on a straight way of 48.', given,
                occt=petals_occt, scad=petals_scad(shape, fn), fn=fn, formula=petals_formula)


SHEET_PATH = [through([(0, 0, 0), (3, -1.2, 0), (6, 0.8, 0), (9, -0.8, 0), (12, 0.4, 0)], False)]
KEPT_PATH = [through([(0, 0, 0), (10, 3, 1), (20, 0, 3), (30, -3, 1), (40, 0, 0)], False)]
ACROSS_X = [0, 0, 0, 1, 0, 0, 0, 1, 0]


def kept_case():
    given = dict(op='sweep', path=KEPT_PATH, rings=[square(3)], place=ACROSS_X, twist=0.0, scale=1.0, kept=1, solid=1,
                 corners='cut')
    fn = (24, 48, 96)
    return Case('solid_kept_spline', 'A square that keeps its direction along a gentle curve in space.', given,
                occt=kept_occt, scad=kept_scad(KEPT_PATH, [square(3)], fn), fn=fn, formula=kept_formula)


def sheet_case():
    given = dict(op='sweep', path=SHEET_PATH, rings=[[3, 0, 0, 0, 5]], place=ACROSS_X, twist=0.0, scale=1.0, kept=1,
                 solid=0, corners='cut')
    fn, thick = (24, 48, 96), 0.5
    return Case('sheet_kept_spline', 'An upright line that keeps its direction along a level curve with waves.', given,
                occt=sheet_occt, scad=sheet_scad(SHEET_PATH, 5, thick, fn), fn=fn,
                scad_is=lambda m: {'area': m.volume / thick},
                formula=lambda p: {'area': 5 * length(p.path), 'faces': 1, 'edges': 4})


def spring_case(name, why, **given):
    one = threads_spring.case(name, why, 'compression', wire=0.8, diameter=8.0, active=3.0, length=16.0, **given)
    one.given['op'] = 'spring'
    return one


HELIX = [[6, 13.0, 6.0, 3.0]]
TURN = 10 - 10 / 2 ** 0.5
BENT = [[1, 0, 0, 0, 30, 0, 0],
        [2, 30, 0, 0, 40 - TURN, TURN, 0, 40, 10, 0],
        [1, 40, 10, 0, 40, 30, 0],
        [2, 40, 30, 0, 40, 40 - TURN, TURN, 40, 40, 10],
        [1, 40, 40, 10, 40, 40, 30]]
WAVE = [c for i in range(9) for c in (10.0 * i, 9 * sin(1.1 * i), 4 * cos(0.7 * i))]
LOOP = [(30, 0, 0), (9, 29, 7), (-24, 18, 2), (-24, -18, -6), (9, -29, -3)]


def conic_case(name, rho):
    return rounded_pipe(name, 'A round pipe along a conic with the fullness %g.' % rho,
                        [[7, -38, 0, 16, -38, 0, 68, 0, 0, 68, rho]], 5.0)


CASES = [
    rounded_pipe('pipe_closed_spline', 'A round pipe along a closed curve in space through five points.',
                 [through(LOOP, True)], 4.0, closed=True),
    rounded_pipe('pipe_flat_spline', 'A round pipe along a flat closed curve through five points.',
                 [through([(x, y, 0) for x, y, _ in LOOP], True)], 4.0, closed=True),
    sheet_case(),
    kept_case(),
    curl_case('tube_corner_up', 'A thin tube along an arc and a line that leaves upwards at 32 degrees.', curl(32),
              0.4, 'cut'),
    curl_case('rod_corner_up', 'The same, full.', curl(32), 0.0, 'cut'),
    curl_case('tube_rounded_up', 'The tube with a rounded corner.', curl(32), 0.4, 'round'),
    curl_case('rod_rounded_up', 'The full rod with a rounded corner.', curl(32), 0.0, 'round'),
    curl_case('tube_corner_level', 'The corner in the plane of the arc.', curl(0, -32), 0.4, 'cut'),
    curl_case('rod_rounded_level', 'A rounded corner in the plane of the arc.', curl(0, -32), 0.0, 'round'),
    mast_case(),
    ring_case('ring_twisted', 'A square of 10 around a whole circle with a quarter turn of twist.', 27.0, 10.0),
    ring_case('ring_twisted_small', 'The same at half the size.', 13.5, 5.0),
    spring_case('spring_open', 'A thin compression spring of three turns with open ends.'),
    spring_case('spring_closed', 'The same with closed ends.', end='closed'),
    rounded_pipe('helix_rod', 'A full round pipe along a helix of three turns.', HELIX, 2.0),
    rounded_pipe('helix_tube', 'A hollow pipe along the same helix.', HELIX, 2.0, 0.4),
    rounded_pipe('bent_tube', 'A hollow pipe along lines and quarter circles in space.', BENT, 6.0, 1.0),
    conic_case('conic_quarter', 0.25),
    conic_case('conic_half', 0.5),
    conic_case('conic_three_quarters', 0.75),
    rounded_pipe('rod_beside_three', 'A thin rod along the curve 3 beside a wave.', [[8, 3.0, *WAVE]], 1.0,
                 wider={'box': 2e-3}, wider_why='the box is that of the facets, which can be 0.002 mm too small'),
    rounded_pipe('rod_beside_six', 'A thin rod along the curve 6 on the other side of the wave.', [[8, -6.0, *WAVE]],
                 1.0),
    petals_case(),
]
