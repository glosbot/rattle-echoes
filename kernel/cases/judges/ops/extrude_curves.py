# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude with a taper: ellipses and splines, whose sides stay at the same slope everywhere."""
import math

from judge import Case
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.Geom import Geom_BezierCurve, Geom_BSplineCurve
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt
from OCP.LocOpe import LocOpe_DPrism
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.TopAbs import TopAbs_SOLID
from occt import Refused, common, cone, cut, cylinder, extrude, parts, polygon

# The other files of the extrusion use these too.
#
# An outline is a list of pieces, walked with the area on the left: [area, border, kind, numbers...]. Kinds:
#   1  a line        x y x y
#   2  an arc        centre, radius, from, to (degrees; clockwise when `to` is smaller)
#   3  an ellipse    centre, major, minor, turn of the major axis, from, to (degrees of its parameter)
#   4  a Bezier      from, to (of its parameter, 0 to 1 for all of it), then its points
#   5  a closed uniform cubic spline: from, to (each point is 1 further than the one before), then its points


def edge(row):
    """One piece of an outline as an edge."""
    kind, n = row[2], [float(x) for x in row[3:]]
    if kind == 1:
        return BRepBuilderAPI_MakeEdge(gp_Pnt(n[0], n[1], 0), gp_Pnt(n[2], n[3], 0)).Edge()
    if kind in (2, 3):
        x, y, *size, start, end = n
        turn = math.radians(size.pop()) if kind == 3 else 0.0
        flip = 1 if end > start else -1
        place = gp_Ax2(gp_Pnt(x, y, 0), gp_Dir(0, 0, flip), gp_Dir(math.cos(turn), math.sin(turn), 0))
        curve = gp_Circ(place, size[0]) if kind == 2 else gp_Elips(place, *size)
        if abs(end - start) == 360:
            return BRepBuilderAPI_MakeEdge(curve).Edge()
        return BRepBuilderAPI_MakeEdge(curve, math.radians(start * flip), math.radians(end * flip)).Edge()
    if kind == 4:
        points = TColgp_Array1OfPnt(1, (len(n) - 2) // 2)
        for i in range(points.Length()):
            points.SetValue(i + 1, gp_Pnt(n[2 + 2 * i], n[3 + 2 * i], 0))
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(points), n[0], n[1]).Edge()
    start, end, *n = n
    count = len(n) // 2
    points, knots = TColgp_Array1OfPnt(1, count), TColStd_Array1OfReal(1, count + 1)
    many = TColStd_Array1OfInteger(1, count + 1)
    for i in range(count):
        points.SetValue(i + 1, gp_Pnt(n[2 * i], n[2 * i + 1], 0))
    for i in range(count + 1):
        knots.SetValue(i + 1, float(i))
        many.SetValue(i + 1, 1)
    return BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(points, knots, many, 3, True), start, end).Edge()


def face(outline, area=0):
    """A flat face from the pieces of one area; its borders after the first one are holes."""
    maker = None
    for border in sorted({row[1] for row in outline if row[0] == area}):
        wire = BRepBuilderAPI_MakeWire()
        for row in outline:
            if row[0] == area and row[1] == border:
                wire.Add(edge(row))
        if maker is None:
            maker = BRepBuilderAPI_MakeFace(wire.Wire(), True)
        else:
            maker.Add(wire.Wire())
    return maker.Face()


def leans(flat, height, degrees):
    """OpenCascade's own prism with a taper. Its height counts along the slope, and corners from which the sides move
    away it makes round, so it is asked only where there are none."""
    angle = math.radians(degrees)
    try:
        solids = parts(LocOpe_DPrism(flat, height / math.cos(angle), -angle).Shape(), TopAbs_SOLID)
    except Exception as error:      # what OpenCascade throws has many types
        raise Refused(str(error)) from None
    if len(solids) != 1:
        raise Refused('the prism has %d solids' % len(solids))
    return solids[0]


def half(p, q, slope, height, far=200.0):
    """All to the left of the line from p to q, up to a height; its wall moves outwards by `slope` for each mm."""
    p, q = [float(x) for x in p], [float(x) for x in q]
    long = math.hypot(q[0] - p[0], q[1] - p[1])
    u, v = (q[0] - p[0]) / long, (q[1] - p[1]) / long
    at = lambda along, left, z: (p[0] + u * along - v * left, p[1] + v * along + u * left, z)
    flat = polygon([at(-far, 0, 0), at(-far, far, 0), at(-far, far, height), at(-far, -slope * height, height)])
    return extrude(flat, (2 * far * u, 2 * far * v, 0))


