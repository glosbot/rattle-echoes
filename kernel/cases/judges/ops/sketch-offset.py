# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Offset: outlines made larger or smaller by a distance, pushed up by 10 mm so that they can be measured."""
import math
from math import pi, sqrt

from judge import Case
from occt import (BRep_Tool, BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
BRepCheck_Analyzer,
                  BRepGProp, GProp_GProps, Refused, TopAbs_EDGE, TopAbs_FACE, TopoDS, common, compound, cut, disc,
                  extrude, frame, join, length_of, line, parts, polygon, spot, surface_of)
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffset
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import Geom_BezierCurve, Geom_OffsetCurve, Geom_TrimmedCurve
from OCP.GeomAbs import GeomAbs_Arc, GeomAbs_Intersection
from OCP.gp import gp_Dir, gp_Elips, gp_Pnt, gp_Vec
from OCP.ShapeFix import ShapeFix_Shape
from OCP.GeomAPI import GeomAPI_Interpolate
from OCP.TColgp import TColgp_Array1OfPnt, TColgp_HArray1OfPnt
from OCP.TColStd import TColStd_HArray1OfReal
from OCP.TopAbs import TopAbs_WIRE
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedMapOfShape

HEIGHT = 10


# An outline is a list of rows [kind, x, y, ...], each a piece from (x, y) to the point of the next row: 0 is a line,
# 1 an arc with its bulge, the tangent of a quarter of its angle, positive when it goes counter-clockwise, 2 a curve of
# Bezier with its two inner points.

def pieces(rows, closed=True):
    found = []
    ends = [r[1:3] for r in rows[1:]] + ([rows[0][1:3]] if closed else [])
    for row, b in zip(rows, ends):
        a = row[1:3]
        if row[0] == 0:
            found.append(line(a, b))
        elif row[0] == 1:
            middle = [(a[0] + b[0]) / 2 + row[3] * (b[1] - a[1]) / 2, (a[1] + b[1]) / 2 - row[3] * (b[0] - a[0]) / 2]
            found.append(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(spot(a), spot(middle), spot(b)).Value()).Edge())
        else:
            poles = TColgp_Array1OfPnt(1, 4)
            for i, p in enumerate([a, row[3:5], row[5:7], b]):
                poles.SetValue(i + 1, spot(p))
            found.append(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge())
    return found


def wire(edges):
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    if not maker.IsDone():
        raise Refused('a wire: the edges do not hang together')
    return maker.Wire()


def face(w):
    found = BRepBuilderAPI_MakeFace(w, True).Face()
    if not BRepCheck_Analyzer(found).IsValid():
        repair = ShapeFix_Shape(found)
        repair.Perform()
        found, = parts(repair.Shape(), TopAbs_FACE)
    return found


def wires(shape):
    found = TopTools_IndexedMapOfShape()
    TopExp.MapShapes_s(shape, TopAbs_WIRE, found)
    return [TopoDS.Wire_s(found.FindKey(i)) for i in range(1, found.Extent() + 1)]


def filled(borders):
    """Borders inside of others are holes."""
    faces = sorted((face(w) for w in borders), key=lambda f: -surface_of(f).Mass())
    whole = []
    for f in faces:
        for i, other in enumerate(whole):
            if parts(common(other, f), TopAbs_FACE):
                whole[i] = cut(other, f)
                break
        else:
            whole.append(f)
    return whole


def moved_wires(w, d, join, is_open=False):
    maker = BRepOffsetAPI_MakeOffset()
    maker.Init(join, is_open)
    maker.AddWire(w)
    maker.Perform(float(d))
    if not maker.IsDone():
        raise Refused('offset: OpenCascade does not finish')
    shape = maker.Shape()
    return [] if shape is None or shape.IsNull() else wires(shape)


def through(curves, count=120):
    """One spline through exact points of curves that go on each other."""
    low, high = curves[0].FirstParameter(), curves[-1].LastParameter()
    found, times = TColgp_HArray1OfPnt(1, count + 1), TColStd_HArray1OfReal(1, count + 1)
    for i in range(count + 1):
        t = low + (high - low) * i / count
        curve = next(c for c in curves if t <= c.LastParameter() + 1e-9)
        found.SetValue(i + 1, curve.Value(t))
        times.SetValue(i + 1, t)
    maker = GeomAPI_Interpolate(found, times, False, 1e-9)
    first, last = gp_Vec(), gp_Vec()
    curves[0].D1(low, gp_Pnt(), first)
    curves[-1].D1(high, gp_Pnt(), last)
    maker.Load(first, last, False)
    maker.Perform()
    return BRepBuilderAPI_MakeEdge(maker.Curve()).Edge()


