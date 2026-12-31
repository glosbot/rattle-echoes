# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves of sketches that nothing had looked at: lines and arcs off the plane, control and NURBS curves, open offsets."""
import importlib
import math

from judge import Case
from occt import extrude, join, line as straight, polygon, spot
from ops.curves import CHORDS, bar, bar_length, edge, told

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                    BRepBuilderAPI_Transform)
    from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
    from OCP.GC import GC_MakeArcOfCircle
    from OCP.Geom import Geom_BSplineCurve, Geom_Circle, Geom_Line
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Ax2, gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
except ImportError:
    pass        # occt.py says that OpenCascade is missing

offsets = importlib.import_module('ops.sketch-offset')

HEIGHT = 10


def unit(v):
    long = math.sqrt(sum(x * x for x in v))
    return [x / long for x in v]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def axes(p):
    """Of a tilted plane: origin and the directions x, y, z. `x` has to stand at a right angle on `z`."""
    x, z = unit(p.x), unit(p.z)
    return p.origin, x, cross(z, x), z


# Lines and arcs in space. A line from a to b; an arc from angle `low` to `high` around `origin` in the plane (x, z).

def line_occ(p):
    d = [b - a for a, b in zip(p.a, p.b)]
    curve = Geom_Line(spot(p.a), gp_Dir(*map(float, d)))
    return told(curve, 0, math.hypot(*d))


LINE = CHORDS + 'function pt(t) = a + (b - a) * t;\ntell(0, 1, base, 1, 1);'


def seen(base):
    """A case that is drawn from another place has places too rough for its centre: the bar gives its length then."""
    return bar_length() if any(base) else bar


def line(name, why, a, b):
    base = a if max(map(abs, a)) > 1000 else [0, 0, 0]
    return Case(name, why, dict(what='line', a=a, b=b, base=base),
                occt=line_occ, scad=LINE, scad_is=seen(base),
                formula=lambda p: {'length': math.dist(p.a, p.b),
                                   'centre': [(x + y) / 2 for x, y in zip(p.a, p.b)]})


ARC = CHORDS + '''
u = x / norm(x); w = z / norm(z); v = cross(w, u);
function pt(t) = origin + radius * (u * cos(t) + v * sin(t));
tell(low, high, base, 1, 400);'''


def arc_occ(p):
    origin, x, _y, z = axes(p)
    curve = Geom_Circle(gp_Ax2(spot(origin), gp_Dir(*z), gp_Dir(*x)), float(p.radius))
    return told(curve, math.radians(p.low), math.radians(p.high))


def arc_formula(p):
    """The centre of an arc lies on its middle direction, at r sin(half) / half from the centre of the circle."""
    origin, x, y, _z = axes(p)
    low, high = math.radians(p.low), math.radians(p.high)
    half, mid = (high - low) / 2, (high + low) / 2
    far = p.radius * math.sin(half) / half
    return {'length': p.radius * (high - low),
            'centre': [o + far * (u * math.cos(mid) + v * math.sin(mid)) for o, u, v in zip(origin, x, y)]}


def arc(name, why, origin, x, z, radius, low, high):
    base = origin if max(map(abs, origin)) > 1000 else [0, 0, 0]
    return Case(name, why, dict(what='arc', origin=origin, x=x, z=z, radius=radius, low=low, high=high, base=base),
                occt=arc_occ, scad=ARC, scad_is=seen(base), formula=arc_formula)


# Splines of control points (clamped, uniform knots) and exact NURBS curves.

def clamped(count, degree):
    return [0] * degree + list(range(count - degree + 1)) + [count - degree] * degree