def leaning(points, height, slopes, far=200.0):
    """The body over a polygon without inner corners: what all its sides have in common. One slope or one for each."""
    slopes = slopes if isinstance(slopes, (list, tuple)) else [slopes] * len(points)
    return common(*(half(p, q, s, height, far) for p, q, s in zip(points, points[1:] + points[:1], slopes)))


def frustum(x, y, r, slope, height):
    """The cone over a disc that grows by `slope` for each mm, up to its tip."""
    if slope == 0:
        return cylinder(r, height, (x, y, 0))
    return cone(r, max(r + slope * height, 0.0), min(height, -r / slope if slope < 0 else height), (x, y, 0))


def tan(degrees):
    return math.tan(math.radians(degrees))


# The same for OpenSCAD: `flat(a)` is an area of `outline`, `slabs(h, s)` a pile of $fn / 2 plates whose outlines are
# moved outwards by s for each mm, each as wide as the body is in its middle. It has the right volume and centre. Each
# plate goes on inside of the wider ones, so that none only touches another one.
SCAD = '''
function bez(p, t) = len(p) == 1 ? p[0] : bez([for (i = [0:len(p) - 2]) p[i] * (1 - t) + p[i + 1] * t], t);
function pairs(r, k) = [for (i = [k:2:len(r) - 2]) [r[i], r[i + 1]]];
function ring(p, i, t) = let(n = len(p), q = [for (k = [0:3]) p[(i + k) % n]])
    (q[0] * pow(1 - t, 3) + q[1] * (3 * t * t * t - 6 * t * t + 4) + q[2] * (3 * t + 3 * t * t - 3 * t * t * t + 1)
     + q[3] * t * t * t) / 6;
function many(r) = max(2, ceil($fn * abs(r[len(r) - 1] - r[len(r) - 2]) / 360));
function spots(r) =
    r[2] == 1 ? [[r[3], r[4]]] :
    r[2] == 2 ? let(n = many(r)) [for (i = [0:n - 1]) let(a = r[6] + (r[7] - r[6]) * i / n)
        [r[3] + r[5] * cos(a), r[4] + r[5] * sin(a)]] :
    r[2] == 3 ? let(n = many(r)) [for (i = [0:n - 1]) let(a = r[8] + (r[9] - r[8]) * i / n,
        x = r[5] * cos(a), y = r[6] * sin(a)) 
            [r[3] + x * cos(r[7]) - y * sin(r[7]), r[4] + x * sin(r[7]) + y * cos(r[7])]] :
    r[2] == 4 ? let(p = pairs(r, 5), n = $fn / 2) [for (i = [0:n - 1]) bez(p, r[3] + (r[4] - r[3]) * i / n)] :
    let(p = pairs(r, 5), n = $fn / 8) [for (i = [0:n - 1])
        let(t = r[3] + (r[4] - r[3]) * i / n, k = floor(t)) ring(p, k, t - k)];
module line_of(rows, a, b) polygon([for (r = rows) if (r[0] == a && r[1] == b) each spots(r)]);
module flat(a = 0, rows = outline) difference() {
    line_of(rows, a, 0);
    for (b = [1:1:max([for (r = rows) if (r[0] == a) r[1]])]) line_of(rows, a, b);
}
module slabs(h, s, n = $fn / 2) for (i = [0:n - 1]) translate([0, 0, s < 0 ? 0 : h * i / n])
    linear_extrude(s < 0 ? h * (i + 1) / n : h - h * i / n) offset(delta = s * h * (i + 0.5) / n) children();
module half(p, q, s, h, far = 200) {
    d = (q - p) / norm(q - p);
    function at(a, l, z) = [p[0] + d[0] * a - d[1] * l, p[1] + d[1] * a + d[0] * l, z];
    polyhedron([for (a = [-far, far]) for (w = [[0, 0], [far, 0], [far, h], [-s * h, h]]) at(a, w[0], w[1])],
        [[0, 1, 2, 3], [7, 6, 5, 4], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]]);
}
module leaning(p, h, s, far = 200) intersection_for (i = [0:len(p) - 1])
    half(p[i], p[(i + 1) % len(p)], is_list(s) ? s[i] : s, h, far);
module frustum(x, y, r, s, h) translate([x, y, 0]) 
    cylinder(r1 = r, r2 = max(r + s * h, 0), h = s < 0 ? min(h, -r / s) : h);
'''
# So many plates touch each other that more facets take minutes
ONLY = dict(scad_is=lambda m: {'volume': m.volume, 'centre': m.centre}, fn=(16, 32, 64))


