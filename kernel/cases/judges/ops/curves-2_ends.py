# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves through points that have a given direction and a given bend at their ends."""
import importlib
import math

import numpy as np
from numpy.polynomial.legendre import leggauss

from judge import Case
from occt import Refused
from ops.curves import bar, bar_length, built, told
from ops.curves_joined import chains, spline
from ops.curves_knots import curve_of

try:
    from OCP.gp import gp_Dir, gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

way = importlib.import_module('ops.curves-2_blend').way

# OpenCascade and OpenSCAD lay no curve with a given bend. So the case works the curve out in a second way, straight from
# the rule, and the judges measure that one: of all curves of degree 5 with five even steps between two points and the
# parameter t from 0 to 1, the one with the least integral of 25.6 |C'|^2 + |C''|^2 + 0.2048 |C'''|^2 under the
# conditions. The points stand where the roots of their distances, each with 2.2 mm / pieces added, put them. An end with a
# direction d alone has C' = 1.0308 s d, where s is the speed of the curve without any wish. An end with a bend k has
# C' = s d, and C'' - s^2 k along d. All unknowns stand in one dense system, with one row for each condition, in numpy.

DEGREE, STEPS = 5, 5


def basis(n, t, order):
    """All n functions on even knots at the place t, which counts in steps, or their derivatives."""
    def b(i, p, k):
        if k > 0:
            return b(i, p - 1, k - 1) - b(i + 1, p - 1, k - 1)
        if p == 0:
            return 1.0 if i == span else 0.0
        x = t - (i - DEGREE)
        return (x * b(i, p - 1, 0) + (p + 1 - x) * b(i + 1, p - 1, 0)) / p
    span = min(int(t), n - DEGREE - 1) + DEGREE
    return np.array([b(i, DEGREE, order) if span - DEGREE <= i <= span else 0.0 for i in range(n)])


def least(points, wishes):
    """`wishes` are rows (end, order, direction of the row, value): what a derivative by t has to be along a direction."""
    points = np.array(points, float)
    pieces = len(points) - 1
    roots = [math.sqrt(math.dist(a, b) + 2.2 / pieces) for a, b in zip(points, points[1:])]
    places = np.concatenate([[0], np.cumsum(roots)]) / sum(roots)
    steps = STEPS * pieces
    n = steps + DEGREE
    energy = np.zeros((n, n))
    for x, w in zip(*leggauss(6)):
        for i in range(steps):
            for order, share in ((1, 25.6), (2, 1.0), (3, 0.2048)):
                row = basis(n, i + (1 + x) / 2, order) * float(steps)**(order - 2)
                energy += share * w * np.outer(row, row)
    whole = np.kron(energy, np.eye(3))
    rows, values = [], []
    for q, t in zip(points, places):
        own = basis(n, min(t * steps, steps), 0)
        for axis in np.eye(3):
            rows.append(np.kron(own, axis))
            values.append((q - points[0]) @ axis)
    for end, order, axis, value in wishes:
        rows.append(np.kron(basis(n, end * steps, order), axis))
        values.append(value / float(steps)**order)
    rows = np.array(rows)
    size = np.abs(whole).max()
    m = len(rows)
    system = np.block([[whole / size, rows.T], [rows, np.zeros((m, m))]])
    right = np.concatenate([np.zeros(3 * n), values])
    found = np.linalg.solve(system, right)
    found += np.linalg.solve(system, right - system @ found)
    return found[:3 * n].reshape(n, 3) + points[0], steps


def derived(net, steps, end, order):
    return basis(len(net), end * steps, order) @ (net - net[0]) * float(steps)**order


def unit(v):
    v = np.array(v, float)
    return v / np.linalg.norm(v)


def solved(p):
    free, steps = least(p.points, [])
    wishes = []
    for end in (0, 1):
        ways, bends = p.ways[end], p.bends[end]
        d, k = (np.array(x[1:], float) if x[0] else None for x in (ways, bends))
        if d is None and k is None:
            continue
        own = derived(free, steps, end, 1)
        speed = np.linalg.norm(own)
        if d is None:
            side = unit(k) if np.linalg.norm(k) > 0 else np.zeros(3)
            d = own - side * (own @ side)
        d = unit(d)
        for axis in np.eye(3):
            wishes.append((end, 1, axis, (d @ axis) * speed * (1.0308 if k is None else 1.0)))
        if k is not None:
            one = unit(np.cross(d, np.eye(3)[np.argmin(np.abs(d))]))
            for axis in (one, np.cross(d, one)):
                wishes.append((end, 2, axis, (k @ axis) * speed**2))
    return least(p.points, wishes)


def told_ends(p):
    for end in (0, 1):
        ways, bends = p.ways[end], p.bends[end]
        d = built(lambda: gp_Dir(*map(float, ways[1:]))) if ways[0] else None
        if d and bends[0] and any(bends[1:]) and not d.IsNormal(gp_Dir(*map(float, bends[1:])), 1e-6):
            raise Refused('for OpenCascade the bend and the direction are not normal to each other')
    net, steps = solved(p)
    curve = curve_of(DEGREE, [i - DEGREE for i in range(steps + 2 * DEGREE + 1)], net.tolist(), [])
    found = dict(told(curve), way=way(curve))
    for end, t in enumerate((curve.FirstParameter(), curve.LastParameter())):
        q, one, two = gp_Pnt(), gp_Vec(), gp_Vec()
        curve.D2(t, q, one, two)
        d, two = (np.array([v.X(), v.Y(), v.Z()]) for v in (one, two))
        # The bend without a length: radius of the chord 1, so that small and large curves count alike
        far = math.dist(p.points[0], p.points[-1])
        found['way_%d' % end] = unit(d).tolist()
        found['bend_%d' % end] = ((two - unit(d) * (two @ unit(d))) / (d @ d) * far).tolist()
    return found


