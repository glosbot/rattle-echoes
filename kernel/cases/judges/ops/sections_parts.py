# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bodies, curves and measures that the cases `sections_*` share; no cases of its own.

A body is a list of parts, each a row of numbers that begins with its kind. The first part is the body; each further one is
joined to what is there, or cut away from it when its kind is negative. Everything in millimetres:

1 box: size, corner. 2 cylinder or cone: radius below, radius above, height, middle of the bottom, axis. 3 ball: radius,
middle. 4 ring: large radius, small radius, middle, axis. 5 cylinder over an ellipse: half axes along x and y, height, middle
of the bottom. 6 prism along z: height, z of the bottom, corners x y. 7 the same with a border of one Bezier curve and the
line that closes it. 8 turned around the z axis: the radius of a
bore, then a Bezier curve of points (distance, height), closed towards the bore.

A curve is a row too: 1 line: both ends. 2 arc: radius, middle, axis, direction of angle 0, both angles in degrees.
3 Bezier curve: its points.
"""
from math import radians

import numpy as np
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire
from OCP.Bnd import Bnd_Box
from OCP.BRepBndLib import BRepBndLib
from OCP.Geom import Geom_BezierCurve
from OCP.GeomAPI import GeomAPI_Interpolate, GeomAPI_ProjectPointOnSurf
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Line
from OCP.GeomLProp import GeomLProp_SLProps
from OCP.HLRAlgo import HLRAlgo_Projector
from OCP.HLRBRep import HLRBRep_Algo, HLRBRep_HLRToShape, HLRBRep_OutLine
from OCP.gp import gp_Ax2, gp_Ax3, gp_Circ, gp_Dir, gp_Elips, gp_Pnt, gp_Trsf, gp_Vec
from OCP.TColgp import TColgp_Array1OfPnt, TColgp_HArray1OfPnt
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_WIRE
from OCP.TopExp import TopExp, TopExp_Explorer
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape
from OCP.BRep import BRep_Tool

import occt

CASES = []


def bezier(points):
    poles = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        poles.SetValue(i + 1, occt.spot(p))
    return Geom_BezierCurve(poles)


def edge(curve, *ends):
    return BRepBuilderAPI_MakeEdge(curve, *ends).Edge()


def face(*edges):
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def pairs(numbers, n):
    return [list(numbers[i:i + n]) for i in range(0, len(numbers), n)]


def part(row):
    kind, a = abs(row[0]), list(map(float, row[1:]))
    if kind == 1:
        return occt.box(a[:3], a[3:6])
    if kind == 2:
        r, s, h, at, up = a[0], a[1], a[2], a[3:6], a[6:9]
        return occt.cylinder(r, h, at, up) if r == s else occt.cone(r, s, h, at, up)
    if kind == 3:
        return occt.sphere(a[0], a[1:4])
    if kind == 4:
        return occt.torus(a[0], a[1], a[2:5], a[5:8])
    if kind == 5:
        along = (1, 0, 0) if a[0] >= a[1] else (0, 1, 0)
        oval = gp_Elips(occt.frame(a[3:6], (0, 0, 1), along), max(a[:2]), min(a[:2]))
        return occt.extrude(face(edge(oval)), a[2])
    if kind == 6:
        return occt.extrude(occt.polygon([(*p, a[1]) for p in pairs(a[2:], 2)]), a[0])
    if kind == 7:
        points = [(*p, a[1]) for p in pairs(a[2:], 2)]
        return occt.extrude(face(edge(bezier(points)), occt.line(points[-1], points[0])), a[0])
    points = [(x, 0, z) for x, z in pairs(a[1:], 2)]
    first, last = (a[0], 0, points[0][2]), (a[0], 0, points[-1][2])
    sides = [edge(bezier(points))]
    corners = [points[-1], last, first, points[0]]
    sides += [occt.line(a, b) for a, b in zip(corners, corners[1:]) if a != b]
    return occt.revolve(face(*sides))


def body(rows):
    whole = part(rows[0])
    for row in rows[1:]:
        whole = (occt.cut if row[0] < 0 else occt.join)(whole, part(row))
    return whole


def curve(row):
    a = list(map(float, row[1:]))
    if row[0] == 1:
        return occt.line(a[:3], a[3:6])
    if row[0] == 2:
        round_ = gp_Circ(occt.frame(a[1:4], a[4:7], a[7:10]), a[0])
        full = abs(a[11] - a[10]) == 360
        return edge(round_) if full else edge(round_, radians(a[10]), radians(a[11]))
    return edge(bezier(pairs(a, 3)))


def wire(rows):
    maker = BRepBuilderAPI_MakeWire()
    for row in rows:
        maker.Add(curve(row))
    return maker.Wire()


def lines(shape):
    """The edges of a shape, each once."""
    return [e for e in occt.parts(shape, TopAbs_EDGE) if not BRep_Tool.Degenerated_s(e)]


def real(shape):
    """The edges between two faces. The seam of a round face has only one."""
    faces_ = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, faces_)
    return [e for e in lines(shape) if faces_.FindFromKey(e).Extent() > 1]


def sampled(at, start, end, count=2000):
    """Length, moment and box of a curve that is known point by point: Gauss on pieces of its speed."""
    x, w = np.polynomial.legendre.leggauss(8)
    t = np.linspace(start, end, count // 8 + 1)
    half = np.diff(t) / 2
    places = (t[:-1, None] + half[:, None] * (x + 1)).ravel()
    found = np.array([at(p) for p in places])
    points, speed = found[:, 0], np.linalg.norm(found[:, 1], axis=1)
    weight = (half[:, None] * w).ravel() * speed
    return weight.sum(), (points * weight[:, None]).sum(axis=0)


def measured(shape, gap=1e-4):
    """Length, centre, box, and how many chains."""
    own = lines(shape)
    if not own:
        return occt.compound([])
    length, moment = 0.0, np.zeros(3)
    limits, ends = Bnd_Box(), []
    for e in own:
        curve_ = BRepAdaptor_Curve(e)

        def at(t, curve_=curve_):
            p, v = gp_Pnt(), gp_Vec()
            curve_.D1(t, p, v)
            return (p.X(), p.Y(), p.Z()), (v.X(), v.Y(), v.Z())
        size, about = sampled(at, curve_.FirstParameter(), curve_.LastParameter())
        length, moment = length + size, moment + about
        ends.append([at(t)[0] for t in (curve_.FirstParameter(), curve_.LastParameter())])
        BRepBndLib.AddOptimal_s(e, limits, False, False)
    limits.SetGap(0.0)
    return {'length': length, 'centre': (moment / length).tolist(), 'box': list(limits.Get()),
            'chains': chains(ends, gap)}


def chains(ends, gap):
    """How many sets of curves there are that hang together at their ends."""
    groups = []
    for own in ends:
        met = [g for g in groups if any(np.linalg.norm(np.subtract(p, q)) <= gap for p in g for q in own)]
        groups = [g for g in groups if not any(g is m for m in met)] + [sum(met, list(own))]
    return len(groups)


class Contour:
    """Places where a look only touches the faces of a body, on the surfaces of OpenCascade."""

    def __init__(self, shape, look, eye):
        self.look, self.eye = np.array(look, dtype=float) / np.linalg.norm(look), eye
        self.faces = [BRep_Tool.Surface_s(f) for f in occt.parts(shape, TopAbs_FACE)]

    def side(self, surface, u, v):
        local = GeomLProp_SLProps(surface, u, v, 1, 1e-12)
        q, n = local.Value(), local.Normal()
        q, n = np.array([q.X(), q.Y(), q.Z()]), np.array([n.X(), n.Y(), n.Z()])
        way = self.look if self.eye is None else (q - self.eye) / np.linalg.norm(q - self.eye)
        return q, float(n @ way)

    def settled(self, surface, p, along):
        """The place of the contour in the plane through p square to `along`."""
        found = GeomAPI_ProjectPointOnSurf(gp_Pnt(*map(float, p)), surface)
        u, v = found.LowerDistanceParameters()

        def off(u, v):
            q, turn = self.side(surface, u, v)
            return q, np.array([turn, float((q - p) @ along)])
        h = 1e-6
        for _ in range(20):
            q, value = off(u, v)
            if abs(value).max() < 1e-13:
                break
            du, dv = (off(u + h, v)[1] - off(u - h, v)[1]) / 2 / h, (off(u, v + h)[1] - off(u, v - h)[1]) / 2 / h
            step = np.linalg.lstsq(np.stack([du, dv], axis=1), -value, rcond=None)[0]
            u, v = u + step[0], v + step[1]
            if abs(step).max() < 1e-14:
                break
        return off(u, v)[0]


def outlines(shape, look, eye=None, count=240):
    """The curves where a look only touches round faces: the outlines of the removal of hidden lines, seen and hidden,
    without the edges of the body among them. On a ring and on free faces these lie up to some 0.001 mm beside the true
    curve; there many of their places are moved to where the normal is square to the look."""
    way = np.array(look, dtype=float) / np.linalg.norm(look)
    # It looks from a point only when the plane of the picture goes through the origin
    shift = np.zeros(3) if eye is None else np.array(eye, dtype=float) + way * FOCUS
    place = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(*(-way)))
    search = HLRBRep_Algo()
    search.Add(occt.moved(shape, -shift))
    search.Projector(HLRAlgo_Projector(place) if eye is None else HLRAlgo_Projector(place, FOCUS))
    search.Update()
    search.Hide()
    found, kept = HLRBRep_HLRToShape(search), []
    edges_, contour = occt.compound(lines(shape)), Contour(shape, look, eye)
    for seen in (True, False):
        some = found.CompoundOfEdges(HLRBRep_OutLine, seen, True)
        if some is None or some.IsNull():
            continue
        for e in lines(occt.moved(some, shift)):
            curve_ = BRepAdaptor_Curve(e)
            t = np.linspace(curve_.FirstParameter(), curve_.LastParameter(), count + 1)
            middle = curve_.Value(t[count // 2 + 1])
            if is_edge(edges_, middle, contour):
                continue
            if curve_.GetType() in (GeomAbs_Line, GeomAbs_Circle):
                kept.append(e)
                continue
            surface = min(contour.faces, key=lambda s: GeomAPI_ProjectPointOnSurf(middle, s).LowerDistance())
            places = []
            for x in t:
                p, v = gp_Pnt(), gp_Vec()
                curve_.D1(float(x), p, v)
                v = np.array([v.X(), v.Y(), v.Z()])
                places.append(contour.settled(surface, np.array([p.X(), p.Y(), p.Z()]), v / np.linalg.norm(v)))
            kept.append(through(places))
    return occt.compound(kept)


def is_edge(edges_, p, contour):
    """Whether a place lies on a real edge of the body; a seam of a round face is none."""
    if occt.distance(BRepBuilderAPI_MakeVertex(p).Vertex(), edges_) > 1e-5:
        return False
    at = [s for s in contour.faces if GeomAPI_ProjectPointOnSurf(p, s).NbPoints()
          and GeomAPI_ProjectPointOnSurf(p, s).LowerDistance() < 1e-5]
    return len(at) > 1


def through(places):
    """A smooth curve through many places, closed where the last one is the first."""
    places = [np.array(p, dtype=float) for p in places]
    closed = np.linalg.norm(places[0] - places[-1]) < 1e-3
    if closed:
        places = places[:-1]
    points = TColgp_HArray1OfPnt(1, len(places))
    for i, p in enumerate(places):
        points.SetValue(i + 1, gp_Pnt(*map(float, p)))
    maker = GeomAPI_Interpolate(points, closed, 1e-9)
    maker.Perform()
    return edge(maker.Curve())


FOCUS = 50.0
EMPTY = 'its projection() ends in an error where nothing is cut'
SCAD = '''
function bez(p, t) = len(p) == 1 ? p[0] : bez([for (i = [0:len(p) - 2]) p[i] * (1 - t) + p[i + 1] * t], t);
function from(a, i, n) = [for (k = [i:n:len(a) - 1]) [for (j = [0:n - 1]) a[k + j]]];
function unit(v) = v / norm(v);
module on(at, up) {
    u = unit(up); s = norm([u[0], u[1]]);
    translate(at) rotate([0, 0, atan2(u[1], u[0])]) rotate([0, atan2(s, u[2]), 0]) children();
}
module part(a) {
    k = abs(a[0]);
    if (k == 1) translate([a[4], a[5], a[6]]) cube([a[1], a[2], a[3]]);
    if (k == 2) on([a[4], a[5], a[6]], [a[7], a[8], a[9]]) cylinder(r1 = a[1], r2 = a[2], h = a[3]);
    if (k == 3) translate([a[2], a[3], a[4]]) rotate_extrude() intersection() {
        circle(r = a[1]); translate([0, -a[1]]) square([a[1], 2 * a[1]]); }
    if (k == 4) on([a[3], a[4], a[5]], [a[6], a[7], a[8]]) rotate_extrude() translate([a[1], 0]) circle(r = a[2]);
    if (k == 5) translate([a[4], a[5], a[6]]) linear_extrude(a[3]) scale([a[1], a[2]]) circle(r = 1);
    if (k == 6) translate([0, 0, a[2]]) linear_extrude(a[1]) polygon(from(a, 3, 2));
    if (k == 7) translate([0, 0, a[2]]) linear_extrude(a[1])
        polygon([for (i = [0:$fn]) bez(from(a, 3, 2), i / $fn)]);
    if (k == 8) rotate_extrude() polygon(concat([[a[1], a[3]]],
        [for (i = [0:$fn]) bez(from(a, 2, 2), i / $fn)], [[a[1], a[len(a) - 1]]]));
}
module made(rows) { first(rows, len(rows) - 1); }
module first(rows, n) {
    if (n == 0) part(rows[0]);
    else if (rows[n][0] > 0) { first(rows, n - 1); part(rows[n]); }
    else difference() { first(rows, n - 1); part(rows[n]); }
}
// What lies at `origin` and looks along `up` comes to the plane z = 0; `along` becomes x.
module into(origin, up, along) {
    z = unit(up); x = unit(along - z * (along * z)); y = cross(z, x);
    multmatrix([[x[0], x[1], x[2], -x * origin], [y[0], y[1], y[2], -y * origin], [z[0], z[1], z[2], -z * origin]])
        children();
}
'''


def wires(face_):
    found, search = [], TopExp_Explorer(face_, TopAbs_WIRE)
    while search.More():
        found.append(search.Current())
        search.Next()
    return found


def sheets(shape):
    """Flat areas in the plane z = 0: area, length of the borders, centre, box, how many areas and how many holes."""
    own = occt.parts(occt.merged(shape), TopAbs_FACE)
    if not own:
        return occt.compound([])
    size, limits = occt.surface_of(occt.compound(own)), Bnd_Box()
    border = 0.0
    for f in own:
        BRepBndLib.AddOptimal_s(f, limits, False, False)
        border += sum(measured(w)['length'] for w in wires(f))
    limits.SetGap(0.0)
    x0, y0, _, x1, y1, _ = limits.Get()
    at = occt.centre_of(size)
    return {'area': size.Mass(), 'border': border, 'centre': [at[0], at[1], 0], 'box': [x0, y0, 0, x1, y1, 0],
            'areas': len(own), 'holes': sum(len(wires(f)) - 1 for f in own)}


def plate(m):
    """The same of a plate 1 mm high that OpenSCAD made of flat areas."""
    x0, y0, _, x1, y1, _ = m.box
    return {**faceted(m), 'box': [x0, y0, 0, x1, y1, 0]}


def faceted(m):
    """The same for round bodies. Where the corners of the facets lie changes with their number, and how far they reach
    changes in jumps, so the box says nothing."""
    return {'area': m.volume, 'border': m.area - 2 * m.volume, 'centre': [m.centre[0], m.centre[1], 0]}


def size(m):
    """Only the area, where a plane leaves the facets in the middle of one and their border jumps too."""
    return {'area': m.volume}


def flat(shape, origin, up, along):
    """Moves what lies at a place to the plane z = 0."""
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(occt.frame(origin, up, along)))
    return occt.placed(shape, change)


def upright(up):
    """Some direction square to `up`, the same here and in our test."""
    up = np.array(up, dtype=float) / np.linalg.norm(up)
    other = np.eye(3)[int(np.argmin(abs(up)))]
    return np.cross(other, up)
