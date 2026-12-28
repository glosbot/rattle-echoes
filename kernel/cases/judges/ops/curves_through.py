# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""An open spline of degree 3 through points, without directions and with directions at its ends and inner points."""
import math

import numpy as np

from judge import Case
from ops.curves import CHORDS, built, pnt, told, vec

try:
    from OCP.GeomAPI import GeomAPI_Interpolate
    from OCP.TColgp import TColgp_Array1OfVec, TColgp_HArray1OfPnt
    from OCP.TColStd import TColStd_HArray1OfBoolean, TColStd_HArray1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# The parameters of a case: `points`, and `dirs` with a row [1, x, y, z] for a point with a direction and [0, 0, 0, 0]
# for one without. `closed` is 0 or 1. With `places` the case is for `through_at`: the parameters of the points, one
# more than points when closed, and a direction is then the derivative itself. Without, it is for `through_with`: the
# parameter is the length of the chords and a direction counts with the length 1.


def ways(p):
    """The given derivatives, `None` where there is none."""
    scale = (lambda v: 1.0) if hasattr(p, 'places') else (lambda v: math.hypot(*v) or 1.0)
    return [[x / scale(d[1:]) for x in d[1:]] if d[0] else None for d in p.dirs]


def interpolate(p):
    """OpenCascade's curve through the points."""
    points = TColgp_HArray1OfPnt(1, len(p.points))
    for i, point in enumerate(p.points):
        points.SetValue(i + 1, pnt(point))
    if hasattr(p, 'places'):
        places = TColStd_HArray1OfReal(1, len(p.places))
        for i, t in enumerate(p.places):
            places.SetValue(i + 1, float(t))
        maker = GeomAPI_Interpolate(points, places, bool(p.closed), 1e-7)
    else:
        maker = GeomAPI_Interpolate(points, bool(p.closed), 1e-7)
    given = ways(p)
    if any(w is not None for w in given):
        vectors = TColgp_Array1OfVec(1, len(p.points))
        flags = TColStd_HArray1OfBoolean(1, len(p.points))
        for i, way in enumerate(given):
            vectors.SetValue(i + 1, vec(way if way is not None else [1, 0, 0]))
            flags.SetValue(i + 1, way is not None)
        maker.Load(vectors, flags, False)       # False: the vector is the derivative, OpenCascade does not scale it
    maker.Perform()
    if not maker.IsDone():
        raise ValueError('OpenCascade: not done')
    return maker.Curve()


# For OpenSCAD: the curve as Hermite pieces. The slopes at the points without a direction are solved here by Jacobi
# steps from the condition that the bend does not jump; each step at least halves what is missing. An open end without
# a direction takes the slope of the one polynomial through the four points next to it (all when there are fewer).
HERMITE = '''
n = len(points); N = closed == 1 ? n : n - 1;
H = [for (i = [0 : N - 1]) %s];
s = [for (i = [0 : N - 1]) (points[(i + 1) %% n] - points[i]) / H[i]];
T = [for (i = 0, t = 0; i <= N; t = t + (i < N ? H[i] : 0), i = i + 1) t];
function given(i) = %s;
function prod(v, i=0, r=1) = i == len(v) ? r : prod(v, i + 1, r * v[i]);
function add(v, i=0, r=[0, 0, 0]) = i == len(v) ? r : add(v, i + 1, r + v[i]);
function slope(ids, at) = add([for (i = ids) points[i] * add([for (k = ids) if (k != i)
    [prod([for (j = ids) if (j != i && j != k) (T[at] - T[j]) / (T[i] - T[j])]) / (T[i] - T[k]), 0, 0]])[0]]);
near = min(n, 4);
first = closed == 1 ? [0, 0, 0] : slope([0 : near - 1], 0);
last = closed == 1 ? [0, 0, 0] : slope([n - near : n - 1], n - 1);
function step(m, i) = dirs[i][0] == 1 ? given(i) : closed != 1 && i == 0 ? first : closed != 1 && i == n - 1 ? last
    : let (a = (i + N - 1) %% N, b = i %% N)
      (3 * (s[a] * H[b] + s[b] * H[a]) - m[(i + n - 1) %% n] * H[b] - m[(i + 1) %% n] * H[a]) / (2 * (H[a] + H[b]));
function solve(m, k) = k == 0 ? m : solve([for (i = [0 : n - 1]) step(m, i)], k - 1);
m = solve([for (i = [0 : n - 1]) [0, 0, 0]], 60);
function piece(i, u) = let (j = (i + 1) %% n, h = H[i], v = 1 - u)
    points[i] * (v * v * (1 + 2 * u)) + m[i] * (h * u * v * v) + points[j] * (u * u * (3 - 2 * u))
    - m[j] * (h * u * u * v);
per = %s;
chords = concat([for (i = [0 : N - 1], k = [0 : per - 1]) (piece(i, k / per) - base) / size],
                [(piece(N - 1, 1) - base) / size]);
bar(chords);
'''


