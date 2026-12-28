# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Loft: straight ones, corners that differ or are joined by hand, edges and points as ends, and skins that cross themselves."""
from math import asin, cos, hypot, pi, sin, sqrt

from OCP.BRepAlgoAPI import BRepAlgoAPI_Check
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
from OCP.BRepGProp import BRepGProp
from OCP.BRepLib import BRepLib
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.BRepTools import BRepTools
from OCP.Geom import Geom_BezierSurface
from OCP.GeomAPI import GeomAPI_PointsToBSplineSurface
from OCP.GProp import GProp_GProps
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Circ

from judge import Case
from occt import Refused, box, cut, cylinder, disc, done, frame, line, moved, polygon, spot


def volume(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    return props.Mass()


# A skin by OpenCascade's own loft

def border(face):
    return BRepTools.OuterWire_s(face)


def through(sections, straight=True):
    """A solid through faces; a point (x, y, z) can be the first or the last one."""
    maker = BRepOffsetAPI_ThruSections(True, straight, 1e-7)
    maker.CheckCompatibility(False)
    for section in sections:
        if isinstance(section, tuple):
            maker.AddVertex(BRepBuilderAPI_MakeVertex(spot(section)).Vertex())
        else:
            maker.AddWire(border(section))
    return done(maker, 'loft')


# The second way: every face from its formula, sewn together

def grid(points):
    result = TColgp_Array2OfPnt(1, len(points), 1, len(points[0]))
    for i, row in enumerate(points):
        for k, p in enumerate(row):
            result.SetValue(i + 1, k + 1, spot(p))
    return result


def bilinear(a, b, c, d):
    """The face between the lines a b and c d."""
    return BRepBuilderAPI_MakeFace(Geom_BezierSurface(grid([[a, c], [b, d]])), 1e-7).Face()


def sheet(point, across=32, along=32):
    """The face through the points of a formula of u and v from 0 to 1, by curves of degree 3."""
    points = [[point(i / across, k / along) for k in range(along + 1)] for i in range(across + 1)]
    maker = GeomAPI_PointsToBSplineSurface()
    maker.Interpolate(grid(points))
    return BRepBuilderAPI_MakeFace(maker.Surface(), 1e-7).Face()


def sewn(faces, by=1e-5):
    """The solid inside of faces that meet within a small distance."""
    maker = BRepBuilderAPI_Sewing(by)
    for face in faces:
        maker.Add(face)
    maker.Perform()
    shells = TopExp_Explorer(maker.SewedShape(), TopAbs_SHELL)
    if not shells.More() or maker.NbFreeEdges():
        raise ValueError('the faces do not close')
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(shells.Current())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def between(one, two):
    """The skin from corner to corner of two polygons in space. Corners can be there twice."""
    faces = []
    for i in range(len(one)):
        k = (i + 1) % len(one)
        a, b, c, d = one[i], one[k], two[i], two[k]
        if a == b and c == d:
            continue
        if a == b:
            faces.append(polygon([a, d, c]))
        elif c == d:
            faces.append(polygon([a, b, c]))
        else:
            faces.append(bilinear(a, b, c, d))
    return faces


def plain(points):
    return [p for i, p in enumerate(points) if p != points[i - 1]]


def prism(*rows):
    """The solid through polygons whose corners belong together, straight from one to the next."""
    faces = [polygon(plain(rows[k])) for k in (0, -1) if len(set(rows[k])) > 2]
    for one, two in zip(rows, rows[1:]):
        faces += between(one, two)
    return sewn(faces)


def at(points, z):
    return [(float(x), float(y), float(z)) for x, y in points]


def content(*rows):
    """The volume between polygons at heights: h/6 (A + 4 M + B) for each two of them."""
    def area(points):
        return abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1])) / 2)
    total = 0
    for one, two in zip(rows, rows[1:]):
        middle = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(one, two)]
        total += (two[0][2] - one[0][2]) / 6 * (area(one) + 4 * area(middle) + area(two))
    return total


