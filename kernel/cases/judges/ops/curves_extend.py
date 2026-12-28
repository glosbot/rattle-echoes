# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A curve made longer at one end: straight on, on the circle of its bend, or as the curve itself goes on."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, bar, built, pnt, refused
from ops.curves_offset import FULL, SCAD, WAVE, chain, conic, line, piece, spline

try:
    from OCP.GCPnts import GCPnts_AbscissaPoint
    from OCP.Geom import Geom_Circle, Geom_Line, Geom_Plane, Geom_TrimmedCurve
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.GeomAPI import GeomAPI_IntCS
    from OCP.GeomConvert import GeomConvert_BSplineCurveToBezierCurve
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def straight(at, way, length):
    return Geom_TrimmedCurve(Geom_Line(at, gp_Dir(way)), 0.0, length)


def pole(curve):
    """The first parameter above 1 where the weights of a Bezier curve add up to nothing, at most 40."""
    n = curve.Degree()
    weights = [curve.Weight(i + 1) for i in range(n + 1)]

    def w(u):
        return sum(math.comb(n, i) * u ** i * (1 - u) ** (n - i) * weights[i] for i in range(n + 1))
    u = 1.0
    while u < 40:
        if w(u + 0.001) <= 0:
            low, high = u, u + 0.001
            for _ in range(60):
                middle = (low + high) / 2
                low, high = (middle, high) if w(middle) > 0 else (low, middle)
            return low
        u += 0.001
    return 40.0


def on(p, curve, a, far, length):
    """The parameter that lies `length` further on than a, not above `far`."""
    found = GCPnts_AbscissaPoint(1e-12, GeomAdaptor_Curve(curve, a, far), float(length), a)
    if not found.IsDone():
        raise Refused('OpenCascade finds no place at this length')
    return found.Parameter()


def further(p, old):
    """The new piece behind the end of `old`, which is walked towards that end."""
    b, length = old.LastParameter(), float(p.length)
    at, one, two = gp_Pnt(), gp_Vec(), gp_Vec()
    old.D2(b, at, one, two)
    if p.curve == 'line' or p.how == 'straight':
        return straight(at, one, length)
    if p.how == 'round':
        ahead = one.Normalized()
        across = two - ahead * two.Dot(ahead)
        bend = across.Magnitude() / one.SquareMagnitude()
        if bend * length * length <= 1e-9:
            return straight(at, one, length)
        inwards = across.Normalized()
        middle = at.Translated(inwards / bend)
        place = gp_Ax2(middle, gp_Dir(ahead.Crossed(inwards)), gp_Dir(inwards.Reversed()))
        return Geom_TrimmedCurve(Geom_Circle(place, 1 / bend), 0.0, length * bend)
    if p.curve == 'spline':
        pieces = GeomConvert_BSplineCurveToBezierCurve(old)
        last = pieces.Arc(pieces.NbArcs())
        top = on(p, last, 1.0, min(pole(last) - 1e-7, 40.0), length)
        last.Segment(1.0, top)
        return last
    whole = old.BasisCurve()
    if p.curve == 'circle':
        return Geom_TrimmedCurve(whole, b, b + length / p.sizes[0])
    rounds = math.ceil(length / (4 * p.sizes[1])) + 1
    end = on(p, whole, b, b + rounds * FULL, length)
    if end - b <= FULL:
        return Geom_TrimmedCurve(whole, b, end)
    # A trimmed curve holds one round at most, so what is longer is two curves
    return [Geom_TrimmedCurve(whole, b, b + FULL), Geom_TrimmedCurve(whole, b, end - FULL)]


def occ(p):
    old = piece(p)
    if not p.at_end:
        old = old.Reversed()
    new = further(p, old)
    more = new if isinstance(new, list) else [new]
    new = more[0]
    if 'wall' in p.__dict__:
        meet = GeomAPI_IntCS(new, Geom_Plane(pnt(p.wall), gp_Dir(*map(float, p.facing))))
        places = [meet.Parameters(i) for i in range(1, meet.NbPoints() + 1)]
        start = new.Value(new.FirstParameter())
        places = [t[2] for t in places if new.Value(t[2]).Distance(start) > 1e-6]
        if not places:
            raise Refused('OpenCascade: the longer curve does not meet the plane')
        more = [Geom_TrimmedCurve(new, new.FirstParameter(), min(places))]
    if p.result == 'new':
        return chain(more)
    return chain([old, *more] if p.at_end else [*(c.Reversed() for c in more[::-1]), old.Reversed()])