def spline_of(points, degree, knots, weights):
    poles = TColgp_Array1OfPnt(1, len(points))
    for i, q in enumerate(points):
        poles.SetValue(i + 1, spot(q))
    values = sorted(set(knots))
    reals = TColStd_Array1OfReal(1, len(values))
    times = TColStd_Array1OfInteger(1, len(values))
    for i, k in enumerate(values):
        reals.SetValue(i + 1, float(k))
        times.SetValue(i + 1, knots.count(k))
    w = TColStd_Array1OfReal(1, len(points))
    for i, x in enumerate(weights):
        w.SetValue(i + 1, float(x))
    return Geom_BSplineCurve(poles, w, reals, times, int(degree))


def built_spline(p):
    degree = int(p.degree)
    knots = list(p.knots) if hasattr(p, 'knots') else clamped(len(p.points), degree)
    weights = list(p.weights) if hasattr(p, 'weights') else [1] * len(p.points)
    return spline_of(p.points, degree, knots, weights)


# de Boor over points times weights with the weight as fourth number.
DEBOOR = '''
function span(t, i) = i < len(points) - 1 && t >= knots[i + 1] ? span(t, i + 1) : i;
function four(i) = concat(points[i] * weights[i], [weights[i]]);
function d(r, i, t) = r == 0 ? four(i) :
    let (a = (t - knots[i]) / (knots[i + degree + 1 - r] - knots[i])) (1 - a) * d(r - 1, i - 1, t) + a * d(r - 1, i, t);
function pt(t) = let (q = d(degree, span(t, degree), t)) [q[0], q[1], q[2]] / q[3];
'''


def spline_scad(given):
    """The knots and weights of a control curve are written out; an exact curve has them as parameters."""
    if 'knots' in given:
        extra, low, high = '', given['knots'][0], given['knots'][-1]
    else:
        count, degree = len(given['points']), int(given['degree'])
        extra = 'knots = %s;\nweights = [for (q = points) 1];\n' % clamped(count, degree)
        low, high = 0, count - degree
    return extra + CHORDS + DEBOOR + 'tell(%r, %r, base, 1, 1500);' % (float(low), float(high))


def curve_case(name, why, parameters, **more):
    first = parameters['points'][0]
    given = dict(parameters, base=first if max(map(abs, first)) > 1000 else [0, 0, 0])
    return Case(name, why, given, occt=lambda p: told(built_spline(p)), scad=lambda: spline_scad(given),
                scad_is=seen(given['base']), **more)


def control(name, why, degree, points, **more):
    return curve_case(name, why, dict(what='control', degree=degree, points=points), **more)


def nurbs(name, why, degree, points, weights, knots, **more):
    return curve_case(name, why, dict(what='nurbs', degree=degree, points=points, weights=weights, knots=knots), **more)


# Areas closed by a curve and a straight line, pushed up.

def area_face(curve, a, b):
    edges = [edge(curve), BRepBuilderAPI_MakeEdge(spot(b), spot(a)).Edge()]
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def placed_to(shape, p):
    """From the plane z = 0 to the tilted plane of the case."""
    origin, x, _y, z = axes(p)
    trsf = gp_Trsf()
    trsf.SetTransformation(gp_Ax3(spot(origin), gp_Dir(*z), gp_Dir(*x)), gp_Ax3())
    return BRepBuilderAPI_Transform(shape, trsf, True).Shape()


def area_occ(p):
    curve = built_spline(p)
    a, b = curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())
    face = area_face(curve, [a.X(), a.Y()], [b.X(), b.Y()])
    body = BRepBuilderAPI_NurbsConvert(extrude(face, HEIGHT), True).Shape()
    return placed_to(body, p)


MATRIX = '''
u = x / norm(x); w = z / norm(z); v = cross(w, u);
m = [[u[0], v[0], w[0], origin[0]], [u[1], v[1], w[1], origin[1]], [u[2], v[2], w[2], origin[2]]];
'''


