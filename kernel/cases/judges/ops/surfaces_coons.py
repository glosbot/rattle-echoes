# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Coons: a patch between four, three or two bent curves."""
import os
import sys

import numpy as np
from OCP.GeomFill import GeomFill_BSplineCurves, GeomFill_CoonsStyle, GeomFill_CurvedStyle, GeomFill_StretchStyle

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import area_of, curve, exactly, face, line, plate, weighted  # noqa: E402

from judge import Case  # noqa: E402

STYLES = {'even': GeomFill_StretchStyle, 'smooth': GeomFill_CoonsStyle, 'mean': GeomFill_CurvedStyle}


def filled(p):
    return face(GeomFill_BSplineCurves(*[curve(row) for row in p.curves], STYLES[p.blend]).Surface())


# The four curves run one after the other around the patch. Points and weights are blended together: so a patch of arcs is
# again a spline.
COONS = '''
function point(r) = let (p = at(r, 0)) [0, p[0], p[1], p[2], p[0], p[1], p[2]];
function all4(c) = len(c) == 4 ? c : len(c) == 3 ? [c[0], c[1], point(c[2]), c[2]] : [c[0], point(c[1]), c[1], point(c[0])];
function f(t) = blend == "smooth" ? t * t * (3 - 2 * t) : t;
function s(u, v) = let (a = f(u), b = f(v), c = all4(curves), p = at4(c[0], 0), q = at4(c[1], 0), r = at4(c[2], 0), o = at4(c[3], 0))
    plain(at4(c[0], u) * (1 - b) + at4(c[2], 1 - u) * b + at4(c[3], 1 - v) * (1 - a) + at4(c[1], v) * a
    - p * (1 - a) * (1 - b) - q * a * (1 - b) - r * a * b - o * (1 - a) * b);
'''


def all_four(c):
    """The sides that are missing are points."""
    def point(row):
        p = [float(x) for x in weighted(row, 0.0)[:3]]
        return line(p, p)
    return {4: lambda: c, 3: lambda: [c[0], c[1], point(c[2]), c[2]], 2: lambda: [c[0], point(c[1]), c[1], point(c[0])]}[len(c)]()


def sheet4(curves, blend='even'):
    """The same in Python: points times their weights, and the weights."""
    f = (lambda t: t * t * (3 - 2 * t)) if blend == 'smooth' else (lambda t: t)
    curves = all_four(curves)
    p, q, r, o = (weighted(row, 0.0) for row in curves)

    def s(u, v):
        a, b, c = f(u), f(v), curves
        return (weighted(c[0], u) * (1 - b) + weighted(c[2], 1 - u) * b + weighted(c[3], 1 - v) * (1 - a)
                + weighted(c[1], v) * a - p * (1 - a) * (1 - b) - q * a * (1 - b) - r * a * b - o * (1 - a) * b)
    return s


def sheet(curves, blend='even'):
    def s(u, v):
        p = sheet4(curves, blend)(u, v)
        return p[:3] / p[3]
    return s


def second_way(degrees, inner=((), ())):
    """Where GeomFill_BSplineCurves does not do the same: with weights and with inner knots it blends by the numbers of the
    points and not by the parameter, and it has no smooth blend for sides of unlike degree. Then the surface is put
    together in OpenCascade from the formula of S. A. Coons."""
    return lambda p: face(exactly(sheet4(p.curves, p.blend), degrees, inner))


def of_three(p):
    """OpenCascade puts the point in which the patch ends into the start of the first curve, and we opposite to it."""
    a, b, c = (curve(row) for row in p.curves)
    return face(GeomFill_BSplineCurves(c, a, b, STYLES[p.blend]).Surface())


def of_two(p):
    return face(GeomFill_BSplineCurves(*map(curve, p.curves), GeomFill_CurvedStyle).Surface())


def case(name, why, curves, blend='even', formula=None, up=(0, 0, 1), occt=filled, **more):
    judge = {} if 'no_scad' in more else plate(COONS, curves, up, **{k: more.pop(k) for k in ('fn',) if k in more})
    return Case(name, why, dict(curves=curves, blend=blend), occt=occt, formula=formula, **judge, **more)


def by_sum(blend='even', n=40, parts=1):
    return lambda p: {'area': area_of(sheet(p.curves, blend), n, parts)}


def sail(corners, highs):
    """Arcs that stand on the sides of a figure in the plane."""
    rows = []
    for i, high in enumerate(highs):
        a, b = np.array(corners[i], float), np.array(corners[(i + 1) % len(corners)], float)
        half = np.linalg.norm(b - a) / 2
        r = (half ** 2 + high ** 2) / (2 * high)
        centre = (a + b) / 2 + np.array([0, 0, high - r])
        along = (b - a) / (2 * half)
        up = np.cross(np.array([0, 0, 1.0]), along)
        angle = float(np.degrees(np.arcsin(half / r)))
        rows.append([1, *map(float, centre), *map(float, up), 0, 0, 1, float(r), -angle, angle])
    return rows


