# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Minkowski sum of two bodies: two flat-faced ones, or one with a ball (an offset with round edges).

The case has two bodies, `a` and `b`, each a row: [0, x, y, z, r] a ball, [1, x, y, z, X, Y, Z, r, R] a cylinder or
cone from one end to the other, [2, x, y, z, dx, dy, dz, angle] a box turned around the vertical through its corner,
[4, x, y, z, ...] the convex hull of points, [6, x, y, z, w, d, s, t, h] a prism of an L outline (w by d, the legs s and
t wide, h high), [7, x, y, z, dx, dy, dz, w] a box with a square hole of the side w through it, [8, x, y, z, dx, dy, dz,
r] a box with a round hole of the radius r through it, [10, x, y, z, dx, dy] a flat sheet.

OpenCascade has no Minkowski sum: the sum of two flat-faced bodies is built as the fusion of the hulls of the pairwise
sums of the corners of their convex pieces, and the sum with a ball as an offset with arc joins (moved to the ball's
middle).
"""
from math import acos, dist, pi, radians

from judge import Case
from occt import Refused, box, cone, cut, cylinder, join, merged, moved, sphere
from ops.openscad_hull import cross, dot, planes_of, sub, times, tetrahedron_volume, unit, box_corners
from OCP.BRepOffset import BRepOffset_Mode
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape
from OCP.GeomAbs import GeomAbs_JoinType
from OCP.ShapeFix import ShapeFix_Solid
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS


def pieces(row):
    """The convex pieces of a flat-faced body, each as its corners."""
    kind = row[0]
    if kind == 2:
        return [box_corners(row)]
    if kind == 4:
        return [[tuple(row[i:i + 3]) for i in range(1, len(row), 3)]]
    if kind == 6:
        _, x, y, z, w, d, s, t, h = row
        return [box_corners([2, x, y, z, w, s, h, 0]), box_corners([2, x, y, z, t, d, h, 0])]
    if kind == 7:
        _, x, y, z, dx, dy, dz, w = row
        a, b = (dx - w) / 2, (dy - w) / 2
        return [box_corners([2, *q, 0]) for q in ((x, y, z, a, dy, dz), (x + dx - a, y, z, a, dy, dz),
                                                  (x, y, z, dx, b, dz), (x, y + dy - b, z, dx, b, dz))]
    raise ValueError('not a flat body: %r' % (row,))


def body(row):
    """A body of a row as a shape of OpenCascade."""
    kind = row[0]
    if kind == 1:
        _, x, y, z, X, Y, Z, r, R = row
        way = sub((X, Y, Z), (x, y, z))
        long = dist((x, y, z), (X, Y, Z))
        if r == R:
            return cylinder(r, long, (x, y, z), unit(way))
        return cone(r, R, long, (x, y, z), unit(way))
    if kind == 8:
        _, x, y, z, dx, dy, dz, r = row
        return cut(box((dx, dy, dz), (x, y, z)), cylinder(r, dz + 2, (x + dx / 2, y + dy / 2, z - 1)))
    parts = [planes_of(p) for p in pieces(row)]
    return merged(join(parts[0], *parts[1:])) if len(parts) > 1 else parts[0]


def flat(p):
    sums = [planes_of([tuple(u + v for u, v in zip(s, t)) for s in one for t in two])
            for one in pieces(p.a) for two in pieces(p.b)]
    return merged(join(sums[0], *sums[1:])) if len(sums) > 1 else sums[0]


def round_sum(p):
    """The first body grown by the radius of the ball, the second, and moved to its middle."""
    _, x, y, z, r = p.b
    if p.a[0] == 0:
        _, u, v, w, s = p.a
        return sphere(r + s, (x + u, y + v, z + w))
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(body(p.a), r, 1e-7, BRepOffset_Mode.BRepOffset_Skin, False, False,
                        GeomAbs_JoinType.GeomAbs_Arc)
    if not maker.IsDone():
        raise Refused('OpenCascade does not finish the offset')
    found = TopExp_Explorer(maker.Shape(), TopAbs_SHELL)
    solid = ShapeFix_Solid().SolidFromShell(TopoDS.Shell_s(found.Current()))
    return moved(merged(solid), (x, y, z))


def no_sum(why):
    def occt(p):
        raise Refused(why)
    return occt


SHAPE = '''
module shape(p) {
    if (p[0] == 0) translate([p[1], p[2], p[3]]) sphere(p[4]);
    else if (p[0] == 1) {
        d = [p[4] - p[1], p[5] - p[2], p[6] - p[3]];
        translate([p[1], p[2], p[3]]) rotate([0, acos(d[2] / norm(d)), atan2(d[1], d[0])])
            cylinder(h = norm(d), r1 = p[7], r2 = p[8]);
    }
    else if (p[0] == 2) translate([p[1], p[2], p[3]]) rotate([0, 0, p[7]]) cube([p[4], p[5], p[6]]);
    else if (p[0] == 4) hull() polyhedron([for (i = [0 : (len(p) - 1) / 3 - 1]) [p[1 + 3 * i], p[2 + 3 * i], p[3 + 3 * i]]],
        [[for (i = [0 : (len(p) - 1) / 3 - 1]) i]]);
    else if (p[0] == 6) translate([p[1], p[2], p[3]]) linear_extrude(p[8])
        polygon([[0, 0], [p[4], 0], [p[4], p[6]], [p[7], p[6]], [p[7], p[5]], [0, p[5]]]);
    else if (p[0] == 7) translate([p[1], p[2], p[3]]) difference() {
        cube([p[4], p[5], p[6]]);
        translate([(p[4] - p[7]) / 2, (p[5] - p[7]) / 2, -1]) cube([p[7], p[7], p[6] + 2]); }
    else translate([p[1], p[2], p[3]]) difference() {
        cube([p[4], p[5], p[6]]);
        translate([p[4] / 2, p[5] / 2, -1]) cylinder(h = p[6] + 2, r = p[7]); }
}
'''
SCAD = 'minkowski() { shape(a); shape(b); }' + SHAPE


def case(name, why, a, b, occt=flat, **more):
    if 'no_scad' not in more and not more.get('refused'):
        more.setdefault('scad', SCAD)
    return Case(name, why, dict(a=a, b=b), occt=occt, **more)


def ball_case(name, why, a, b, **more):
    more.setdefault('fn', (32, 64, 128))
    return case(name, why, a, b, occt=round_sum, **more)


def cube(x, y, z, dx, dy, dz, angle=0):
    return [2, x, y, z, dx, dy, dz, angle]


def ball(x, y, z, r):
    return [0, x, y, z, r]


def points(*p):
    return [4, *[x for q in p for x in q]]


TETRA = [(0, 0, 0), (6, 0, 0), (1.5, 5, 0), (2.5, 1.5, 4)]
OCTA = points((3, 0, 0), (-3, 0, 0), (0, 3, 0), (0, -3, 0), (0, 0, 3), (0, 0, -3))


def block(x, y, z):
    return lambda p: dict(volume=x * y * z, faces=6, edges=12, box=[*[u + v for u, v in zip(p.a[1:4], p.b[1:4])],
                                                                   *[u + v + w for u, v, w in
                                                                     zip(p.a[1:4], p.b[1:4], (x, y, z))]])


def steiner_box(dx, dy, dz, r):
    """Volume of a box grown by r: the box, the slabs on its faces, quarter cylinders on its edges, the ball."""
    return (dx * dy * dz + 2 * (dx * dy + dy * dz + dz * dx) * r + pi * r * r * (dx + dy + dz)
            + 4 / 3 * pi * r ** 3)


def rounded_tetra(r, factor=1):
    """Steiner for the tetrahedron TETRA: volume, area times r, edges times half the outer angle and r squared, ball."""
    faces = [(0, 1, 2, 3), (0, 1, 3, 2), (0, 2, 3, 1), (1, 2, 3, 0)]
    normals, area = [], 0
    for a, b, c, other in faces:
        n = cross(sub(TETRA[b], TETRA[a]), sub(TETRA[c], TETRA[a]))
        area += dot(n, n) ** 0.5 / 2
        n = unit(n)
        normals.append(times(n, -1) if dot(n, sub(TETRA[other], TETRA[a])) > 0 else n)
    volume = abs(dot(sub(TETRA[1], TETRA[0]), cross(sub(TETRA[2], TETRA[0]), sub(TETRA[3], TETRA[0])))) / 6
    edges = 0
    for i in range(4):
        for j in range(i + 1, 4):
            both = [k for k, f in enumerate(faces) if i in f[:3] and j in f[:3]]
            edges += acos(dot(normals[both[0]], normals[both[1]])) * dist(TETRA[i], TETRA[j]) / 2
    return volume + area * r + edges * r * r + 4 / 3 * pi * r ** 3


def cylinder_and_ball(radius, high, r):
    return (pi * radius * radius * high + (2 * pi * radius * radius + 2 * pi * radius * high) * r
            + (pi * high + pi * pi * radius) * r * r + 4 / 3 * pi * r ** 3)


def plate_and_ball(dx, dy, dz, hole, r):
    """Grown by sqrt(r^2 - z^2) over and under the plate, outside and into the hole: the square terms cancel."""
    area = dx * dy - pi * hole * hole
    border = 2 * (dx + dy) + 2 * pi * hole
    return dz * (area + border * r) + 2 * r * area + border * pi * r * r / 2


def l_and_box(w, d, s, t, h, a, b, c):
    return ((w + a) * (s + b) + (t + a) * (d + b) - (t + a) * (s + b)) * (h + c)


CASES = [
    case('flat_two_boxes', 'Two boxes: one box with the sides added up.', cube(0, 0, 0, 30, 20, 10),
         cube(2, 1, 0, 6, 4, 3), formula=block(36, 24, 13)),
    case('flat_box_and_tetrahedron', 'A box and a tetrahedron: skew faces and triangles between them.',
         cube(0, 0, 0, 20, 14, 9), points(*TETRA)),
    case('flat_l_and_box', 'A prism of an L outline and a box: the inner corner stays.',
         [6, 0, 0, 0, 30, 24, 8, 8, 6], cube(0, 0, 0, 5, 4, 3),
         formula=lambda p: dict(volume=l_and_box(30, 24, 8, 8, 6, 5, 4, 3), faces=8, edges=18)),
    case('flat_two_l_prisms', 'Two L prisms: four pairs of convex pieces that overlap in many ways.',
         [6, 0, 0, 0, 24, 20, 6, 6, 5], [6, 0, 0, 0, 10, 12, 3, 3, 4]),
    case('flat_square_hole_and_box', 'A box with a square hole and a small box: the hole gets smaller.',
         [7, 0, 0, 0, 24, 20, 8, 10], cube(0, 0, 0, 3, 4, 2),
         formula=lambda p: dict(volume=(27 * 24 - 7 * 6) * 10, faces=10)),
    case('flat_closes_hole', 'The box is wider than the square hole: the hole closes.',
         [7, 0, 0, 0, 24, 20, 8, 5], cube(0, 0, 0, 6, 6, 2),
         formula=lambda p: dict(volume=30 * 26 * 10, faces=6, edges=12, bodies=1, cavities=0)),
    case('flat_turned_box', 'A box turned by 30 degrees and a box: a prism with eight sides.',
         cube(0, 0, 0, 16, 9, 5, 30), cube(0, 0, 0, 4, 4, 4)),
    case('flat_octahedron', 'A box and an octahedron: every edge is cut off by a chamfer.',
         cube(0, 0, 0, 20, 16, 12), OCTA),
    case('flat_two_tetrahedra', 'Two tetrahedra, one upside down: faces from faces, edges and corners.',
         points(*TETRA), points((0, 0, 0), (-4, 1, 0), (1, -5, 1), (0, 0, -3))),
    case('flat_tiny_on_huge', 'A box of 0.05 mm added to one of 200 mm.', cube(0, 0, 0, 200, 150, 100),
         cube(0, 0, 0, 0.05, 0.05, 0.05), formula=block(200.05, 150.05, 100.05)),
    case('flat_far_away', 'Both boxes a long way from the origin.', cube(5000, -4000, 3000, 6, 5, 4),
         cube(-120, 70, 900, 2, 3, 1), formula=block(8, 8, 5)),

    ball_case('ball_two_balls', 'Two balls make one ball of the radii added up.', ball(1, 2, 3, 5), ball(4, 0, -1, 3),
              formula=lambda p: dict(volume=4 / 3 * pi * 512, faces=1, edges=0)),
    ball_case('ball_box', 'A box and a ball beside the origin: the offset with round edges, moved.',
              cube(0, 0, 0, 20, 14, 8), ball(1, -2, 3, 3),
              formula=lambda p: dict(volume=steiner_box(20, 14, 8, 3), faces=26)),
    ball_case('ball_tetrahedron', 'A tetrahedron and a ball: sharp corners become parts of balls.', points(*TETRA),
              ball(0, 0, 0, 1.5), fn=(96, 192, 384),
              formula=lambda p: dict(volume=rounded_tetra(1.5), faces=14)),
    ball_case('ball_l_prism', 'An L prism and a ball: the inner edge stays sharp inside.',
              [6, 0, 0, 0, 20, 18, 7, 6, 8], ball(0, 0, 0, 2)),
    ball_case('ball_square_hole', 'A box with a square hole and a ball that fits into it.',
              [7, 0, 0, 0, 24, 20, 8, 10], ball(0, 0, 0, 2)),
    ball_case('ball_cylinder', 'A cylinder and a ball: its rims become rings.', [1, 0, 0, 0, 0, 0, 8, 5, 5],
              ball(0, 0, 0, 2), formula=lambda p: dict(volume=cylinder_and_ball(5, 8, 2), faces=5, edges=0)),
    ball_case('ball_plate_with_hole', 'A plate with a round hole and a ball that fits into it.',
              [8, -15, -10, 0, 30, 20, 4, 5], ball(0, 0, 0, 1.5), fn=(16, 32, 64),
              formula=lambda p: dict(volume=plate_and_ball(30, 20, 4, 5, 1.5))),
    ball_case('ball_cone', 'A frustum and a ball: the slanted side passes into the rings.',
              [1, 0, 0, 0, 0, 0, 12, 9, 4], ball(0, 0, 0, 2.5), fn=(96, 192, 384)),
    ball_case('ball_tiny_on_huge', 'A ball of 0.5 mm on a box of 100 mm: thin long round faces.',
              cube(0, 0, 0, 100, 80, 60), ball(0, 0, 0, 0.5),
              formula=lambda p: dict(volume=steiner_box(100, 80, 60, 0.5), faces=26)),
    ball_case('ball_far_away', 'A box and a ball a long way from the origin.', cube(4000, -3000, 2000, 7, 5, 4),
              ball(100, 50, -20, 2), fn=(96, 192, 384), formula=lambda p: dict(volume=steiner_box(7, 5, 4, 2), faces=26),
              wider=dict(inertia=5e-5), wider_why='OpenSCAD writes its STL with six digits, 0.01 mm at 4100 mm; '
              'OpenCascade and our exact value agree on the inertia'),

    case('flat_sheet_refused', 'A flat sheet has no volume: a sum with it is refused.', [10, 0, 0, 0, 10, 8],
         cube(0, 0, 0, 2, 2, 2), occt=no_sum('a sheet has no volume, and there is no sum with it'), refused=True),
    case('flat_empty_refused', 'What is left of a box cut by itself is empty.', [11, 0, 0, 0, 4, 4, 4],
         cube(0, 0, 0, 2, 2, 2), occt=no_sum('an empty body has no sum'), refused=True),
]
