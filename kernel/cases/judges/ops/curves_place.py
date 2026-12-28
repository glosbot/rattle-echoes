# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Places at a length along a piece of a curve: one, evenly spaced ones, one every step, and a line of points."""
import math

from judge import Case
from occt import Refused

from ops.curves import built

from ops.curves_bend import BASIS, CURVES, TURN, curve_of, flat, said, say, spline, xyz

try:
    from OCP.GCPnts import GCPnts_AbscissaPoint, GCPnts_TangentialDeflection, GCPnts_UniformAbscissa
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.gp import gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing

# A piece runs from `start` to `end`, which may be below it. `value` is the length, the count, the step or the distance.


def walk_of(p):
    return GeomAdaptor_Curve(curve_of(p), float(min(p.start, p.end)), float(max(p.start, p.end)))


def long_of(p, walk):
    """The length, piece by piece between the knots: over one long piece OpenCascade integrates too roughly."""
    low, high = min(p.start, p.end), max(p.start, p.end)
    cuts = [low + (high - low) * i / 64 for i in range(65)]
    return sum(GCPnts_AbscissaPoint.Length_s(walk, a, b, 1e-11) for a, b in zip(cuts, cuts[1:]))


def parameter(p, walk, length):
    """The parameter after a length from the start of the piece."""
    if length == 0:
        return float(p.start)
    found = GCPnts_AbscissaPoint(1e-11, walk, length if p.end > p.start else -length, float(p.start))
    if not found.IsDone():
        raise Refused('OpenCascade finds no place at this length')
    return found.Parameter()


def measured(walk, ts, distance, angle):
    """How far the curve leaves the straight ways between neighbouring parameters, and how much it turns within one."""
    far, turned = 0.0, 0.0
    for a, b in zip(ts, ts[1:]):
        first, last = walk.Value(a), walk.Value(b)
        chord = gp_Vec(first, last)
        square, turn, before = chord.SquareMagnitude(), 0.0, None
        for i in range(401):
            t = a + (b - a) * min(max(i / 400, 1e-9), 1 - 1e-9)
            point, way = gp_Pnt(), gp_Vec()
            walk.D1(t, point, way)
            out = gp_Vec(first, point)
            share = min(max(out.Dot(chord) / square, 0.0), 1.0) if square > 0 else 0.0
            far = max(far, out.Subtracted(chord.Multiplied(share)).Magnitude())
            if before is not None:
                turn += before.Angle(way)
            before = way
        turned = max(turned, turn)
    return max(0.0, far - distance), max(0.0, turned - angle)


def places(p):
    walk = walk_of(p)
    long = long_of(p, walk)
    if p.ask == 'polyline':
        # OpenCascade puts no place on a corner and turns more than asked at sharp ends: each span of a spline is walked
        # by itself, and a quarter of the angle is asked for.
        low, high = min(p.start, p.end), max(p.start, p.end)
        cuts = [low, *sorted(k for k in set(p.knots) if low < k < high), high] if p.what == 'spline' else [low, high]
        ts = [low]
        for a, b in zip(cuts, cuts[1:]):
            part = GeomAdaptor_Curve(curve_of(p), float(a), float(b))
            found = built(lambda: GCPnts_TangentialDeflection(part, float(p.angle) / 4, float(p.value), 2, 1e-12))
            ts += [found.Parameter(i) for i in range(2, found.NbPoints() + 1)]
        if p.end < p.start:
            ts.reverse()
        gap, turn = measured(walk, ts, p.value, p.angle)
        return {'length': long, 'p0': xyz(walk.Value(ts[0])), 'p1': xyz(walk.Value(ts[-1])), 'over_gap': gap,
                'over_turn': turn}
    if p.ask == 'every' and not p.value > 0:
        if not built(lambda: GCPnts_UniformAbscissa(walk, float(p.value), 1e-11)).IsDone():
            raise Refused('OpenCascade takes no such step')
    if p.ask == 'at':
        ts = [parameter(p, walk, p.value if p.value >= 0 else long + p.value)]
    elif p.ask == 'evenly':
        found = built(lambda: GCPnts_UniformAbscissa(walk, int(p.value), 1e-11))
        if not found.IsDone():
            raise Refused('OpenCascade does not part the curve so')
        ts = [found.Parameter(i) for i in range(1, found.NbPoints() + 1)]
        if p.end < p.start:
            ts.reverse()
    else:
        ts = [parameter(p, walk, min(p.value * i, long)) for i in range(int(long / p.value + 1e-9) + 1)]
    result = {'length': long, 'count': float(len(ts))}
    for i, t in enumerate(ts):
        result['p%d' % i] = xyz(walk.Value(t))
    return result