BENT = [[0, 0, 0, 0, 7, 1, 5, 13, -2, 4, 20, 0, 1], [0, 20, 0, 1, 23, 6, 6, 19, 12, -2, 20, 18, 0],
        [0, 20, 18, 0, 14, 20, 7, 6, 17, 7, 0, 18, 2], [0, 0, 18, 2, -2, 12, 5, 1, 6, 4, 0, 0, 0]]
UNLIKE = [[0, 0, 0, 0, 10, 0, 8, 20, 0, 0], BENT[1][:0] + [0, 20, 0, 0, 20, 18, 0],
          [0, 20, 18, 0, 14, 20, 7, 6, 17, 7, 0, 18, 2], [0, 0, 18, 2, 0, 9, 9, 0, 0, 0]]
SQUARE = [(0, 0, 0), (20, 0, 0), (20, 20, 0), (0, 20, 0)]
KNOTS = [[3, 0, 0, 0, 5, 3, 4, 12, -2, 6, 20, 1, 0, 26, 0, 3, 30, 0, 5], [0, 30, 0, 5, 33, 12, 9, 30, 25, 1],
         [0, 30, 25, 1, 20, 27, 5, 10, 24, 6, 0, 25, 0], line((0, 25, 0), (0, 0, 0))]
TRIANGLE = [BENT[0], [0, 20, 0, 1, 22, 9, 8, 10, 18, 3], [0, 10, 18, 3, 4, 10, 8, 0, 0, 0]]
TINY = [line((0, 0, 0), (800, 0, 0)), line((800, 0, 0), (800, 0.05, 0)), [0, 800, 0.05, 0, 400, 0.05, 40, 0, 0.05, 0],
        line((0, 0.05, 0), (0, 0, 0))]

QUARTERS = ((), ((0.5, 2),))


def shifted(row, by):
    return [row[0], *[x + by[k % 3] for k, x in enumerate(row[1:])]]


MOVED = [BENT[0], BENT[1], shifted(BENT[0], (0, 18, -1)), shifted(BENT[1], (-20, 0, -1))]
LENS = [BENT[0], [0, 20, 0, 1, 13, 9, 7, 7, 12, 2, 0, 0, 0]]


CASES = [
    case('flat', 'Four lines in one plane: a plane.',
         [line(a, b) for a, b in zip([(0, 0, 0), (30, 0, 0), (25, 20, 0), (5, 15, 0)], [(30, 0, 0), (25, 20, 0), (5, 15, 0), (0, 0, 0)])],
         formula=lambda p: {'area': (30 * 20 + 25 * 15 - 5 * 20) / 2, 'edges': 4}),
    case('bent', 'Four curves of degree 3.', BENT, formula=by_sum()),
    case('bent_smooth', 'The same with a smooth blend: patches side by side go over into each other.', BENT, 'smooth',
         formula=by_sum('smooth')),
    case('bent_mean', 'The same, as the mean of both ways to join the sides.', BENT, 'mean',
         no_scad='this mean is defined by the points of the net, not by the curves'),
    case('unlike', 'Degrees 2, 1, 3 and 2 around one patch.', UNLIKE, formula=by_sum()),
    case('unlike_smooth', 'The same with a smooth blend.', UNLIKE, 'smooth', occt=second_way((3, 3)), formula=by_sum('smooth')),
    case('saddle', 'The sides of z = xy / 10: the patch is that saddle.',
         [line(a, b) for a, b in zip([(0, 0, 0), (20, 0, 0), (20, 20, 40), (0, 20, 0)], [(20, 0, 0), (20, 20, 40), (0, 20, 0), (0, 0, 0)])],
         formula=by_sum()),
    case('sail', 'Four arcs over a square: weights on all sides.', sail(SQUARE, [3, 3, 3, 3]),
         occt=second_way((2, 2)),
         formula=lambda p: {**by_sum()(p), 'box': [0, 0, 0, 20, 20, 600 / 91]}, wider={'box': 0.16},
         wider_why='its box ends at 6.436 mm, but the middle of the patch lies at 600/91 = 6.593 mm by the formula'),
    case('sail_unlike', 'Four unlike arcs, so the weights differ from side to side.', sail(SQUARE, [2, 5, 3, 8]),
         occt=second_way((2, 2), QUARTERS), formula=by_sum(n=24, parts=2)),
    case('knots', 'One side with inner knots.', KNOTS,
         occt=second_way((3, 2), (((1 / 3, 1), (2 / 3, 1)), ())), formula=by_sum()),
    case('three', 'Three curves: one side of the patch is a point.', TRIANGLE, occt=of_three, formula=by_sum()),
    case('three_smooth', 'The same with a smooth blend.', TRIANGLE, 'smooth',
         occt=second_way((3, 3)), formula=by_sum('smooth')),
    case('two', 'Two curves with the same ends: a lens with two tips.', LENS, occt=second_way((3, 1)), formula=by_sum()),
    case('tiny_on_huge', 'A strip of 800 mm that is 0.05 mm wide.', TINY, formula=by_sum(),
         no_scad='its files keep six digits, a thousandth of a millimetre here'),
    Case('moved', 'Two curves from one corner: one moves along the other.', dict(curves=BENT[:2], blend='moved'), occt=of_two,
         **plate('function s(u, v) = at(curves[0], u) + at(curves[1], v) - at(curves[1], 0);', MOVED)),
]
