# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A NURBS curve that is a line, a circle or an ellipse, and one that is none of them."""
import numpy as np
from OCP.Geom import Geom_BSplineCurve, Geom_Circle, Geom_Ellipse, Geom_TrimmedCurve
from OCP.GeomConvert import GeomConvert, GeomConvert_CurveToAnaCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

from judge import Case


def spline(degree, knots, rows):
    """From a whole list of knots and points with weights."""
    points, weights = TColgp_Array1OfPnt(1, len(rows)), TColStd_Array1OfReal(1, len(rows))
    for k, (x, y, z, w) in enumerate(rows, 1):
        points.SetValue(k, gp_Pnt(x, y, z))
        weights.SetValue(k, w)
    places = sorted(set(knots))
    values, counts = TColStd_Array1OfReal(1, len(places)), TColStd_Array1OfInteger(1, len(places))
    for k, at in enumerate(places, 1):
        values.SetValue(k, at)
        counts.SetValue(k, knots.count(at))
    return Geom_BSplineCurve(points, weights, values, counts, int(degree))


def told(curve):
    """Degree, knots and points of a curve, as the case keeps them."""
    knots = [curve.Knot(k) for k in range(1, curve.NbKnots() + 1) for _ in range(curve.Multiplicity(k))]
    rows = [[p.X(), p.Y(), p.Z(), curve.Weight(k)] for k in range(1, curve.NbPoles() + 1) for p in [curve.Pole(k)]]
    return dict(degree=curve.Degree(), knots=knots, points=rows)


def round_one(centre, up, along, r, r2=None, turn=(0, 360), degree=2, more=()):
    place = gp_Ax2(gp_Pnt(*centre), gp_Dir(*up), gp_Dir(*along))
    curve = Geom_Circle(place, r) if r2 is None else Geom_Ellipse(place, r, r2)
    if turn != (0, 360):
        curve = Geom_TrimmedCurve(curve, *np.radians(turn))
    curve = GeomConvert.CurveToBSplineCurve_s(curve)
    curve.SetNotPeriodic()
    curve.IncreaseDegree(degree)
    for at in more:
        first, last = curve.FirstParameter(), curve.LastParameter()
        curve.InsertKnot(first + at * (last - first), 1, 0.0, True)
    return told(curve)


def straight(a, b, places):
    """A line, its points unevenly spread."""
    a, b = np.array(a, float), np.array(b, float)
    knots = [0.0] * 4 + [k / (len(places) - 3) for k in range(1, len(places) - 3)] + [1.0] * 4
    return dict(degree=3, knots=knots, points=[[*map(float, a + (b - a) * t), 1.0] for t in places])


def line_at(p, d):
    d = np.array(d, float) / np.linalg.norm(d)
    foot = np.array(p, float) - d * np.dot(p, d)
    return {'kind': 1, **named('at', foot), **named('along', abs(d))}


def named(word, three):
    return {f'{word}_{name}': float(x) for name, x in zip('xyz', three)}


def xyz(p):
    return [p.X(), p.Y(), p.Z()]


def judged(p):
    curve = spline(p.degree, p.knots, p.points)
    first, last = curve.FirstParameter(), curve.LastParameter()
    work = GeomConvert_CurveToAnaCurve(curve)
    # The binding cannot hand a new curve out of `ConvertToAnalytical`; its parts give theirs back
    for kind, maker in ((1, work.ComputeLine_s), (2, work.ComputeCircle_s), (3, work.ComputeEllipse_s)):
        found = maker(curve, p.within, first, last, 0.0, 0.0, 0.0)
        found = found[0] if isinstance(found, tuple) else found
        if found is None:
            continue
        if kind == 1:
            axis = found.Position()
            return line_at(xyz(axis.Location()), xyz(axis.Direction()))
        axis = found.Position()
        sizes = {'radius': found.Radius()} if kind == 2 else {'radius': found.MajorRadius(), 'second': found.MinorRadius()}
        return {'kind': kind, **named('at', xyz(axis.Location())), **named('along', map(abs, xyz(axis.Direction()))), **sizes}
    return {'kind': 0}