def crossed(shape):
    """A body whose faces cross is refused, as OpenCascade finds it."""
    if not BRepAlgoAPI_Check(shape, True).IsValid():
        raise Refused('the faces cross each other')
    return shape


# The same for OpenSCAD: rings of points at levels, triangles between them, flat ends
SKIN = '''
function flat(rows) = [for (row = rows) for (p = row) p];
module skin(rows) {
  n = len(rows[0]); m = len(rows);
  function id(i, k) = k * n + i % n;
  function same(a, b) = norm(a - b) < 1e-9;
  function good(a, b, c) = !same(a, b) && !same(b, c) && !same(c, a);
  pts = flat(rows);
  polyhedron(points = pts, faces = concat(
    [[for (i = [0:n-1]) if (!same(pts[id(i, 0)], pts[id(i + 1, 0)])) id(i, 0)]],
    [[for (i = [n-1:-1:0]) if (!same(pts[id(i, m-1)], pts[id(i + 1, m-1)])) id(i, m-1)]],
    [for (k = [0:m-2]) for (i = [0:n-1])
      if (good(pts[id(i, k)], pts[id(i, k+1)], pts[id(i+1, k+1)])) [id(i, k), id(i, k+1), id(i+1, k+1)]],
    [for (k = [0:m-2]) for (i = [0:n-1])
      if (good(pts[id(i, k)], pts[id(i+1, k+1)], pts[id(i+1, k)])) [id(i, k), id(i+1, k+1), id(i+1, k)]]));
}
function mix(a, b, t) = a + (b - a) * t;
function up(points, z) = [for (p = points) [p[0], p[1], z]];
'''
# Bilinear faces between polygons whose corners belong together: each side in s steps, s levels
TWIST = SKIN + '''
s = $fn / 4;
function side(q, i) = mix(q[floor(i / s) % len(q)], q[(floor(i / s) + 1) % len(q)], (i % s) / s);
module twist(one, two) skin([for (k = [0:s]) [for (i = [0:s*len(one)-1]) mix(side(one, i), side(two, i), k / s)]]);
'''
TOWER = '''
module part(i) hull() {
  translate([0, 0, z[i]]) linear_extrude(1e-9) square(2*half[i], center = true);
  translate([0, 0, z[i+1] - 1e-9]) linear_extrude(1e-9) square(2*half[i+1], center = true);
}
'''


def square(half, z, x=0, y=0):
    return [(x + half, y + half, z), (x - half, y + half, z), (x - half, y - half, z), (x + half, y - half, z)]


def frusta(z, half):
    return sum((b - a) / 3 * 4 * (p * p + p * q + q * q) for a, b, p, q in zip(z, z[1:], half, half[1:]))


def ring(n, r, z, turn=0.0):
    return [(r * cos(2 * pi * i / n + turn), r * sin(2 * pi * i / n + turn), z) for i in range(n)]


def quarter(p, corner, k, off=0.0):
    """The side from corner k of a square to the next one and the quarter of a circle that belongs to it."""
    a, b = corner[k], corner[(k + 1) % 4]

    def point(u, v):
        angle = pi / 4 + pi / 2 * (k + u) + off
        x, y = p.r * cos(angle), p.r * sin(angle)
        return ((1 - v) * (a[0] + (b[0] - a[0]) * u) + v * x, (1 - v) * (a[1] + (b[1] - a[1]) * u) + v * y, p.h * v)
    return sheet(point, 32, 4)


def square_to_disc(p, off=0.0):
    corner = square(p.half, 0.0)
    return sewn([quarter(p, corner, k, off) for k in range(4)] + [polygon(corner), disc(p.r, (0, 0, p.h))], 1e-4)