# OpenSCAD writes its STL with six digits, so a bar of 1 x 1 mm at y = 10 would be 1e-5 too thick or thin: the bar is
# 64 x 64 mm thick instead. Where the chords of $fn = 48 are so near that judge.py would take the body for a flat one,
# `n` chords are taken for each piece.
THICK = 64


def bar(m):
    return {'length': m.volume / THICK ** 2, 'centre': m.centre}


def bar_length(size):
    return lambda m: {'length': m.volume / THICK ** 2 * size}


def hermite(timed, base, size, n):
    step = 'places[i + 1] - places[i]' if timed else 'norm(points[(i + 1) % n] - points[i])'
    way = 'let (d = [dirs[i][1], dirs[i][2], dirs[i][3]]) ' + ('d' if timed else 'd / norm(d)')
    # CHORDS without its last line, `tell`: the chords here are cut at the points
    chords = CHORDS.split('module tell')[0].replace('cube([total(l), 1, 1]', 'cube([total(l), %d, %d]' % (THICK, THICK))
    return chords + 'base = %s; size = %r;\n' % (list(base), size) + HERMITE % (step, way, n or '$fn')


def spline(name, why, points, dirs=None, closed=0, places=None, base=(0, 0, 0), size=1, occt=None,
           fn=(48, 96, 192), n=None, **more):
    """A case. `dirs` maps the number of a point to its direction."""
    dirs = dirs or {}
    given = dict(what='at' if places else 'with', points=[list(q) for q in points], closed=closed,
                 dirs=[[1, *dirs[i]] if i in dirs else [0, 0, 0, 0] for i in range(len(points))])
    if places:
        given['places'] = places
    plain = tuple(base) == (0, 0, 0) and size == 1
    return Case(name, why, given, occt=occt or (lambda p: told(interpolate(p))),
                scad=hermite(bool(places), base, size, n), scad_is=bar if plain else bar_length(size), fn=fn, **more)


def refused(name, why, points, dirs=None, closed=0, places=None):
    dirs = dirs or {}
    given = dict(what='at' if places else 'with', points=[list(q) for q in points], closed=closed,
                 dirs=[[1, *dirs[i]] if i in dirs else [0, 0, 0, 0] for i in range(len(points))])
    if places:
        given['places'] = places
    return Case(name, why, given, occt=lambda p: built(lambda: interpolate(p)), no_scad='only OpenCascade can refuse',
                refused=True)


FLAT = [(0, 0, 0), (10, 2, 0), (14, 9, 0), (5, 12, 0), (-3, 7, 0)]
SPACE = [(0, 0, 0), (8, 3, 2), (12, 11, 7), (4, 14, 12), (-5, 9, 13), (-7, 1, 9)]
TIMES = [-1.0, -0.6, -0.2, 0.1, 0.55, 1.0]


def twisted(t):
    """A cubic whose speed is 3 (1 + 2 t^2), so its length is known."""
    return [3 * t, 3 * t * t, 2 * t ** 3]


def rate(t):
    return [3, 6 * t, 6 * t * t]


# Over -1 to 1: length 6 + 4, centre from the integral of y times the speed
TWISTED = lambda p: {'length': 10.0, 'centre': [0, 1.32, 0], 'box': [-3, 0, -2, 3, 3, 2]}

