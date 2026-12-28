# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A closed spline of degree 3 through points, without directions and with directions at some of them."""
import math

import numpy as np

from ops.curves import pnt, told
from ops.curves_through import interpolate, refused, spline, ways

try:
    from OCP.Geom import Geom_BSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def textbook(p):
    """Without a direction in the first point OpenCascade's closed curve has a jump of the bend there, ours has none. So
    the periodic spline is solved here from its conditions: piece i is a0 + a1 u + a2 u^2 + a3 u^3 with u from 0 to h,
    it starts and ends in its points; in a point without a direction slope and bend pass over, in one with a direction
    both pieces have that slope. OpenCascade only measures the result."""
    points, given = np.array(p.points, float), ways(p)
    n = len(points)
    if hasattr(p, 'places'):
        places = np.array(p.places, float)
    else:
        chords = np.linalg.norm(np.roll(points, -1, axis=0) - points, axis=1)
        places = np.concatenate([[0.0], np.cumsum(chords)])
    h = np.diff(places)
    matrix, right = np.zeros((4 * n, 4 * n)), np.zeros((4 * n, 3))
    row = 0

    def put(entries, value=(0, 0, 0)):
        nonlocal row
        for piece, factors in entries:
            matrix[row, 4 * piece:4 * piece + 4] += factors
        right[row] = value
        row += 1

    for i in range(n):
        put([(i, [1, 0, 0, 0])], points[i])
        put([(i, [1, h[i], h[i] ** 2, h[i] ** 3])], points[(i + 1) % n])
        before = (i - 1) % n
        end = [0, 1, 2 * h[before], 3 * h[before] ** 2]
        if given[i] is None:
            put([(before, end), (i, [0, -1, 0, 0])])
            put([(before, [0, 0, 2, 6 * h[before]]), (i, [0, 0, -2, 0])])
        else:
            put([(before, end)], given[i])
            put([(i, [0, 1, 0, 0])], given[i])
    a = np.linalg.solve(matrix, right).reshape(n, 4, 3)
    poles = [points[0]]
    for i in range(n):
        a0, a1, a2, a3 = a[i]
        d = h[i]
        poles += [a0 + a1 * d / 3, a0 + 2 * a1 * d / 3 + a2 * d * d / 3, points[(i + 1) % n]]
    all_poles = TColgp_Array1OfPnt(1, len(poles))
    for i, q in enumerate(poles):
        all_poles.SetValue(i + 1, pnt(q))
    knots, times = TColStd_Array1OfReal(1, n + 1), TColStd_Array1OfInteger(1, n + 1)
    for i, t in enumerate(places):
        knots.SetValue(i + 1, float(t))
        times.SetValue(i + 1, 4 if i in (0, n) else 3)
    return Geom_BSplineCurve(all_poles, knots, times, 3)


def judged(name, why, points, dirs=None, **more):
    """A closed case: judged by OpenCascade's interpolation when the first point has a direction, else by `textbook`."""
    seam = dirs is not None and 0 in dirs
    return spline(name, why, points, dirs, closed=1,
                  occt=(lambda p: told(interpolate(p))) if seam else (lambda p: told(textbook(p))), **more)


FLAT = [(0, 0, 0), (10, 2, 0), (14, 9, 0), (5, 12, 0), (-3, 7, 0)]
SPACE = [(0, 0, 0), (10, 2, 0), (14, 9, 3), (5, 12, 0), (-3, 7, 1)]
SQUARE = [(5, 0, 0), (0, 5, 0), (-5, 0, 0), (0, -5, 0)]
TANGENTS = {0: (0, 1, 0), 1: (-1, 0, 0), 2: (0, -1, 0), 3: (1, 0, 0)}
CLOSE = [(0, 0, 0), (10, 0, 0), (10.001, 0.001, 0), (20, 8, 0), (8, 14, 0)]
THIN = [(0, 0, 0), (30, 0.001, 0), (70, 0, 0), (100, 0.001, 0), (60, 0.5, 0), (20, 0.4, 0)]