def area_scad(given):
    """The curve is drawn in the plane of the case (points have z = 0), closed by the straight line between its ends."""
    if 'knots' in given:
        extra, low, high = '', given['knots'][0], given['knots'][-1]
    else:
        count, degree = len(given['points']), int(given['degree'])
        extra = 'knots = %s;\nweights = [for (q = points) 1];\n' % clamped(count, degree)
        low, high = 0, count - degree
    return (extra + DEBOOR + MATRIX + 'multmatrix(m) linear_extrude(10) polygon([for (i = [0 : 8 * $fn]) '
            'let (q = pt(%r + %r * i / (8 * $fn))) [q[0], q[1]]]);' % (float(low), float(high - low)))


def area(name, why, degree, points, origin=(0, 0, 0), x=(1, 0, 0), z=(0, 0, 1), weights=None, knots=None, **more):
    given = dict(what='area', degree=degree, points=points, origin=list(origin), x=list(x), z=list(z),
                 exact=1 if weights else 0)
    if weights:
        given.update(weights=weights, knots=knots)
    return Case(name, why, given, occt=area_occ, scad=lambda: area_scad(given), **more)


# Open offsets: the region between a run of lines and arcs and its offset, as strips and fillings.

# Each piece of the run as (a, b, centre, sweep): a line has no centre. A piece sweeps counter-clockwise when
# `sweep` is positive.

def shapes_of(rows):
    found = []
    for row, after in zip(rows, rows[1:]):
        a, b = row[1:3], after[1:3]
        if row[0] == 0:
            found.append((a, b, None, 0))
            continue
        k = row[3]
        h = [(b[0] - a[0]) / 2, (b[1] - a[1]) / 2]
        s = (1 - k * k) / (2 * k)
        centre = [(a[0] + b[0]) / 2 - s * h[1], (a[1] + b[1]) / 2 + s * h[0]]
        found.append((a, b, centre, 4 * math.atan(k)))
    return found


def heading(piece, at_end):
    a, b, centre, sweep = piece
    if centre is None:
        return unit2(b[0] - a[0], b[1] - a[1])
    q = b if at_end else a
    way = unit2(-(q[1] - centre[1]), q[0] - centre[0])
    return way if sweep > 0 else (-way[0], -way[1])


def unit2(x, y):
    long = math.hypot(x, y)
    return x / long, y / long


def away(q, u, d):
    """The point at distance d to the left of q, walking along u; to the right when d is negative."""
    return [q[0] - u[1] * d, q[1] + u[0] * d]


def on_circle(centre, radius, angle):
    return [centre[0] + radius * math.cos(angle), centre[1] + radius * math.sin(angle)]


def arc_edge(centre, radius, start, sweep):
    points = [on_circle(centre, radius, start + sweep * i / 2) for i in range(3)]
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*map(spot, points)).Value()).Edge()


def closed_face(edges):
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def strip_face(piece, d):
    """What lies between a piece and the same moved by d to the left."""
    a, b, centre, sweep = piece
    first, last = away(a, heading(piece, False), d), away(b, heading(piece, True), d)
    if centre is None:
        return polygon([a, b, last, first])
    radius = math.dist(a, centre)
    start = math.atan2(a[1] - centre[1], a[0] - centre[0])
    other = radius - d if sweep > 0 else radius + d
    return closed_face([arc_edge(centre, radius, start, sweep), straight(b, last),
                        arc_edge(centre, other, start + sweep, -sweep), straight(first, a)])


def filling_face(at, u, v, d, corners):
    """In a corner where the walk turns away from the side of d: a kite, or a sector of the disc around it."""
    turned = math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1])
    one, other = away(at, u, d), away(at, v, d)
    if corners == 'round':
        start = math.atan2(one[1] - at[1], one[0] - at[0])
        return closed_face([straight(at, one), arc_edge(at, abs(d), start, turned), straight(other, at)])
    far = abs(d) * math.tan(abs(turned) / 2)
    return polygon([at, one, [one[0] + u[0] * far, one[1] + u[1] * far], other])