def whole(w):
    """OpenCascade cuts the curve beside a curve in several places. Puts the pieces of each together again."""
    found = []
    for e in parts(w, TopAbs_EDGE):
        curve = BRepAdaptor_Curve(e)
        low, high = curve.FirstParameter(), curve.LastParameter()
        found.append([e, low, high, curve.Value(low), curve.Value(high),
                      str(curve.GetType()).endswith('OffsetCurve'), [curve]])
    i = 0
    while i < len(found):
        _, _, high, _, last, bent, _ = found[i]
        on = [n for n in found if bent and n[5] and abs(n[1] - high) < 1e-9 and n[3].Distance(last) < 1e-6]
        if on:
            found[i][2], found[i][4] = on[0][2], on[0][4]
            found[i][6] = found[i][6] + on[0][6]
            found.remove(on[0])
            i = 0
        else:
            i += 1
    return wire([through(f[6]) if f[5] else f[0] for f in found])


def offset(p, join=GeomAbs_Intersection, name='outline'):
    old = pieces(getattr(p, name))
    new = moved_wires(wire(old), p.d, join)
    if any(row[0] == 2 for row in getattr(p, name)):
        new = [whole(w) for w in new]
        # It measures a surface of splines from knot to knot, and one that was pushed up with too few places.
        body = compound([extrude(f, HEIGHT) for f in filled(new)])
        return BRepBuilderAPI_NurbsConvert(body, True).Shape()
    return compound([extrude(f, HEIGHT) for f in filled(new)])


def round_offset(p):
    return offset(p, GeomAbs_Arc)


# A second way with OpenCascade, where its own offset gives up: everything is put together from its parts, which are a
# strip beside each piece and a filling in each corner.

def ends_of(edge):
    """The curve, the two ends and the directions there."""
    curve = BRepAdaptor_Curve(edge)
    found = []
    for t in (curve.FirstParameter(), curve.LastParameter()):
        p, v = gp_Pnt(), gp_Vec()
        curve.D1(t, p, v)
        found.append(((p.X(), p.Y()), (v.X() / v.Magnitude(), v.Y() / v.Magnitude())))
    return found


def beside(p, way, d):
    return p[0] - way[1] * d, p[1] + way[0] * d


def strip(edge, d):
    """What lies up to d to the left of an edge,
    which nowhere bends more sharply to that side; negative to the right."""
    (a, u), (b, v) = ends_of(edge)
    first, last = beside(a, u, d), beside(b, v, d)
    curve = BRepAdaptor_Curve(edge)
    if str(curve.GetType()).endswith('Line'):
        other = line(first, last)
    else:
        # OpenCascade counts to the right of a curve in the plane that is seen from above.
        plain = Geom_TrimmedCurve(BRep_Tool.Curve_s(edge, 0.0, 0.0), curve.FirstParameter(), curve.LastParameter())
        other = BRepBuilderAPI_MakeEdge(Geom_OffsetCurve(plain, -d, gp_Dir(0, 0, 1))).Edge()
    if math.dist(a, b) < 1e-9:
        return cut(*sorted((face(wire([edge])), face(wire([other]))), key=lambda f: -surface_of(f).Mass()))
    return face(wire([edge, line(b, last), other, line(first, a)]))


def turn(u, v):
    return math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1])


def filling(p, u, v, d, corners):
    """In a corner where the walk turns away from the side of d."""
    a, b, angle = beside(p, u, d), beside(p, v, d), abs(turn(u, v))
    if corners == 'round':
        return disc(abs(d), (*p, 0))
    far = abs(d) * math.tan(angle / (4 if corners == 'cut' else 2))
    one, other = (a[0] + u[0] * far, a[1] + u[1] * far), (b[0] - v[0] * far, b[1] - v[1] * far)
    return polygon([p, a, one, other, b] if corners == 'cut' else [p, a, one, b])


