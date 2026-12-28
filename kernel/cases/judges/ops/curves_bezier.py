# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Splines cut into Bezier pieces or smooth pieces, and pieces joined into one spline again."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, bar, bar_length, built, pnt, told
from ops.curves_knots import (DEBOOR, HALF_CIRCLE, HALF_WEIGHTS, PATCH, SURFACE, TUBE, TUBE_WEIGHTS, WAVE, clamped,
                              clean, curve_of, grid_told, numbers, scad_curve, surface_clean, surface_numbers,
                              surface_of)

try:
    from OCP.Geom import Geom_BezierCurve, Geom_BezierSurface
    from OCP.GeomConvert import (GeomConvert, GeomConvert_BSplineCurveToBezierCurve,
                                 GeomConvert_BSplineSurfaceToBezierSurface, GeomConvert_CompCurveToBSplineCurve,
                                 GeomConvert_CompBezierSurfacesToBSplineSurface)
    from OCP.TColGeom import TColGeom_Array2OfBezierSurface, TColGeom_HArray1OfBSplineCurve
    from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array1OfReal, TColStd_Array2OfReal
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def spline_of(p):
    return built(lambda: curve_of(p.degree, p.knots, p.points, p.weights))


def measured(curve):
    found = told(curve, box=False)
    return {'length': found['length'], 'centre': found['centre']}


def xyz(points):
    return [c for p in points for c in (p.X(), p.Y(), p.Z())]


def beziers_told(p):
    curve = spline_of(p)
    cut = GeomConvert_BSplineCurveToBezierCurve(curve)
    arcs = [cut.Arc(i) for i in range(1, cut.NbArcs() + 1)]
    breaks = TColStd_Array1OfReal(1, len(arcs) + 1)
    cut.Knots(breaks)
    poles, weights = [], []
    for a in arcs:
        poles += xyz(a.Pole(i) for i in range(1, a.NbPoles() + 1))
        weights += [a.Weight(i) / a.Weight(1) for i in range(1, a.NbPoles() + 1)]
    found = dict(measured(curve), count=float(len(arcs)), poles=poles,
                 breaks=list(breaks))
    if p.weights:
        found['weights'] = weights
    return found


def round_told(p):
    """Cut and joined again is the spline without the knots that it does not need."""
    curve = spline_of(p)
    clean(curve, 1e-9)
    return dict(measured(curve), **numbers(curve))


# A Bezier piece is a row: its degree, its first and last parameter, and x, y, z and the weight of each point.
def part(degree, start, end, points, weights=None):
    weights = weights or [1] * len(points)
    return [degree, start, end] + [x for q, w in zip(points, weights) for x in (*q, w)]


def bezier_of(row):
    d = row[3:]
    n = len(d) // 4
    poles, weights = TColgp_Array1OfPnt(1, n), TColStd_Array1OfReal(1, n)
    for i in range(n):
        poles.SetValue(i + 1, pnt(d[4 * i:4 * i + 3]))
        weights.SetValue(i + 1, float(d[4 * i + 3]))
    return Geom_BezierCurve(poles, weights)


def pieces_joined(p):
    maker = GeomConvert_CompCurveToBSplineCurve(bezier_of(p.pieces[0]))
    for i, row in enumerate(p.pieces[1:]):
        if not maker.Add(bezier_of(row), 1e-6, True):
            raise Refused('OpenCascade does not add piece %d' % (i + 1))
    return maker.BSplineCurve()


def smooth_told(p):
    curve = spline_of(p)
    for n in range(1, 40):
        # The array has to have the size of the answer
        array = TColGeom_HArray1OfBSplineCurve(0, n - 1)
        try:
            GeomConvert.C0BSplineToArrayOfC1BSplineCurve_s(curve, array, p.angle, 1e-7)
        except Exception as error:
            if 'Dimension' in type(error).__name__:
                continue
            raise
        # Where a point is there twice it also gives a piece of length 0, which is no piece
        parts = [c for c in array if told(c, box=False, count=0)['length'] > 1e-12] if p.zero else list(array)
        ends = [c.StartPoint() for c in parts] + [parts[-1].EndPoint()]
        return dict(measured(spline_of(p)), count=float(len(parts)), ends=xyz(ends),
                    lengths=[told(c, box=False)['length'] for c in parts])
    raise Refused('OpenCascade gives no pieces')


