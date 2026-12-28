# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Circles and lines that touch curves, go through points, or have their centre on a curve: all answers.

What a circle has to do is a row of numbers:
  1 x y        it goes through the place
  2 r          it has this radius
  3 curve      it touches the curve, a row as in sketch-edit-changes.py; lines, circles and ellipses count as a whole
  4 x y        its centre is there
  5 curve      its centre lies on the curve
A line knows 1 and 3, and 6 x y: it runs in this direction.

The answers are compared as lists: radii with the places of the centres, from small to large; for lines the angle from 0 to
180 degrees and the distance from the origin, to the left of that direction.
"""
import importlib.util
import itertools
import pathlib
from math import asinh, atan2, cos, degrees, hypot, pi, radians, sin, sqrt

import numpy as np
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.Geom2d import Geom2d_CartesianPoint, Geom2d_Circle, Geom2d_Ellipse, Geom2d_Line
from OCP.Geom2dAdaptor import Geom2dAdaptor_Curve
from OCP.Geom2dAPI import Geom2dAPI_ProjectPointOnCurve
from OCP.Geom2dGcc import (Geom2dGcc_Circ2d2TanOn, Geom2dGcc_Circ2d2TanRad, Geom2dGcc_Circ2d3Tan, Geom2dGcc_Circ2dTanCen,
                           Geom2dGcc_Circ2dTanOnRad, Geom2dGcc_Lin2d2Tan, Geom2dGcc_QualifiedCurve)
from OCP.GccEnt import GccEnt_unqualified
from OCP.GeomAPI import GeomAPI
from OCP.gp import gp_Ax2d, gp_Dir2d, gp_Pln, gp_Pnt2d, gp_Vec2d

from judge import Case
from occt import Refused

_spec = importlib.util.spec_from_file_location('changes', pathlib.Path(__file__).with_name('sketch-edit-changes.py'))
_changes = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_changes)

TOL = 1e-9
STEP = 2e-5         # answers nearer than this are one, and the order does not look at less
NO = 'it has no way to look for circles or lines that touch something'


def flat(row):
    """The curve without its ends, but a spline with them; and the parameters where a search can begin."""
    kind, *n = row
    axis = lambda x, y, dx, dy: gp_Ax2d(gp_Pnt2d(x, y), gp_Dir2d(dx, dy))
    turns = [2 * pi * (i + 0.37) / 12 for i in range(12)]
    if kind == 1:
        long = hypot(n[2] - n[0], n[3] - n[1])
        return Geom2d_Line(axis(n[0], n[1], n[2] - n[0], n[3] - n[1])), [long * i for i in (-2.1, -0.3, 0.4, 1.2, 3.3)]
    if kind == 5:
        return Geom2d_Circle(axis(n[0], n[1], 1, 0), float(n[2])), turns
    if kind in (3, 6):
        t = radians(n[4])
        return Geom2d_Ellipse(axis(n[0], n[1], cos(t), sin(t)), float(n[2]), float(n[3])), turns
    e = _changes.edge(row)
    if kind == 2:
        c = BRepAdaptor_Curve(e).Circle()
        return Geom2d_Circle(axis(c.Location().X(), c.Location().Y(), 1, 0), c.Radius()), turns
    curve = GeomAPI.To2d_s(BRep_Tool.Curve_s(e, 0.0, 0.0), gp_Pln())
    a, b = curve.FirstParameter(), curve.LastParameter()
    return curve, [a + (b - a) * (i + 0.5) / 12 for i in range(12)]


def distance(curve, x, y):
    """To all feet and ends, the ways in which a circle around the place may touch."""
    foot = Geom2dAPI_ProjectPointOnCurve(gp_Pnt2d(x, y), curve)
    return [foot.Distance(i) for i in range(1, foot.NbPoints() + 1)]


def tidy(found):
    kept = []
    for one in found:
        # A circle of 4 m that hardly bends is less certain than one of 10 mm.
        if not any(all(abs(a - b) < STEP * max(1, abs(one[0]) / 100) for a, b in zip(one, other)) for other in kept):
            kept.append(one)
    return sorted(kept, key=lambda c: tuple(round(v / STEP) for v in c))


def misses(rows, c):
    """How far a circle x, y, r is from doing each of its demands. Of several feet on a curve the best one counts."""
    x, y, r = c
    found = []
    for row, curve in rows:
        if row[0] == 1:
            found.append(hypot(x - row[1], y - row[2]) - r)
        elif row[0] == 2:
            found.append(r - row[1])
        elif row[0] == 3:
            found.append(min((d - r for d in distance(curve, x, y)), key=abs, default=1e3))
        elif row[0] == 4:
            found += [x - row[1], y - row[2]]
        else:
            # The side of the curve is needed too: a distance alone has a kink where it is 0.
            foot = Geom2dAPI_ProjectPointOnCurve(gp_Pnt2d(x, y), curve)
            if not foot.NbPoints():
                return None
            at, way = gp_Pnt2d(), gp_Vec2d()
            curve.D1(foot.LowerDistanceParameter(), at, way)
            found.append(((x - at.X()) * -way.Y() + (y - at.Y()) * way.X()) / way.Magnitude())
    return np.array(found)


def polished(rows, c):
    """Newton's way from a circle to one that does everything, or None."""
    c = np.array(c, dtype=float)
    for _ in range(40):
        now = misses(rows, c)
        if now is None or not np.isfinite(now).all():
            return None
        if abs(now).max() < 1e-12:
            return tuple(map(float, c)) if c[2] > 1e-6 else None
        step = 1e-6 * max(1, abs(c).max() / 100)
        columns = []
        for i in range(3):
            more, less = c.copy(), c.copy()
            more[i] += step
            less[i] -= step
            a, b = misses(rows, more), misses(rows, less)
            if a is None or b is None:
                return None
            columns.append((a - b) / (2 * step))
        way = np.linalg.lstsq(np.array(columns).T, -now, rcond=None)[0]
        # Not farther than half of its size at once.
        long, most = np.linalg.norm(way), 0.5 * (abs(c[2]) + 10)
        c = c + way * min(1, most / max(long, 1e-300))
        if abs(c).max() > 1e6:
            return None
    now = misses(rows, c)
    # A circle of 25 m that misses a small curve by a millionth moves by 5 mm, so this has to be exact.
    good = now is not None and abs(now).max() < 1e-9 * max(1, abs(c).max() / 1e4) and c[2] > 1e-6
    return tuple(map(float, c)) if good else None