def swept(rows, sides, corners, closed=True):
    """The strips and fillings on the given sides."""
    edges, found = pieces(rows, closed), []
    for d in sides:
        found += [strip(e, d) for e in edges]
        for i in range(len(edges) if closed else len(edges) - 1):
            (_, (p, u)), ((_, v), _) = ends_of(edges[i]), ends_of(edges[(i + 1) % len(edges)])
            if turn(u, v) * d < -1e-9:
                found.append(filling(p, u, v, d, corners))
    return found


def raised(f):
    """The body above a face, whichever way that looks."""
    body = extrude(f, HEIGHT)
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(body, props)
    return body if props.Mass() > 0 else body.Reversed()


def grown(p, corners='round'):
    """The outline has to go counter-clockwise."""
    base, more = raised(face(wire(pieces(p.outline)))), map(raised, swept(p.outline, [-p.d], corners))
    return join(base, *more) if p.d > 0 else cut(base, *more)


def hill_straight(p):
    """Round corners, which OpenCascade can do beside curves, filled up to the tangents."""
    edges, more = pieces(p.outline), []
    for i, e in enumerate(edges):
        (_, (at, u)), ((_, v), _) = ends_of(e), ends_of(edges[(i + 1) % len(edges)])
        if turn(u, v) > 1e-9:
            more.append(raised(filling(at, u, v, -p.d, 'straight')))
    return join(round_offset(p), *more)


# The same rows as points for OpenSCAD.
SCAD = '''
function at(a, b, t) = a + (b - a) * t;
function arc(a, b, k, t) = let (m = (a + b) / 2, h = (b - a) / 2, s = (1 - k * k) / (2 * k),
    c = m + s * [-h[1], h[0]], w = 4 * atan(k) * t, r = a - c)
    c + [r[0] * cos(w) - r[1] * sin(w), r[0] * sin(w) + r[1] * cos(w)];
function bezier(a, b, c, d, t) = at(at(at(a, b, t), at(b, c, t), t), at(at(b, c, t), at(c, d, t), t), t);
function points(o) = [for (i = [0 : len(o) - 1]) let (r = o[i], n = o[(i + 1) % len(o)],
    a = [r[1], r[2]], b = [n[1], n[2]], m = r[0] == 0 ? 1 : $fn / 4)
    for (j = [0 : m - 1]) r[0] == 0 ? a : r[0] == 1 ? arc(a, b, r[3], j / m) :
        bezier(a, [r[3], r[4]], [r[5], r[6]], b, j / m)];
'''


def scad(text):
    return SCAD + 'linear_extrude(10) ' + text


SHARP = scad('offset(delta = d) polygon(points(outline));')
ROUND = scad('offset(r = d) polygon(points(outline));')


def lines(*points):
    return [[0, *p] for p in points]


def size(points):
    n = len(points)
    return sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n)) / 2


RECTANGLE = lines((0, 0), (40, 0), (40, 30), (0, 30))
ANGLE = lines((0, 0), (40, 0), (40, 20), (20, 20), (20, 40), (0, 40))
# Two rooms of 20 x 20 with a passage 4 wide.
ROOMS = lines((0, 0), (20, 0), (20, 8), (40, 8), (40, 0), (60, 0), (60, 20), (40, 20), (40, 12), (20, 12), (20, 20),
              (0, 20))
U = lines((0, 0), (26, 0), (26, 20), (16, 20), (16, 10), (10, 10), (10, 20), (0, 20))
# A pocket whose mouth is 4 wide and whose room is 12 wide.
POCKET = lines((0, 0), (30, 0), (30, 25), (17, 25), (17, 20), (21, 20), (21, 8), (9, 8), (9, 20), (13, 20), (13, 25),
               (0, 25))
GROOVE = lines((0, 0), (20, 0), (20, 15), (16, 15), (11, 10), (9, 10), (4, 15), (0, 15))
HALF = [[0, -10, 0], [1, 10, 0, 1.0]]
SLOT = [[0, 0, 0], [1, 30, 0, 1.0], [0, 30, 12], [1, 0, 12, 1.0]]
# A line below, and above it curves with two hills and a dent that go into it at an angle.
HILL = [[0, 0, 0], [2, 40, 0, 44, 16, 28, 6], [2, 20, 6, 12, 6, 2, 22]]
# A drop: one curve from its tip back to its tip.
DROP = [[2, 0, 0, 40, -30, 40, 30]]
# Two curves that pass smoothly into each other, without dents.
EGG = [[2, 0, 0, 0, -16, 34, -12], [2, 34, 0, 34, 12, 0, 16]]
FILLETED = [[0, 5, 0], [1, 35, 0, math.tan(pi / 8)], [0, 40, 5], [1, 40, 25, math.tan(pi / 8)], [0, 35, 30],
            [1, 5, 30, math.tan(pi / 8)], [0, 0, 25], [1, 0, 5, math.tan(pi / 8)]]


