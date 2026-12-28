# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pieces of a curve: cut out, parted, begun elsewhere, with other parameters, walked the other way."""
import math

from judge import Case
from ops.curves import CHORDS, bar, bar_length, built, refused, told
from ops.curves_offset import FULL, SCAD, WAVE, array, basis, chain, conic, line, piece, spline

try:
    from OCP.Geom import Geom_TrimmedCurve
    from OCP.TColStd import TColStd_Array1OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def between(curve, a, b):
    """The piece of a whole Geom_Curve walked from a to b."""
    found = Geom_TrimmedCurve(curve, float(min(a, b)), float(max(a, b)))
    return found if a < b else found.Reversed()


def point(q):
    return [q.X(), q.Y(), q.Z()]


def stops(p):
    """The parameters where the pieces of a split begin and end, in the order of the walk."""
    low, high = sorted(map(float, p.ends))
    return sorted({low, high, *map(float, p.places)}, reverse=p.ends[0] > p.ends[1])


def cut_occ(p):
    a, b = map(float, p.part)
    # The parameters of the piece are those of the curve it comes from
    found = told(between(piece(p) if p.curve == 'spline' else basis(p), min(a, b), max(a, b)), *map(float, (a, b)))
    found['mid'] = point(basis(p).Value((a + b) / 2))
    return found


def split_occ(p):
    at, whole = stops(p), piece(p)
    low, high = sorted(map(float, p.ends))
    if any(not low <= t <= high for t in at):
        # OpenCascade has to refuse the place itself
        whole.Segment(min(at), max(at))
    pieces = [between(basis(p), a, b) for a, b in zip(at, at[1:])]
    found = chain(pieces)
    for i, c in enumerate(pieces):
        found['length%d' % i] = told(c, box=False)['length']
        found['from%d' % i] = point(c.Value(c.FirstParameter()))
        found['to%d' % i] = point(c.Value(c.LastParameter()))
    return found


def round_(p):
    """The stretches of the parameter that make one round which begins at t."""
    low, high = sorted(map(float, p.ends))
    up, t = p.ends[0] < p.ends[1], float(p.t)
    if p.curve != 'spline':
        return [(t, t + (high - low) * (1 if up else -1))]
    both = [(t, high), (low, t)] if up else [(t, low), (high, t)]
    return [(a, b) for a, b in both if a != b]


def start_occ(p):
    if p.curve == 'spline':
        curve = basis(p)
        if curve.Value(curve.FirstParameter()).Distance(curve.Value(curve.LastParameter())) > 1e-6:
            # Only a periodic curve has another origin: OpenCascade has to say so
            curve.SetOrigin(1)
    found = chain([between(basis(p), a, b) for a, b in round_(p)])
    # Half a round of the parameter further on
    low, high = sorted(map(float, p.ends))
    half = (high - low) / 2 * (1 if p.ends[0] < p.ends[1] else -1)
    m = float(p.t) + half
    if p.curve == 'spline' and not low <= m <= high:
        m -= 2 * half
    found['mid'] = point(basis(p).Value(m))
    return found


def domain_occ(p):
    curve = basis(p)
    knots = sorted(set(map(float, p.knots)))
    first, last = map(float, p.to)
    low, high = knots[0], knots[-1]
    curve.SetKnots(array(TColStd_Array1OfReal, [first + (last - first) * (k - low) / (high - low) for k in knots]))
    found = told(curve)
    found['at'] = point(curve.Value(first + 0.3 * (last - first)))
    return found


def reversed_occ(p):
    return told(piece(p).Reversed())


OCC = {'cut': cut_occ, 'split': split_occ, 'start': start_occ, 'domain': domain_occ, 'reversed': reversed_occ}

# The pieces that are drawn, as stretches of the parameter of c0
DRAW = {
    'cut': 'stretches = [part];\n',
    'split': '''low = min(ends); high = max(ends);
function next(t) = min([for (s = concat(places, [high])) if (s > t) s]);
function from(t) = t >= high ? [] : concat([[t, next(t)]], from(next(t)));
stretches = from(low);
''',
    'start': '''low = min(ends); high = max(ends);
stretches = curve != "spline" ? [[t, t + (ends[1] - ends[0])]] :
    [for (s = [[t, high], [low, t]]) if (s[0] != s[1]) s];
''',
    # The same curve over other parameters: drawing it needs only the old ones
    'domain': 'stretches = [[min(knots), max(knots)]];\n',
    'reversed': 'stretches = [[ends[1], ends[0]]];\n',
}
# Stretches follow each other, so the step of the bar from one to the next has the length 0
DRAWN = '''n = 4000;
module drawn(base, size) bar([for (s = stretches, i = [0 : n]) (c0(s[0] + (s[1] - s[0]) * i / n) - base) / size]);
'''


def case(name, why, op, curve, base=(0, 0, 0), size=1, **more):
    given = {k: more.pop(k) for k in ('ends', 'part', 'places', 't', 'to') if k in more}
    scad = SCAD[curve['curve']] + DRAW[op] + CHORDS + DRAWN + 'drawn(%s, %s);' % (list(base), size)
    scad_is = bar if tuple(base) == (0, 0, 0) and size == 1 else bar_length(size)
    return Case(name, why, dict(curve, op=op, **given), occt=OCC[op], scad=scad, scad_is=scad_is, fn=(8, 16, 32),
                **more)