def open_occ(p):
    d = p.d if p.side > 0 else -p.d
    found = shapes_of(p.outline)
    faces = [strip_face(piece, d) for piece in found]
    for one, two in zip(found, found[1:]):
        u, v = heading(one, True), heading(two, False)
        if (u[0] * v[1] - u[1] * v[0]) * d < -1e-9:
            faces.append(filling_face(one[1], u, v, d, p.corners))
    bodies = [offsets.raised(f) for f in faces]
    return placed_to(join(*bodies) if len(bodies) > 1 else bodies[0], p)


# The pieces that go on smoothly make one polygon: the run forth and its offset back. So no two of them only touch.
def open_scad(given):
    found = shapes_of(given['outline'])
    d = given['d'] if given['side'] > 0 else -given['d']
    chains, parts_ = [[found[0]]], []
    for one, two in zip(found, found[1:]):
        u, v = heading(one, True), heading(two, False)
        turned = u[0] * v[1] - u[1] * v[0]
        if abs(turned) < 1e-9:
            chains[-1].append(two)
            continue
        chains.append([two])
        if turned * d < 0:
            parts_.append((one[1], u, v))
    text = []
    for chain_ in chains:
        points = []
        for a, b, centre, sweep in chain_:
            if centre is None:
                points.append('[[%r, %r], [%r, %r]]' % (*a, *heading((a, b, centre, sweep), False)))
                points.append('[[%r, %r], [%r, %r]]' % (*b, *heading((a, b, centre, sweep), False)))
                continue
            radius = math.dist(a, centre)
            start = math.atan2(a[1] - centre[1], a[0] - centre[0])
            sign = 1 if sweep > 0 else -1
            points.append('each [for (j = [0 : $fn]) let (w = %r + %r * j / ($fn)) '
                          '[[%r + %r * cos(w), %r + %r * sin(w)], [%r * -sin(w), %r * cos(w)]]]'
                          % (math.degrees(start), math.degrees(sweep), centre[0], radius, centre[1], radius, sign, sign))
        text.append('band([%s]);' % ', '.join(points))
    for at, u, v in parts_:
        one, other = away(at, u, d), away(at, v, d)
        turned = math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1])
        if given['corners'] == 'round':
            start = math.degrees(math.atan2(one[1] - at[1], one[0] - at[0]))
            text.append('polygon(concat([%s], [for (j = [0 : $fn]) let (w = %r + %r * j / ($fn)) '
                        '[%r + %r * cos(w), %r + %r * sin(w)]]));'
                        % (at, start, math.degrees(turned), at[0], abs(d), at[1], abs(d)))
        else:
            far = abs(d) * math.tan(abs(turned) / 2)
            text.append('polygon(%s);' % [at, one, [one[0] + u[0] * far, one[1] + u[1] * far], other])
    return (MATRIX + 'function moved(p) = p[0] + %r * [-p[1][1], p[1][0]];\n' % float(d)
            + 'module band(p) polygon(concat([for (q = p) q[0]], [for (i = [len(p) - 1 : -1 : 0]) moved(p[i])]));\n'
            + 'multmatrix(m) linear_extrude(10) union() {\n' + '\n'.join(text) + '\n}\n')


def open_offset(name, why, outline, d, side=1, corners='sharp', origin=(0, 0, 0), x=(1, 0, 0), z=(0, 0, 1), **more):
    case = Case(name, why, dict(what='offset', outline=outline, d=d, side=side, corners=corners,
                                origin=list(origin), x=list(x), z=list(z)),
                occt=open_occ, scad=lambda: open_scad(case.given), **more)
    return case


def bulge(angle):
    return math.tan(math.radians(angle) / 4)