def one(name, why, curve, formula, within=1e-6):
    if 'radius' in formula:
        up = np.array(formula.pop('up'), float)
        formula = {**named('at', formula.pop('centre')), **named('along', abs(up / np.linalg.norm(up))), **formula}
    return Case(name, why, dict(curve, within=within), occt=judged, scad=None, no_scad='it knows no splines', formula=lambda p: formula)


def circle(centre, up, r):
    return dict(kind=2, centre=centre, up=up, radius=r)


def ellipse(centre, up, r, r2):
    return dict(kind=3, centre=centre, up=up, radius=r, second=r2)


def bent(curve, number, by):
    rows = [list(row) for row in curve['points']]
    rows[number] = [*map(float, np.array(rows[number][:3]) + by), rows[number][3]]
    return dict(curve, points=rows)


X, Z, SLANTED = (1, 0, 0), (0, 0, 1), (2, -1, 2)
SIDE = (1, 2, 0)

CASES = [
    one('line', 'A cubic whose points lie on a line, unevenly.', straight([1, 2, 3], [40, -10, 7], [0, 0.1, 0.15, 0.6, 0.9, 1]), line_at([1, 2, 3], [39, -12, 4])),
    one('line_two_points', 'The shortest description there is.', dict(degree=1, knots=[0.0, 0.0, 1.0, 1.0], points=[[0, 0, 5, 1.0], [0, 8, 5, 1.0]]), line_at([0, 0, 5], [0, 1, 0])),
    one('line_far', 'Ten metres away.', straight([1e4, 2e4, 0], [1e4, 2e4, 30], [0, 0.3, 0.5, 1]), line_at([1e4, 2e4, 0], Z)),
    one('circle', 'A whole circle with a seam.', round_one([1, 2, 3], Z, X, 10), circle([1, 2, 3], Z, 10)),
    one('arc', 'A quarter that leans.', round_one([5, 0, -3], SLANTED, SIDE, 25, turn=(20, 110)), circle([5, 0, -3], SLANTED, 25)),
    one('arc_degree_five', 'Raised to degree 5, with more knots.', round_one([0, 0, 0], SLANTED, SIDE, 7, turn=(0, 200), degree=5, more=(0.21, 0.77)), circle([0, 0, 0], SLANTED, 7)),
    one('arc_flat', 'Three degrees of a radius of a metre: 0.34 mm away from its chord.', round_one([0, 0, 0], Z, X, 1000, turn=(0, 3)), circle([0, 0, 0], Z, 1000)),
    one('circle_tiny', 'A radius of 0.05 mm.', round_one([100, 50, 0], Z, X, 0.05), circle([100, 50, 0], Z, 0.05)),
    one('ellipse', 'A whole ellipse.', round_one([1, 2, 3], Z, X, 10, 8), ellipse([1, 2, 3], Z, 10, 8)),
    # OpenCascade finds ellipses only when they lie along the axes of the world; ours that lean stand in `geom/tests/recognise.rs`
    one('ellipse_arc', 'A piece of an ellipse.', round_one([5, 0, -3], Z, X, 15, 12, turn=(20, 60)), ellipse([5, 0, -3], Z, 15, 12)),
    one('ellipse_nearly_round', 'Radii of 10 and 9.99 mm: no circle within 0.000001 mm.', round_one([0, 0, 0], Z, X, 10, 9.99), ellipse([0, 0, 0], Z, 10, 9.99)),
    one('wave', 'A cubic with a bend to each side.', dict(degree=3, knots=[0.0] * 4 + [1.0] * 4, points=[[0, 0, 0, 1.0], [10, 9, 0, 1.0], [20, -9, 0, 1.0], [30, 0, 0, 1.0]]), {'kind': 0}),
    one('dented_circle', 'One point of the arc moved by 0.01 mm.', bent(round_one([0, 0, 0], Z, X, 10, turn=(0, 180)), 2, [0, 0.01, 0]), {'kind': 0}),
    one('dent_out_of_the_plane', 'One point of the arc raised by 0.01 mm.', bent(round_one([0, 0, 0], Z, X, 10, turn=(0, 180)), 2, [0, 0, 0.01]), {'kind': 0}),
]