def surface_beziers_told(p):
    surface = built(lambda: surface_of(p))
    cut = GeomConvert_BSplineSurfaceToBezierSurface(surface)
    rows, columns = cut.NbUPatches(), cut.NbVPatches()
    poles, weights = [], []
    for i in range(1, rows + 1):
        for j in range(1, columns + 1):
            s = cut.Patch(i, j)
            places = [(a, b) for a in range(1, s.NbUPoles() + 1) for b in range(1, s.NbVPoles() + 1)]
            poles += xyz(s.Pole(a, b) for a, b in places)
            weights += [s.Weight(a, b) / s.Weight(1, 1) for a, b in places]
    found = grid_told(surface, p.knots_u, p.knots_v, p.degree_u, p.degree_v)
    found.update(rows=float(rows), columns=float(columns), poles=poles)
    if p.weights:
        found['weights'] = weights
    return found


def surface_round_told(p):
    surface = surface_of(p)
    surface_clean(surface, 1e-9)
    found = grid_told(surface, p.knots_u, p.knots_v, p.degree_u, p.degree_v)
    found.update(surface_numbers(surface))
    return found


# A patch is a row: its row and column, degrees, first and last u and v, and x, y, z and the weight of each point.
def patch(i, j, p, q, u, v, points, weights=None):
    weights = weights or [1] * len(points)
    return [i, j, p, q, *u, *v] + [x for s, w in zip(points, weights) for x in (*s, w)]


def bezier_surface(row):
    p, q = int(row[2]), int(row[3])
    d = row[8:]
    poles, weights = TColgp_Array2OfPnt(1, p + 1, 1, q + 1), TColStd_Array2OfReal(1, p + 1, 1, q + 1)
    for i in range(p + 1):
        for j in range(q + 1):
            k = 4 * (i * (q + 1) + j)
            poles.SetValue(i + 1, j + 1, pnt(d[k:k + 3]))
            weights.SetValue(i + 1, j + 1, float(d[k + 3]))
    if any(w != 1 for w in d[3::4]):
        return Geom_BezierSurface(poles, weights)
    return Geom_BezierSurface(poles)


def patches_told(p):
    rows = 1 + max(int(r[0]) for r in p.patches)
    columns = 1 + max(int(r[1]) for r in p.patches)
    array = TColGeom_Array2OfBezierSurface(1, rows, 1, columns)
    for row in p.patches:
        array.SetValue(int(row[0]) + 1, int(row[1]) + 1, bezier_surface(row))
    # Its own parameters follow the lengths, so it gets those of the patches; knots are taken out below
    breaks = []
    for way, count in ((0, rows), (1, columns)):
        ends = [next(r for r in p.patches if int(r[way]) == i)[4 + 2 * way:6 + 2 * way] for i in range(count)]
        values = [ends[0][0]] + [e[1] for e in ends]
        knots = TColStd_Array1OfReal(1, len(values))
        for i, k in enumerate(values):
            knots.SetValue(i + 1, float(k))
        breaks.append(knots)
    maker = GeomConvert_CompBezierSurfacesToBSplineSurface(array, *breaks)
    if not maker.IsDone():
        raise Refused('OpenCascade does not join the patches')
    u, v = maker.UKnots(), maker.VKnots()
    mu, mv = maker.UMultiplicities(), maker.VMultiplicities()
    flat_u = [k for k, times in zip(list(u.Array1()), list(mu.Array1())) for _ in range(times)]
    flat_v = [k for k, times in zip(list(v.Array1()), list(mv.Array1())) for _ in range(times)]
    table = maker.Poles()
    points = [[q.X(), q.Y(), q.Z()] for i in range(table.LowerRow(), table.UpperRow() + 1)
              for j in range(table.LowerCol(), table.UpperCol() + 1) for q in [table(i, j)]]
    weights = []
    if any(w != 1 for r in p.patches for w in r[8:][3::4]):
        raise Refused('this helper reads no weights of the joined surface')
    du, dv = maker.UDegree(), maker.VDegree()
    given = type('', (), dict(degree_u=du, degree_v=dv, knots_u=flat_u, knots_v=flat_v, points=points,
                              weights=weights))
    surface = surface_of(given)
    surface_clean(surface, 1e-9)
    found = grid_told(surface, flat_u, flat_v, du, dv)
    found.update(surface_numbers(surface))
    return found