# Rows: [0, x, y] a line, [1, x, y, bulge] an arc, each to the point of the next row. The last row is the end point.
ANGLE = [[0, 0, 0], [0, 40, 0], [0, 40, 25]]
STEP = [[0, 0, 0], [0, 30, 0], [0, 40, 12], [0, 70, 12], [0, 70, 30]]
# A line, a quarter circle of radius 10 that goes on smoothly, and a line.
BEND = [[0, 0, 0], [1, 30, 0, bulge(90)], [0, 40, 10], [0, 40, 35]]
# A line that meets an arc at a corner, and the arc goes on into a line at another one.
HUMP = [[0, 0, 0], [1, 25, 0, -bulge(140)], [0, 50, 0], [0, 70, -10]]

DEG3 = [[0, 0, 0], [10, 25, 0], [30, -5, 0], [45, 20, 0], [60, 0, 0], [70, 15, 0]]
DEG5 = [[0, 0, 0], [5, 30, 0], [20, 35, 0], [35, -10, 0], [50, 5, 0], [55, 30, 0], [70, 20, 0], [80, 0, 0]]
SPACE = [[0, 0, 0], [10, 25, 8], [30, -5, 20], [45, 20, -6], [60, 0, 12], [70, 15, 30]]
QUARTERS = [[20, 0, 0], [20, 20, 0], [0, 20, 0], [-20, 20, 0], [-20, 0, 0], [-20, -20, 0], [0, -20, 0],
            [20, -20, 0], [20, 0, 0]]
C45 = math.sqrt(0.5)
FULL_W = [1, C45, 1, C45, 1, C45, 1, C45, 1]
FULL_K = [0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4]


def far(points, by):
    return [[a + b for a, b in zip(q, by)] for q in points]