def searched(p):
    """The second way, where no formula is at hand: from 4000 circles all over the place Newton's way to an answer.

    It knows only the distance from a point to a curve. Its answers are complete when no new ones come for long."""
    rows = [(list(r), flat(r[1:])[0] if r[0] in (3, 5) else None) for r in p.demands]
    places = []
    for row, curve in rows:
        if curve is None:
            places += [row[1:]] if row[0] in (1, 4) else []
            continue
        at = gp_Pnt2d()
        for t in flat(row[1:])[1]:
            curve.D0(t, at)
            places.append([at.X(), at.Y()])
    low, high = np.min(places, axis=0), np.max(places, axis=0)
    size = max(high - low)
    dice, found = np.random.default_rng(7), []
    for _ in range(4000):
        x, y = low - 0.7 * size + dice.random(2) * (high - low + 1.4 * size)
        c = polished(rows, (x, y, size * 10 ** (dice.random() * 5 - 2)))
        if c and c[2] < 1e4 * size:
            found.append((c[2], c[0], c[1]))
    return answers_of(found)


def answers_of(found):
    found = tidy(found)
    return {'count': len(found), 'radii': [c[0] for c in found] or [0], 'x': [c[1] for c in found] or [0],
            'y': [c[2] for c in found] or [0]}