# For OpenSCAD: pieces as they are given, by de Casteljau.
PIECES = '''
function hom(r, i) = [r[i] * r[i + 3], r[i + 1] * r[i + 3], r[i + 2] * r[i + 3], r[i + 3]];
function bez(h, u) = len(h) == 1 ? h[0] : bez([for (i = [0 : len(h) - 2]) h[i] * (1 - u) + h[i + 1] * u], u);
function on(r, u) = let (h = bez([for (i = [0 : r[0]]) hom(r, 3 + 4 * i)], u)) [h[0], h[1], h[2]] / h[3];
''' + CHORDS + 'bar([for (r = pieces, i = [0 : $fn]) on(r, i / $fn)]);'

# The patches of a surface at 7 x 7 parameters from 0 to the number of rows and columns.
PATCHES = '''
function hom(r, i) = [r[i] * r[i + 3], r[i + 1] * r[i + 3], r[i + 2] * r[i + 3], r[i + 3]];
function bez(h, u) = len(h) == 1 ? h[0] : bez([for (i = [0 : len(h) - 2]) h[i] * (1 - u) + h[i + 1] * u], u);
function inside(r, u, v) = let (p = r[2], q = r[3], a = (u - r[4]) / (r[5] - r[4]), b = (v - r[6]) / (r[7] - r[6]),
    h = bez([for (i = [0 : p]) bez([for (j = [0 : q]) hom(r, 8 + 4 * (i * (q + 1) + j))], b)], a))
    [h[0], h[1], h[2]] / h[3];
u1 = max([for (r = patches) r[5]]); v1 = max([for (r = patches) r[7]]);
function on(u, v) = [for (r = patches) if (u >= r[4] && (u < r[5] || r[5] == u1) && v >= r[6]
    && (v < r[7] || r[7] == v1)) inside(r, u, v)][0];
''' + CHORDS + 'bar([for (i = [0 : 6], j = [0 : 6]) on(u1 * i / 6, v1 * j / 6)]);'


def of_curve(name, why, told_by, what, degree, knots, points, weights=(), base=(0, 0, 0), size=1, scad=None,
             **more):
    plain = tuple(base) == (0, 0, 0) and size == 1
    given = dict(what=what, degree=degree, knots=knots, points=points, weights=list(weights))
    if 'angle' in more:
        given['angle'], given['zero'] = more.pop('angle'), more.pop('zero')
    return Case(name, why, given, occt=told_by,
                scad=scad or scad_curve(base, size), scad_is=bar if plain else bar_length(size),
                fn=(96, 192, 384), **more)


def cut(name, why, degree, knots, points, weights=(), **more):
    return of_curve(name, why, beziers_told, 'beziers', degree, knots, points, weights, **more)


def back(name, why, degree, knots, points, weights=(), **more):
    return of_curve(name, why, round_told, 'round', degree, knots, points, weights, **more)


def smooth(name, why, degree, knots, points, angle=0.01, zero=0, **more):
    return of_curve(name, why, smooth_told, 'smooth', degree, knots, points, angle=angle, zero=zero, **more)


def join(name, why, pieces, **more):
    return Case(name, why, dict(what='pieces', pieces=pieces), occt=lambda p: told(pieces_joined(p)), scad=PIECES,
                scad_is=bar, fn=(96, 192, 384), **more)


def of_surface(name, why, told_by, what, degree_u, degree_v, knots_u, knots_v, points, weights=(), **more):
    given = dict(what=what, degree_u=degree_u, degree_v=degree_v, knots_u=knots_u, knots_v=knots_v, points=points,
                 weights=list(weights))
    return Case(name, why, given, occt=told_by, scad=SURFACE, scad_is=bar, **more)


def sewn(name, why, patches, **more):
    return Case(name, why, dict(what='patches', patches=patches), occt=patches_told, scad=PATCHES, scad_is=bar, **more)


def refused(name, why, maker, **given):
    return Case(name, why, given, occt=maker, no_scad='only OpenCascade can refuse', refused=True)


R = math.sqrt(0.5)
QUINTIC_KNOTS = clamped(5, [0.4, 0.4, 0.4, 1.0], 0.0, 3.0)
LONG = WAVE + [[22, -2, 1], [25, 4, 3], [28, 1, 0]]
CORNERS = [[0, 0, 0], [10, 0, 0], [10, 10, 0], [0, 10, 0]]