def grown_square(p):
    return {'volume': 10 * size([(-p.d, -p.d), (40 + p.d, -p.d), (40 + p.d, 30 + p.d), (-p.d, 30 + p.d)]),
            'bodies': 1, 'faces': 6}


def around(a, b):
    """The length of an ellipse: Gauss, with the arithmetic and geometric mean."""
    x, y, total, power = a, b, a * a - (a * a - b * b) / 2, 1
    while abs(x - y) > 1e-15 * a:
        total -= power * ((x - y) / 2) ** 2
        x, y, power = (x + y) / 2, sqrt(x * y), 2 * power
    return 2 * pi * total / x


def an_ellipse(p):
    x, y, a, b = map(float, p.ellipse)
    return gp_Elips(frame((x, y, 0)), a, b)


def ellipse_offset(p):
    # In eight pieces, because one whole curve is measured with too few places.
    w = wire([BRepBuilderAPI_MakeEdge(an_ellipse(p), i * pi / 4, (i + 1) * pi / 4).Edge() for i in range(8)])
    return compound([extrude(f, HEIGHT) for f in filled(moved_wires(w, p.d, GeomAbs_Arc))])


def ellipse_deep(p):
    """The curve at the distance from the upper half, between the places that lie as far from the lower half."""
    x, y, a, b = map(float, p.ellipse)
    # The normal from (a cos t, b sin t) comes to the long axis after b sqrt(1 - (c / a)^2 cos^2 t), c^2 = a^2 - b^2.
    t = math.acos(a / sqrt(a * a - b * b) * sqrt(1 - (p.d / b) ** 2))
    from OCP.Geom import Geom_Ellipse
    # Cut where the pieces of the ellipse end.
    ends = [[t, pi / 4], [pi / 4, pi / 2], [pi / 2, 3 * pi / 4], [3 * pi / 4, pi - t]]
    halves = [Geom_OffsetCurve(Geom_TrimmedCurve(Geom_Ellipse(an_ellipse(p)), low, high), p.d, gp_Dir(0, 0, 1))
              for low, high in ends + [[low + pi, high + pi] for low, high in ends]]
    return raised(face(wire([BRepBuilderAPI_MakeEdge(h).Edge() for h in halves])))


def lens(p):
    """Twice the area between the long axis and the upper curve, by the rule of Gauss and Legendre in 200 parts."""
    import numpy as np
    _, _, a, b = map(float, p.ellipse)
    d, t0 = -p.d, math.acos(a / sqrt(a * a - b * b) * sqrt(1 - (p.d / b) ** 2))
    knots, weights = np.polynomial.legendre.leggauss(200)
    t, half = pi / 2 + (pi / 2 - t0) * knots, pi / 2 - t0
    n = np.hypot(b * np.cos(t), a * np.sin(t))
    y = b * np.sin(t) - d * a * np.sin(t) / n
    # x = a cos t - d b cos t / n, and the derivative of cos t / n is -sin t a^2 / n^3.
    dx = -a * np.sin(t) + d * b * a * a * np.sin(t) / n ** 3
    return {'volume': 2 * HEIGHT * float(-(weights * y * dx).sum() * half)}


def apart(p):
    return moved_wires(wire([line(r[1:3], r[3:5]) for r in p.outline]), p.d, GeomAbs_Arc)


CUT = scad('offset(delta = d, chamfer = true) polygon(points(outline));')
ELLIPSE = scad('offset(r = d) translate([ellipse[0], ellipse[1]]) scale([1, ellipse[3] / ellipse[2]]) '
               'circle(ellipse[2]);')