def circles(p):
    rows = [list(r) for r in p.demands]
    curves = [flat(r[1:]) for r in rows if r[0] == 3]
    points = [r[1:] for r in rows if r[0] == 1]
    on = [flat(r[1:]) for r in rows if r[0] == 5]
    centre = [r[1:] for r in rows if r[0] == 4]
    radius = [float(r[1]) for r in rows if r[0] == 2]
    if len(curves) + len(points) + len(on) + len(radius) + 2 * len(centre) != 3:
        raise Refused('OpenCascade has no way for so many or so few demands')
    if len(radius) and radius[0] <= 0:
        raise Refused('a radius that is not above 0')
    whole = [Geom2dGcc_QualifiedCurve(Geom2dAdaptor_Curve(c), GccEnt_unqualified) for c, _ in curves]
    spots = [Geom2d_CartesianPoint(float(x), float(y)) for x, y in points]
    things = whole + spots
    # From every place where a search can begin; only the curves have such places, and a point none.
    found = []

    def take(work):
        if not work.IsDone():
            return
        for i in range(1, work.NbSolutions() + 1):
            c = work.ThisSolution(i)
            found.append((c.Radius(), c.Location().X(), c.Location().Y()))
    starts = [s for _, s in curves] + [s for _, s in on]

    def every(maker, *given):
        for begin in itertools.product(*starts):
            try:
                take(maker(*given, *map(float, begin)))
            except Exception:       # from many a beginning the search finds nothing
                pass
    line = Geom2dAdaptor_Curve
    if centre:
        x, y = centre[0]
        if spots:
            found.append((hypot(x - points[0][0], y - points[0][1]), x, y))
        else:
            take(Geom2dGcc_Circ2dTanCen(whole[0], Geom2d_CartesianPoint(float(x), float(y)), TOL))
    elif radius and on:
        take(Geom2dGcc_Circ2dTanOnRad(things[0], line(on[0][0]), radius[0], TOL))
    elif radius:
        take(Geom2dGcc_Circ2d2TanRad(*things, radius[0], TOL))
    elif on:
        if len(spots) == 2:
            take(Geom2dGcc_Circ2d2TanOn(*things, line(on[0][0]), TOL))
        else:
            every(Geom2dGcc_Circ2d2TanOn, *things, line(on[0][0]), TOL)
    elif len(spots) == 3:
        take(Geom2dGcc_Circ2d3Tan(*things, TOL))
    else:
        every(Geom2dGcc_Circ2d3Tan, *things, TOL)

    # What it finds is right to some digits only; a few steps of Newton's way make it exact, and drop what is wrong.
    named = [(r, flat(r[1:])[0] if r[0] in (3, 5) else None) for r in rows]
    exact = []
    for r, x, y in tidy(found):
        # It counts a circle as touching itself. Here it does not.
        if any(d[0] == 3 and d[1] == 5 and max(abs(d[2] - x), abs(d[3] - y), abs(d[4] - r)) < 1e-4 for d in rows):
            continue
        c = polished(named, (x, y, r))
        if c and hypot(c[0] - x, c[1] - y) + abs(c[2] - r) < 1e-3 * max(1, r):
            exact.append((c[2], c[0], c[1]))
    return answers_of(exact)


def lines(p):
    rows = [list(r) for r in p.demands]
    curves = [flat(r[1:]) for r in rows if r[0] == 3]
    points = [gp_Pnt2d(float(r[1]), float(r[2])) for r in rows if r[0] == 1]
    ways = [r[1:] for r in rows if r[0] == 6]
    whole = [Geom2dGcc_QualifiedCurve(Geom2dAdaptor_Curve(c), GccEnt_unqualified) for c, _ in curves]
    found = []

    def take(l):
        x, y, dx, dy = l.Location().X(), l.Location().Y(), l.Direction().X(), l.Direction().Y()
        if dy < -1e-12 or abs(dy) <= 1e-12 and dx < 0:
            dx, dy = -dx, -dy
        found.append((degrees(atan2(dy, dx)), -dy * x + dx * y))
    if ways:
        # Its own way for lines in a direction knows only circles, so the curve is asked where its tangent runs so. The
        # places lie between two samples where the side of the derivative changes.
        from OCP.gp import gp_Lin2d
        dx, dy = ways[0]
        curve, _ = curves[0]

        def side(t):
            at, way = gp_Pnt2d(), gp_Vec2d()
            curve.D1(t, at, way)
            return dx * way.Y() - dy * way.X(), at
        first, last = curve.FirstParameter(), curve.LastParameter()
        ends = [first + (last - first) * i / 400 for i in range(401)]
        for low, high in zip(ends, ends[1:]):
            below = side(low)[0]
            if below * side(high)[0] >= 0:
                continue
            for _ in range(80):
                middle = (low + high) / 2
                low, high = (middle, high) if below * side(middle)[0] > 0 else (low, middle)
            take(gp_Lin2d(side(low)[1], gp_Dir2d(dx, dy)))
        return listed(found)
    if len(points) == 2:
        from OCP.gce import gce_MakeLin2d
        take(gce_MakeLin2d(*points).Value())
        return listed(found)
    for begin in itertools.product(*[s for _, s in curves]):
        try:
            work = Geom2dGcc_Lin2d2Tan(whole[0], points[0], TOL, *begin) if points else Geom2dGcc_Lin2d2Tan(
                *whole, TOL, *begin)
        except Exception:
            continue
        for i in range(1, work.NbSolutions() + 1) if work.IsDone() else ():
            take(work.ThisSolution(i))
    return listed(found)