CASES = [
    spline('no_direction_plane', 'Five points in a plane: the ends follow the four points next to them.', FLAT),
    spline('no_direction_space', 'Six points in space.', SPACE),
    spline('two_points', 'Two points and no direction: a straight line.', [(1, 2, 3), (7, 5, 9)],
           n=400, formula=lambda p: {'length': 9.0, 'centre': [4, 3.5, 6], 'box': [1, 2, 3, 7, 5, 9]}),
    spline('three_points', 'Three points and no direction: a parabola.', [(-4, 4, 0), (0, 0, 0), (4, 4, 0)],
           formula=lambda p: {'length': 4 * math.sqrt(5) + 2 * math.asinh(2), 'box': [-4, 0, 0, 4, 4, 0]}),
    spline('ends_directed', 'Directions at both ends, of unlike lengths.', FLAT, {0: (0, 1, 0), 4: (5, -2, 0)}),
    spline('one_end_directed', 'Only the last end has a direction, out of the plane.', FLAT, {4: (0, 0, 3)}),
    spline('inner_directed', 'Only an inner point has a direction: the knot is there twice.', FLAT, {2: (0, 1, 0)}),
    spline('all_directed', 'Directions everywhere, in space.', SPACE,
           {0: (1, 0, 0), 1: (1, 1, 0), 2: (0, 1, 1), 3: (-1, 0, 1), 4: (-1, -1, 0), 5: (0, -1, -1)}),
    spline('inner_and_ends', 'Both ends and two inner points have directions.', SPACE,
           {0: (1, 0, 0), 2: (0, 1, 1), 3: (-1, 0, 0), 5: (0, -1, 0)}),
    spline('across_two_points', 'Two points, both directions at right angles to the chord: an S.',
           [(0, 0, 0), (10, 0, 0)], {0: (0, 1, 0), 1: (0, 1, 0)}),
    spline('along_the_chord', 'Both directions along the chord: the straight line.', [(0, 0, 0), (3, 4, 12)],
           {0: (3, 4, 12), 1: (6, 8, 24)}, n=400, formula=lambda p: {'length': 13.0, 'centre': [1.5, 2, 6]}),
    spline('close_pair', 'Two points 0.0014 mm apart between points 10 mm away.',
           [(0, 0, 0), (10, 0, 0), (10.001, 0.001, 0), (20, 5, 0), (30, 4, 0)]),
    spline('close_pair_directed', 'The same with a direction at one of the close points.',
           [(0, 0, 0), (10, 0, 0), (10.001, 0.001, 0), (20, 5, 0), (30, 4, 0)], {1: (1, 1, 0)}),
    spline('tiny_gap_directed', 'Two points 2e-7 mm apart, more than the 1e-7 that OpenCascade takes for one point.',
           [(0, 0, 0), (10, 0, 0), (10.0000002, 0, 0), (20, 8, 0), (8, 14, 0)], {1: (1, 0, 0)}),
    spline('nearly_a_line', 'Points 0.001 mm beside a line of 100 mm.',
           [(0, 0, 0), (20, 0.001, 0), (45, -0.001, 0), (70, 0.001, 0), (100, 0, 0)], n=4000),
    spline('on_a_line', 'Unevenly spaced points on a line: the curve is that line at even speed.',
           [(0, 0, 0), (1, 2, 2), (4, 8, 8), (5, 10, 10), (9, 18, 18)], n=400,
           formula=lambda p: {'length': 27.0, 'centre': [4.5, 9, 9], 'box': [0, 0, 0, 9, 18, 18]}),
    spline('crosses_itself', 'A loop: one point is passed twice.',
           [(0, 0, 0), (10, 5, 0), (10, 12, 0), (3, 12, 0), (10, 5, 0), (20, 0, 0)]),
    spline('far_away', 'A small curve a kilometre away, with a direction.',
           [(1000000, 1000000, 0), (1000003, 1000001, 0), (1000004, 1000004, 1), (1000001, 1000006, 2)],
           {1: (1, 1, 0)}, base=(1000000, 1000000, 0)),
    spline('large', 'A curve over kilometres.', [(0, 0, 0), (3e6, 1e6, 0), (4e6, 5e6, 1e6), (0, 8e6, 0)],
           {0: (1, 0, 0)}, size=1e5),
    spline('cubic_at_places', 'Points of a cubic at uneven parameters: the curve is that cubic.',
           [twisted(t) for t in TIMES], places=TIMES, formula=TWISTED),
    spline('cubic_with_derivatives', 'The same with the derivatives at the ends and at one inner point.',
           [twisted(t) for t in TIMES], {0: rate(-1.0), 3: rate(0.1), 5: rate(1.0)}, places=TIMES, formula=TWISTED),
    spline('long_derivatives', 'Derivatives that are long beside the parameter steps: the curve swings out.', FLAT,
           {0: (0, 30, 0), 2: (-20, 0, 5), 4: (0, -15, 0)}, places=[0.0, 1.0, 1.5, 4.0, 5.0]),
    refused('twice_the_same', 'Two neighbouring points are one.', [(0, 0, 0), (5, 1, 0), (5, 1, 0), (9, 0, 0)]),
    refused('twice_the_same_directed', 'The same with a direction.', [(0, 0, 0), (5, 1, 0), (5, 1, 0), (9, 0, 0)],
            {1: (1, 0, 0)}),
    refused('one_point', 'One point is no curve.', [(1, 2, 3)]),
    refused('direction_without_length', 'A direction of length 0.', [(0, 0, 0), (5, 1, 0), (9, 0, 0)], {1: (0, 0, 0)}),
    refused('places_do_not_rise', 'Two parameters are the same.', [(0, 0, 0), (5, 1, 0), (9, 0, 0)],
            places=[0.0, 1.0, 1.0]),
]