# In OpenSCAD: a0 and e are the parameters where the old piece begins and ends, seen towards the end that goes on.
BASE = '''function unit(v) = v / norm(v);
a0 = at_end == 1 ? ends[0] : ends[1];
e = at_end == 1 ? ends[1] : ends[0];
sg = e > a0 ? 1 : -1;
te = e - sg * 1e-9;
Pe = c0(e); Ve = c1(te) * sg; Ae = c2(te);
'''
# The length over q of the parameter by a rule of Gauss, and q for a length by halving.
PLACE = '''GX = [-0.906179845938664, -0.538469310105683, 0, 0.538469310105683, 0.906179845938664];
GW = [0.236926885056189, 0.478628670499366, 0.568888888888889, 0.478628670499366, 0.236926885056189];
function sum(v, i = 0, s = 0) = i == len(v) ? s : sum(v, i + 1, s + v[i]);
function long(q) = sum([for (i = [0 : 63], j = [0 : 4])
    GW[j] * norm(more1(e + sg * q * (i + 0.5 + GX[j] / 2) / 64)) * q / 128]);
function half(l, low, high, k = 0) = k == 60 ? low : let (m = (low + high) / 2)
    long(m) < l ? half(l, m, high, k + 1) : half(l, low, m, k + 1);
'''
# A spline goes on with the polynomial of the span that ends there
MORE = {
    'spline': '''S = span(knots, len(H), degree, te, degree);
function on(P, K, p, s, t) = boor([for (j = [0 : p]) P[s - p + j]], K, p, s, t, 1);
function mw(t) = on(H, knots, degree, S, t)[3];
function more0(t) = xyz(on(H, knots, degree, S, t)) / mw(t);
function more1(t) = (xyz(on(H1, K1, degree - 1, S - 1, t)) - more0(t) * on(H1, K1, degree - 1, S - 1, t)[3]) / mw(t);
''',
}
SAME = '''function more0(t) = c0(t);
function more1(t) = c1(t);
'''
NEW = {
    'straight': '''function new(f, l) = Pe + unit(Ve) * (f * l);
''',
    'round': '''W = unit(Ve); across = Ae - W * (Ae * W); bend = norm(across) / (Ve * Ve);
function new(f, l) = bend * l * l <= 1e-9 ? Pe + W * (f * l) :
    Pe + unit(across) * ((1 - cos(f * l * bend * 180 / PI)) / bend) + W * (sin(f * l * bend * 180 / PI) / bend);
''',
    'circle': '''function new(f, l) = c0(e + sg * f * l / sizes[0]);
''',
    'natural': PLACE + '''Q = half(length, 0, top);
function new(f, l) = more0(e + sg * f * Q);
''',
}
UNTIL = {
    'straight': '''L = ((wall - Pe) * facing) / (unit(Ve) * facing);
''',
    'round': '''function off(f) = (new(f, length) - wall) * facing;
function first(i) = i > 4000 ? undef : off(i / 4000) * off((i - 1) / 4000) <= 0 ? i : first(i + 1);
function fine(low, high, k = 0) = k == 50 ? low : let (m = (low + high) / 2)
    off(m) * off(low) > 0 ? fine(m, high, k + 1) : fine(low, m, k + 1);
i = first(2);
L = fine((i - 1) / 4000, i / 4000) * length;
''',
}
UNTIL['circle'] = UNTIL['round']
DRAW = '''n = 4000;
old = [for (i = [0 : n]) c0(a0 + (e - a0) * i / n)];
beyond = [for (i = [0 : n]) new(i / n, L)];
bar(result == "new" ? beyond : concat(old, beyond));
'''


def case(name, why, curve, ends, length, how, result='whole', at_end=1, top=None, **more):
    kind = curve['curve']
    rule = 'straight' if kind == 'line' or how == 'straight' else how
    if rule == 'natural' and kind == 'circle':
        rule = 'circle'
    given = dict(curve, ends=ends, at_end=at_end, length=length, how=how, result=result, until=int('wall' in more))
    if 'wall' in more:
        given.update(wall=more.pop('wall'), facing=more.pop('facing'))
    if top is not None:
        given['top'] = top
    code = SCAD[kind] + BASE + MORE.get(kind, SAME) + NEW[rule]
    code += UNTIL[rule] if 'wall' in given else 'L = length;\n'
    return Case(name, why, given, occt=occ, scad=code + CHORDS + DRAW, scad_is=bar, fn=(8, 16, 32), **more)


def no(p):
    return built(lambda: occ(p))


def total(length):
    return lambda p: {'length': length}


ELLIPSE = conic('ellipse', [10, 4])
# A loop that ends where it begins, with a corner there
LOOP = spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [12, 2, 0], [-2, 14, 0], [0, 0, 0]])
FAST = spline(2, [0, 0, 0, 1, 1, 1], [[0, 0, 0], [1, 1, 0], [2, 0, 0]], [1, 3, 1])
QUARTER = spline(2, [0, 0, 0, 1, 1, 1], [[5, 0, 0], [5, 5, 0], [0, 5, 0]], [1, math.sqrt(0.5), 1])