CASES = [
    line('line_slant', 'A line that leaves the plane of the sketch.', [0, 0, 0], [30, 40, 12]),
    line('line_up', 'A line that goes straight up.', [7, -3, -5], [7, -3, 45]),
    line('line_far', 'A line far from the origin, off the plane.', [100000, -250000, 4000], [100012, -249984, 4021]),
    line('line_tiny', 'A line of 0.2 mm, off the plane.', [1, 2, 3], [1.12, 2.0, 3.16]),
    arc('arc_tilted', 'An arc on a tilted plane.', [10, 5, 8], [1, 1, 0], [-1, 1, 1], 12, 20, 200),
    arc('arc_upright', 'An arc on an upright plane.', [0, 0, 20], [1, 0, 0], [0, -1, 0], 30, -30, 150),
    arc('arc_level', 'An arc in a level plane above the sketch.', [5, 5, 17], [1, 0, 0], [0, 0, 1], 9, 10, 300),
    arc('arc_far', 'A tilted arc far from the origin.', [90000, -90000, 7000], [2, -1, 0], [1, 2, 2], 25, 0, 270),
    arc('arc_small', 'An arc of radius 0.05 on a tilted plane.', [1, 1, 1], [0, 1, 0], [1, 0, 1], 0.05, 0, 90),
    control('spline3', 'Degree 3, open, in the plane.', 3, DEG3),
    control('spline5', 'Degree 5, open, in the plane.', 5, DEG5),
    control('spline3_space', 'Degree 3 with points in space.', 3, SPACE),
    control('spline5_space', 'Degree 5 with points in space.', 5, SPACE),
    control('spline3_bezier', 'Degree 3 with just 4 points: a curve of Bezier.', 3, SPACE[:4]),
    control('spline5_bezier', 'Degree 5 with just 6 points.', 5, SPACE),
    control('spline3_far', 'Far from the origin.', 3, far(SPACE, [50000, -70000, 9000])),
    control('spline3_small', 'A spline of less than a millimetre.', 3, [[x / 100 for x in q] for q in DEG3]),
    control('spline3_double', 'Two control points in one place.', 3, DEG3[:3] + [DEG3[2]] + DEG3[3:]),
    nurbs('nurbs_quarter', 'A quarter circle of radius 20 as a NURBS curve.', 2, QUARTERS[:3], [1, C45, 1],
          [0, 0, 0, 1, 1, 1], formula=lambda p: {'length': 10 * math.pi,
                                                 'centre': [40 / math.pi, 40 / math.pi, 0]}),
    nurbs('nurbs_circle', 'A whole circle of radius 20 as a NURBS curve.', 2, QUARTERS, FULL_W, FULL_K,
          formula=lambda p: {'length': 40 * math.pi, 'centre': [0, 0, 0]}),
    nurbs('nurbs_uneven', 'Degree 3 with uneven knots and weights, in space.', 3, SPACE, [1, 2.5, 0.4, 3, 1, 1],
          [0, 0, 0, 0, 0.3, 2, 3.5, 3.5, 3.5, 3.5]),
    nurbs('nurbs_far', 'A quarter circle far from the origin, tilted.', 2,
          [[30000 + 20, 500, -40], [30000 + 20, 500 + 12, -40 + 16], [30000, 500 + 12, -40 + 16]], [1, C45, 1],
          [0, 0, 0, 1, 1, 1], formula=lambda p: {'length': 10 * math.pi}),
    area('area_spline3', 'The area under a spline of degree 3 closed by a line, pushed up.', 3,
         [[0, 0, 0], [5, 25, 0], [30, 30, 0], [45, 5, 0], [60, 20, 0], [70, 0, 0]]),
    area('area_spline5', 'The same of degree 5 on a tilted plane.', 5, DEG5, origin=[5, -3, 12], x=[1, 1, 0],
         z=[-1, 1, 2]),
    area('area_half_disc', 'Half a disc of radius 20 by a NURBS curve, on a tilted plane.', 2,
         QUARTERS[:5], weights=FULL_W[:5], knots=[0, 0, 0, 1, 1, 2, 2, 2], origin=[0, 0, 30], x=[0, 1, 0],
         z=[1, 0, 1], formula=lambda p: {'volume': math.pi * 200 * HEIGHT}),
    area('area_nurbs_uneven', 'An uneven NURBS curve closed by a line.', 3,
         [[0, 0, 0], [2, 30, 0], [30, 35, 0], [45, 8, 0], [60, 25, 0], [65, 0, 0]], weights=[1, 1.6, 0.7, 1.8, 1, 1],
         knots=[0, 0, 0, 0, 0.3, 2, 3.5, 3.5, 3.5, 3.5]),
    open_offset('open_angle', 'Two lines, to the outer side.', ANGLE, 4, side=-1),
    open_offset('open_angle_in', 'Two lines, to the inner side.', ANGLE, 4),
    open_offset('open_step', 'Lines with corners to both sides.', STEP, 3),
    open_offset('open_step_round', 'The same with round corners.', STEP, 3, side=-1, corners='round'),
    open_offset('open_bend_out', 'A line, an arc and a line that go on smoothly, outwards.', BEND, 4, side=-1),
    open_offset('open_bend_in', 'The same inwards: the arc gets smaller.', BEND, 6),
    open_offset('open_hump', 'An arc with corners at both ends.', HUMP, 3),
    open_offset('open_hump_under', 'The same on the other side, both sides going on straight in the corners.', HUMP, 3, side=-1,
                corners='straight'),
    open_offset('open_hump_round', 'Round corners beside an arc.', HUMP, 3, side=-1, corners='round'),
    open_offset('open_thin', 'A distance of 1 mm.', BEND, 1),
    open_offset('open_tilted', 'An open run on a tilted plane.', HUMP, 3, origin=[20, -10, 15], x=[1, 1, 0],
                z=[-1, 1, 1]),
    open_offset('open_upright', 'An open run on an upright plane, round corners.', STEP, 3, side=-1,
                corners='round', origin=[0, 8, 0], x=[1, 0, 0], z=[0, 1, 0]),
]
# Far from the origin.
CASES.append(open_offset('open_far', 'Far from the origin.',
                         [[r[0], r[1] + 3000, r[2] - 2000] + r[3:] for r in HUMP], 3))