def listed(found):
    found = tidy(found)
    return {'count': len(found), 'angles': [a for a, _ in found] or [0], 'offsets': [d for _, d in found] or [0]}


def refused(_p):
    raise Refused('nothing settles the answer')


A, B, C = [3, 5, 0, 0, 10], [3, 5, 30, 0, 6], [3, 5, 12, 25, 8]
WAVE = [4, 0, 0, 10, 20, 25, -15, 40, 10]


# Where OpenCascade's own constructions fail, tried from up to 1728 beginnings. There it only measures the distances to
# the curves, and `searched` finds the answers with them.
CANNOT = {
    'line_circles': 'one of eight is missing',
    'ellipse_circle_line': 'miss the curves by 0.4 to 5 mm',
    'spline_line_circle': 'miss the curves by 0.01 to 3 mm',
    'far': 'none is found so far from the origin',
    'on_line_circles': 'none is found: an error inside, a vector without a length',
    'on_circle_lines': 'two of four are missing',
}


def tangent_circles():
    def case(name, why, *demands, formula=None, **more):
        if name in CANNOT:
            why += ' OpenCascade only measures distances here, because of its own circles %s.' % CANNOT[name]
            more['occt'] = searched
            formula = formula or False
        return Case('circle_' + name, why, dict(how='circles', demands=list(demands)), scad=None,
                    formula=None if more.get('refused') or formula is False else formula or searched,
                    **({} if more.get('refused') else dict(no_scad=NO)), **{'occt': circles, **more})

    def known(*answers):
        answers = tidy(answers)
        return lambda p: {'count': len(answers), 'radii': [a[0] for a in answers] or [0],
                          'x': [a[1] for a in answers] or [0], 'y': [a[2] for a in answers] or [0]}
    X, Y = [3, 1, 0, 0, 10, 0], [3, 1, 0, 0, 0, 10]
    # Two curves and a radius
    yield case('radius_lines', 'Two lines across each other: four quarters.', X, Y, [2, 3],
               formula=known(*[(3, 3 * a, 3 * b) for a in (1, -1) for b in (1, -1)]))
    yield case('radius_line_circle', 'A line through a circle: eight.', X, A, [2, 3],
               formula=known(*[(3, a * sqrt(r * r - 9), b * 3) for r in (13, 7) for a in (1, -1) for b in (1, -1)]))
    yield case('radius_circles', 'Two circles beside each other.', A, B, [2, 9])
    yield case('radius_circles_exact', 'The circle fits exactly between them: two answers become one.', A, B, [2, 7],
               formula=known((7, 17, 0)))
    yield case('radius_none', 'Too small to reach both.', A, B, [2, 6.9], formula=known())
    yield case('radius_inside', 'One circle in the other.', [3, 5, 0, 0, 20], [3, 5, 5, 0, 6], [2, 5])
    yield case('radius_points', 'Two places.', [1, 0, 0], [1, 8, 0], [2, 5], formula=known((5, 4, 3), (5, 4, -3)))
    yield case('radius_point_line', 'A place and a line.', [1, 0, 8], X, [2, 5], formula=known((5, 4, 5), (5, -4, 5)))
    yield case('radius_ellipse_line', 'An ellipse and a line beside it.', [3, 6, 0, 0, 20, 8, 25], [3, 1, 0, -14, 30, -18], [2, 6])
    yield case('radius_ellipses', 'Two ellipses.', [3, 6, 0, 0, 20, 8, 25], [3, 6, 35, 5, 12, 7, 100], [2, 8])
    yield case('radius_spline_line', 'A cubic curve and a line.', [3, *WAVE], [3, 1, 0, -5, 40, -8], [2, 4])
    yield case('radius_spline_circle', 'A cubic curve and a circle.', [3, *WAVE], [3, 5, 20, 18, 7], [2, 5])
    # Three curves
    yield case('three_lines', 'A right triangle with the sides 30, 40 and 50: one inside, three outside.',
               X, Y, [3, 1, 40, 0, 0, 30], formula=known((10, 10, 10), (20, -20, 20), (30, 30, -30), (60, 60, 60)))
    yield case('three_parallels', 'Two of the three lines run along each other.', X, [3, 1, 0, 12, 5, 12], [3, 1, 0, 0, 5, 9])
    yield case('three_circles', 'The problem of Apollonius with all eight answers.', A, B, C)
    middle = 20 / sqrt(3)
    yield case('three_touching', 'Three equal circles that touch each other: the small one between and the one around.',
               [3, 5, 0, 0, 10], [3, 5, 20, 0, 10], [3, 5, 10, 10 * sqrt(3), 10],
               formula=known((middle - 10, 10, 10 / sqrt(3)), (middle + 10, 10, 10 / sqrt(3))))
    yield case('line_line_circle', 'Two lines and a circle between them.', X, [3, 1, 0, 0, 20, 30], [3, 5, 30, 14, 5])
    yield case('line_circles', 'A line and two circles.', [3, 1, 0, -20, 10, -18], A, B)
    yield case('points', 'Through three places.', [1, 10, 0], [1, 0, 10], [1, -10, 0], formula=known((10, 0, 0)))
    yield case('points_line', 'Through two places, touching a line.', [1, 0, 2], [1, 0, 8], X,
               formula=known((5, 4, 5), (5, -4, 5)))
    yield case('point_circles', 'Through a place, touching two circles.', [1, 14, 14], A, B)
    yield case('ellipse_circle_line', 'An ellipse, a circle and a line.', [3, 6, 0, 0, 20, 8, 25], [3, 5, 35, 10, 6],
               [3, 1, 0, -25, 30, -27])
    yield case('spline_line_circle', 'A cubic curve, a line and a circle.', [3, *WAVE], [3, 1, 0, -12, 40, -15], [3, 5, 50, 0, 5])
    yield case('far', 'Three circles far away.', *[[3, 5, 8000 + r[2], -6000 + r[3], r[4]] for r in (A, B, C)])
    yield case('tiny_on_huge', 'Between a circle of 1 mm and one of 1 km.', [3, 5, 0, 0, 1], [3, 5, 0, -1001.5, 1000], [2, 0.5])
    # Centre given, or on a curve
    yield case('centre_circle', 'Around a place, touching a circle on its near and its far side.', [4, 25, 0], A,
               formula=known((15, 25, 0), (35, 25, 0)))
    yield case('centre_line', 'Around a place, touching a line.', [4, 3, 7], X, formula=known((7, 3, 7)))
    yield case('on_line_circles', 'The centre on a line, touching two circles.', [5, 1, 0, 14, 10, 15], A, B)
    yield case('on_line_radius', 'The centre on a line, with a radius.', [5, 1, 0, 5, 10, 5], A, [2, 3],
               formula=known((3, 12, 5), (3, -12, 5), (3, 2 * sqrt(6), 5), (3, -2 * sqrt(6), 5)))
    yield case('on_circle_lines', 'The centre on a circle, touching two lines.', [5, 5, 0, 0, 10], X, Y,
               formula=known(*[(10 / sqrt(2), a * 10 / sqrt(2), b * 10 / sqrt(2)) for a in (1, -1) for b in (1, -1)]))
    yield case('on_line_points', 'The centre on a line, through two places.', [5, 1, 0, 0, 10, 0], [1, 0, 4], [1, 7, 3],
               formula=known((sqrt(9 + 16), 3, 0)))
    # Refused
    yield case('radius_negative', 'A radius of -1.', X, Y, [2, -1], refused=True)
    yield case('too_little', 'Two demands leave a whole family.', X, Y, refused=True)
    yield case('too_much', 'Four demands.', X, Y, A, B, refused=True)
    yield case('one_line_thrice', 'Three times the same line.', X, X, X, occt=refused, refused=True)


