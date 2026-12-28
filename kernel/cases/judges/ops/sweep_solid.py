# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep of a body: the room that a solid passes through while it moves along a path.

A body is a list of convex parts that are joined, less a list of holes: [0, x, y, z, a, b, c] a box of a by b by c around
(x, y, z), [1, x, y, z, r, h] a cylinder along z from its foot, [2, x, y, z, r1, r2, h] a cone, [3, x, y, z, r] a ball,
[4, h, x, y, x, y, ...] a prism over a convex polygon. A path is written as for the other sweeps (`sweeps/parts.py`):
[1, a, b] a line, [2, a, m, b] an arc through three points, [3, a, b, c, d] a curve of degree 3.

OpenCascade builds the room in its own way: the body, joined with the prism or the turned room of each of its faces,
after the body is cut where a face turns from going forwards to going backwards, or with a pipe for a ball, or by hand. OpenSCAD joins the hulls of each
convex part at neighbouring places.
"""
import math

import numpy as np

from judge import Case
from occt import Refused, common, cut, done, faces, join, moved, revolve, spot
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.TopoDS import TopoDS
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                BRepBuilderAPI_MakeWire)
from OCP.GC import GC_MakeArcOfCircle
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp_Face
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipe
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder,
                             BRepPrimAPI_MakePrism, BRepPrimAPI_MakeSphere)
from OCP.BRepTools import BRepTools
from OCP.ShapeAnalysis import ShapeAnalysis
from OCP.TopAbs import TopAbs_SOLID, TopAbs_SHELL
from OCP.TopoDS import TopoDS_Shell
from OCP.BRep import BRep_Builder
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Vec

from ops.sweeps.parts import edge, three, wire
from occt import parts, polygon


def part(row):
    kind, rest = row[0], [float(x) for x in row[1:]]
    if kind == 0:
        x, y, z, a, b, c = rest
        return BRepPrimAPI_MakeBox(gp_Pnt(x - a / 2, y - b / 2, z - c / 2), a, b, c).Shape()
    if kind == 4:
        h, xy = rest[0], rest[1:]
        face = polygon([(xy[i], xy[i + 1], 0) for i in range(0, len(xy), 2)])
        return BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, h)).Shape()
    # The seam of a round face lies at +y, where no face of these cases goes forwards
    foot = gp_Ax2(gp_Pnt(*rest[:3]), gp_Dir(0, 0, 1), gp_Dir(0, 1, 0))
    if kind == 1:
        return BRepPrimAPI_MakeCylinder(foot, rest[3], rest[4]).Shape()
    if kind == 2:
        return BRepPrimAPI_MakeCone(foot, rest[3], rest[4], rest[5]).Shape()
    return BRepPrimAPI_MakeSphere(foot, rest[3]).Shape()


def body_of(p):
    made = [part(row) for row in p.body]
    body = join(made[0], *made[1:]) if len(made) > 1 else made[0]
    return cut(body, *[part(row) for row in p.holes]) if p.holes else body


def split(solids, origin, normal):
    """Every solid cut in two at a plane."""
    n = np.array(normal, dtype=float)
    n = n / np.linalg.norm(n)
    big = 1e3
    other = np.array([1.0, 0, 0]) if abs(n[0]) < 0.9 else np.array([0, 1.0, 0])
    x = np.cross(n, other)
    x = x / np.linalg.norm(x)
    y = np.cross(n, x)
    out = []
    for side in (n, -n):
        corners = [np.array(origin) + big * (a * x + b * y) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        half = BRepPrimAPI_MakePrism(polygon([tuple(c) for c in corners]), gp_Vec(*map(float, side * big))).Shape()
        for solid in solids:
            out += parts(common(solid, half), TopAbs_SOLID)
    return out


def looks(face, way):
    """Whether a face goes out of itself when it moves along `way`, anywhere on it."""
    prop = BRepGProp_Face(face)
    u0, u1, v0, v1 = BRepTools.UVBounds_s(face)
    point, normal = gp_Pnt(), gp_Vec()
    for i in range(1, 8):
        for j in range(1, 8):
            prop.Normal(u0 + (u1 - u0) * i / 8, v0 + (v1 - v0) * j / 8, point, normal)
            if normal.Magnitude() > 1e-12 and abs(normal.Normalized().Dot(gp_Vec(*way).Normalized())) > 1e-9:
                return True
    return False


def split_for_line(p, solids, way):
    flat = np.array([way[0], way[1], 0.0])
    for row in p.body + p.holes:
        if row[0] in (1, 2) and np.linalg.norm(flat) > 0:
            solids = split(solids, row[1:4], flat)
        if row[0] == 3:
            solids = split(solids, row[1:4], way)
    return solids


def circle_of(piece):
    a, m, b = (np.array(q, dtype=float) for q in three(piece[1:]))
    u, v = m - a, b - a
    w = np.cross(u, v)
    centre = a + (np.cross(w, u) * (v @ v) + np.cross(v, w) * (u @ u)) / (2 * w @ w)
    k = w / np.linalg.norm(w)
    f, e = a - centre, b - centre
    return centre, k, math.degrees(math.atan2(k @ np.cross(f, e), f @ e)) % 360


def normals(solids):
    """The normals of the flat faces."""
    out = []
    for solid in solids:
        for face in faces(solid):
            surface = BRepAdaptor_Surface(face)
            if 'Plane' in str(surface.GetType()):
                d = surface.Plane().Axis().Direction()
                out.append(np.array([d.X(), d.Y(), d.Z()]))
    return out


def by_faces(p):
    """For lines and for turns: the prisms and the turned faces, all joined."""
    start = body_of(p)
    room = [start]
    solids = parts(start, TopAbs_SOLID)
    at = np.zeros(3)
    pose = None
    for piece in p.path:
        if piece[0] == 1:
            way = np.array(piece[4:7], dtype=float) - piece[1:4]
            here = split_for_line(p, [moved(s, tuple(at)) for s in solids] if p.keeps else solids, way)
            for solid in here:
                for face in faces(solid):
                    if looks(face, way):
                        room.append(done(BRepPrimAPI_MakePrism(face, gp_Vec(*map(float, way))), 'prism'))
            if p.keeps:
                at = at + way
            else:
                solids = [moved(s, tuple(way)) for s in solids]
        elif piece[0] == 2 and not p.keeps:
            centre, axis, angle = circle_of(piece)
            here = solids
            for n in normals(here):
                across = np.cross(axis, n)
                if np.linalg.norm(across) > 1e-9:
                    here = split(here, centre, across)
            for row in p.body + p.holes:
                if row[0] == 1:
                    across = np.cross(axis, np.array(row[1:4], dtype=float) - centre)
                    if np.linalg.norm(across) > 1e-9:
                        here = split(here, centre, across)
            count = max(1, int(math.ceil(angle / 180 - 1e-9)))
            for k in range(count):
                for solid in here:
                    for face in faces(solid):
                        try:
                            turned_face = revolve(face, angle / count, tuple(centre), tuple(axis))
                        except Refused:
                            continue
                        if abs(volume(turned_face)) > 1e-9:
                            room.append(positive(turned_face))
                here = [turn(s, angle / count, axis, centre) for s in here]
                solids = [turn(s, angle / count, axis, centre) for s in solids]
        else:
            raise Refused('this way of judging knows lines and turns')
    return unite(room)


def volume(shape):
    from OCP.GProp import GProp_GProps
    from OCP.BRepGProp import BRepGProp
    g = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, g)
    return g.Mass()


def positive(shape):
    return shape if volume(shape) > 0 else shape.Reversed()


def turn(shape, angle, axis, origin):
    from occt import turned
    return turned(shape, angle, tuple(axis), tuple(origin))


def unite(room):
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse
    from OCP.TopTools import TopTools_ListOfShape
    one, rest = TopTools_ListOfShape(), TopTools_ListOfShape()
    one.Append(room[0])
    if len(room) == 1:
        return room[0]
    for shape in room[1:]:
        rest.Append(shape)
    maker = BRepAlgoAPI_Fuse()
    maker.SetArguments(one)
    maker.SetTools(rest)
    return done(maker, 'join')


def probe(path, share):
    """The direction of the first piece of a path at a share of it."""
    curve = BRepAdaptor_Curve(edge(path[0]))
    a, b = curve.FirstParameter(), curve.LastParameter()
    point, way = gp_Pnt(), gp_Vec()
    curve.D1(a + (b - a) * share, point, way)
    return np.array([way.X(), way.Y(), way.Z()])


def balls(p):
    """A ball on a path: a pipe on every piece, a ball at every end and corner."""
    row = p.body[0]
    centre, r = np.array(row[1:4], dtype=float), float(row[4])
    begin = np.array(p.path[0][1:4], dtype=float)
    room = [part(row)]
    for piece in p.path:
        spine = wire([TopoDS.Edge_s(moved(edge(piece), tuple(centre - begin)))])
        a = np.array(piece[1:4], dtype=float) + centre - begin
        way = probe([piece], 0.0)
        circle = gp_Circ(gp_Ax2(gp_Pnt(*a), gp_Dir(*way)), r)
        disc = BRepBuilderAPI_MakeFace(wire([BRepBuilderAPI_MakeEdge(circle).Edge()]), True).Face()
        room.append(positive(done(BRepOffsetAPI_MakePipe(spine, disc), 'pipe')))
        end = np.array(piece[-3:], dtype=float) + centre - begin
        room.append(BRepPrimAPI_MakeSphere(gp_Pnt(*end), r).Shape())
    return unite(room)


def corner(angle):
    """Two lines of 10 mm. The second turns away from the first by this many degrees."""
    way = math.radians(angle)
    end = (10 + 10 * math.cos(way), 10 * math.sin(way), 0)
    return [line((0, 0, 0), (10, 0, 0)), line((10, 0, 0), end)]


def around(angle):
    """A ball on such a path: two tubes with half a ball at each end. Outside of the corner a wedge of a ball fills the
    gap, and inside the tubes lie in each other up to the plane between them."""
    way = math.radians(angle)

    def known(p):
        r, both = p.body[0][4], 20
        return {'volume': math.pi * r**2 * both + r**3 * (4 * math.pi + 2 * way - 4 * math.tan(way / 2)) / 3,
                'area': 2 * math.pi * r * both + r**2 * (4 * math.pi + 2 * way - 4 * math.tan(way / 2)),
                'faces': 5, 'edges': 1}
    return known


def straight(a, b):
    return BRepBuilderAPI_MakeEdge(a, b).Edge()


def square_on_arc(p):
    """By hand: what a square of 2 passes through along a quarter circle of radius 10 is bounded by the way of its
    corner (1, 1), the way of its corner (-1, -1), and sides of the square where it starts and ends."""
    def at(x, y):
        return gp_Pnt(float(x), float(y), -1.5)

    def way(x, y):
        a, m, b = (at(x + 10 * math.cos(t) - 10, y + 10 * math.sin(t)) for t in (0, math.pi / 4, math.pi / 2))
        return a, b, lambda back: BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*((b, m, a) if back else (a, m, b)))
                                                          .Value()).Edge()
    outer, inner = way(1, 1), way(-1, -1)
    edges = [straight(at(-1, -1), at(1, -1)), straight(at(1, -1), outer[0]), outer[2](False),
             straight(outer[1], at(-11, 11)), straight(at(-11, 11), inner[1]), inner[2](True)]
    face = BRepBuilderAPI_MakeFace(wire(edges), True).Face()
    return BRepPrimAPI_MakePrism(face, gp_Vec(0, 0, 3)).Shape()


def box_on_curve(p):
    """By hand: a box whose curve in x and z rises all the way is bounded in x and z by the way of its upper left and
    of its lower right corner, and by its sides where it starts and ends."""
    def way(x, z, back):
        row = p.path[0][1:]
        poles = [(x + row[i], -1.0, z + row[i + 2]) for i in range(0, 12, 3)]
        flat = [v for q in (poles[::-1] if back else poles) for v in q]
        return edge([3, *flat]), poles[0], poles[-1]
    low, high = way(1, -1.5, False), way(-1, 1.5, True)
    at = lambda q: gp_Pnt(*map(float, q))
    end = (13.0, -1.0, 9.5)
    edges = [straight(at((-1, -1, -1.5)), at(low[1])), low[0], straight(at(low[2]), at(end)),
             straight(at(end), at(high[2])), high[0], straight(at(high[1]), at((-1, -1, -1.5)))]
    face = BRepBuilderAPI_MakeFace(wire(edges), True).Face()
    return BRepPrimAPI_MakePrism(face, gp_Vec(0, 2, 0)).Shape()


def ring_sector(p):
    """By hand: what a cylinder passes through that turns around a parallel axis is a piece of a square ring around that
    axis with a cylinder at each end."""
    x, y, z, r, h = p.body[0][1:]
    flat = polygon([(x - r, 0, z), (x + r, 0, z), (x + r, 0, z + h), (x - r, 0, z + h)])
    angle = circle_of(p.path[0])[2]
    ring = revolve(flat, angle)
    return join(ring, part(p.body[0]), turn(part(p.body[0]), angle, (0, 0, 1), (0, 0, 0)))


def nothing(p):
    """What has to be refused: a path without pieces, or a sheet in place of a solid."""
    if not p.path:
        wire([])
    face = faces(part(p.body[0]))[0]
    shell, builder = TopoDS_Shell(), BRep_Builder()
    builder.MakeShell(shell)
    builder.Add(shell, face)
    return BRepBuilderAPI_MakeSolid(shell).Solid()


# OpenSCAD: the hull of every convex part at neighbouring places

SCAD = '''
function three(l, i) = [l[i], l[i + 1], l[i + 2]];
function unit(v) = v / norm(v);
function spun(v, k, a) = v * cos(a) + cross(k, v) * sin(a) + k * (k * v) * (1 - cos(a));
function around(p) = let (a = three(p, 1), u = three(p, 4) - a, v = three(p, 7) - a, w = cross(u, v),
    c = a + (cross(w, u) * (v * v) + cross(v, w) * (u * u)) / (2 * w * w), k = unit(w), e = three(p, 7) - c, f = a - c,
    g = atan2(k * cross(f, e), f * e)) [c, k, g > 0 ? g : g + 360];
function at(p, t) = p[0] == 1 ? three(p, 1) * (1 - t) + three(p, 4) * t
    : p[0] == 2 ? let (c = around(p)) c[0] + spun(three(p, 1) - c[0], c[1], c[2] * t)
    : let (s = 1 - t) three(p, 1) * s * s * s + 3 * three(p, 4) * s * s * t + 3 * three(p, 7) * s * t * t + three(p, 10) * t * t * t;
function count(p) = p[0] == 1 ? 1 : p[0] == 2 ? ceil($fn * around(p)[2] / 360 - 0.001) : $fn;

module part(r) {
    if (r[0] == 0) translate([r[1] - r[4] / 2, r[2] - r[5] / 2, r[3] - r[6] / 2]) cube([r[4], r[5], r[6]]);
    if (r[0] == 1) translate([r[1], r[2], r[3]]) cylinder(r = r[4], h = r[5]);
    if (r[0] == 2) translate([r[1], r[2], r[3]]) cylinder(r1 = r[4], r2 = r[5], h = r[6]);
    if (r[0] == 3) translate([r[1], r[2], r[3]]) sphere(r = r[4]);
    if (r[0] == 4) linear_extrude(r[1]) polygon([for (i = [2:2:len(r) - 2]) [r[i], r[i + 1]]]);
}
'''

SHIFTED = SCAD + '''
begin = at(path[0], 0);
union() for (b = body) for (p = path, n = [count(p)]) for (i = [0:n - 1]) hull() {
    translate(at(p, i / n) - begin) part(b);
    translate(at(p, (i + 1) / n) - begin) part(b);
}
'''

# One piece: an arc turns the part around its axis. A hull of two places holds more than what lies between them when
# a face in it goes partly forwards and partly backwards, so the parts are first cut in halves at the planes of `cuts`,
# each given by its normal, through the origin
TURNED = SCAD + '''
c = around(path[0]);
n = count(path[0]);
module place(a) translate(c[0]) rotate(a = a, v = c[1]) translate(-c[0]) children();
module side(v, s) multmatrix(along(unit(v) * s)) translate([-500, -500, 0]) cube([1000, 1000, 500]);
function along(z) = let (x = unit(cross(abs(z[0]) < 0.9 ? [1, 0, 0] : [0, 1, 0], z)), y = cross(z, x))
    [[x[0], y[0], z[0], 0], [x[1], y[1], z[1], 0], [x[2], y[2], z[2], 0]];
module half(b, k) if (len(cuts) == 0) part(b);
    else if (len(cuts) == 1) intersection() { part(b); side(cuts[0], k % 2 == 0 ? 1 : -1); }
    else intersection() { part(b); side(cuts[0], k % 2 == 0 ? 1 : -1); side(cuts[1], floor(k / 2) == 0 ? 1 : -1); }
union() for (b = body) for (k = [0:pow(2, len(cuts)) - 1]) for (i = [0:n - 1]) hull() {
    place(c[2] * i / n) half(b, k);
    place(c[2] * (i + 1) / n) half(b, k);
}
'''


# A ball along a quarter of a circle: the circle turned around the axis of the arc, and a ball at each end
BENT = '''
translate([-10, 0, 0]) rotate_extrude(angle = 90) translate([10, 0]) circle(r = 2);
sphere(r = 2);
translate([-10, 10, 0]) sphere(r = 2);
'''

# A cylinder around a parallel axis: the rectangle it shows, turned, and the cylinder at both ends
AROUND = '''
rotate_extrude(angle = 240) translate([8, 0]) square([4, 5]);
translate([10, 0, 0]) cylinder(r = 2, h = 5);
rotate([0, 0, 240]) translate([10, 0, 0]) cylinder(r = 2, h = 5);
'''


def bent_pipe(p):
    """A ball along a curve that bends less tightly than it: a disc times the length of the curve, and a ball."""
    q = np.array(SPLINE[1:], dtype=float).reshape(4, 3)

    def speed(t):
        return np.linalg.norm(3 * ((1 - t) ** 2 * (q[1] - q[0]) + 2 * (1 - t) * t * (q[2] - q[1]) + t ** 2 * (q[3] - q[2])))
    n = 2000
    length = sum((1 if i in (0, n) else 4 if i % 2 else 2) * speed(i / n) for i in range(n + 1)) / (3 * n)
    return {'volume': math.pi * 4 * length + 32 * math.pi / 3, 'faces': 3}


def case(name, why, body, path, occt, keeps=True, holes=(), scad=None, cuts=(), **more):
    scad = scad or (SHIFTED if keeps else TURNED)
    given = dict(body=body, path=path, keeps=int(keeps))
    given['holes'] = list(holes)
    if not keeps:
        given['cuts'] = list(cuts)
    return Case(name, why, given, occt=occt, scad=None if more.get('refused') or more.get('no_scad') else scad,
                **more)


def line(a, b):
    return [1, *a, *b]


def arc(centre, radius, start, end, x=(1, 0, 0), y=(0, 1, 0)):
    """An arc around `centre` from one angle to another, in degrees, in the plane of x and y."""
    def at(a):
        a = math.radians(a)
        return [float(c + radius * (math.cos(a) * u + math.sin(a) * v)) for c, u, v in zip(centre, x, y)]
    return [2, *at(start), *at((start + end) / 2), *at(end)]


O = (0, 0, 0)
CUBE = [0, 0, 0, 0, 4, 6, 8]
BAR = [0, 0, 0, 0, 2, 2, 3]
FAR = [0, 10000, -10000, 5000, 2, 2, 2]
BALL = [3, 0, 0, 0, 2]
PLATE = [0, 0, 0, 2, 20, 20, 4]
HOLE = [1, 0, 0, -1, 5, 6]
ELL = [[0, 5, 2, 1.5, 10, 4, 3], [0, 2, 5, 1.5, 4, 10, 3]]

# The plate with a hole, as facets in the plane: every side of it swept, then pushed up
HOLED = '''
n = $fn;
outer = [[-10, -10], [10, -10], [10, 10], [-10, 10]];
inner = [for (i = [0:n - 1]) 5 * [cos(360 * i / n), sin(360 * i / n)]];
d = [path[0][4] - path[0][1], path[0][5] - path[0][2]];
linear_extrude(4) union() {
    difference() { polygon(outer); polygon(inner); }
    for (i = [0:n - 1]) let (a = inner[i], b = inner[(i + 1) % n]) polygon([a, b, b + d, a + d]);
    for (i = [0:3]) let (a = outer[i], b = outer[(i + 1) % 4]) polygon([a, b, b + d, a + d]);
}
'''

SPLINE = [3, 0, 0, 0, 5, 0, 0, 5, 0, 8, 12, 0, 8]

CASES = [
    case('box_along', 'A box along one of its edges: it only gets longer, six faces.', [CUBE], [line(O, (0, 0, 10))],
         by_faces, formula=lambda p: {'volume': 4 * 6 * 18, 'faces': 6, 'edges': 12, 'bodies': 1}),
    case('box_aslant', 'A box aslant: three faces go forwards, the room has twelve faces.', [CUBE],
         [line(O, (3, -4, 5))], by_faces,
         formula=lambda p: {'volume': 192 + 48 * 3 + 32 * 4 + 24 * 5, 'faces': 12, 'bodies': 1}),
    case('box_far', 'The same ten kilometres away: lengths are small beside the places.', [FAR],
         [line((10000, 0, 0), (10003, 4, 5))], by_faces, formula=lambda p: {'volume': 8 + 4 * 12}),
    case('tiny_step', 'A large box moved by a thousandth: slivers of prisms beside large faces.',
         [[0, 0, 0, 0, 100, 100, 100]], [line(O, (0.001, 0.0005, 0))], by_faces,
         formula=lambda p: {'volume': 1e6 + 1e4 * 0.0015}),
    case('ell_aslant', 'A concave body in its plane: the two sides at the inner corner sweep away from each other.',
         ELL, [line(O, (2, 3, 0))], by_faces, formula=lambda p: {'volume': 3 * (64 + 50)}),
    case('ell_overlap', 'A concave body moved so that one arm sweeps over the notch.', ELL, [line(O, (-9, 2, 1))],
         by_faces),
    case('wedge_aslant', 'A prism with a slanted side, moved out of all of its planes.',
         [[4, 5, 0, 0, 8, 0, 2, 6]], [line(O, (3, 2, 4))], by_faces),
    case('plate_hole_across', 'A plate with a round hole, moved across the hole: what stays open is a lens.', [PLATE],
         [line(O, (6, 0, 0))], by_faces, holes=[HOLE], scad=HOLED,
         formula=lambda p: {'volume': 4 * (520 - (50 * math.asin(0.8) - 24)), 'bodies': 1}),
    case('plate_hole_closes', 'The same moved so far that nothing stays open: a plain box.', [PLATE],
         [line(O, (12, 0, 0))], by_faces, holes=[HOLE], scad=HOLED,
         formula=lambda p: {'volume': 4 * 32 * 20, 'faces': 6}),
    case('cylinder_along', 'A cylinder along its axis: a longer cylinder.', [[1, 0, 0, 0, 3, 5]],
         [line(O, (0, 0, 4))], by_faces, formula=lambda p: {'volume': math.pi * 81, 'faces': 3, 'edges': 2}),
    case('cylinder_across', 'A cylinder across its axis: two halves and the box between them.', [[1, 0, 0, 0, 3, 5]],
         [line(O, (10, 0, 0))], by_faces, formula=lambda p: {'volume': math.pi * 45 + 300}),
    case('cylinder_aslant', 'A cylinder aslant: the wall of each end is a slanted cylinder, a spline surface.',
         [[1, 0, 0, 0, 3, 5]], [line(O, (10, 0, 4))], by_faces,
         formula=lambda p: {'volume': math.pi * 81 + 300, 'area': 397.4171238648}, wider={'area': 5e-5},
         wider_why='the area by hand is 397.417124; OpenSCAD agrees with it and OpenCascade, whose walls are splines here, '
         'is 0.008 above'),
    case('cone_along', 'A truncated cone along its axis: the foot sweeps a cylinder around it.',
         [[2, 0, 0, 0, 4, 2, 6]], [line(O, (0, 0, 5))], by_faces,
         formula=lambda p: {'volume': math.pi * (56 + 80)}),
    case('cone_across', 'A cone with its tip, across its axis: the walls are planes and halves of the cone.',
         [[2, 0, 0, 0, 3, 0, 4]], [line(O, (5, 0, 0))], by_faces,
         formula=lambda p: {'volume': math.pi * 12 + 60}),
    case('ball_line', 'A ball along a line: a cylinder with round ends.', [BALL], [line(O, (3, 4, 12))], balls, fn=(24, 48, 96),
         formula=lambda p: {'volume': math.pi * 4 * 13 + 32 * math.pi / 3, 'faces': 3}),
    case('ball_arc', 'A ball along an arc: a piece of a ring with round ends.', [BALL],
         [arc((-10, 0, 0), 10, 0, 90)], balls, scad=BENT,
         formula=lambda p: {'volume': math.pi * 4 * 5 * math.pi + 32 * math.pi / 3}),
    case('ball_corner', 'A ball around a corner of the path: the outer side of the corner is round.', [BALL],
         [line(O, (10, 0, 0)), line((10, 0, 0), (10, 10, 0))], balls, fn=(24, 48, 96)),
    case('ball_corner_30', 'A ball around a flat corner: at both ends of the inner edge the two tubes touch.', [BALL],
         corner(30), balls, fn=(24, 48, 96), formula=around(30)),
    case('ball_corner_45', 'The same around a corner of 45 degrees.', [BALL], corner(45), balls, fn=(24, 48, 96),
         formula=around(45)),
    case('ball_spline', 'A ball along a curve of degree 3.', [BALL], [SPLINE], balls,
         no_scad='hulls of balls with enough facets along a curve take longer than an hour', formula=bent_pipe),
    case('box_two_lines', 'A box on two lines with a corner, keeping its direction.', [BAR],
         [line(O, (10, 0, 0)), line((10, 0, 0), (10, 7, 3))], by_faces),
    case('box_returns', 'A box that goes and comes back part of the way.', [BAR],
         [line(O, (7, 0, 0)), line((7, 0, 0), (3, 0, 0))], by_faces, formula=lambda p: {'volume': 6 * 9, 'faces': 6}),
    case('box_arc_kept', 'A box along a quarter circle, keeping its direction: its walls are translated arcs.', [BAR],
         [arc((0, 0, 0), 10, 0, 90)], square_on_arc, formula=lambda p: {'volume': 3 * 44, 'bodies': 1}),
    case('box_spline_kept', 'A box along a curve in x and z that rises all the way, keeping its direction.', [BAR],
         [SPLINE], box_on_curve, formula=lambda p: {'volume': 2 * (2 * 3 + 2 * 8 + 3 * 12), 'bodies': 1}),
    case('box_turns', 'A box that turns with an arc: the outer corners go on a circle beyond the outer side.',
         [[0, 10, 0, 0, 2, 2, 3]], [arc((0, 0, 0), 10, 0, 112.5)], by_faces, keeps=False, cuts=[[0, 1, 0]], fn=(96, 192, 384),
         formula=lambda p: {'volume': 3 * (4 + math.radians(112.5) * 41 / 2 + 122 * math.atan(1 / 11) - 11)}),
    case('box_turns_on_axis', 'A box around the axis of the turn: what it passes through is a disc.', [BAR],
         [arc((0, 0, 0), 7, 0, 135)], by_faces, keeps=False, cuts=[[1, 0, 0], [0, 1, 0]], exact=True,
         formula=lambda p: {'volume': 6 * math.pi, 'faces': 3}),
    case('cylinder_turns', 'A cylinder around a parallel axis, most of a turn.', [[1, 10, 0, 0, 2, 5]],
         [arc((0, 0, 0), 10, 0, 240)], ring_sector, keeps=False, scad=AROUND,
         formula=lambda p: {'volume': 5 * (math.pi * 4 + 40 * math.radians(240))}),
    case('no_path', 'A path without pieces.', [BAR], [], nothing, refused=True),
    case('sheet_body', 'A face in place of a solid.', [BAR], [line(O, (1, 0, 0))], nothing, refused=True),
]