def around(a, b, count=2000):
    """The border of an ellipse. This sum is right to the last digit, because the curve is closed and smooth."""
    return sum(math.hypot(a * math.sin(t), b * math.cos(t)) for t in
               (2 * math.pi * i / count for i in range(count))) * 2 * math.pi / count


def steiner(a, b):
    """The volume over an ellipse: the area A + P g + pi g^2 when it has moved outwards by g."""
    def volume(p):
        s, h = tan(p.degrees), p.height
        return {'volume': math.pi * a * b * h + around(a, b) * s * h**2 / 2 + math.pi * s * s * h**3 / 3}
    return volume


def quarters(x, y, major, minor, turn=0, border=0):
    """An ellipse in four pieces, because OpenCascade's prism has a face for each quarter. Border 1 is a hole."""
    ends = [(90 * i, 90 * i + 90) for i in range(4)]
    ends = [(b, a) for a, b in reversed(ends)] if border else ends
    return [[0, border, 3, x, y, major, minor, turn, a, b] for a, b in ends]


def rim(x0, y0, x1, y1, border=0, area=0):
    points = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    return [[area, border, 1, *p, *q] for p, q in zip(points, points[1:] + points[:1])]


def corners(outline, area=0, border=0):
    return [r[3:5] for r in outline if r[:3] == [area, border, 1]]


def around_hole(p):
    """A plate whose hole leans the other way."""
    hole = [[r[0], 0, *r[2:]] for r in p.outline if r[1] == 1]
    hole = [[*r[:-2], r[-1], r[-2]] for r in reversed(hole)]
    slope = tan(p.degrees)
    return cut(leaning(corners(p.outline), p.height, slope, 1000.0), leans(face(hole), p.height, -p.degrees))


def longer(points, low, high):
    """The points of the same Bezier curve from another place to another one, also outside of 0 to 1."""
    def mixed(p, places):
        for t in places:
            p = [[a[0] * (1 - t) + b[0] * t, a[1] * (1 - t) + b[1] * t] for a, b in zip(p, p[1:])]
        return p[0]
    n = len(points) - 1
    return [mixed(points, [low] * (n - i) + [high] * i) for i in range(n + 1)]


WHOLE = 'slabs(height, tan(degrees)) flat();'
# OpenCascade's prism has a new face wherever a spline bends most or least, so the pieces end there.
MOST = 0.39723046993837163
ARCH = [[0, 0, 4, a, b, 6, 0, 5, 9, 0, 6, -3, 0] for a, b in ((0, MOST), (MOST, 1))] + [[0, 0, 1, -3, 0, 6, 0]]
WHOLE_ARCH = [[0, 0, 4, 0, 1, 6, 0, 5, 9, 0, 6, -3, 0], ARCH[2]]
LONG = longer([[6, 0], [5, 9], [0, 6], [-3, 0]], -0.3, 1.3)
EGG = [9, 0, 6, 5, 0, 6, -7, 4, -8, 0, -7, -4, 0, -6, 6, -5]
ENDS = [0, 1, 1.1929798929391966, 2, 2.334722177583087, 3, 3.6652778234289127, 4, 4.807020106475406, 5, 6,
        6.169650242622909, 7, 7.830349758405091, 8]
CLOSED = [[0, 0, 5, a, b, *EGG] for a, b in zip(ENDS, ENDS[1:])]
WHOLE_CLOSED = [[0, 0, 5, i, i + 1, *EGG] for i in range(8)]