def no(p):
    return built(lambda: OCC[p.op](p))


def total(length):
    return lambda p: {'length': length}


ELLIPSE = conic('ellipse', [10, 4], [1, 2, 3], [1, 2, 2], [2, 1, -2])
CIRCLE = conic('circle', [5])
RATIONAL = spline(2, [0, 0, 0, 1, 2, 2, 2], [[0, 0, 0], [4, 6, 1], [9, -2, 2], [14, 3, 0]], [1, 2.5, 0.5, 1])
LOOP = spline(3, [0, 0, 0, 0, 1, 2, 2, 2, 2], [[0, 0, 0], [12, 2, 0], [9, 12, 4], [-4, 9, 0], [0, 0, 0]])
# A whole circle as a spline of degree 2 in four quarters
W = math.sqrt(0.5)
RING = spline(2, [0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4],
              [[5, 0, 0], [5, 5, 0], [0, 5, 0], [-5, 5, 0], [-5, 0, 0], [-5, -5, 0], [0, -5, 0], [5, -5, 0], [5, 0, 0]],
              [1, W, 1, W, 1, W, 1, W, 1])

CASES = [
    case('line_cut', 'A part of a line, walked backwards.', 'cut', line([1, 2, 3], [2, -1, 2]), ends=[-3, 9],
        part=[6, 0],
         formula=lambda p: {'length': 6, 'centre': [3, 1, 5]}),
    case('arc_cut', 'A part of an arc.', 'cut', CIRCLE, ends=[0, 4], part=[1, 3], formula=total(10)),
    case('ellipse_cut', 'A part of a tilted ellipse keeps its angles.', 'cut', ELLIPSE, ends=[0, FULL], part=[5, 1.5]),
    case('parabola_cut', 'A part of a parabola, over its tip.', 'cut',
         spline(2, [-6, -6, -6, 6, 6, 6], [[2.25, -6, 0], [-2.25, 0, 0], [2.25, 6, 0]]), ends=[-6, 6], part=[-2, 5]),
    case('spline_cut', 'A part over a knot of a spline.', 'cut', WAVE, ends=[0, 2], part=[0.4, 1.7]),
    case('rational_cut', 'A part of a spline with weights.', 'cut', RATIONAL, ends=[0, 2], part=[1.8, 0.1]),
    case('tiny_on_huge', 'Ten millimetres of a circle of one kilometre.', 'cut', conic('circle', [1e6]), ends=[0, 1],
         part=[0.5, 0.50001], base=[877583, 479425, 0], formula=total(10)),
    case('spline_split', 'Places in any order, some twice, and the ends.', 'split', WAVE, ends=[0, 2],
         places=[1.5, 0.5, 1.5, 0, 2, 1]),
    case('circle_split_backwards', 'An arc walked backwards falls apart in the order of the walk.', 'split', CIRCLE,
         ends=[5, 1], places=[2, 4], formula=total(20)),
    case('rational_split', 'Parts of a spline with weights.', 'split', RATIONAL, ends=[0, 2], places=[0.3, 1.9]),
    case('circle_start', 'A whole circle begins elsewhere.', 'start', CIRCLE, ends=[0, FULL], t=2,
         formula=lambda p: {'length': 10 * math.pi, 'centre': [0, 0, 0]}),
    case('ellipse_start_backwards', 'A whole ellipse walked backwards begins elsewhere.', 'start', ELLIPSE,
         ends=[FULL, 0], t=4),
    case('loop_start', 'A closed spline begins between its knots.', 'start', LOOP, ends=[0, 2], t=1.3),
    case('loop_start_at_a_knot', 'A closed spline begins at a knot, walked backwards.', 'start', LOOP, ends=[2, 0],
        t=1),
    case('ring_start', 'A circle written with weights begins in the middle of a quarter.', 'start', RING, ends=[0, 4],
         t=2.5, formula=lambda p: {'length': 10 * math.pi, 'centre': [0, 0, 0]}),
    case('spline_domain', 'Other parameters do not move the curve.', 'domain', WAVE, to=[10, 11]),
    case('rational_domain', 'Parameters far from 0.', 'domain', RATIONAL, to=[-1000, -999.5]),
    case('arc_reversed', 'An arc walked the other way.', 'reversed', CIRCLE, ends=[0.5, 4], formula=total(17.5)),
    case('ellipse_reversed', 'A tilted ellipse walked the other way.', 'reversed', ELLIPSE, ends=[1, 3]),
    case('spline_reversed', 'A spline walked the other way.', 'reversed', RATIONAL, ends=[0.2, 1.6]),
    refused('cut_outside', 'A piece that leaves the curve.', no, op='cut', **WAVE, ends=[0, 2], part=[1, 2.5]),
    refused('cut_nothing', 'Both ends are one place.', no, op='cut', **WAVE, ends=[0, 2], part=[1, 1]),
    refused('split_outside', 'A place behind the end.', no, op='split', **WAVE, ends=[0, 2], places=[1, 3]),
    refused('start_of_an_open_curve', 'Only a closed curve has no first place.', no, op='start', **WAVE, ends=[0,
        2], t=1),
    refused('domain_falling', 'Parameters have to rise.', no, op='domain', **WAVE, to=[1, 0]),
]