# For OpenSCAD: 4200 steps, the knots fall on their ends. The length of a step from its chord and the two chords over
# its middle (Richardson); the place inside a step in proportion.
ALONG = '''
n = 4200;
function T(i) = start + (end - start) * i / n;
v = [for (i = [0 : 2 * n]) pt(T(i / 2))];
l = [for (i = [0 : n - 1])
    (4 * (norm(v[2 * i + 1] - v[2 * i]) + norm(v[2 * i + 2] - v[2 * i + 1])) - norm(v[2 * i + 2] - v[2 * i])) / 3];
c = [for (i = 0, s = 0; i <= n; s = s + (i < n ? l[i] : 0), i = i + 1) s];
long = c[n];
function place(s) = let (k = max([for (i = [0 : n - 1]) if (c[i] <= s) i]))
    base + pt(T(k + (l[k] > 0 ? min((s - c[k]) / l[k], 1) : 0)));
'''
ASKED = {
    'at': 'spots = [value >= 0 ? value : long + value];',
    'evenly': 'spots = [for (i = [0 : value - 1]) long * i / (value - 1)];',
    'every': 'spots = [for (i = [0 : floor(long / value + 1e-6)]) min(value * i, long)];',
    'polyline': 'spots = [0, long];',
}
SPLINE = BASIS + '''base = points[0]; count_ = len(points);
function N(k, i, u) = B(knots, k, i, degree, u) * weights[i];
function at_(k, u) = add([for (i = [k - degree : k]) (points[i] - base) * N(k, i, u)])
    / add([for (i = [k - degree : k]) N(k, i, u)]);
function pt(u) = at_(span(knots, degree, count_, u), u);'''


def asked(name, why, what, ask, start, end, value, count, angle=0.5, scale=(10.0, 100.0), formula=None, **given):
    """`count` is the number of places that OpenSCAD draws."""
    parts = [('length', 1, scale[0])] + [('p%d' % i, 3, scale[1]) for i in range(count)]
    drawn = ''.join('p%d = place(spots[%d]); ' % (i, i) for i in range(count))
    curve = SPLINE if what == 'spline' else CURVES[what]
    scad = TURN + curve + ALONG + ASKED[ask] + '\nlength = [long];\n' + drawn + '\n' + say(parts)
    return Case(name, why, dict(what=what, ask=ask, start=start, end=end, value=value, angle=angle, **given),
                occt=places, scad=scad, scad_is=said(parts), formula=formula)


def line_of_points(name, why, what, start, end, distance, angle, **more):
    kept = lambda p: {'over_gap': 0, 'over_turn': 0}
    return asked(name, why, what, 'polyline', start, end, distance, 2, angle=angle, formula=kept, **more)


def refused(name, why, what, ask, start, end, value, **given):
    return Case(name, why, dict(what=what, ask=ask, start=start, end=end, value=value, angle=0.5, **given),
                occt=places, no_scad='only OpenCascade can refuse', refused=True)


CUBIC = [[0, 0, 0], [10, 20, 0], [30, 25, 10], [40, 0, 15], [55, -5, 0]]
KNOTS = [0, 0, 0, 0, 1, 2, 2, 2, 2]
TILTED = flat([1, 2, 3], [1, 2, 2], [2, 1, -2])
TURNS = 2 * math.pi