CASES = [
    case('line_new_piece', 'A line goes on as itself.', line([1, 2, 3], [2, -1, 2]), [-3, 6], 4, 'round', 'new',
         formula=lambda p: {'length': 4, 'centre': [1 + 8 * 2 / 3, 2 - 8 / 3, 3 + 8 * 2 / 3]}),
    case('line_at_its_start', 'The other end of a line.', line([0, 0, 0], [1, 0, 0]), [2, 9], 5, 'natural', at_end=0,
         formula=lambda p: {'length': 12, 'centre': [3, 0, 0], 'box': [-3, 0, 0, 9, 0, 0]}),
    case('arc_natural', 'An arc goes on on its circle.', conic('circle', [6], [1, 2, 3], [1, 2, 2], [2, 1, -2]),
         [0.2, 1.4], 9, 'natural', formula=total(16.2)),
    case('arc_natural_backwards', 'Walked against the circle, at the start.', conic('circle', [4]), [3, 1], 2,
        'natural',
         at_end=0, formula=total(10)),
    case('arc_straight', 'Along the tangent.', conic('circle', [5]), [0, 2], 7, 'straight', formula=total(17)),
    case('arc_round_at_start', 'The circle of the bend of a circle is that circle.', conic('circle', [5]), [1, 2], 8,
         'round', at_end=0, formula=total(13)),
    case('full_circle_straight', 'A whole circle ends where it begins; the line leaves its end.', conic('circle', [5]),
         [0, FULL], 6, 'straight', formula=total(10 * math.pi + 6)),
    case('ellipse_round', 'The circle that bends as the ellipse does at its end.', ELLIPSE, [0, 1.2], 5, 'round', 'new',
         formula=total(5)),
    case('ellipse_natural', 'More than a whole round further on the ellipse.', ELLIPSE, [0, 1], 60, 'natural', 'new',
         top=12, formula=total(60)),
    case('spline_straight', 'A spline with a straight tail.', WAVE, [0, 2], 6, 'straight'),
    case('spline_round_at_start', 'A circle at the start of a spline.', WAVE, [0, 2], 6, 'round', at_end=0),
    case('spline_natural', 'The last polynomial goes on.', WAVE, [0, 2], 8, 'natural', 'new', top=2, formula=total(8)),
    case('spline_natural_at_start', 'The first polynomial goes on backwards.', WAVE, [0, 2], 8, 'natural', at_end=0,
        top=2),
    case('spline_natural_at_a_knot', 'A piece that ends at a knot goes on as it was, not as the next one.', WAVE,
        [0, 1], 5,
         'natural', top=2),
    case('spline_round_at_a_knot', 'The bend of the piece that ends at the knot.', WAVE, [0, 1], 5, 'round'),
    case('parabola_as_spline', 'A spline of degree 2 goes on as the same parabola.',
         spline(2, [0, 0, 0, 1, 1, 1], [[0, 0, 0], [5, 10, 0], [10, 0, 0]]), [0, 1], 12, 'natural', 'new', top=4,
         formula=total(12)),
    case('rational_quarter_natural', 'A quarter circle written as a spline goes on on the circle.', QUARTER, [0, 1], 6,
         'natural', top=10, formula=total(2.5 * math.pi + 6)),
    case('rational_towards_infinity', 'The curve runs to infinity, so it reaches every length before.', FAST, [0,
        1], 20,
         'natural', 'new', top=0.20710678, formula=total(20)),
    case('flat_end_round', 'Where the end does not bend, the circle is a line.',
         spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [3, 5, 0], [6, 6, 0], [9, 7, 0]]), [0, 1], 4, 'round'),
    case('closed_loop_straight', 'A closed spline goes on straight behind its end.', LOOP, [0, 1], 5, 'straight'),
    case('closed_loop_at_start', 'A closed spline goes on before its start.', LOOP, [0, 1], 5, 'straight', at_end=0),
    case('until_a_wall', 'Straight up to a plane.', line([0, 0, 0], [1, 1, 0]), [0, 5], 100, 'straight',
         wall=[20, 0, 0], facing=[1, 0, 0], formula=total(20 * math.sqrt(2))),
    case('arc_until_a_wall', 'On the circle up to the first of two meetings with a plane.', conic('circle', [5]),
        [0, 1],
         30, 'natural', wall=[-3, 0, 0], facing=[1, 0, 0], formula=total(5 * math.acos(-0.6))),
    case('spline_until_a_wall', 'The straight tail of a spline up to a tilted plane.', WAVE, [0, 2], 100, 'straight',
         wall=[30, 0, 0], facing=[1, 0.2, 0]),
    refused('no_length', 'A piece of length 0.', no, **conic('circle', [5]), ends=[0, 1], at_end=1, length=0,
            how='straight', result='new', until=0),
    refused('no_direction', 'The last two points of the spline are one, so it has no direction there.', no,
            **spline(3, [0, 0, 0, 0, 1, 1, 1, 1], [[0, 0, 0], [3, 5, 0], [6, 6, 0], [6, 6, 0]]), ends=[0, 1], at_end=1,
            length=4, how='straight', result='new', until=0),
    refused('wall_not_met', 'The wall lies behind.', no, **line([0, 0, 0], [1, 0, 0]), ends=[0, 5], at_end=1,
            length=100, how='straight', result='new', until=1,
            wall=[-3, 0, 0], facing=[1, 0, 0]),
]