CASES = [
    # Lines, sharp
    Case('rectangle_out', 'The simplest one.', dict(outline=RECTANGLE, d=5, corners='sharp'), occt=offset, scad=SHARP,
         formula=grown_square),
    Case('rectangle_in', 'The simplest one, inwards.', dict(outline=RECTANGLE, d=-5, corners='sharp'), occt=offset,
         scad=SHARP,
         formula=grown_square),
    Case('angle_out', 'An inner corner: there the sides get shorter outwards.', dict(outline=ANGLE, d=3,
         corners='sharp'), occt=offset,
         scad=SHARP, formula=lambda p: {'volume': 10 * (46 * 46 - 20 * 20), 'faces': 8}),
    Case('angle_in', 'An inner corner stays sharp inwards too.', dict(outline=ANGLE, d=-3, corners='sharp'),
         occt=offset,
         scad=SHARP, formula=lambda p: {'volume': 10 * (34 * 34 - 20 * 20), 'faces': 8}),
    Case('needle', 'A corner of 11 degrees goes far out.',
         dict(outline=lines((0, 0), (50, 0), (0, 10)), d=1, corners='sharp'), occt=offset, scad=SHARP,
         # The three lines moved out make the same triangle, larger around the centre of its inner circle.
         formula=lambda p: {'volume': 2500 * (1 + p.d * (60 + sqrt(2600)) / 500) ** 2, 'faces': 5}),
    Case('groove_floor_gone', 'The floor of a groove vanishes, and its walls meet.', dict(outline=GROOVE, d=4.5,
         corners='sharp'),
         occt=offset, scad=SHARP),
    Case('slot_closes', 'The walls of a U meet, and nothing is left of its slot.', dict(outline=U, d=4,
         corners='sharp'), occt=offset,
         scad=SHARP, formula=lambda p: {'volume': 10 * 34 * 28, 'faces': 6, 'bodies': 1}),
    Case('walls_just_meet', 'The walls of a U meet at just this distance: no slit may stay between them.',
         dict(outline=U, d=3, corners='sharp'),
         no_occt='OpenCascade gives an outline that touches itself along the slit, which makes no '
         'proper body', scad=SHARP, formula=lambda p: {'volume': 10 * 32 * 26, 'faces': 6, 'bodies': 1}),
    Case('pocket_becomes_a_hole', 'The mouth of a pocket closes before its room is gone: a hole stays.',
         dict(outline=POCKET, d=3, corners='sharp'), occt=offset, scad=SHARP,
         formula=lambda p: {'volume': 10 * (36 * 31 - 6 * 6), 'faces': 10, 'bodies': 1}),
    Case('falls_apart', 'A passage closes inwards: two rooms are left.', dict(outline=ROOMS, d=-3, corners='sharp'),
         occt=offset,
         scad=SHARP, formula=lambda p: {'volume': 10 * 2 * 196, 'bodies': 2, 'faces': 12}),
    Case('nothing_left', 'More than half of the width: nothing is left.', dict(outline=RECTANGLE, d=-16,
         corners='sharp'), occt=offset, scad=SHARP),
    Case('just_nothing_left', 'Just half of the width: a line without a size is nothing.',
         dict(outline=RECTANGLE, d=-15, corners='sharp'), no_occt='OpenCascade gives a line there and '
         'back, which makes no proper body', scad=SHARP),
    Case('almost_nothing_left', 'A strip of 0.002 mm is left.', dict(outline=RECTANGLE, d=-14.999, corners='sharp'),
         occt=offset,
         no_scad='it moves corners to a grid of about 0.00001 mm, which is a hundredth of this strip',
         formula=lambda p: {'volume': 10 * 10.002 * 0.002}),
    Case('tiny_step', 'An outline of 1000 mm with a step of 0.01 mm that vanishes.',
         dict(outline=lines((0, 0), (1000, 0), (1000, 500), (500.01, 500), (500.01, 499.99), (500, 499.99), (500, 500),
                            (0, 500)), d=2, corners='sharp'), occt=offset, scad=SHARP,
         formula=lambda p: {'volume': 10 * 1004 * 504, 'faces': 6}),
    Case('far_away', 'A place far from the origin.',
         dict(outline=lines((9000, -7000), (9040, -7000), (9040, -6980), (9020, -6980), (9020, -6960), (9000, -6960)),
              d=2.5, corners='sharp'), occt=offset, scad=SHARP),
    # Lines, round
    Case('round_rectangle', 'Round corners outwards.', dict(outline=RECTANGLE, d=5, corners='round'),
         occt=round_offset, scad=ROUND,
         formula=lambda p: {'volume': 10 * (1200 + 140 * 5 + 25 * pi), 'faces': 10}),
    Case('round_angle_in', 'Inwards only the inner corner gets an arc.', dict(outline=ANGLE, d=-3, corners='round'),
         occt=round_offset,
         scad=ROUND, formula=lambda p: {'volume': 10 * (34 * 34 - 20 * 20 + 9 - 9 * pi / 4), 'faces': 9}),
    Case('round_slot_closes', 'The arcs of two corners cross above a slot that has closed.', dict(outline=U, d=4,
         corners='round'),
         occt=round_offset, scad=ROUND),
    Case('round_falls_apart', 'Arcs from both sides of a passage meet in its middle.', dict(outline=ROOMS, d=-3,
         corners='round'),
         occt=round_offset, scad=ROUND, formula=lambda p: {'bodies': 2}),
    Case('round_pocket', 'A pocket becomes a hole, with arcs above its mouth.', dict(outline=POCKET, d=3,
         corners='round'),
         occt=round_offset, scad=ROUND, formula=lambda p: {'bodies': 1}),
    # Arcs
    Case('fillets_out', 'Arcs that go into lines smoothly keep their centres.', dict(outline=FILLETED, d=4,
         corners='sharp'), occt=offset,
         scad=SHARP, formula=lambda p: {'volume': 10 * (48 * 38 - (4 - pi) * 81), 'faces': 10}),
    Case('fillets_in', 'Arcs get smaller.', dict(outline=FILLETED, d=-3, corners='sharp'), occt=offset, scad=SHARP,
         formula=lambda p: {'volume': 10 * (34 * 24 - (4 - pi) * 4), 'faces': 10}),
    Case('fillets_gone', 'Arcs that have shrunk to nothing leave sharp corners.', dict(outline=FILLETED, d=-7,
         corners='sharp'),
         occt=offset, scad=SHARP, formula=lambda p: {'volume': 10 * 26 * 16, 'faces': 6}),
    Case('slot_in', 'A slot with round ends, almost gone.', dict(outline=SLOT, d=-5.5, corners='sharp'), occt=offset,
         scad=SHARP,
         formula=lambda p: {'volume': 10 * (30 * 1 + pi / 4), 'faces': 6}),
    Case('slot_gone', 'A slot with round ends, gone.', dict(outline=SLOT, d=-6.5, corners='sharp'), occt=offset,
         scad=SHARP),
    Case('half_disc_sharp', 'An arc at a sharp corner goes on on its circle until it meets the line.',
         dict(outline=HALF, d=2, corners='sharp'), occt=offset,
         no_scad='OpenSCAD has facets for the arc, and the last of them goes on straight: see half_disc_straight',
         formula=lambda p: {'volume': 10 * (144 * pi / 2 + 144 * math.asin(2 / 12) + 2 * sqrt(140)), 'faces': 4}),
    Case('half_disc_straight', 'The same corner when both sides go on straight.', dict(outline=HALF, d=2,
         corners='straight'),
         no_occt='OpenCascade lets the arc go on on its circle: see half_disc_sharp', scad=SHARP,
         formula=lambda p: {'volume': 10 * (72 * pi + 24 * 2), 'box': [-12, -2, 0, 12, 12, 10]}, fn=(1536, 3072, 6144),
         wider={'volume': 1e-4, 'area': 1e-4, 'inertia': 2e-4, 'box': 5e-3},
         wider_why='The last facet of an arc stands half a facet beside its '
         'tangent, so the error falls with the number of facets and not with its square. The formula is exact.'),
    Case('half_disc_in', 'Inwards an arc and a line just meet.', dict(outline=HALF, d=-2, corners='sharp'),
         occt=offset, scad=SHARP, fn=(768, 1536, 3072),
         formula=lambda p: {'volume': 10 * (64 * math.acos(2 / 8) - 2 * sqrt(60)), 'faces': 4}),
    Case('half_disc_round', 'Arcs around the ends of an arc.', dict(outline=HALF, d=2, corners='round'),
         occt=round_offset, scad=ROUND,
         formula=lambda p: {'volume': 10 * (50 * pi + (10 * pi + 20) * 2 + 4 * pi), 'faces': 6}),
    # Curves
    Case('hill_out_round', 'A curve with a dent, at an angle to a line.', dict(outline=HILL, d=2, corners='round'),
         occt=round_offset,
         scad=ROUND, fn=(384, 768, 1536)),
    Case('hill_out_straight', 'The same with sharp corners: beside a curve they are straight.', dict(outline=HILL,
         d=2, corners='sharp'),
         occt=hill_straight, scad=SHARP, fn=(1536, 3072, 6144)),
    Case('hill_in', 'The same inwards.', dict(outline=HILL, d=-1.5, corners='round'), occt=round_offset, scad=ROUND,
         fn=(192, 384, 768)),
    Case('egg_out', 'Curves without a corner.', dict(outline=EGG, d=6, corners='round'), occt=round_offset,
         scad=ROUND, fn=(96, 192, 384)),
    Case('egg_in', 'Curves without a corner, inwards.', dict(outline=EGG, d=-4, corners='round'), occt=round_offset,
         scad=ROUND,
         fn=(96, 192, 384)),
    Case('drop_round', 'One curve that ends where it begins, in a tip.', dict(outline=DROP, d=3, corners='round'),
         occt=round_offset,
         scad=ROUND, fn=(768, 1536, 3072)),
    Case('ellipse_out', 'An ellipse is no ellipse any more at a distance.', dict(ellipse=[3, 1, 20, 8], d=5,
         corners='round'),
         occt=ellipse_offset, scad=ELLIPSE, fn=(96, 192, 384),
         formula=lambda p: {'volume': 10 * (160 * pi + around(20, 8) * 5 + 25 * pi), 'faces': 10}),
    Case('ellipse_in', 'Inwards, before its tips are too sharp: they bend with a radius of 3.2.',
         dict(ellipse=[3, 1, 20, 8], d=-3, corners='round'), occt=ellipse_offset, scad=ELLIPSE, fn=(192, 384, 768),
         formula=lambda p: {'volume': 10 * (160 * pi - around(20, 8) * 3 + 9 * pi), 'faces': 10}),
    Case('ellipse_deep', 'Further inside the two halves cross at a corner on the long axis.',
         dict(ellipse=[3, 1, 20, 8], d=-6, corners='round'), occt=ellipse_deep, scad=ELLIPSE, fn=(768, 1536, 3072),
         formula=lens, wider={'volume': 3e-5, 'area': 3e-5, 'inertia': 3e-5},
         wider_why='OpenSCAD: the corner on the long axis lies between two of '
         'its facets, so the error falls with the number of facets and not with its square. The formula, an integral '
         'along the curve, agrees with OpenCascade.'),
    Case('ellipse_gone', 'Its smaller radius is used up.', dict(ellipse=[3, 1, 20, 8], d=-8.1, corners='round'),
         no_occt='OpenCascade says that it does not finish, which is no answer', scad=ELLIPSE),
    # Corners that are cut
    Case('cut_rectangle', 'Corners cut at the distance.', dict(outline=RECTANGLE, d=5, corners='cut'),
         occt=lambda p: grown(p, 'cut'),
         scad=CUT, formula=lambda p: {'volume': 10 * (2000 - 4 * (5 * (sqrt(2) - 1)) ** 2), 'faces': 10}),
    Case('cut_angle_in', 'Inwards only the inner corner is cut.', dict(outline=ANGLE, d=-3, corners='cut'),
         occt=lambda p: grown(p, 'cut'), scad=CUT,
         formula=lambda p: {'volume': 10 * (34 * 34 - 20 * 20 + (3 * (sqrt(2) - 1)) ** 2), 'faces': 9}),
    Case('cut_needle', 'A sharp corner is cut across at the distance from it.',
         dict(outline=lines((0, 0), (50, 0), (0, 10)), d=1, corners='cut'), occt=lambda p: grown(p, 'cut'), scad=CUT,
         formula=lambda p: {'faces': 8}),
    Case('cut_groove', 'Cut corners above a groove that closes.', dict(outline=GROOVE, d=4.5, corners='cut'),
         occt=lambda p: grown(p, 'cut'), scad=CUT),
    Case('cut_slot_closes', 'Above a slot that closes.', dict(outline=U, d=4, corners='cut'), occt=lambda p: grown(p,
         'cut'), scad=CUT),
    # Wrong input
    Case('apart', 'Lines that do not hang together have no outline.',
         dict(outline=[[3, 0, 0, 20, 0], [3, 20, 5, 20, 20]], d=2, corners='sharp'), occt=apart, refused=True),
]