def slopes(dx, dy):
    """Where the derivative of WAVE has this direction: a square equation."""
    p = np.array(WAVE[1:], dtype=float).reshape(4, 2)
    d = 3 * np.diff(p, axis=0) @ np.array([-dy, dx])        # the points of the derivative, across the direction
    found = []
    for t in np.roots([d[0] - 2 * d[1] + d[2], 2 * (d[1] - d[0]), d[0]]):
        if abs(t.imag) < 1e-12 and 0 <= t.real <= 1:
            t = t.real
            x, y = ((1 - t) ** 3 * p[0] + 3 * t * (1 - t) ** 2 * p[1] + 3 * t * t * (1 - t) * p[2] + t ** 3 * p[3])
            found.append((degrees(atan2(dy, dx)), (dx * y - dy * x) / hypot(dx, dy)))
    found = tidy(found)
    return lambda p: {'count': len(found), 'angles': [a for a, _ in found], 'offsets': [d for _, d in found]}


def tangent_lines():
    def case(name, why, *demands, formula=None, **more):
        return Case('line_' + name, why, dict(how='lines', demands=list(demands)), scad=None, formula=formula,
                    **({} if more.get('refused') else dict(no_scad=NO)), **{'occt': lines, **more})

    def known(*answers):
        answers = tidy(answers)
        return lambda p: {'count': len(answers), 'angles': [a for a, _ in answers], 'offsets': [d for _, d in answers]}
    yield case('circles', 'Two circles beside each other: two outside, two across.', A, B)
    yield case('circles_equal', 'Two equal circles: the outer ones run along their centres.',
               [3, 5, 0, 0, 5], [3, 5, 20, 1, 5])
    yield case('circles_crossing', 'Circles that cross have only the two outer ones.', A, [3, 5, 9, 4, 7])
    yield case('circle_in_circle', 'A circle in the other has none.', [3, 5, 0, 0, 20], [3, 5, 3, 0, 5],
               formula=lambda p: {'count': 0})
    yield case('point_circle', 'Through a place, touching a circle: with r = 5 and 10 away the angle is 30 degrees.',
               [1, 10, 0], [3, 5, 0, 0, 5], formula=known((30, -5), (150, -5)))
    yield case('point_on_circle', 'A place on the circle has one.', [1, 3, 4], [3, 5, 0, 0, 5],
               formula=known((180 - degrees(atan2(3, 4)), -5)))
    yield case('points', 'Two places.', [1, 0, 1], [1, 3, 5], formula=known((degrees(atan2(4, 3)), 0.6)))
    yield case('along_circle', 'In a direction, touching a circle.', [6, 3, 4], [3, 5, 2, 1, 5],
               formula=known((degrees(atan2(4, 3)), -1 + 5), (degrees(atan2(4, 3)), -1 - 5)))
    yield case('along_ellipse', 'In a direction, touching an ellipse.', [6, 3, 4], [3, 6, 5, 2, 20, 8, 25])
    yield case('along_spline', 'In a direction, touching a cubic curve.', [6, 5, 1], [3, *WAVE],
               formula=slopes(5, 1))
    yield case('ellipses', 'Two ellipses.', [3, 6, 0, 0, 20, 8, 25], [3, 6, 50, 10, 12, 7, 100])
    yield case('ellipse_circle', 'An ellipse and a circle.', [3, 6, 0, 0, 20, 8, 25], [3, 5, 45, 10, 9])
    yield case('point_ellipse', 'Through a place, touching an ellipse.', [1, 30, 20], [3, 6, 0, 0, 20, 8, 25])
    yield case('spline_circle', 'A cubic curve and a circle.', [3, *WAVE], [3, 5, 60, -20, 6])
    yield case('point_spline', 'Through a place, touching a cubic curve.', [1, 20, 25], [3, *WAVE])
    yield case('far', 'Two circles far away.', [3, 5, 8000, 5000, 4], [3, 5, 8020, 5007, 3])
    yield case('one_circle_twice', 'Twice the same circle.', A, A, occt=refused, refused=True)
    yield case('one_place_twice', 'Twice the same place.', [1, 3, 4], [1, 3, 4], occt=refused, refused=True)
    yield case('one_demand', 'One demand leaves a whole family.', A, occt=refused, refused=True)


