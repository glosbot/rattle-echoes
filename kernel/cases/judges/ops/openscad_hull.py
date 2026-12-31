# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Convex hull of bodies and points: flat-faced ones exact, round ones with exact round faces.

A shape is a row of `parts`: [0, x, y, z, r] a ball, [1, x, y, z, X, Y, Z, r, R] a cylinder or cone from one end to the
other, [2, x, y, z, dx, dy, dz, angle] a box turned around the vertical through its corner, [3, x, y, z, R, r] a ring
flat on the xy plane, [4, x, y, z, ...] points, [5, z0, z1, x, y, ...] a prism over a polygon, [6, x, y, z, r] the upper
half of a ball, [7, x, y, z, dx, dy, dz, w] a box with a square hole of the side w through it.

OpenCascade has no hull: each body is built from planes through known corners, turned profiles, fillets, an offset,
and tangent planes, cones and caps worked out here.
"""
import math
from math import atan2, cos, pi, sin, sqrt

from judge import Case
from occt import Refused, box, cut, join, merged, moved, revolve, sphere, spot
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
from OCP.BRepOffset import BRepOffset_Mode
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape, BRepOffsetAPI_ThruSections
from OCP.BRepPrimAPI import BRepPrimAPI_MakeHalfSpace
from OCP.GC import GC_MakeArcOfCircle
from OCP.GeomAbs import GeomAbs_Sphere, GeomAbs_JoinType
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pln, gp_Pnt
from OCP.ShapeFix import ShapeFix_Solid
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS


# Small vectors.

def add(a, b):
    return tuple(x + y for x, y in zip(a, b))


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def times(a, s):
    return tuple(x * s for x in a)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    return times(a, 1 / sqrt(dot(a, a)))


def pnt(p):
    return gp_Pnt(*p)


# Faces to a solid.

def face_of(points):
    wire = BRepBuilderAPI_MakeWire()
    for a, b in zip(points, points[1:] + points[:1]):
        wire.Add(BRepBuilderAPI_MakeEdge(pnt(a), pnt(b)).Edge())
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def solid_of(faces):
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sewing.Add(f)
    sewing.Perform()
    shells = TopExp_Explorer(sewing.SewedShape(), TopAbs_SHELL)
    if not shells.More():
        raise Refused('the faces do not close')
    fix = ShapeFix_Solid()
    return merged(fix.SolidFromShell(TopoDS.Shell_s(shells.Current())))


def planes_of(points):
    """The hull of points: every plane through three of them that has all on one side, and the polygon in it."""
    points = list(dict.fromkeys(tuple(float(x) for x in p) for p in points))
    size = max([1.0] + [abs(x) for p in points for x in sub(p, points[0])]) if points else 1.0
    least = 1e-9 * size
    faces = {}
    count = len(points)
    for i in range(count):
        for j in range(i + 1, count):
            for k in range(j + 1, count):
                n = cross(sub(points[j], points[i]), sub(points[k], points[i]))
                if dot(n, n) < (least * size) ** 2:
                    continue
                n = unit(n)
                side = [dot(sub(p, points[i]), n) for p in points]
                if max(side) > least and min(side) < -least:
                    continue
                if max(side) > least:
                    n, side = times(n, -1), [-s for s in side]
                if min(side) > -least:
                    continue        # all in one plane
                on = frozenset(m for m, s in enumerate(side) if abs(s) <= least)
                faces[on] = n
    if len(faces) < 4:
        raise Refused('no volume: the points lie in one plane')
    out = []
    for on, n in faces.items():
        at = points[min(on)]
        u = unit(cross(n, (1, 0, 0) if abs(n[0]) < 0.9 else (0, 1, 0)))
        v = cross(n, u)
        flat = sorted(((dot(sub(points[m], at), u), dot(sub(points[m], at), v), m) for m in on))

        def half(order):
            chain = []
            for p in order:
                while len(chain) > 1 and ((chain[-1][0] - chain[-2][0]) * (p[1] - chain[-2][1])
                                          - (chain[-1][1] - chain[-2][1]) * (p[0] - chain[-2][0])) <= least * size:
                    chain.pop()
                chain.append(p)
            return chain[:-1]
        out.append(face_of([points[p[2]] for p in half(flat) + half(flat[::-1])]))
    return solid_of(out)


def box_corners(row):
    _, x, y, z, dx, dy, dz, angle = row
    c, s = cos(math.radians(angle)), sin(math.radians(angle))
    return [(x + c * a - s * b, y + s * a + c * b, z + h) for a in (0, dx) for b in (0, dy) for h in (0, dz)]


def corners_of(row):
    kind = row[0]
    if kind == 2:
        return box_corners(row)
    if kind == 4:
        return [tuple(row[i:i + 3]) for i in range(1, len(row), 3)]
    if kind == 5:
        z0, z1 = row[1], row[2]
        return [(row[i], row[i + 1], z) for i in range(3, len(row), 2) for z in (z0, z1)]
    if kind == 7:
        _, x, y, z, dx, dy, dz, _ = row
        return box_corners([2, x, y, z, dx, dy, dz, 0])
    raise ValueError('not a flat part: %r' % (row,))


def flat(p):
    return planes_of([c for row in p.parts for c in corners_of(row)])


# Turned profiles.

def profile(steps):
    """Turns a profile in the half plane x >= 0 of xz around z: ('line', a, b) and ('arc', a, middle, b)."""
    wire = BRepBuilderAPI_MakeWire()
    for step in steps:
        ends = [pnt((q[0], 0, q[1])) for q in step[1:]]
        if step[0] == 'line':
            wire.Add(BRepBuilderAPI_MakeEdge(*ends).Edge())
        else:
            wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*ends).Value()).Edge())
    return revolve(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())


def two_balls_of(r, s, d):
    """Balls of the radii r at the origin and s at the height d: two caps and the cone that touches both."""
    lean = math.asin((r - s) / d)
    a, b = (r * cos(lean), r * sin(lean)), (s * cos(lean), d + s * sin(lean))
    half = (lean - pi / 2) / 2
    other = (pi / 2 + lean) / 2
    return profile([('arc', (0, -r), (r * cos(half), r * sin(half)), a), ('line', a, b),
                    ('arc', b, (s * cos(other), d + s * sin(other)), (0, d + s)), ('line', (0, d + s), (0, -r))])


def two_balls(p):
    (_, x, y, z, r), (_, u, v, w, s) = p.parts[0], p.parts[1]
    d = math.dist((x, y, z), (u, v, w))
    body = two_balls_of(r, s, d)
    way = unit(sub((u, v, w), (x, y, z)))
    axis = cross((0, 0, 1), way)
    if dot(axis, axis) > 1e-20:
        from occt import turned
        body = turned(body, math.degrees(math.acos(max(-1, min(1, way[2])))), unit(axis))
    return moved(body, (x, y, z))


# Tangent planes, cones and caps on a square top.

def arc_of(centre, normal, radius, a, b):
    """The shorter arc from a to b on a circle."""
    mid = add(centre, times(unit(sub(times(add(a, b), 0.5), centre)), radius))
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(pnt(a), pnt(mid), pnt(b)).Value()).Edge()


def cone_face(tip, edge):
    loft = BRepOffsetAPI_ThruSections(False, True)
    loft.AddVertex(BRepBuilderAPI_MakeVertex(pnt(tip)).Vertex())
    loft.AddWire(BRepBuilderAPI_MakeWire(edge).Wire())
    loft.CheckCompatibility(False)
    loft.Build()
    return loft.Shape()


def flat_sides(x, y, z, a):
    """The square of the side a with its middle at (x, y, z), and the bottom and four sides of the box of height z."""
    h = a / 2
    top = [(x - h, y - h, z), (x + h, y - h, z), (x + h, y + h, z), (x - h, y + h, z)]
    low = [(q[0], q[1], 0.0) for q in top]
    faces = [face_of(low[::-1])]
    faces += [face_of([low[i], low[(i + 1) % 4], top[(i + 1) % 4], top[i]]) for i in range(4)]
    return top, faces


def box_and_ball(p):
    """A box from z = 0 to its top, and a ball above the top, inside its outline."""
    (_, x0, y0, _, dx, _, dz, _), (_, x, y, z, r) = p.parts
    top, faces = flat_sides(x0 + dx / 2, y0 + dx / 2, dz, dx)
    ball = (x, y, z)
    touch = []
    for i in range(4):
        a, b = top[i], top[(i + 1) % 4]
        along = unit(sub(b, a))
        w = sub(ball, a)
        w = sub(w, times(along, dot(w, along)))
        far = sqrt(dot(w, w))
        e1 = times(w, 1 / far)
        e2 = cross(along, e1)
        if dot(e2, sub((x0 + dx / 2, y0 + dx / 2, dz), a)) > 0:
            e2 = times(e2, -1)
        c = -r / far
        n = add(times(e1, c), times(e2, sqrt(1 - c * c)))
        t = add(ball, times(n, r))
        touch.append(t)
        faces.append(face_of([a, b, t]))
    circles = []
    for i in range(4):
        tip = top[i]
        w = sub(tip, ball)
        far2 = dot(w, w)
        centre = add(ball, times(w, r * r / far2))
        radius = r * sqrt(1 - r * r / far2)
        normal = unit(w)
        circles.append((centre, normal))
        edge = arc_of(centre, normal, radius, touch[(i + 3) % 4], touch[i])
        faces.append(cone_face(tip, edge))
    cap = sphere(r, ball)
    for centre, normal in circles:
        outside = pnt(add(centre, times(normal, r)))
        plane = BRepBuilderAPI_MakeFace(gp_Pln(pnt(centre), gp_Dir(*normal))).Face()
        half = BRepPrimAPI_MakeHalfSpace(plane, outside).Solid()
        cap = cut(cap, half)
    found = TopExp_Explorer(cap, TopAbs_FACE)
    while found.More():
        face = TopoDS.Face_s(found.Current())
        if BRepAdaptor_Surface(face).GetType() == GeomAbs_Sphere:
            faces.append(face)
        found.Next()
    return solid_of(faces)


def box_and_disc(p):
    """A box from z = 0, and a cylinder standing in the middle of its top."""
    (_, x0, y0, _, dx, _, dz, _), (_, x, y, _, _, _, high, r, _) = p.parts
    top, faces = flat_sides(x0 + dx / 2, y0 + dx / 2, dz, dx)
    out = [(0, -1), (1, 0), (0, 1), (-1, 0)]
    touch = [(x + r * u, y + r * v, high) for u, v in out]
    for i in range(4):
        faces.append(face_of([top[i], top[(i + 1) % 4], touch[i]]))
    edges = []
    for i in range(4):
        edge = arc_of((x, y, high), (0, 0, 1), r, touch[(i + 3) % 4], touch[i])
        edges.append(edge)
        faces.append(cone_face(top[i], edge))
    wire = BRepBuilderAPI_MakeWire()
    for e in edges:
        wire.Add(e)
    faces.append(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face())
    return solid_of(faces)


# Others.

def two_cylinders(p):
    """Two upright cylinders of one height: the belt around two wheels, pushed up."""
    (_, x, y, z, _, _, Z, r, _), (_, u, v, _, _, _, _, s, _) = p.parts
    d = math.hypot(u - x, v - y)
    lean, way = math.asin((r - s) / d), atan2(v - y, u - x)
    wire = BRepBuilderAPI_MakeWire()
    ways = [way + pi / 2 - lean, way - pi / 2 + lean]
    at = lambda cx, cy, rad, a: (cx + rad * cos(a), cy + rad * sin(a), z)
    wire.Add(BRepBuilderAPI_MakeEdge(pnt(at(x, y, r, ways[1])), pnt(at(u, v, s, ways[1]))).Edge())
    wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(pnt(at(u, v, s, ways[1])), pnt(at(u, v, s, way)),
                                                        pnt(at(u, v, s, ways[0]))).Value()).Edge())
    wire.Add(BRepBuilderAPI_MakeEdge(pnt(at(u, v, s, ways[0])), pnt(at(x, y, r, ways[0]))).Edge())
    wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(pnt(at(x, y, r, ways[0])), pnt(at(x, y, r, way + pi)),
                                                        pnt(at(x, y, r, ways[1]))).Value()).Edge())
    from occt import extrude
    return merged(extrude(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face(), (0, 0, Z - z)))


def cylinder_and_point(p):
    """A cylinder and a point above its top: the cylinder and the slanted cone on it."""
    (_, x, y, z, _, _, Z, r, _), (_, a, b, c) = p.parts
    from occt import cylinder
    circle = gp_Circ(gp_Ax2(gp_Pnt(x, y, Z), gp_Dir(0, 0, 1)), r)
    edge = BRepBuilderAPI_MakeEdge(circle).Edge()
    lid = BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()
    cap = solid_of([cone_face((a, b, c), edge), lid])
    return merged(join(cylinder(r, Z - z, (x, y, z)), cap))


def cone_and_point(p):
    """A frustum on the z axis and a point on it above."""
    (_, _, _, z, _, _, Z, r, R), (_, _, _, top) = p.parts
    steps = [('line', (0, z), (r, z))]
    if (top - Z) * (r - R) < R * (Z - z):
        steps += [('line', (r, z), (R, Z)), ('line', (R, Z), (0, top))]
    else:
        steps += [('line', (r, z), (0, top))]
    return profile(steps + [('line', (0, top), (0, z))])


def rounded_box(p):
    """Eight equal balls at the corners of a box: the box grown by the radius, with round edges."""
    rows = p.parts
    r = rows[0][4]
    low = [min(row[i] for row in rows) for i in (1, 2, 3)]
    high = [max(row[i] for row in rows) for i in (1, 2, 3)]
    body = box([h - l + 2 * r for l, h in zip(low, high)], [l - r for l in low])
    maker = BRepFilletAPI_MakeFillet(body)
    found = TopExp_Explorer(body, TopAbs_EDGE)
    while found.More():
        maker.Add(r, TopoDS.Edge_s(found.Current()))
        found.Next()
    maker.Build()
    return maker.Shape()


def rounded_tetrahedron(p):
    """Four equal balls: the solid through their middles, grown by the radius with round edges."""
    r = p.parts[0][4]
    core = planes_of([tuple(row[1:4]) for row in p.parts])
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(core, r, 1e-7, BRepOffset_Mode.BRepOffset_Skin, False, False, GeomAbs_JoinType.GeomAbs_Arc)
    found = TopExp_Explorer(maker.Shape(), TopAbs_SHELL)
    return ShapeFix_Solid().SolidFromShell(TopoDS.Shell_s(found.Current()))


def rim(p):
    """The hull of a ring: two discs and the outer half of its tube."""
    (_, x, y, z, R, r), = p.parts
    return moved(profile([('line', (0, -r), (R, -r)), ('arc', (R, -r), (R + r, 0), (R, r)), ('line', (R, r), (0, r)),
                          ('line', (0, r), (0, -r))]), (x, y, z))


def dome(p):
    """The upper half of a ball and a point below its middle."""
    (_, x, y, z, r), (_, _, _, low) = p.parts
    a = r * cos(pi / 4)
    foot = z - low
    # From the point the lines touch the ball where the half ball begins only when the point is far; here the rim is it.
    return moved(profile([('line', (0, -foot), (r, 0)), ('arc', (r, 0), (a, a), (0, r)), ('line', (0, r), (0, -foot))]),
                 (x, y, z))


def cylinder_part(p):
    (_, x, y, z, X, Y, Z, r, R), = p.parts[:1]
    from occt import cylinder
    return cylinder(r, Z - z, (x, y, z))


def nothing(p):
    return planes_of([c for row in p.parts for c in corners_of(row)])


SHAPE = '''
module rod(p) {
    d = [p[4] - p[1], p[5] - p[2], p[6] - p[3]];
    translate([p[1], p[2], p[3]]) rotate([0, acos(d[2] / norm(d)), atan2(d[1], d[0])])
        cylinder(h = norm(d), r1 = p[7], r2 = p[8]);
}
module points(p) {
    pts = [for (i = [0 : (len(p) - 1) / 3 - 1]) [p[1 + 3 * i], p[2 + 3 * i], p[3 + 3 * i]]];
    polyhedron(pts, [[for (i = [0 : len(pts) - 1]) i]]);
}
module spots(p) {
    n = (len(p) - 1) / 3;
    if (n < 4) for (i = [0 : n - 1]) translate([p[1 + 3 * i], p[2 + 3 * i], p[3 + 3 * i]]) cube(0.00001, center = true);
    else points(p);
}
module shape(p) {
    if (p[0] == 0) translate([p[1], p[2], p[3]]) sphere(p[4]);
    else if (p[0] == 1) rod(p);
    else if (p[0] == 2) translate([p[1], p[2], p[3]]) rotate([0, 0, p[7]]) cube([p[4], p[5], p[6]]);
    else if (p[0] == 3) translate([p[1], p[2], p[3]]) rotate_extrude() translate([p[4], 0]) circle(p[5]);
    else if (p[0] == 4) spots(p);
    else if (p[0] == 5) translate([0, 0, p[1]]) linear_extrude(p[2] - p[1])
        polygon([for (i = [0 : (len(p) - 3) / 2 - 1]) [p[3 + 2 * i], p[4 + 2 * i]]]);
    else if (p[0] == 6) translate([p[1], p[2], p[3]]) difference() {
        sphere(p[4]); translate([-2 * p[4], -2 * p[4], -4 * p[4]]) cube(4 * p[4]); }
    else translate([p[1], p[2], p[3]]) difference() {
        cube([p[4], p[5], p[6]]);
        translate([(p[4] - p[7]) / 2, (p[5] - p[7]) / 2, -1]) cube([p[7], p[7], p[6] + 2]); }
}
'''
SCAD = 'hull() { for (p = parts) shape(p); }' + SHAPE


def case(name, why, parts, occt, **more):
    if 'no_scad' not in more:
        more.setdefault('scad', SCAD)
    return Case(name, why, dict(parts=parts), occt=occt, **more)


def ball(x, y, z, r):
    return [0, x, y, z, r]


def rod(a, b, r, R=None):
    return [1, *a, *b, r, r if R is None else R]


def cube(x, y, z, dx, dy, dz, angle=0):
    return [2, x, y, z, dx, dy, dz, angle]


def points(*p):
    return [4, *[x for q in p for x in q]]


def two_ball_volume(r, s, d):
    c = (r - s) / d
    cap = lambda R, h: pi * h * h * (R - h / 3)
    a, b, high = r * sqrt(1 - c * c), s * sqrt(1 - c * c), d - (r - s) * c
    return cap(r, r + r * c) + cap(s, s - s * c) + pi * high * (a * a + a * b + b * b) / 3


def spiral(n):
    """Points spread over an ellipsoid, some of them inside it."""
    out = []
    for i in range(n):
        z = 1 - (2 * i + 1) / n
        a = i * 2.39996323
        f = 0.6 if i % 7 == 3 else 1.0
        w = sqrt(1 - z * z) * f
        out.append(tuple(round(4 * q) / 4 for q in (20 * w * cos(a), 14 * w * sin(a), 9 * z * f)))
    return out


CAGE = [(0, 0, 0), (30, 2, 0), (28, 22, 0), (-3, 18, 0), (1, 3, 15), (22, 0, 19), (25, 17, 12), (2, 20, 17),
        (10, 8, 24), (12, 10, 8), (15, 9, 3)]

CUBE_ON = [(x, y, z) for x in (0, 5, 10) for y in (0, 5, 10) for z in (0, 5, 10) if (x, y, z) != (5, 5, 5)]

TETRA = [(0, 0, 0), (24, 0, 0), (6, 20, 0), (10, 7, 18)]


def tetrahedron_volume(r):
    """Steiner: the volume, the area times r, half the outer angle of each edge times its length and r squared, and
    the ball."""
    faces = [(0, 1, 2, 3), (0, 1, 3, 2), (0, 2, 3, 1), (1, 2, 3, 0)]
    normals = []
    area = 0
    for a, b, c, other in faces:
        n = cross(sub(TETRA[b], TETRA[a]), sub(TETRA[c], TETRA[a]))
        area += sqrt(dot(n, n)) / 2
        n = unit(n)
        if dot(n, sub(TETRA[other], TETRA[a])) > 0:
            n = times(n, -1)
        normals.append(n)
    volume = abs(dot(sub(TETRA[1], TETRA[0]), cross(sub(TETRA[2], TETRA[0]), sub(TETRA[3], TETRA[0])))) / 6
    edges = 0
    for i in range(4):
        for j in range(i + 1, 4):
            both = [k for k, f in enumerate(faces) if i in f[:3] and j in f[:3]]
            angle = math.acos(dot(normals[both[0]], normals[both[1]]))
            edges += angle * math.dist(TETRA[i], TETRA[j]) / 2
    return volume + area * r + edges * r * r + 4 / 3 * pi * r ** 3


CASES = [
    case('flat_points_cage', 'Points, some inside, some corners: the hull has triangles and a few larger faces.',
         [points(*CAGE)], flat),
    case('flat_cube_with_hole', 'A cube with a square hole through it: the hole is bridged.',
         [[7, 2, 3, 4, 20, 20, 10, 8]], flat, formula=lambda p: dict(volume=4000, faces=6, edges=12)),
    case('flat_l_prism', 'A prism of an L shape: the notch is bridged by one face.',
         [[5, 0, 8, 0, 0, 30, 0, 30, 8, 8, 8, 8, 24, 0, 24]], flat,
         formula=lambda p: dict(volume=8 * (30 * 24 - 22 * 16 / 2), faces=7)),
    case('flat_two_boxes', 'Two boxes apart, one turned about the vertical.',
         [cube(0, 0, 0, 12, 10, 6), cube(20, 14, 9, 8, 8, 8, 27)], flat),
    case('flat_many_points', 'Forty-eight points on and within an ellipsoid: many small faces.',
         [points(*spiral(48))], flat),
    case('flat_cube_of_points', 'Points on every face and edge of a cube: six faces and nothing left of the others.',
         [points(*CUBE_ON)], flat, formula=lambda p: dict(volume=1000, faces=6, edges=12, area=600)),
    case('flat_box_inside', 'A box wholly inside a larger one adds nothing.',
         [cube(0, 0, 0, 20, 15, 10), cube(5, 5, 2, 4, 4, 4, 33)], flat, formula=lambda p: dict(volume=3000, faces=6)),
    case('flat_tiny_on_huge', 'A box of 0.05 mm held 30 mm above a box of 100 mm: long thin faces that end in a face of 0.0025 mm2.',
         [cube(0, 0, 0, 100, 100, 100), cube(40, 40, 130, 0.05, 0.05, 0.05)], flat),
    case('flat_far_away', 'Two boxes a long way from the origin.',
         [cube(5000, -4000, 3000, 6, 5, 4), cube(5012, -3996, 3006, 3, 3, 3, 18)], flat),
    case('flat_one_point', 'One point has no hull with a volume.', [points((1, 2, 3))], nothing, refused=True),
    case('flat_in_a_plane', 'Five points in one slanted plane have no volume.',
         [points((0, 0, 0), (10, 0, 2), (10, 10, 5), (0, 10, 3), (4, 4, 2))], nothing, refused=True),

    case('round_two_balls', 'Balls of 9 and 4 mm: two caps and the cone that touches both, without a kink.',
         [ball(0, 0, 0, 9), ball(20, 6, 3, 4)], two_balls,
         formula=lambda p: dict(volume=two_ball_volume(9, 4, sqrt(20 ** 2 + 6 ** 2 + 9)), faces=3, edges=0), fn=(96, 192, 384)),
    case('round_ball_and_box', 'A ball above a box, off its middle: flat triangles, slanted cones and a cap.',
         [cube(0, 0, 0, 20, 20, 6), ball(8, 11, 20, 4)], box_and_ball, pieces=None),
    case('round_parallel_cylinders', 'Two upright cylinders of one height: two round walls and two tangent sides.',
         [rod((0, 0, 0), (0, 0, 8), 10), rod((30, 8, 0), (30, 8, 8), 4)], two_cylinders),
    case('round_crossed_cylinders', 'Two cylinders across each other: surfaces of straight lines between their ends.',
         [rod((-18, 0, 0), (18, 0, 0), 4), rod((0, -12, 9), (0, 12, 9), 3)], None,
         no_occt='OpenCascade has no hull, and no closed construction of the sides between circles that are not '
                 'parallel was found', fn=(96, 192, 384)),
    case('round_cone_and_point', 'A frustum and a point above its axis: one more cone on the top rim.',
         [rod((0, 0, 0), (0, 0, 10), 12, 7), points((0, 0, 18))], cone_and_point),
    case('round_cylinder_and_point', 'A point beside the axis above a cylinder: a slanted cone on the top circle.',
         [rod((0, 0, 0), (0, 0, 4), 9), points((5, 3, 19))], cylinder_and_point,
         formula=lambda p: dict(volume=pi * 81 * 4 + pi * 81 * 15 / 3)),
    case('round_eight_balls', 'Eight equal balls at the corners of a box: the box with all edges round.',
         [ball(i * 30, j * 18, k * 10, 3) for i in (0, 1) for j in (0, 1) for k in (0, 1)], rounded_box,
         formula=lambda p: dict(volume=30 * 18 * 10 + 2 * (540 + 300 + 180) * 3 + pi * 9 * 58 + 36 * pi, faces=26)),
    case('round_four_balls', 'Four equal balls not on one plane: a tetrahedron grown with round edges.',
         [ball(*q, 1) for q in TETRA], rounded_tetrahedron,
         formula=lambda p: dict(volume=tetrahedron_volume(1), faces=14), fn=(64, 128, 256)),
    case('round_cylinder_on_box', 'A cylinder standing on a larger box: cones from the corners to the top circle.',
         [cube(0, 0, 0, 30, 30, 5), rod((15, 15, 0), (15, 15, 25), 6)], box_and_disc,
         formula=lambda p: dict(volume=30 * 30 * 5 + 20 * (900 + 2 * 15 * 6 * 2 + pi * 36) / 3)),
    case('round_ring', 'A ring: its hole is closed by two flat discs that the tube passes into smoothly.',
         [[3, 4, 5, 6, 14, 3]], rim, formula=lambda p: dict(
             volume=pi * 196 * 6 + pi * pi * 14 * 9 + 4 / 3 * pi * 27, faces=3, edges=0)),
    case('round_half_ball_and_point', 'Half a ball on a point: a cone from the point to the rim.',
         [[6, 0, 0, 2, 8], points((0, 0, -9))], dome,
         formula=lambda p: dict(volume=2 / 3 * pi * 512 + pi * 64 * 11 / 3, faces=2)),
    case('round_ball_touches_inside', 'A third ball that touches the cone of the hull of two from inside adds nothing.',
         [ball(0, 0, 0, 8), ball(0, 0, 20, 4), ball(0, 0, 10, 6)], two_balls,
         formula=lambda p: dict(volume=two_ball_volume(8, 4, 20), faces=3),
         no_scad='its facets of the touching ball stick out of the facets of the other two, so its values do not come '
                 'nearer evenly: 0.0016 % at 384 facets'),
    case('round_ball_inside', 'A ball wholly inside a cylinder vanishes.',
         [rod((0, 0, -5), (0, 0, 7), 8), ball(1, 0, 0, 3)], cylinder_part,
         formula=lambda p: dict(volume=pi * 64 * 12, faces=3, edges=2)),
    case('round_tiny_on_huge', 'A ball of half a millimetre that sits on a ball of 60.',
         [ball(0, 0, 0, 60), ball(0, 0, 60, 0.5)], two_balls,
         formula=lambda p: dict(volume=two_ball_volume(60, 0.5, 60), faces=3)),
    case('round_far_away', 'Two small balls a long way from the origin.',
         [ball(3000, -2000, 1500, 3), ball(3008, -1996, 1501, 1.5)], two_balls,
         formula=lambda p: dict(volume=two_ball_volume(3, 1.5, 9))),
]