ROUND = SKIN + '''
s = $fn / 4;
c = [[half, half], [-half, half], [-half, -half], [half, -half]];
function low(i) = mix(c[floor(i / s)], c[(floor(i / s) + 1) % 4], (i % s) / s);
function high(i) = let (a = 45 + 90 * i / s + turn) r * [cos(a), sin(a)];
skin([for (k = [0:s]) [for (i = [0:4*s-1]) let (p = mix(low(i), high(i), k / s)) [p[0], p[1], h * k / s]]]);
'''


def mixed_area(half, r, off):
    """The area between a square and a circle half way in terms of both: the part of 2 t (1 - t)."""
    n, total = 4000, 0.0
    corner = square(half, 0)
    for k in range(4):
        a, b = corner[k], corner[(k + 1) % 4]
        for i in range(n):
            u = (i + 0.5) / n
            angle = pi / 4 + pi / 2 * (k + u) + off
            x, y = a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u
            dx, dy = (b[0] - a[0]) / n, (b[1] - a[1]) / n
            c, d = r * cos(angle), r * sin(angle)
            dc, dd = -r * sin(angle) * pi / 2 / n, r * cos(angle) * pi / 2 / n
            total += (x * dd - y * dc + c * dy - d * dx) / 4
    return total


def disc_volume(p, off=0.0):
    return p.h / 3 * (4 * p.half ** 2 + mixed_area(p.half, p.r, off) + pi * p.r ** 2)


def halves(points):
    """The corners and the middles of the sides."""
    return [q for a, b in zip(points, points[1:] + points[:1])
            for q in (a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, a[2]))]


def tower(p, at=(0, 0, 0)):
    return through([polygon([(x + at[0], y + at[1], h + at[2]) for x, y, h in square(half, z)])
                    for half, z in zip(p.half, p.z)])


def inside(outside, hole):
    """A body with a hole, as long as the hole lies in it."""
    out = volume(cut(hole, outside))
    if out > 1e-3:
        raise Refused('%.3f mm3 of the hole lie outside' % out)
    return cut(outside, hole)


def crossed_hole(p):
    corner = square(p.half, 0)
    outside = prism(corner, square(p.half, p.h)[1:] + square(p.half, p.h)[:1])
    return inside(outside, cylinder(p.hole[2], p.h, (p.hole[0], p.hole[1], 0)))


