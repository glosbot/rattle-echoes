# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The middle line of an area: how long it is, how large the largest ball is, and what the mountain over it holds."""
import importlib.machinery
import importlib.util
import math
import os
from math import asinh, pi, sqrt

import numpy as np

from judge import Case
from occt import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire, BRepCheck_Analyzer,
                  BRepGProp, GProp_GProps, Refused, TopAbs_EDGE, TopAbs_FACE, TopoDS, check, cone,
                  extrude, line, merged, parts, revolve, surface_of)
from OCP.Bnd import Bnd_Box
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.GeomAbs import GeomAbs_Plane
from OCP.GeomAPI import GeomAPI_Interpolate
from OCP.GeomLProp import GeomLProp_CLProps
from OCP.TColgp import TColgp_HArray1OfPnt
from OCP.TColStd import TColStd_HArray1OfReal
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_ListOfShape
from OCP.gp import gp_Elips, gp_Pnt, gp_Vec


def helpers(name):
    """The helpers of another file of ops/, whose name has a hyphen. Its cases stay in that module."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), name + '.py')
    loader = importlib.machinery.SourceFileLoader(name.replace('-', '_') + '_helpers', path)
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    return module


so = helpers('sketch-offset')
area = helpers('sketch-offset-area')


# The parameter `rows` holds all borders of one area, [border, kind, x, y, ...], with the kinds of sketch-offset.py.
# Border 0 is the outer one and goes counter-clockwise, the holes go clockwise.

def borders(p):
    found = {}
    for row in p.rows:
        found.setdefault(row[0], []).append(row[1:])
    return [found[n] for n in sorted(found)]


def face_of(wires):
    maker = BRepBuilderAPI_MakeFace(wires[0], True)
    for w in wires[1:]:
        maker.Add(w)
    return maker.Face()


# The mountain: over every place of the area as high as the border is far away. It is the prism of the area less what
# stands above the distance to some part of the border: a roof of 45 degrees beside each side, on the side of the area,
# a part of a cone on each corner that points inwards, and the same roof turned around the centre of each arc.

def leaving(a, b, row, at_end):
    """The direction of a piece where it starts or ends."""
    chord = math.atan2(b[1] - a[1], b[0] - a[0])
    half = 2 * math.atan(row[3]) if row[0] == 1 else 0.0
    return chord + half if at_end else chord - half


def roof(rows, high):
    found = []
    ends = [r[1:3] for r in rows[1:]] + [rows[0][1:3]]
    for i, (row, b) in enumerate(zip(rows, ends)):
        a = row[1:3]
        before = leaving(rows[i - 1][1:3], a, rows[i - 1], True)
        turn = math.remainder(leaving(a, b, row, False) - before, 2 * pi)
        if turn < -1e-9:
            # The area is to the left. Where the walk turns right, the corner points into it.
            first = before + turn + pi / 2
            flank = wedge([(a[0], a[1], 0), (a[0] + high * math.cos(first), a[1] + high * math.sin(first), high),
                           (a[0], a[1], high)])
            found.append(revolve(flank, math.degrees(-turn), (a[0], a[1], 0), (0, 0, 1)))
        if row[0] == 0:
            u = np.subtract(b, a) / math.dist(a, b)
            n = np.array([-u[1], u[0]])
            corners = [(a[0], a[1], 0), (a[0] + high * n[0], a[1] + high * n[1], high), (a[0], a[1], high)]
            found.append(extrude(wedge(corners), (b[0] - a[0], b[1] - a[1], 0)))
        elif row[0] == 1:
            bulge = row[3]
            middle = np.add(a, b) / 2 + np.array([-(b[1] - a[1]), b[0] - a[0]]) / 2 * ((1 - bulge ** 2) / 2 / bulge)
            radius = math.dist(middle, a)
            # From the end that comes first counter-clockwise.
            first = a if bulge > 0 else b
            u = np.subtract(first, middle) / radius
            at = lambda r, z: (middle[0] + r * u[0], middle[1] + r * u[1], z)
            if bulge < 0:
                corners = [at(radius, 0), at(radius + high, high), at(radius, high)]
            elif radius > high:
                corners = [at(radius, 0), at(radius, high), at(radius - high, high)]
            else:
                corners = [at(radius, 0), at(radius, high), at(0, high), at(0, radius)]
            turn = math.degrees(4 * math.atan(abs(bulge)))
            found.append(revolve(wedge(corners), turn, (middle[0], middle[1], 0), (0, 0, 1)))
        else:
            raise Refused('no roof over a curve of Bezier')
    return found


def wedge(corners):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon
    maker = BRepBuilderAPI_MakePolygon()
    for c in corners:
        maker.Add(gp_Pnt(*map(float, c)))
    maker.Close()
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def mountain(p):
    outlines = borders(p)
    face = face_of([so.wire(so.pieces(rows)) for rows in outlines])
    if not BRepCheck_Analyzer(face).IsValid():
        raise Refused('the borders of the area make no proper face')
    spots = np.array([r[2:4] for r in p.rows], dtype=float)
    limits = Bnd_Box()
    BRepBndLib.AddOptimal_s(face, limits, False, False)
    low_x, low_y, _, high_x, high_y, _ = limits.Get()
    # Higher than any ball inside, and no round number.
    high = 0.6137 * min(high_x - low_x, high_y - low_y)
    # All tools in one cut: one after the other it crashes on the tiny hole.
    body, tools = TopTools_ListOfShape(), TopTools_ListOfShape()
    body.Append(extrude(face, high))
    for tool in [t for rows in outlines for t in roof(rows, high)]:
        tools.Append(tool)
    maker = BRepAlgoAPI_Cut()
    maker.SetArguments(body)
    maker.SetTools(tools)
    maker.Build()
    if not maker.IsDone():
        raise Refused('OpenCascade does not finish the mountain')
    return merged(maker.Shape()), face


def two_d_length(edge):
    """The length of the edge as seen from above, by Gauss."""
    curve = BRepAdaptor_Curve(edge)
    at, weight = np.polynomial.legendre.leggauss(24)
    total, low, high = 0.0, curve.FirstParameter(), curve.LastParameter()
    for k in range(16):
        a, b = (low + (high - low) * i / 16 for i in (k, k + 1))
        for t, w in zip(at, weight):
            point, way = gp_Pnt(), gp_Vec()
            curve.D1((a + b) / 2 + (b - a) / 2 * t, point, way)
            total += w * (b - a) / 2 * math.hypot(way.X(), way.Y())
    return total


def measured(body, face, counts=True):
    """Volume, the area under it, the highest place, and the ridges: their length from above, ends and meetings."""
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(body, props, 1e-10, False, False)
    limits = Bnd_Box()
    BRepBndLib.AddOptimal_s(body, limits, False, False)
    limits.SetGap(0.0)
    found = {'volume': props.Mass(), 'covered': surface_of(face).Mass(), 'largest': limits.Get()[5]}
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(body, TopAbs_EDGE, TopAbs_FACE, owners)
    floor = lambda f: BRepAdaptor_Surface(f).GetType() == GeomAbs_Plane and abs(
        surface_of(f).CentreOfMass().Z()) < 1e-9
    length, corners = 0.0, []
    for i in range(1, owners.Extent() + 1):
        edge, sides = TopoDS.Edge_s(owners.FindKey(i)), [TopoDS.Face_s(f) for f in owners.FindFromIndex(i)]
        if BRep_Tool.Degenerated_s(edge) or len(sides) != 2 or sides[0].IsSame(sides[1]):
            continue
        if any(map(floor, sides)):
            continue
        a, b = (normal(edge, f) for f in sides)
        if math.atan2(np.linalg.norm(np.cross(a, b)), a @ b) < math.radians(0.001):
            continue                # two roofs that pass smoothly into each other: a corner pointing inwards
        length += two_d_length(edge)
        curve = BRepAdaptor_Curve(edge)
        for t in (curve.FirstParameter(), curve.LastParameter()):
            v = curve.Value(t)
            here = np.array([v.X(), v.Y(), v.Z()])
            for c in corners:
                if np.linalg.norm(c[0] - here) < 1e-5:
                    c[1] += 1
                    break
            else:
                corners.append([here, 1])
    found['length'] = length
    if counts:
        found['ends'] = sum(c[1] == 1 for c in corners)
        found['meets'] = sum(c[1] >= 3 for c in corners)
    return found


def normal(edge, face):
    from occt import middle_on_face, normal_at
    return normal_at(face, middle_on_face(edge, face))[1]


def by_occt(p):
    return measured(*mountain(p))


def disc_occt(p):
    """The mountain over a disc is one cone; the cut of two half cones does not finish."""
    face = face_of([so.wire(so.pieces(rows)) for rows in borders(p)])
    return measured(cone(5, 0, 5, (3, 4, 0)), face)


def refused_face(p):
    body, face = mountain(p)
    check(face, deep=True)
    return body


# The ellipse: the mountain over it is ruled from the ellipse at the floor to its ridge over the long axis. The ridge
# comes from OpenCascade's own normals: where the normal meets the long axis, as high as that is far.

def of_ellipse(p):
    x, y, a, b = map(float, p.ellipse)
    elips = gp_Elips(so.frame((x, y, 0)), a, b)
    edge = BRepBuilderAPI_MakeEdge(elips).Edge()
    curve = BRep_Tool.Curve_s(edge, 0.0, 0.0)
    face = BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()
    count = 720

    def ridge(t):
        look = GeomLProp_CLProps(curve, t, 2, 1e-12)
        at, way = look.Value(), look.D1()
        inward = np.array([-way.Y(), way.X()]) / math.hypot(way.X(), way.Y())
        if abs(inward[1]) < 1e-9:
            centre = gp_Pnt()
            look.CentreOfCurvature(centre)
            return (centre.X(), y, centre.Distance(at))
        s = (y - at.Y()) / inward[1]
        return (at.X() + s * inward[0], y, abs(s))

    def half(first):
        sections = []
        for at in (lambda t: (curve.Value(t).X(), curve.Value(t).Y(), 0.0), ridge):
            points, times = TColgp_HArray1OfPnt(1, count + 1), TColStd_HArray1OfReal(1, count + 1)
            for i in range(count + 1):
                t = first + pi * i / count
                points.SetValue(i + 1, gp_Pnt(*at(t)))
                times.SetValue(i + 1, t)
            maker = GeomAPI_Interpolate(points, times, False, 1e-12)
            maker.Perform()
            sections.append(BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(maker.Curve()).Edge()).Wire())
        loft = BRepOffsetAPI_ThruSections(False, True)
        for w in sections:
            loft.AddWire(w)
        loft.Build()
        return loft.Shape()
    return face, ridge, [half(0.0), half(pi)]


def ellipse_occt(p):
    from OCP.BRepGProp import BRepGProp_Face
    x, y, a, b = map(float, p.ellipse)
    face, ridge, halves = of_ellipse(p)
    # The volume under the two ruled faces: the integral of z over the floor that they cover.
    volume = 0.0
    at, weight = np.polynomial.legendre.leggauss(12)
    for f in [f for h in halves for f in parts(h, TopAbs_FACE)]:
        look = BRepGProp_Face(TopoDS.Face_s(f))
        u0, u1, v0, v1 = look.Bounds()
        total = 0.0
        for i in range(180):
            for j in range(2):
                for s, w in zip(at, weight):
                    for t, q in zip(at, weight):
                        u = u0 + (u1 - u0) * (i + (s + 1) / 2) / 180
                        v = v0 + (v1 - v0) * (j + (t + 1) / 2) / 2
                        point, up = gp_Pnt(), gp_Vec()
                        look.Normal(u, v, point, up)
                        total += w * q * point.Z() * up.Z() * (u1 - u0) / 360 * (v1 - v0) / 4
        volume += abs(total)
    ends = [ridge(0.0), ridge(pi)]
    border = BRepBuilderAPI_MakeEdge(gp_Elips(so.frame((x, y, 0)), a, b)).Edge()
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    near = BRepExtrema_DistShapeShape(BRepBuilderAPI_MakeVertex(gp_Pnt(x, y, 0)).Vertex(), border)
    return {'volume': volume, 'covered': surface_of(face).Mass(), 'largest': near.Value(),
            'length': abs(ends[0][0] - ends[1][0]), 'ends': 2, 'meets': 0}


# OpenSCAD: the same mountain. It gets the outlines themselves; where a border has arcs or splines, they become sides
# with $fn corners to the full turn. SCAD_HULLS takes away the hull of the two cones at the ends of each side,
# SCAD_ROOFS the roof along each straight side and the cone on each corner.

SCAD_OUTLINE = '''
function bez(a, b, c, d, t) = a * pow(1 - t, 3) + b * 3 * t * pow(1 - t, 2) + c * 3 * t * t * (1 - t) + d * pow(t, 3);
function middle(a, b, g) = (a + b) / 2 + [a[1] - b[1], b[0] - a[0]] * (1 - g * g) / (4 * g);
function turns(a, c) = atan2(a[1] - c[1], a[0] - c[0]);
function arc(a, b, g, c, n) = [for (i = [0 : n - 1]) c + norm(a - c) * [cos(turns(a, c) + i / n * 4 * atan(g)),
    sin(turns(a, c) + i / n * 4 * atan(g))]];
function piece(r, b) = let(a = [r[2], r[3]]) r[1] == 0 ? [a]
    : r[1] == 1 ? arc(a, b, r[4], middle(a, b, r[4]), ceil($fn * abs(atan(r[4])) / 90))
    : [for (i = [0 : $fn - 1]) bez(a, [r[4], r[5]], [r[6], r[7]], b, i / $fn)];
function of(n) = [for (r = rows) if (r[0] == n) r];
function outline(n) = let(o = of(n)) [for (i = [0 : len(o) - 1]) let(next = o[(i + 1) % len(o)])
    each piece(o[i], [next[2], next[3]])];
function last() = max([for (r = rows) r[0]]);
module floor_of() { difference() { polygon(outline(0)); if (last() > 0) for (n = [1 : last()]) polygon(outline(n)); } }
function low(i, p) = min([for (q = p) q[i]]);
function top(i, p) = max([for (q = p) q[i]]);
high = 0.6137 * min(top(0, outline(0)) - low(0, outline(0)), top(1, outline(0)) - low(1, outline(0)));
'''

SCAD_HULLS = SCAD_OUTLINE + '''
module peak(p) { translate(p) cylinder(r1 = 0, r2 = high, h = high); }
difference() {
    linear_extrude(high) floor_of();
    for (n = [0 : last()]) let(o = outline(n)) for (i = [0 : len(o) - 1])
        hull() { peak(o[i]); peak(o[(i + 1) % len(o)]); }
}
'''

# For straight sides the roof along a side is exact: a triangle pushed along it.
SCAD_ROOFS = SCAD_OUTLINE + '''
module along(a, b) {
    translate(a) rotate(atan2(b[1] - a[1], b[0] - a[0])) rotate([90, 0, 90])
        linear_extrude(norm(b - a)) polygon([[-high, high], [0, 0], [high, high]]);
}
module peak(p) { translate(p) cylinder(r1 = 0, r2 = high, h = high); }
difference() {
    linear_extrude(high) floor_of();
    for (n = [0 : last()]) let(o = outline(n)) for (i = [0 : len(o) - 1]) {
        along(o[i], o[(i + 1) % len(o)]);
        peak(o[i]);
    }
}
'''

# Round borders are not put together from facets of their own: a disc, a hole and a ring are cones, a slot is the hull
# of two, and a rounded rectangle is the roof over the rectangle less what stands above a cone in each corner.

SCAD_DISC = 'translate([3, 4]) cylinder(r1 = 5, r2 = 0, h = 5);'

SCAD_SLOT = 'hull() for (x = [0, 30]) translate([x, 0]) cylinder(r1 = 6, r2 = 0, h = 6);'

SCAD_HALF_DISC = '''
intersection() {
    cylinder(r1 = 10, r2 = 0, h = 10);
    translate([-20, 0, 0]) rotate([90, 0, 90]) linear_extrude(40) polygon([[0, 0], [20, 0], [20, 20]]);
}
'''

SCAD_ROUNDED = SCAD_OUTLINE.split('function bez')[0] + '''
module side(length) { rotate([90, 0, 90]) linear_extrude(length) polygon([[0, 0], [30, 0], [15, 15]]); }
difference() {
    intersection() {
        side(40);
        translate([40, 0, 0]) rotate(90) rotate([90, 0, 90]) linear_extrude(30) polygon([[0, 0], [40, 0], [20, 20]]);
    }
    for (c = [[5, 5, -1, -1], [35, 5, 1, -1], [35, 25, 1, 1], [5, 25, -1, 1]]) difference() {
        translate([c[0] + (c[2] < 0 ? -5 : 0), c[1] + (c[3] < 0 ? -5 : 0), 0]) cube([5, 5, 20]);
        translate([c[0], c[1], 0]) cylinder(r1 = 5, r2 = 0, h = 5);
    }
}
'''

# A plate of 60 by 40 less the cone that stands on its round hole.
SCAD_ROUND_HOLE = SCAD_ROOFS.replace('floor_of();', 'polygon(outline(0));').replace(
    'for (n = [0 : last()])', 'translate([30, 20]) cylinder(r1 = 8, r2 = 8 + high, h = high);\n    for (n = [0])')

# Between two circles: under the cone of the outer one and above the cone of the hole.
SCAD_RINGS = '''
difference() {
    cylinder(r1 = outer, r2 = 0, h = outer);
    translate([off, 0, 0]) cylinder(r1 = inner, r2 = inner + outer, h = outer);
}
'''

# A convex outline with $fn corners: under the roofs of all of its sides, taken two by two, which is much quicker.
SCAD_UNDER = '''
module under(i) {
    p = o[i]; q = o[(i + 1) % len(o)];
    translate(p) rotate(atan2(q[1] - p[1], q[0] - p[0])) rotate([45, 0, 0])
        translate([-size, 0, -2 * size]) cube([2 * size, 2 * size, 2 * size]);
}
module roofs(i, j) {
    if (j - i == 1) under(i);
    else intersection() { roofs(i, floor((i + j) / 2)); roofs(floor((i + j) / 2), j); }
}
intersection() {
    linear_extrude(high) polygon(o);
    roofs(0, len(o));
}
'''

SCAD_ELLIPSE = '''
x = ellipse[0]; y = ellipse[1]; a = ellipse[2]; b = ellipse[3];
o = [for (i = [0 : $fn - 1]) [x + a * cos(i * 360 / $fn), y + b * sin(i * 360 / $fn)]];
high = 1.1 * b;
size = 4 * a;
''' + SCAD_UNDER

SCAD_CONVEX = SCAD_OUTLINE + '''
o = outline(0);
size = 200;
''' + SCAD_UNDER

# The thin strip as two prisms: a roof with a slope of its own would be bent by the grid of OpenSCAD's corners.
# It is drawn 1024 times as large, because OpenSCAD moves the corners of a flat polygon to a grid of 1/65536 mm.
SCAD_STRIP = '''
k = 1024;
scale([1 / k, 1 / k, 1 / k]) intersection() {
    rotate([90, 0, 90]) linear_extrude(1000 * k) polygon(k * [[0, 0], [0.01, 0], [0.005, 0.005]]);
    rotate([90, 0, 0]) translate([0, 0, -k]) linear_extrude(2 * k)
        polygon(k * [[0, 0], [1000, 0], [999.995, 0.005], [0.005, 0.005]]);
}
'''

VOLUME = lambda m: {'volume': m.volume}


def B(border, outline):
    return [[border, *row] for row in outline]


L = so.lines
box, hole, disc, ring = area.box, area.hole, area.disc, area.ring


def A(name, why, rows, formula=None, occt=by_occt, scad=SCAD_ROOFS, **more):
    if 'no_scad' not in more:
        more.update(scad=scad)
        more.setdefault('scad_is', VOLUME)
    return Case(name, why, dict(rows=rows), occt=occt, formula=formula, **more)


def rectangle(w, h):
    """The roof over a rectangle, w the longer side."""
    return lambda p: dict(volume=h * h * (w - h) / 4 + h ** 3 / 6, covered=w * h, largest=h / 2,
                          length=4 * h / 2 * sqrt(2) + w - h, ends=4, meets=2)


def around_centre(area_, radius, spokes, count):
    """A polygon whose sides all touch one circle: its middle line runs from the centre to the corners."""
    return lambda p: dict(volume=area_ * radius / 3, covered=area_, largest=radius, length=spokes, ends=count, meets=1)


HEXAGON = [(20 * math.cos(i * pi / 3), 20 * math.sin(i * pi / 3)) for i in range(6)]
# An L with arms 20 wide: beside each outer side a parabola around the corner that points inwards.
ANGLE = L((0, 0), (60, 0), (60, 20), (20, 20), (20, 60), (0, 60))
ON_DIAGONAL = 40 - 20 * sqrt(2)
_u = (20 - ON_DIAGONAL) / 20
PARABOLA = 10 * (_u * sqrt(1 + _u * _u) + asinh(_u))
ANGLE_LENGTH = sqrt(2) * ON_DIAGONAL + 2 * PARABOLA + 2 * 30 + 4 * 10 * sqrt(2)
CROSS = L((20, 0), (40, 0), (40, 20), (60, 20), (60, 40), (40, 40), (40, 60), (20, 60), (20, 40), (0, 40), (0, 20),
          (20, 20))
SLOT = [[0, 0, -6], [1, 30, -6, 1.0], [0, 30, 6], [1, 0, 6, 1.0]]
_q = math.tan(pi / 8)
ROUNDED = [[0, 5, 0], [1, 35, 0, _q], [0, 40, 5], [1, 40, 25, _q], [0, 35, 30], [1, 5, 30, _q], [0, 0, 25],
           [1, 0, 5, _q]]
HALF_DISC = [[0, -10, 0], [1, 10, 0, 1.0]]
EGG = [[2, 10, 15, 10, -1, 44, 3], [2, 44, 15, 44, 27, 10, 31]]
NOTCH = 0.01
# Beside the step: the forks of the corners, from the corner above the step 45 degrees down to its height, then a very
# narrow parabola around its corner, and a wide one where the floor takes over, down to the middle at y = 300.
_end = sqrt(300 ** 2 - (300 - NOTCH) ** 2)
_arc = lambda bend, u: (u * sqrt(1 + (bend * u) ** 2) + asinh(bend * u) / bend) / 2
STEP_LENGTH = (((300 - NOTCH / 2) * 2 + 600 + NOTCH) * sqrt(2) + _arc(1 / NOTCH, _end) - _arc(1 / NOTCH, NOTCH)
               + NOTCH / 2 + _arc(1 / (600 - NOTCH), _end) + 400 - _end)


def by_ellipse(p):
    a, b = p.ellipse[2:]
    t = (np.arange(4000) + 0.5) * pi / 2000
    q = np.sqrt(a * a * np.sin(t) ** 2 + b * b * np.cos(t) ** 2)
    volume = (b / a) ** 2 * float(np.sum(q ** 3 / 2 - b * b * q / 3)) * pi / 2000
    return dict(volume=volume, covered=pi * a * b, largest=b, length=2 * (a * a - b * b) / a, ends=2, meets=0)


CASES = [
    A('rectangle', 'A line in the middle with two forks of 45 degrees.', B(0, box(0, 0, 40, 30)), rectangle(40, 30)),
    A('square', 'Four sides meet in one ball, where the line in the middle has no length.', B(0, box(0, 0, 30, 30)),
      lambda p: dict(volume=30 ** 3 / 6, covered=900, largest=15, length=60 * sqrt(2), ends=4, meets=1)),
    A('triangle', 'Three lines to the centre of the circle inside, at slopes without round numbers.',
      B(0, L((0, 0), (40, 0), (0, 30))),
      around_centre(600, 10, 10 * sqrt(2) + sqrt(30 ** 2 + 10 ** 2) + sqrt(20 ** 2 + 10 ** 2), 3)),
    A('hexagon', 'Six sides touch one ball.', B(0, L(*HEXAGON)),
      around_centre(600 * sqrt(3), 10 * sqrt(3), 120, 6), scad=SCAD_CONVEX),
    A('angle', 'Beside the corner that points inwards run two parabolas.', B(0, ANGLE),
      lambda p: dict(covered=2000, largest=ON_DIAGONAL, length=ANGLE_LENGTH, ends=5, meets=3)),
    A('cross', 'Four corners point inwards and one ball touches all four.', B(0, CROSS),
      lambda p: dict(covered=2000, largest=10 * sqrt(2), ends=8, meets=5), scad=SCAD_HULLS, fn=(16, 32, 64)),
    A('round_hole', 'Around a round hole run curves of the second degree, halfway between circle and side.',
      B(0, box(0, 0, 60, 40)) + B(1, ring(30, 20, 8)), lambda p: dict(covered=2400 - 64 * pi), scad=SCAD_ROUND_HOLE),
    A('square_hole', 'Four parabolas around the corners of a hole.',
      B(0, box(0, 0, 40, 40)) + B(1, hole(15, 15, 10, 10)), lambda p: dict(covered=1500, ends=4)),
    A('eccentric_ring', 'Between two circles beside each other runs an ellipse.',
      B(0, disc(0, 0, 20)) + B(1, ring(6, 0, 8)),
      lambda p: dict(covered=336 * pi, largest=9, length=so.around(14, sqrt(187)), ends=0, meets=0),
      scad='outer = 20; inner = 8; off = 6;' + SCAD_RINGS),
    A('ring', 'A ring: the middle is a circle that no corner and no fork belongs to.',
      B(0, disc(0, 0, 20)) + B(1, ring(0, 0, 10)),
      lambda p: dict(volume=750 * pi, covered=300 * pi, largest=5, length=30 * pi, ends=0, meets=0),
      scad='outer = 20; inner = 10; off = 0;' + SCAD_RINGS),
    A('disc', 'A ball fills the whole disc: the middle is one place.', B(0, disc(3, 4, 5)),
      lambda p: dict(volume=pi * 125 / 3, covered=25 * pi, largest=5, length=0, ends=0, meets=0), occt=disc_occt,
      scad=SCAD_DISC),
    A('slot', 'Round ends go smoothly into the sides: the line ends in the centres of the ends.', B(0, SLOT),
      lambda p: dict(volume=30 * 36 + pi * 72, covered=360 + 36 * pi, largest=6, length=30, ends=2, meets=0),
      scad=SCAD_SLOT),
    A('rounded_rectangle', 'The forks end where the round corners have their centres.', B(0, ROUNDED),
      lambda p: dict(volume=30 * 30 * 10 / 4 + 30 ** 3 / 6 - 4 * (125 / 3 - pi * 125 / 12),
                     covered=1200 - (4 - pi) * 25, largest=15, length=40 * sqrt(2) + 10, ends=4, meets=2),
      scad=SCAD_ROUNDED),
    A('half_disc', 'Between an arc and its chord runs one parabola, from corner to corner.', B(0, HALF_DISC),
      lambda p: dict(covered=50 * pi, largest=5, length=10 * (sqrt(2) + asinh(1)), ends=2, meets=0),
      scad=SCAD_HALF_DISC),
    Case('ellipse', 'The middle of an ellipse is a piece of its long axis, which ends where its tips bend most.',
         dict(ellipse=[3, 1, 20, 8]), occt=ellipse_occt, scad=SCAD_ELLIPSE, scad_is=VOLUME, formula=by_ellipse,
         fn=(24, 48, 96)),
    Case('egg', 'An outline of two splines: the lines beside them are none of the known curves.',
         dict(rows=B(0, EGG)), no_occt='it has no exact roof over a spline, and its own middle line is not exact there',
         scad=SCAD_CONVEX, scad_is=VOLUME, fn=(24, 48, 96)),
    A('thin', 'A strip of 1000 mm by 0.01 mm: the forks are a thousandth of a percent of the whole.',
      B(0, box(0, 0, 1000, 0.01)), rectangle(1000, 0.01),
      scad=SCAD_STRIP),
    A('tiny_step', 'A step of 0.01 mm in a side of a plate of 1000 mm: a line runs to it from far inside.',
      B(0, L((0, 0), (1000, 0), (1000, 600), (300, 600), (300, 600 - NOTCH), (0, 600 - NOTCH))),
      lambda p: dict(covered=600000 - 300 * NOTCH, largest=300, length=STEP_LENGTH, ends=5, meets=3)),
    A('far_away', 'The L far from the origin.',
      B(0, [[0, x + 9000, y - 7000] for _, x, y in ANGLE]),
      lambda p: dict(covered=2000, largest=ON_DIAGONAL, length=ANGLE_LENGTH, ends=5, meets=3)),
    # Wrong input
    Case('hole_touches', 'A hole that touches the outline in a corner: the middle falls apart there.',
         dict(rows=B(0, box(0, 0, 40, 30)) + B(1, L((10, 0), (5, 10), (15, 10)))), occt=refused_face, refused=True),
    Case('straight_back', 'A slit: two sides go into the area and come straight back on each other.',
         dict(rows=B(0, L((0, 0), (40, 0), (40, 30), (20, 30), (20, 10), (20, 30), (0, 30)))), occt=refused_face,
         refused=True),
]