CASES = [
    Case('ellipse_grows', 'The outline beside an ellipse is no ellipse, so the wall fits no simple surface.',
         dict(outline=quarters(0, 0, 8, 5), height=4, degrees=20),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, formula=steiner(8, 5), **ONLY),
    Case('ellipse_shrinks', 'Inwards, and not yet as far as the smallest radius of its bend.',
         dict(outline=quarters(1, 2, 8, 5, 30), height=5, degrees=-25),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, formula=steiner(8, 5), **ONLY),
    Case('ellipse_folds', 'Beyond the smallest radius of its bend, 25/8 mm, the wall folds: two corners appear.',
         dict(outline=quarters(0, 0, 8, 5), height=4, degrees=-45),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, **ONLY),
    Case('ellipse_nearly_closed', 'Almost up to the edge in which it ends.',
         dict(outline=quarters(0, 0, 8, 5), height=4.75, degrees=-45),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, **ONLY),
    Case('ellipse_thin', 'Ten times as long as it is wide, growing by its whole width.',
         dict(outline=quarters(0, 0, 10, 1, 90), height=3, degrees=30),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, formula=steiner(10, 1),
         **{**ONLY, 'fn': (24, 48, 96)}),
    Case('ellipse_nearly_round', 'A circle but for a hundredth of a millimetre.',
         dict(outline=quarters(0, 0, 5.01, 5), height=4, degrees=-15),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, formula=steiner(5.01, 5),
         **ONLY),
    Case('ellipse_slight_taper', 'A taper of a hundredth of a degree is still a taper.',
         dict(outline=quarters(0, 0, 8, 5), height=6, degrees=0.01),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, formula=steiner(8, 5), **ONLY),
    Case('ellipse_far_away', 'More than a metre from the origin.',
         dict(outline=quarters(1000, -600, 8, 5), height=4, degrees=20),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, formula=steiner(8, 5), **ONLY),
    Case('half_ellipse', 'A curve and a line: both corners run along curves in space.',
         dict(outline=[*quarters(0, 0, 8, 5)[:2], [0, 0, 1, -8, 0, 8, 0]], height=3, degrees=-25),
         occt=lambda p: leans(face(p.outline), p.height, p.degrees), scad=SCAD + WHOLE, **ONLY),
    Case('elliptic_hole', 'The plate gets smaller and its hole larger.',
         dict(outline=[*rim(-20, -15, 20, 15), *quarters(2, 1, 8, 5, 0, 1)], height=5, degrees=-20),
         occt=around_hole, scad=SCAD + WHOLE, **ONLY),
    Case('tiny_hole', 'An ellipse of a tenth of a millimetre in a plate of 200 mm. It narrows, but does not close.',
         dict(outline=[*rim(-100, -100, 100, 100), *quarters(2, 1, 0.1, 0.05, 0, 1)], height=1, degrees=1),
         occt=around_hole, scad=SCAD + WHOLE,
         formula=lambda p: {'volume': sum(k * v for k, v in (
             (1, 200**2 * p.height + 800 * tan(1) / 2 + 4 * tan(1)**2 / 3),
             (-1, math.pi * 0.005 - around(0.1, 0.05) * tan(1) / 2 + math.pi * tan(1)**2 / 3)))},
         wider={'normals': 0.5}, wider_why='OpenCascade\'s own surface lies 0.00002 mm beside the true one there, and '
         'its normal is turned by up to 0.45 degrees: the exact ones follow from the ellipse', **ONLY),
    Case('spline_arch', 'A Bezier curve over a line: it is one spline and bends more on one side.',
         dict(outline=ARCH, height=1.2, degrees=-30),
         occt=lambda p: leans(face(WHOLE_ARCH), p.height, p.degrees), scad=SCAD + WHOLE, **ONLY),
    Case('spline_arch_grows', 'Outwards the spline goes on behind its ends as the same polynomial, down to the line.',
         dict(outline=ARCH, height=2, degrees=30,
              longer=[[0, 0, 4, 0, 1, *(x for q in LONG for x in q)], [0, 0, 1, *LONG[3], *LONG[0]]]),
         occt=lambda p: common(leans(face(p.longer), p.height, p.degrees),
                               half([-3, 0], [6, 0], tan(p.degrees), p.height)),
         scad=SCAD + '''intersection() {
             slabs(height, tan(degrees)) flat(0, longer);
             half([-3, 0], [6, 0], tan(degrees), height);
         }''', **{**ONLY, 'fn': (24, 48, 96)}),
    Case('closed_spline', 'A closed spline with bends to both sides, and no corner anywhere. It runs over eight '
         'polynomials.',
         dict(outline=CLOSED, height=3, degrees=15),
         occt=lambda p: leans(face(WHOLE_CLOSED), p.height, p.degrees), scad=SCAD + WHOLE, **ONLY),
    Case('closed_spline_shrinks', 'The same inwards.',
         dict(outline=CLOSED, height=3, degrees=-15),
         occt=lambda p: leans(face(WHOLE_CLOSED), p.height, p.degrees), scad=SCAD + WHOLE, **ONLY),
]