def crossed_swing(p):
    """The middle runs along curves of degree 3 with the direction of the parabola through three neighbours."""
    way = [(b - a) / 6 for a, b in zip(p.x, p.x[1:])]
    slopes = [2 * way[0] - (way[0] + way[1]) / 2, (way[0] + way[1]) / 2, (way[1] + way[2]) / 2, 2 * way[2] - (way[1] + way[2]) / 2]

    def middle(z):
        i = min(int(z // 6), 2)
        t, a, b = z / 6 - i, p.x[i], p.x[i + 1]
        return (a * (1 + 2 * t) + 6 * slopes[i] * t) * (1 - t) ** 2 + (b * (3 - 2 * t) + 6 * slopes[i + 1] * (t - 1)) * t * t
    side = [sheet(lambda u, v, s=s: (middle(18 * v) + p.r * cos(pi * (u + s)), p.r * sin(pi * (u + s)), 18 * v), 24, 48) for s in (0, 1)]
    hole = sewn(side + [disc(p.r, (p.x[0], 0, 0)), disc(p.r, (p.x[3], 0, 18))], 1e-3)
    return inside(moved(box((2 * p.half, 2 * p.half, 18)), (-p.half, -p.half, 0)), hole)


def arch(p):
    open_ = asin(p.half / p.r)

    def round_side(u, v):
        angle = open_ * (1 - 2 * u)
        return ((1 - v) * p.r * sin(angle) + v * p.half * (1 - 2 * u), (1 - v) * (p.middle + p.r * cos(angle)), p.h * v)
    a, b, c, d = (p.half, p.low, 0.), (p.half, p.high, 0.), (-p.half, p.high, 0.), (-p.half, p.low, 0.)
    one, two = (float(p.half), 0., float(p.h)), (-float(p.half), 0., float(p.h))
    arc = BRepBuilderAPI_MakeEdge(gp_Circ(frame((0, p.middle, 0)), float(p.r)), spot(b), spot(c)).Edge()
    wire = BRepBuilderAPI_MakeWire(arc)
    for ends in ((c, d), (d, a), (a, b)):
        wire.Add(line(*ends))
    flat = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return sewn([flat, sheet(round_side, 32, 4), polygon([a, b, one]), polygon([c, d, two]), polygon([d, a, one, two])], 1e-4)


def arch_size(p):
    """The width of the outline and of the edge is the same, and what the depth loses it loses evenly but on the round side."""
    open_, n, mixed = asin(p.half / p.r), 20000, 0.0
    area = 2 * p.half * (p.high - p.low) + p.r ** 2 * (open_ - sin(open_) * cos(open_))
    for i in range(n):
        u = (i + 0.5) / n
        angle = open_ * (1 - 2 * u)
        x, y, w = p.r * sin(angle), p.middle + p.r * cos(angle), p.half * (1 - 2 * u)
        dx, dy, dw = -2 * open_ * p.r * cos(angle) / n, 2 * open_ * p.r * sin(angle) / n, -2 * p.half / n
        mixed += (w * dy - y * dw) / 4
    # The straight sides: the one below (y = low, w = x), and both beside it
    mixed += -p.low * 2 * p.half / 4 + 2 * p.half * (p.high - p.low) / 4
    return {'volume': p.h / 3 * (area + mixed), 'faces': 5, 'edges': 9}


CUT = [(5, 4), (4, 5), (-5, 5), (-5, -5), (5, -5)]
PART = sqrt(2) / (sqrt(2) + 9)

CASES = [
    Case('ruled_tower', 'Three squares, straight between them: an edge has to stay at the middle one.',
         dict(half=[5, 3, 4], z=[0, 4, 10]), occt=tower,
         scad=SKIN + 'skin([for (i = [0:2]) up(half[i] * [[1,1], [-1,1], [-1,-1], [1,-1]], z[i])]);',
         formula=lambda p: {'volume': frusta(p.z, p.half), 'faces': 10, 'edges': 20}),
    Case('ruled_hull', 'Two squares: what OpenSCAD makes with hull of two thin plates.', dict(half=[5, 3], z=[0, 8]),
         occt=tower, scad=TOWER + 'part(0);', formula=lambda p: {'volume': frusta(p.z, p.half), 'faces': 6}),
    Case('ruled_rounds', 'Three circles: two cones that meet in an edge.', dict(r=[5, 3, 4], z=[0, 4, 10]),
         occt=lambda p: through([disc(r, (0, 0, z)) for r, z in zip(p.r, p.z)]),
         scad='''for (i = [0:1]) translate([0, 0, z[i]]) cylinder(r1 = r[i], r2 = r[i+1], h = z[i+1] - z[i]);''',
         formula=lambda p: {'volume': frusta(p.z, p.r) * pi / 4, 'faces': 4}),
    Case('ruled_hole', 'An area with a round hole in it, which becomes wider where the outside becomes narrower.',
         dict(half=[5, 3, 5], r=[1, 2, 1], z=[0, 4, 8]),
         occt=lambda p: cut(tower(p), through([disc(r, (0, 0, z)) for r, z in zip(p.r, p.z)])),
         scad=SKIN + '''difference() {
           skin([for (i = [0:2]) up(half[i] * [[1,1], [-1,1], [-1,-1], [1,-1]], z[i])]);
           rotate_extrude() polygon([[0, -1], [r[0] - (r[1]-r[0]) / 4, -1], [r[1], z[1]], [r[2] - (r[1]-r[2]) / 4, z[2] + 1], [0, z[2] + 1]]);
         }''',
         formula=lambda p: {'volume': frusta(p.z, p.half) - frusta(p.z, p.r) * pi / 4, 'faces': 12}),
    Case('ruled_tip', 'A square, a smaller one and a point.', dict(half=[5, 3], z=[0, 4, 9]),
         occt=lambda p: through([polygon(square(5, 0)), polygon(square(3, 4)), (0, 0, 9)]),
         scad=SKIN + '''q = [[1,1], [-1,1], [-1,-1], [1,-1]]; skin([up(5 * q, 0), up(3 * q, 4)]);
           polyhedron(concat(up(3 * q, 4), [[0, 0, 9]]), [[0,1,2,3], [1,0,4], [2,1,4], [3,2,4], [0,3,4]]);''',
         formula=lambda p: {'volume': frusta([0, 4], [5, 3]) + 36 * 5 / 3, 'faces': 9}),
    Case('ruled_far_away', 'The same tower twenty metres beside the origin.',
         dict(half=[5, 3, 4], z=[0, 4, 10], at=[10000, -20000, 5000]), occt=lambda p: tower(p, p.at),
         scad=SKIN + 'translate(at) skin([for (i = [0:2]) up(half[i] * [[1,1], [-1,1], [-1,-1], [1,-1]], z[i])]);',
         formula=lambda p: {'volume': frusta(p.z, p.half), 'faces': 10}),
    Case('ruled_flat', 'A step of two hundredths of a millimetre on a plate that is a hundred wide.',
         dict(half=[50, 49.9, 49.8], z=[0, 0.02, 1]), occt=tower,
         scad=SKIN + 'skin([for (i = [0:2]) up(half[i] * [[1,1], [-1,1], [-1,-1], [1,-1]], z[i])]);',
         formula=lambda p: {'volume': frusta(p.z, p.half), 'faces': 10}),
    Case('ruled_corners', 'A triangle, a hexagon and a triangle: outlines with different numbers of corners.',
         dict(r=4, z=[0, 5, 9]),
         occt=lambda p: prism(halves(ring(3, p.r, p.z[0])), ring(6, p.r, p.z[1]), halves(ring(3, p.r, p.z[2]))),
         scad=TWIST + '''function six(z) = up([for (i = [0:5]) r * [cos(60*i), sin(60*i)]], z);
           function three(z) = up([for (i = [0:5]) (i % 2 == 0 ? r : r / 2) * [cos(60*i), sin(60*i)]], z);
           rows = [three(z[0]), six(z[1]), three(z[2])];
           skin([for (k = [0:2*s]) let (n = min(floor(k / s), 1)) [for (i = [0:6*s-1])
             mix(side(rows[n], i), side(rows[n+1], i), k / s - n)]]);''',
         formula=lambda p: {'volume': content(halves(ring(3, 4, 0)), ring(6, 4, 5), halves(ring(3, 4, 9)))}),
    Case('ruled_square_to_disc', 'A square to a circle: lines from equal shares of a side to those of a quarter.',
         dict(half=5, r=4, h=6, turn=0), occt=square_to_disc, scad=ROUND,
         formula=lambda p: {'volume': disc_volume(p), 'faces': 6}),
    Case('corners_five_to_four', 'A square whose corner is cut off at the other end: the fifth line ends on a side.',
         dict(a=[[5, 5], [5 - 10 * PART, 5], [-5, 5], [-5, -5], [5, -5]], b=CUT, h=6),
         occt=lambda p: prism(at(p.a, 0), at(p.b, p.h)), scad=TWIST + 'twist(up(a, 0), up(b, h));',
         formula=lambda p: {'volume': content(at(p.a, 0), at(p.b, p.h)), 'faces': 7}),
    Case('corners_three_to_six', 'A triangle to a hexagon around the same middle.', dict(r=4, h=5),
         occt=lambda p: prism(halves(ring(3, p.r, 0)), ring(6, p.r, p.h)),
         scad=TWIST + '''twist(up([for (i = [0:5]) (i % 2 == 0 ? r : r / 2) * [cos(60*i), sin(60*i)]], 0),
           up([for (i = [0:5]) r * [cos(60*i), sin(60*i)]], h));''',
         formula=lambda p: {'volume': content(halves(ring(3, 4, 0)), ring(6, 4, 5))}),
    Case('edge_roof', 'A square that ends in an edge: a roof.', dict(half=5, ridge=2, h=6),
         occt=lambda p: prism(square(p.half, 0), [(p.ridge, 0., p.h), (-p.ridge, 0., p.h), (-p.ridge, 0., p.h), (p.ridge, 0., p.h)]),
         scad='''polyhedron([[half,half,0], [-half,half,0], [-half,-half,0], [half,-half,0], [ridge,0,h], [-ridge,0,h]],
           [[0,1,2,3], [1,0,4,5], [2,1,5], [3,2,5,4], [0,3,4]]);''',
         formula=lambda p: {'volume': p.h / 6 * (100 + 4 * (5 + p.ridge) * 5), 'faces': 5, 'edges': 9}),
    Case('edge_of_a_disc', 'A circle that ends in an edge as long as its diameter: two sides meet in the edge.',
         dict(r=4, h=6),
         occt=lambda p: sewn([sheet(lambda u, v, s=s: ((1 - v) * p.r * cos(pi * u) + v * p.r * (1 - 2 * u),
                                                       (1 - v) * p.r * s * sin(pi * u), p.h * v), 48, 4) for s in (1, -1)]
                             + [disc(p.r)], 1e-4),
         scad=SKIN + '''s = $fn / 2;
           function low(i) = r * [cos(180 * i / s), sin(180 * i / s)];
           function high(i) = [i <= s ? r * (1 - 2 * i / s) : r * (2 * i / s - 3), 0];
           skin([for (k = [0:s]) [for (i = [0:2*s-1])
             let (p = mix(low(i), high(i), k / s)) [p[0], p[1] + (k == s ? (i < s ? 1e-9 : -1e-9) * sin(180 * i / s) : 0), h * k / s]]]);''',
         formula=lambda p: {'volume': 2 * p.r ** 2 * p.h * (pi / 6 + 2 / (3 * pi)), 'faces': 3}),
    Case('edge_of_an_arch', 'An outline with a round side that ends in an edge: the round side runs along it as evenly as along itself.',
         dict(half=4, low=-3, high=1, r=5, middle=-2, h=6), occt=arch,
         scad=SKIN + '''s = $fn / 4; open = 2 * asin(half / r);
           function low_(i) = let (k = floor(i / s), t = (i % s) / s) k == 0 ? [half, mix(low, high, t)]
             : k == 1 ? [r * sin(open * (0.5 - t)), middle + r * cos(open * (0.5 - t))]
             : k == 2 ? [-half, mix(high, low, t)] : [mix(-half, half, t), low];
           function end_(i) = let (k = floor(i / s), t = (i % s) / s) k == 0 ? [half, 0]
             : k == 1 ? [mix(half, -half, t), 0] : k == 2 ? [-half, 0] : [mix(-half, half, t), 0];
           m = 3 * s;
           polyhedron(concat([for (k = [0:s-1]) for (i = [0:4*s-1]) let (q = mix(low_(i), end_(i), k / s)) [q[0], q[1], h * k / s]],
               [for (i = [0:s]) [mix(half, -half, i / s), 0, h]]),
             let (n = 4 * s, id = function(i, k) k < s ? k * n + i % n :
                 let (j = i % n, g = floor(j / s)) n * s + (g == 0 ? 0 : g == 1 ? j - s : g == 2 ? s : n - j)) concat(
               [[for (i = [0:n-1]) i]],
               [for (k = [0:s-1]) for (i = [0:n-1]) let (t = [id(i, k), id(i, k+1), id(i+1, k+1)]) if (t[1] != t[2]) t],
               [for (k = [0:s-1]) for (i = [0:n-1]) [id(i, k), id(i+1, k+1), id(i+1, k)]]));''',
         formula=lambda p: arch_size(p)),
    Case('hand_turned', 'A square whose corners are joined to the next ones: every side is twisted.',
         dict(half=5, h=6), occt=lambda p: prism(square(p.half, 0), square(p.half, p.h)[1:] + square(p.half, p.h)[:1]),
         scad=TWIST + '''q = half * [[1,1], [-1,1], [-1,-1], [1,-1]];
           twist(up(q, 0), up([for (i = [1:4]) q[i % 4]], h));''',
         formula=lambda p: {'volume': p.h / 6 * (100 + 200 + 100), 'faces': 6}),
    Case('hand_ruled_back', 'Straight, turned by a corner and back again.', dict(half=5, h=6),
         occt=lambda p: prism(square(p.half, 0), square(p.half, p.h)[1:] + square(p.half, p.h)[:1], square(p.half, 2 * p.h)),
         scad=TWIST + '''q = half * [[1,1], [-1,1], [-1,-1], [1,-1]]; w = [for (i = [1:4]) q[i % 4]];
           skin([for (k = [0:2*s]) [for (i = [0:4*s-1]) k <= s ? mix(side(up(q, 0), i), side(up(w, h), i), k / s)
             : mix(side(up(w, h), i), side(up(q, 2*h), i), k / s - 1)]]);''',
         formula=lambda p: {'volume': p.h / 3 * 400, 'faces': 10}),
    Case('hand_opened', 'Two lines from one corner of a square to two corners of a pentagon.',
         dict(a=[[5, 5], [5, 5], [-5, 5], [-5, -5], [5, -5]], b=CUT, h=6),
         occt=lambda p: prism(at(p.a, 0), at(p.b, p.h)), scad=TWIST + 'twist(up(a, 0), up(b, h));',
         formula=lambda p: {'volume': content(at(p.a, 0), at(p.b, p.h)), 'faces': 7}),
    Case('hand_disc', 'Four lines say where the corners of a square go on a circle: turned by 30 degrees.',
         dict(half=5, r=5, h=6, turn=30), occt=lambda p: square_to_disc(p, pi / 6), scad=ROUND,
         formula=lambda p: {'volume': disc_volume(p, pi / 6), 'faces': 6}),
    Case('hand_vanishing', 'Lines that shrink a side of the outline to a point.',
         dict(a=[[5, 5], [-5, 5], [-5, -5], [5, -5]], b=[[4, 3], [4, 3], [-4, -3], [4, -3]], h=6),
         occt=lambda p: prism(at(p.a, 0), at(p.b, p.h)), scad=TWIST + 'twist(up(a, 0), up(b, h));',
         formula=lambda p: {'volume': content(at(p.a, 0), at(p.b, p.h)), 'faces': 6}),
    Case('crossed_half_turn', 'A slab joined to itself by nearly half a turn: its sides go through each other.',
         dict(a=[[5, 1], [-5, 1], [-5, -1], [5, -1]], b=[[-5, -1], [5, -1], [5, 1.5], [-5, 1]], h=6),
         occt=lambda p: crossed(prism(at(p.a, 0), at(p.b, p.h))), refused=True),
    Case('crossed_hole', 'A straight hole near a corner of a square that is turned by a corner on its way: half way it lies outside.',
         dict(half=5, h=6, hole=[3.5, 3.5, 1]), occt=lambda p: crossed_hole(p), refused=True),
    Case('crossed_swing', 'A hole through four sections that swings out of the outline between the second and the third.',
         dict(half=5, z=[0, 6, 12, 18], x=[0, 3.9, 3.9, 0], r=1), occt=lambda p: crossed_swing(p), refused=True),
]