def symmetric(p):
    return {'centre': [0, 0, 0], 'box': [-5, -5, 0, 5, 5, 0]}


CASES = [
    judged('seam_directed', 'A direction in the first point, the others free.', FLAT, {0: (0, -1, 0)}),
    judged('seam_directed_space', 'The same in space, the direction of length 5.', SPACE, {0: (0, -3, 4)}),
    judged('seam_and_inner', 'Directions in the first and two more points.', SPACE,
           {0: (1, -1, 0), 2: (0, 1, 0), 3: (-1, 0, -1)}),
    judged('all_directed', 'Four points of a circle with its tangents.', SQUARE, TANGENTS, formula=symmetric),
    judged('three_points_directed', 'Three points, the fewest, with a direction in the first.',
           [(0, 0, 0), (10, 0, 0), (4, 7, 2)], {0: (0, -1, 0)}),
    judged('close_pair_directed', 'Two points 0.0014 mm apart between points 10 mm away.', CLOSE, {0: (1, -1, 0)}),
    judged('tiny_gap_directed', 'Two points 2e-7 mm apart, with a direction in the first point.',
           [(0, 0, 0), (10, 0, 0), (10.0000002, 0, 0), (20, 8, 0), (8, 14, 0)], {0: (0, -1, 0)}),
    judged('thin_loop_directed', 'Points nearly on a line: a loop that turns sharply at its ends.', THIN,
           {0: (0, -1, 0)}, fn=(192, 384, 768)),
    judged('far_away_directed', 'A small loop a kilometre away.',
           [(1000000, 1000000, 0), (1000003, 1000001, 0), (1000004, 1000004, 1), (1000001, 1000006, 2)],
           {0: (1, -1, 0)}, base=(1000000, 1000000, 0)),
    judged('no_direction_plane', 'No direction: the bend is even also in the first point.', FLAT),
    judged('no_direction_space', 'No direction, in space.', SPACE),
    judged('no_direction_square', 'Four points of a circle without directions.', SQUARE, formula=symmetric),
    judged('three_points', 'Three points and no direction.', [(0, 0, 0), (10, 0, 0), (4, 7, 2)]),
    judged('inner_directed', 'Directions only in inner points: the first one stays smooth.', SPACE,
           {2: (0, 1, 0), 3: (-1, 0, 0)}),
    judged('one_inner_directed', 'One direction, in the last point.', FLAT, {4: (0, -1, 0)}),
    judged('close_pair', 'Two close points without a direction.', CLOSE),
    judged('thin_loop', 'Points nearly on a line without a direction.', THIN, fn=(192, 384, 768)),
    judged('at_places_directed', 'Given parameters and derivatives with their lengths, one in the first point.', SPACE,
           {0: (0, -8, 0), 2: (0, 5, 2)}, places=[0.0, 1.0, 3.0, 3.5, 5.0, 7.0]),
    judged('at_places', 'Given uneven parameters, no derivative in the first point.', SPACE, {3: (-9, 0, 0)},
           places=[0.0, 1.0, 3.0, 3.5, 5.0, 7.0]),
    refused('first_repeated', 'The first point is given again at the end.',
            [(0, 0, 0), (10, 0, 0), (4, 7, 0), (0, 0, 0)], closed=1),
    refused('first_repeated_directed', 'The same with a direction.', [(0, 0, 0), (10, 0, 0), (4, 7, 0), (0, 0, 0)],
            {0: (0, -1, 0)}, closed=1),
    refused('one_point', 'One point is no curve.', [(1, 2, 3)], closed=1),
    refused('direction_without_length', 'A direction of length 0 in the first point.',
            [(0, 0, 0), (10, 0, 0), (4, 7, 0)], {0: (0, 0, 0)}, closed=1),
    refused('places_fall', 'The parameter of the way back is smaller than the one before.',
            [(0, 0, 0), (10, 0, 0), (4, 7, 0)], closed=1, places=[0.0, 1.0, 2.0, 1.5]),
]