def square(x0, y0, z):
    """The 3 x 3 points of a patch of degree 2 over a square of side 4, with the heights z."""
    return [[x0 + 2 * i, y0 + 2 * j, z[i][j]] for i in range(3) for j in range(3)]


RIDGE = [patch(0, 0, 2, 2, (0, 1), (0, 1), square(0, 0, [[0, 0, 0], [1, 3, 1], [4, 4, 4]])),
         patch(1, 0, 2, 2, (1, 2), (0, 1), square(4, 0, [[4, 4, 4], [1, 2, 1], [0, 0, 0]]))]
# One surface z = x of a parabola along x, cut into two by two
SMOOTH = [patch(i, j, 2, 1, (i, i + 1), (j, j + 1),
                [[4 * i + 2 * a, 5 * j + 5 * b, [[0, 2, 4], [4, 6, 4]][i][a]] for a in range(3) for b in range(2)])
          for i in range(2) for j in range(2)]

CASES = [
    cut('one_piece_already', 'A spline without inner knots is its own only piece.', 3, clamped(3), WAVE[:4]),
    cut('cubic_with_inner_knots', 'Uneven steps between the knots.', 3, clamped(3, [0.2, 0.7, 2.0], 0.0, 4.0), WAVE),
    cut('double_and_triple_knots', 'Degree 5 where knots are there more than once.', 5, QUINTIC_KNOTS, LONG),
    cut('half_circle_with_weights', 'Two quarters with weights.', 2, [0, 0, 0, 1, 1, 2, 2, 2], HALF_CIRCLE,
        HALF_WEIGHTS, formula=lambda p: {'count': 2, 'length': 5 * math.pi}),
    cut('without_clamps', 'The knots run on beyond the ends.', 3, list(range(11)), WAVE),
    cut('far_away', 'A small curve a kilometre away.', 3, clamped(3, [0.3, 0.55, 0.8]),
        [[1e6 + x, 1e6 + y, z] for x, y, z in WAVE], base=[1e6, 1e6, 0]),
    cut('knots_close_together', 'A piece over a billionth of the parameter.', 3, clamped(3, [1.0, 1.000000001, 3.0],
        0.0, 4.0), WAVE),
    cut('straight_pieces', 'Degree 1: each side is a piece.', 1, [0, 0, 1, 2, 3, 3], CORNERS,
        formula=lambda p: {'count': 3, 'length': 30}),

    back('cut_and_sewn', 'Pieces of a cubic give the cubic back.', 3, clamped(3, [0.2, 0.7, 2.0], 0.0, 4.0), WAVE),
    back('cut_and_sewn_with_weights', 'A half circle keeps its two knots.', 2, [0, 0, 0, 1, 1, 2, 2, 2], HALF_CIRCLE,
         HALF_WEIGHTS),
    back('cut_and_sewn_quintic', 'Degree 5 with a triple knot.', 5, QUINTIC_KNOTS, LONG),

    join('two_halves_of_a_parabola', 'They become one piece again.',
         [part(2, 0, 0.5, [[0, 0, 0], [2, 4, 0], [5, 4, 0]]), part(2, 0.5, 1, [[5, 4, 0], [8, 4, 0], [12, 0, 0]])],
         formula=lambda p: {'box': [0, 0, 0, 12, 4, 0]}),
    join('unlike_degrees', 'A line, then a cubic, then a parabola.',
         [part(1, 0, 1, [[0, 0, 0], [3, 0, 0]]), part(3, 1, 3, [[3, 0, 0], [6, 0, 0], [8, 3, 1], [9, 6, 2]]),
          part(2, 3, 4, [[9, 6, 2], [10, 9, 3], [6, 10, 3]])]),
    join('weights_times_seven', 'The second quarter has all its weights seven times as large.',
         [part(2, 0, 1, [[5, 0, 0], [5, 5, 0], [0, 5, 0]], [1, R, 1]),
          part(2, 1, 2, [[0, 5, 0], [-5, 5, 0], [-5, 0, 0]], [7, 7 * R, 7])],
         formula=lambda p: {'length': 5 * math.pi}),

    smooth('corners_of_a_line', 'Three sides at right angles; a knot on a straight side is no corner.', 1,
           [0, 0, 1, 2, 3, 4, 4], [[0, 0, 0], [5, 0, 0], [10, 0, 0], [10, 10, 0], [0, 10, 0]],
           formula=lambda p: {'count': 3, 'lengths': [10, 10, 10]}),
    smooth('smooth_and_sharp_joints', 'Of two triple knots one is smooth and one a kink.', 3,
           [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3],
           [[0, 0, 0], [1, 2, 0], [3, 3, 0], [5, 3, 0], [7, 3, 0], [9, 2, 1], [10, 0, 1], [13, 1, 1], [14, 3, 1],
            [14, 5, 0]], formula=lambda p: {'count': 2}),
    smooth('small_turn_below_the_angle', 'A turn of 0.05 radians is no corner when 0.1 is allowed.', 1,
           [0, 0, 1, 2, 3, 3], [[0, 0, 0], [10, 0, 0], [20, 0.5, 0], [20, 10, 0]], angle=0.1,
           formula=lambda p: {'count': 2}),
    smooth('corner_at_a_doubled_point', 'The points before and at a kink of a cubic are one: the turn is 90 degrees.',
           3, [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2],
           [[0, 0, 0], [3, 0, 0], [10, 0, 0], [10, 0, 0], [10, 3, 0], [10, 7, 0], [10, 10, 0]],
           formula=lambda p: {'count': 2, 'lengths': [10, 10]}),
    smooth('corner_at_a_step_of_no_length', 'A line has one point twice and turns there.', 1, [0, 0, 1, 2, 3, 3],
           [[0, 0, 0], [10, 0, 0], [10, 0, 0], [10, 10, 0]], zero=1,
           formula=lambda p: {'count': 2, 'lengths': [10, 10]}),

    smooth('corner_at_a_doubled_point_the_other_way', 'The same corner, mirrored through the origin.', 3,
           [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2],
           [[0, 0, 0], [-3, 0, 0], [-10, 0, 0], [-10, 0, 0], [-10, -3, 0], [-10, -7, 0], [-10, -10, 0]],
           formula=lambda p: {'count': 2, 'lengths': [10, 10]}),
    smooth('straight_with_a_doubled_point', 'A straight cubic that stands still at its joint has no corner.', 3,
           [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2],
           [[0, 0, 0], [3, 0, 0], [10, 0, 0], [10, 0, 0], [13, 0, 0], [17, 0, 0], [20, 0, 0]],
           formula=lambda p: {'count': 1, 'lengths': [20]}),

    of_surface('surface_into_patches', 'Two by two patches of degrees 3 and 2.', surface_beziers_told, 's_beziers',
               3, 2, clamped(3, [0.5]), clamped(2, [0.4]), PATCH),
    of_surface('surface_with_weights_into_patches', 'A quarter cylinder with one patch along u and v.',
               surface_beziers_told, 's_beziers', 2, 1, clamped(2), clamped(1), TUBE, TUBE_WEIGHTS),
    of_surface('surface_with_double_knot_into_patches', 'A double knot and uneven steps.', surface_beziers_told,
               's_beziers', 2, 2, clamped(2, [0.3, 0.3], 0.0, 2.0), clamped(2, [3.0], 0.0, 4.0), PATCH),
    of_surface('surface_cut_and_sewn', 'Patches give the surface back.', surface_round_told, 's_round', 3, 2,
               clamped(3, [0.5]), clamped(2, [0.4]), PATCH),

    sewn('patches_with_a_ridge', 'Two patches that meet at an angle keep their knot.', RIDGE),
    sewn('patches_of_one_surface', 'Two by two patches that need no inner knot along v.', SMOOTH),

    refused('cut_with_too_few_knots', 'One knot too few for these points.', lambda p: spline_of(p), what='beziers',
            degree=2, knots=[0, 0, 0, 1, 1], points=[[0, 0, 0], [4, 8, 0], [12, 0, 0]], weights=[]),
    refused('pieces_apart', 'The second piece does not begin where the first one ends.', pieces_joined,
            what='pieces', pieces=[part(1, 0, 1, [[0, 0, 0], [3, 0, 0]]), part(1, 1, 2, [[3, 1, 0], [6, 0, 0]])]),
    refused('surface_with_too_few_points', 'One point too few for the knots.', lambda p: built(lambda: surface_of(p)),
            what='s_beziers', degree_u=1, degree_v=1, knots_u=clamped(1), knots_v=clamped(1),
            points=[[0, 0, 0], [1, 0, 0], [0, 1, 0]], weights=[]),
]