CASES = [
    asked('on_a_line', 'On a line the parameter is the length.', 'line', 'at', -3.0, 9.0, 5.0, 1,
          formula=lambda p: {'length': 12, 'p0': [1 + 2 * 2 / 7, -2 + 2 * 3 / 7, 3 + 2 * 6 / 7]},
          **flat([1, -2, 3], [2, 3, 6], [3, -2, 0])),
    asked('circle_three_turns', 'A length in the third turn of a circle.', 'circle', 'at', 0.0, 3 * TURNS, 80.0, 1,
          radius=5, **flat(),
          formula=lambda p: {'length': 30 * math.pi, 'p0': [5 * math.cos(16), 5 * math.sin(16), 0]}),
    asked('circle_backwards', 'Walked against the parameter, four even pieces.', 'circle', 'evenly', 5.0, 1.0, 5, 5,
          radius=7, formula=lambda p: {'length': 28}, **TILTED),
    asked('ellipse_evenly', 'Eight even pieces of a thin ellipse: the parameter is far from the length.', 'ellipse',
          'evenly', 0.0, TURNS, 9, 9, major=20, minor=2, **flat()),
    asked('ellipse_from_the_end', 'A length below 0 counts from the end backwards.', 'ellipse', 'at', 0.3, 4.0, -6.0, 1,
          major=9, minor=4, **TILTED),
    asked('spline_evenly', 'A cubic in space across its knot.', 'spline', 'evenly', 0.0, 2.0, 7, 7,
          **spline(3, KNOTS, CUBIC)),
    asked('spline_with_weights_every', 'A step along a spline with unlike weights; the rest is left.', 'spline',
          'every', 0.25, 1.75, 6.5, 8, **spline(3, KNOTS, CUBIC, [1, 0.4, 2.5, 0.8, 1])),
    asked('spline_with_corners', 'Straight pieces of lengths 5, 10 and 13: a place behind two corners.', 'spline', 'at',
          0.0, 3.0, 20.0, 1, formula=lambda p: {'length': 28, 'p0': [3 + 6 + 0, 4 + 8 + 0, 5]},
          **spline(1, [0, 0, 1, 2, 3, 3], [[0, 0, 0], [3, 4, 0], [9, 12, 0], [9, 12, 13]])),
    asked('spline_that_hurries', 'All points but the last are crowded at the start: the speed differs a thousandfold.',
          'spline', 'evenly', 0.0, 1.0, 5, 5,
          **spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [0.1, 0.1, 0], [0.2, 0, 0], [100, 30, 0]])),
    asked('steps_that_end_on_the_end', 'Ten millimetres in steps of 2.5 are five places.', 'line', 'every', 0.0, 10.0,
          2.5, 5, formula=lambda p: {'length': 10, 'p4': [10, 0, 0]}, **flat(z=(1, 0, 0), x=(0, 1, 0))),
    asked('step_longer_than_the_piece', 'Only the start is left.', 'circle', 'every', 1.0, 2.0, 100.0, 1, radius=3,
          formula=lambda p: {'length': 3, 'p0': [3 * math.cos(1), 3 * math.sin(1), 0]}, **flat()),
    asked('short_arc_of_a_huge_circle', 'Two millimetres along a circle of 1 km.', 'circle', 'at', 0.0, 1e-5, 2.0, 1,
          radius=1e6, scale=(1000.0, 0.01),
          formula=lambda p: {'length': 10, 'p0': [1e6 * math.cos(2e-6), 1e6 * math.sin(2e-6), 0]}, **flat()),
    line_of_points('line_of_points_of_a_circle', 'A circle within 0.01 mm.', 'circle', 0.0, TURNS, 0.01, 0.5, radius=10,
                   **TILTED),
    line_of_points('line_of_points_of_a_thin_ellipse', 'The angle asks for more places at the sharp ends.', 'ellipse',
                   0.0, TURNS, 0.5, 0.1, major=50, minor=1, **flat()),
    line_of_points('line_of_points_of_a_spline', 'A wavy cubic, walked backwards.', 'spline', 2.0, 0.0, 0.02, 0.2,
                   **spline(3, KNOTS, CUBIC)),
    line_of_points('line_of_points_of_a_corner', 'A spline with a right angle: the corner needs a place.', 'spline',
                   0.0, 2.0, 0.01, 0.1, **spline(1, [0, 0, 1, 2, 2], [[0, 0, 0], [10, 0, 0], [10, 10, 0]])),
    line_of_points('line_of_points_of_sixteen_turns', 'Sixteen turns of one circle: every turn is like the first.',
                   'circle', 0.0, 16 * TURNS, 0.05, 0.5, radius=10, scale=(1.0, 100.0), **flat()),
    line_of_points('line_of_points_of_eight_turns', 'Eight turns, so that eighths of the piece are whole turns.',
                   'circle', 0.0, 8 * TURNS, 0.05, 0.5, radius=10, **flat()),
    refused('step_of_nothing', 'A step of 0.', 'circle', 'every', 0.0, 3.0, 0.0, radius=10, **flat()),
    refused('one_evenly', 'One place is not evenly spaced.', 'circle', 'evenly', 0.0, 3.0, 1, radius=10, **flat()),
    refused('no_distance', 'A line of points within 0 mm.', 'circle', 'polyline', 0.0, 3.0, 0.0, radius=10, **flat()),
]