def centres(p):
    """The curves on which the centres of all touching circles lie, by GccAna: their lengths and boxes.

    Open ones are cut where they are `reach` away from their axis, and lines so far from their middle."""
    from OCP import GccAna
    from OCP.Bnd import Bnd_Box2d
    from OCP.BndLib import BndLib_Add2dCurve
    from OCP.GccInt import GccInt_IType
    from OCP.Geom2d import Geom2d_Hyperbola, Geom2d_Parabola
    from OCP.GCPnts import GCPnts_AbscissaPoint
    from OCP.gp import gp_Circ2d, gp_Lin2d
    reach, things, middles = p.reach, [], []
    for row in p.demands:
        kind, n = ('pnt', row[1:]) if row[0] == 1 else (('lin', row[2:]) if row[1] == 1 else ('circ', row[2:]))
        if kind == 'lin':
            things.append((kind, gp_Lin2d(gp_Pnt2d(n[0], n[1]), gp_Dir2d(n[2] - n[0], n[3] - n[1]))))
            middles.append(gp_Pnt2d((n[0] + n[2]) / 2, (n[1] + n[3]) / 2))
        else:
            at = gp_Pnt2d(float(n[0]), float(n[1]))
            things.append((kind, at if kind == 'pnt' else gp_Circ2d(gp_Ax2d(at, gp_Dir2d(1, 0)), float(n[2]))))
            middles.append(at)
    (a, one), (b, two) = sorted(things, key=lambda t: ('circ', 'lin', 'pnt').index(t[0]))
    names = {('circ', 'circ'): 'Circ2dBisec', ('circ', 'lin'): 'CircLin2dBisec', ('circ', 'pnt'): 'CircPnt2dBisec',
             ('lin', 'lin'): 'Lin2dBisec', ('lin', 'pnt'): 'LinPnt2dBisec', ('pnt', 'pnt'): 'Pnt2dBisec'}
    work = getattr(GccAna, 'GccAna_' + names[a, b])(one, two)
    if not work.IsDone():
        raise Refused('OpenCascade finds no such curves')
    if a == b == 'lin' or a == b == 'pnt':
        answers = [work.ThisSolution(i + 1) for i in range(work.NbSolutions())] if a == 'lin' else (
            [work.ThisSolution()] if work.HasSolution() else [])
    elif b == 'pnt' and a == 'lin':
        answers = [work.ThisSolution()]
    else:
        answers = [work.ThisSolution(i + 1) for i in range(work.NbSolutions())]
    round_ones = [m for (kind, _), m in zip(things, middles) if kind != 'lin']
    pieces = []
    for answer in answers:
        kind = answer.ArcType() if hasattr(answer, 'ArcType') else GccInt_IType.GccInt_Lin
        if kind == GccInt_IType.GccInt_Lin:
            line = answer.Line() if hasattr(answer, 'ArcType') else answer
            if len(round_ones) == 2:
                m = gp_Pnt2d((round_ones[0].X() + round_ones[1].X()) / 2, (round_ones[0].Y() + round_ones[1].Y()) / 2)
            elif round_ones:
                m = round_ones[0]
            else:
                m = middles[0]
                if abs(one.Direction().Crossed(two.Direction())) > 1e-9:
                    from OCP.IntAna2d import IntAna2d_AnaIntersection
                    m = IntAna2d_AnaIntersection(one, two).Point(1).Value()
            whole = Geom2d_Line(line)
            t = Geom2dAPI_ProjectPointOnCurve(m, whole).LowerDistanceParameter()
            pieces.append((whole, t - reach, t + reach))
        elif kind == GccInt_IType.GccInt_Cir:
            pieces.append((Geom2d_Circle(answer.Circle()), 0, 2 * pi))
        elif kind == GccInt_IType.GccInt_Ell:
            pieces.append((Geom2d_Ellipse(answer.Ellipse()), 0, 2 * pi))
        elif kind == GccInt_IType.GccInt_Par:
            pieces.append((Geom2d_Parabola(answer.Parabola()), -reach, reach))
        elif kind == GccInt_IType.GccInt_Hpr:
            h = answer.Hyperbola()
            t = asinh(reach / h.MinorRadius())
            pieces.append((Geom2d_Hyperbola(h), -t, t))
        else:
            raise ValueError('a point')
    rows = []
    for curve, first, last in pieces:
        adaptor, box = Geom2dAdaptor_Curve(curve, first, last), Bnd_Box2d()
        parts = [first + (last - first) * i / 64 for i in range(65)]
        long = sum(GCPnts_AbscissaPoint.Length_s(adaptor, u, v) for u, v in zip(parts, parts[1:]))
        BndLib_Add2dCurve.AddOptimal_s(curve, first, last, 0.0, box)
        rows.append((long, *box.Get()))
    rows.sort(key=lambda r: tuple(round(v / 2e-3) for v in r))
    names = ('lengths', 'low_x', 'low_y', 'high_x', 'high_y')
    return {'count': len(rows), **{name: [r[i] for r in rows] for i, name in enumerate(names)}}