def length(net, steps):
    places, shares = leggauss(12)
    total = 0.0
    for i in range(steps):
        for j in range(8):
            for x, w in zip(places, shares):
                total += w / 16 * np.linalg.norm(basis(len(net), i + (2 * j + 1 + x) / 16, 1) @ (net - net[0]))
    return {'length': float(total)}


def give(points, ways, bends):
    row = lambda v: [0, 0, 0, 0] if v is None else [1, *v]
    return dict(points=points, ways=[row(v) for v in ways], bends=[row(v) for v in bends])


def case(name, why, points, ways=(None, None), bends=(None, None), base=(0, 0, 0), size=1, formula=None, n=1500):
    plain = tuple(base) == (0, 0, 0) and size == 1
    given = give(points, ways, bends)

    def scad(p=type('Given', (), given)):
        net, steps = solved(p)
        row = spline(DEGREE, [i - DEGREE for i in range(steps + 2 * DEGREE + 1)], net.tolist())
        return 'mine = %r;\n' % [row] + chains(n, base, size).replace('r = pieces', 'r = mine')
    return Case(name, why, given, occt=told_ends, scad=scad, scad_is=bar if plain else bar_length(size),
                formula=formula or (lambda p: length(*solved(p))))


def refused(name, why, points, ways=(None, None), bends=(None, None)):
    return Case(name, why, give(points, ways, bends), occt=told_ends, no_scad='only OpenCascade can refuse',
                refused=True)


def on_circle(radius, angles):
    return [[radius * math.cos(a), radius * math.sin(a), 0] for a in angles]


def circle_end(radius, a):
    """Direction and bend of a circle that is walked to the left."""
    return [-math.sin(a), math.cos(a), 0], [-math.cos(a) / radius, -math.sin(a) / radius, 0]


ROUND = [0.1, 0.6, 1.2, 1.9, 2.4]
D0, K0 = circle_end(20, ROUND[0])
D1, K1 = circle_end(20, ROUND[-1])
WAVE = [[0, 0, 0], [18, 9, 0], [35, -4, 0], [60, 10, 0], [74, 6, 0]]
SPACE = [[0, 0, 0], [18, 9, 5], [35, -4, 12], [60, 10, 3]]
X, Y, Z = [1, 0, 0], [0, 1, 0], [0, 0, 1]
STRAIGHT = [[0, 0, 0], [10, 0, 0], [25, 0, 0], [40, 0, 0]]


def put(points, size=1.0, far=(0, 0, 0)):
    return [[x * size + f for x, f in zip(q, far)] for q in points]


CASES = [
    case('circle', 'points on a circle, with its directions and bends at both ends', on_circle(20, ROUND), (D0, D1),
         (K0, K1)),
    case('line', 'points on a line with a bend of zero stay a line', STRAIGHT, (X, X), ([0, 0, 0], [0, 0, 0]),
         formula=lambda p: {'length': 40.0}),
    case('straight_ends', 'a wave that runs out straight at both ends', WAVE, (X, X), ([0, 0, 0], [0, 0, 0])),
    case('bends_apart', 'radius 4 at one end and 300 at the other', WAVE, (X, X), ([0, 0.25, 0], [0, 1 / 300, 0])),
    case('to_both_sides', 'the ends bend to opposite sides', WAVE, (X, X), ([0, 0.05, 0], [0, -0.08, 0])),
    case('two_points', 'only the two ends', [[0, 0, 0], [30, 10, 0]], (X, X), ([0, 0.04, 0], [0, -0.04, 0])),
    case('two_points_line', 'two points with a bend of zero along the line', [[0, 0, 0], [30, 0, 0]], (X, X),
         ([0, 0, 0], [0, 0, 0]), formula=lambda p: {'length': 30.0}),
    case('three_points', 'one point between the ends', WAVE[:3], (X, X), ([0, 0.05, 0], [0, 0.05, 0])),
    case('first_only', 'the last end is free', WAVE, (X, None), ([0, 0.1, 0], None)),
    case('last_only', 'the first end is free', WAVE, (None, X), (None, [0, 0.1, 0])),
    case('bend_and_direction', 'a bend at the first end, a direction alone at the last', WAVE, (Y, X), ([0.1, 0, 0], None)),
    case('without_direction', 'a bend alone: the direction turns square to it', WAVE, (None, None),
         ([-0.02, 0.05, 0], None)),
    case('in_space', 'bends out of the plane of the direction and the points', SPACE, (X, Y),
         ([0, 0.03, 0.06], [0.05, 0, -0.02])),
    case('sharp', 'a radius of 0.5 mm at an end', WAVE, (X, X), ([0, 2.0, 0], [0, 0, 0])),
    case('tiny', 'points a hundredth of a millimetre apart', put(WAVE, 1e-3), (X, X), ([0, 50, 0], [0, -80, 0]),
         size=1e-3),
    case('huge', 'a curve of 74 m', put(WAVE, 1e3), (X, X), ([0, 5e-5, 0], [0, -8e-5, 0]), size=1e3),
    case('far_away', 'ten metres away from the origin', put(SPACE, 1.0, (1e4, -1e4, 5e3)), (X, Y),
         ([0, 0.03, 0.06], [0.05, 0, -0.02]), base=(1e4, -1e4, 5e3)),
    refused('leaning', 'a bend that does not stand square to the direction', WAVE, (X, None), ([0.05, 0.05, 0], None)),
    refused('leaning_little', 'the same by half a degree', WAVE, (X, None), ([0.0005, 0.05, 0], None)),
    refused('no_direction', 'a direction without a length', WAVE, ([0, 0, 0], None), ([0, 0.05, 0], None)),
]