def curves_of_centres():
    def case(name, why, *demands, formula=None, reach=40, **more):
        return Case('centres_' + name, why, dict(how='centres', demands=list(demands), reach=reach), scad=None,
                    formula=formula, **({} if more.get('refused') else dict(no_scad=NO)), **{'occt': centres, **more})
    yield case('points', 'Two places: a line.', [1, 0, 0], [1, 12, 5], formula=lambda p: {'count': 1, 'lengths': [80]})
    yield case('lines', 'Two lines that cross: two lines.', [3, 1, 0, 0, 10, 0], [3, 1, 3, -4, 9, 12],
               formula=lambda p: {'count': 2, 'lengths': [80, 80]})
    yield case('parallels', 'Two parallels: the one in the middle.', [3, 1, 0, 0, 10, 5], [3, 1, 0, 9, -10, 4],
               formula=lambda p: {'count': 1, 'lengths': [80]})
    # The length of the parabola y = x^2 / (2 f) from -w to w is w s + f asinh(w / f) with s = sqrt(1 + (w / f)^2).
    bow = lambda f, w: w * hypot(1, w / f) + f * asinh(w / f)
    yield case('line_point', 'A line and a place 8 above it: one parabola.', [3, 1, 0, 0, 10, 0], [1, 3, 8],
               formula=lambda p: {'count': 1, 'lengths': [bow(8, 40)], 'low_y': [4], 'high_y': [4 + 100]})
    yield case('line_circle', 'A line and a circle beside it: two parabolas.', [3, 1, 0, 0, 10, 3], [3, 5, 5, 20, 6])
    yield case('line_circle_crossing', 'A line through a circle.', [3, 1, 0, 0, 10, 0], [3, 5, 0, 4, 9],
               formula=lambda p: {'count': 2, 'lengths': sorted([bow(5, 40), bow(13, 40)])})
    yield case('line_circle_touching', 'A line that touches the circle: one parabola becomes a line.',
               [3, 1, 0, 0, 10, 0], [3, 5, 2, 7, 7], formula=lambda p: {'count': 2, 'lengths': [80, bow(14, 40)]})
    yield case('circle_point_outside', 'A circle and a place outside: both branches of a hyperbola.', A, [1, 25, 7])
    yield case('circle_point_inside', 'A place in the circle: an ellipse.', A, [1, 6, 2])
    yield case('circles_apart', 'Two circles beside each other: four branches.', A, B)
    yield case('circles_equal', 'Two equal circles: a line and two branches.', A, [3, 5, 18, 14, 10])
    yield case('circles_crossing', 'Circles that cross: two branches and an ellipse.', A, [3, 5, 9, 4, 7])
    yield case('circles_inside', 'One circle in the other: two ellipses.', [3, 5, 0, 0, 20], [3, 5, 5, 3, 6])
    yield case('circles_around', 'Two circles around one centre: two circles.', [3, 5, 4, 4, 20], [3, 5, 4, 4, 6],
               formula=lambda p: {'count': 2, 'lengths': [14 * pi, 26 * pi]})
    yield case('circles_far', 'Two circles far away.', [3, 5, 3000, 2000, 10], [3, 5, 3030, 2004, 6])
    yield case('one_place', 'Twice the same place.', [1, 3, 4], [1, 3, 4], occt=refused, refused=True)
    yield case('one_line', 'Twice the same line.', A[:1] + [1, 0, 0, 10, 0], [3, 1, 5, 0, -4, 0], occt=refused, refused=True)


CASES = [*tangent_circles(), *tangent_lines(), *curves_of_centres()]
