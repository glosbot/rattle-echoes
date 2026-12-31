# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Wall of a mesh: hollow it, thicken it outwards or both ways, make a plate of an open one, or grow and shrink it."""
from math import cos, pi, sin, sqrt

from OCP import gp
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing
from OCP.BRepOffset import BRepOffset_Mode
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape
from OCP.GeomAbs import GeomAbs_Arc
from OCP.GC import GC_MakeArcOfCircle
from OCP.TopAbs import TopAbs_SHELL

from judge import Case
import occt as o

# Our side reads only the parameters: `points` and `tris` (the mesh, its triangles looking outwards), `op` ('wall' or
# 'offset'), `inside`, `outside` or `distance`, `corners` ('sharp' or 'round'), `within`, `near` (points in one plane) and
# `shade` ('flat' or 'round': a round result is measured without faces and edges). The judges build the solid that must
# come out, from parameters of their own.

SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]


def box(low, size):
    points = [[float(low[k] + (size[k] if i >> k & 1 else 0)) for k in range(3)] for i in range(8)]
    return points, [t for a, b, c, d in SIDES for t in ([a, b, c], [a, c, d])]


def heap(*meshes):
    points, triangles = [], []
    for p, t in meshes:
        triangles += [[i + len(points) for i in tri] for tri in t]
        points += p
    return points, triangles


def prism(outline, z, h, cap):
    """Walls along a way that turns to the left, and both ends out of the triangles `cap` of its corners."""
    n = len(outline)
    points = [[*map(float, p), float(at)] for at in (z, z + h) for p in outline]
    triangles = []
    for a, b, c in cap:
        triangles += [[a, c, b], [n + a, n + b, n + c]]
    for i in range(n):
        j = (i + 1) % n
        triangles += [[i, j, n + j], [i, n + j, n + i]]
    return points, triangles


def square_ring(outer, inner, h):
    """A plate with a square hole, both squares counter-clockwise and their corners beside each other."""
    points = [[*map(float, p), float(z)] for z in (0, h) for p in outer + inner]
    triangles = []
    for i in range(4):
        j = (i + 1) % 4
        # bottom, top, outer wall, wall of the hole
        triangles += [[i, i + 4, j + 4], [i, j + 4, j], [8 + i, 8 + j, 12 + j], [8 + i, 12 + j, 12 + i]]
        triangles += [[i, j, 8 + j], [i, 8 + j, 8 + i], [4 + i, 12 + j, 4 + j], [4 + i, 12 + i, 12 + j]]
    return points, triangles


def rooms_and_bar():
    """Two rooms of 10 x 10 x 10, from x = 0 and x = 20, joined by a bar of 3 x 3 in their middle."""
    points, triangles = [], []

    def quad(a, b, c, d):
        base = len(points)
        points.extend([[float(x) for x in p] for p in (a, b, c, d)])
        triangles.extend([[base, base + 1, base + 2], [base, base + 2, base + 3]])
    ring = [(3.5, 3.5), (6.5, 3.5), (6.5, 6.5), (3.5, 6.5)]
    whole = [(0, 0), (10, 0), (10, 10), (0, 10)]
    for x, side in ((0, 0), (20, 1)):
        holed, plain = (x + 10, x) if side == 0 else (x, x + 10)
        # The four walls along x, then the end away from the bar
        for i in range(4):
            (a, b), (c, d) = whole[i], whole[(i + 1) % 4]
            quad((x, a, b), (x, c, d), (x + 10, c, d), (x + 10, a, b))
        far = [(plain, y, z) for y, z in whole]
        quad(*(far if side == 1 else far[::-1]))
        # The end with the hole: four pieces around it
        for i in range(4):
            j = (i + 1) % 4
            piece = [(holed, *whole[i]), (holed, *whole[j]), (holed, *ring[j]), (holed, *ring[i])]
            quad(*(piece if side == 0 else piece[::-1]))
    for i in range(4):
        (a, b), (c, d) = ring[i], ring[(i + 1) % 4]
        quad((10, a, b), (10, c, d), (20, c, d), (20, a, b))
    return welded(points, triangles)


def welded(points, triangles):
    """Points in one place become one."""
    names, kept, new = {}, [], []
    for p in points:
        if tuple(p) not in names:
            names[tuple(p)] = len(kept)
            kept.append(p)
        new.append(names[tuple(p)])
    return kept, [[new[i] for i in t] for t in triangles]


def given(mesh, op='wall', inside=0.0, outside=0.0, distance=0.0, corners='sharp', within=0.01, near=1e-9,
          shade='flat', **more):
    return dict(points=mesh[0], tris=mesh[1], op=op, inside=inside, outside=outside, distance=distance,
                corners=corners, within=within, near=near, shade=shade, **more)


def grown(shape, by):
    """The offset of a solid with round outer edges, by OpenCascade."""
    maker = BRepOffsetAPI_MakeOffsetShape()
    maker.PerformByJoin(shape, float(by), 1e-7, BRepOffset_Mode.BRepOffset_Skin, False, False, GeomAbs_Arc)
    if not maker.IsDone():
        raise o.Refused('OpenCascade makes no offset')
    made = o.parts(maker.Shape(), TopAbs_SHELL)
    return BRepBuilderAPI_MakeSolid(made[0]).Solid()


def rounded_box(size, t, low=(0, 0, 0)):
    return o.moved(grown(o.box(size), t), low)


def steiner(size, t):
    a, b, c = size
    return a * b * c + 2 * (a * b + b * c + c * a) * t + pi * (a + b + c) * t * t + 4 / 3 * pi * t ** 3


def steiner_area(size, t):
    a, b, c = size
    return 2 * (a * b + b * c + c * a) + 2 * pi * (a + b + c) * t + 4 * pi * t * t


def surface(a, b, c):
    return 2 * (a * b + b * c + c * a)


def shell(size, t):
    """The box outside, a room of `t` less on every side."""
    return o.cut(o.box(size), o.box([s - 2 * t for s in size], [t] * 3))


def hollow_case(name, why, size, t, at=(0, 0, 0), **more):
    inner = [s - 2 * t for s in size]
    occt = lambda p: o.moved(shell(p.size, p.inside), p.at)
    scad = 'translate(at) difference() { cube(size); translate([inside, inside, inside]) cube(size - 2 * inside * [1, 1, 1]); }'
    return Case(name, why, given(box(at, size), inside=t, size=size, at=list(at), **more), occt=occt, scad=scad,
                formula=lambda p: {'volume': size[0] * size[1] * size[2] - inner[0] * inner[1] * inner[2],
                                   'area': surface(*size) + surface(*inner), 'bodies': 1, 'cavities': 1, 'faces': 12})


# Scad of a box that is round at its edges and corners: the hull of eight balls
COARSE = (24, 48, 96)
BALLS = '''module rounded(low, size, r) hull() {
  for (x = [0, 1], y = [0, 1], z = [0, 1])
    translate(low + [x * size[0], y * size[1], z * size[2]]) sphere(r); }
'''

L = [[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]]
L_CAP = [[3, 4, 5], [3, 5, 0], [3, 0, 1], [3, 1, 2]]


def l_solid(h=10, z=0):
    return o.moved(o.extrude(o.polygon(L), h), (0, 0, z))


def l_room(t):
    """What lies farther than `t` inside the skin of the L: its sides moved inwards, with a quarter of a circle of radius
    `t` around the inner corner."""
    def p(x, y):
        return gp.gp_Pnt(x, y, t)
    corners = [p(t, t), p(30 - t, t), p(30 - t, 10 - t), p(10, 10 - t), p(10 - t, 10), p(10 - t, 25 - t), p(t, 25 - t)]
    wire = BRepBuilderAPI_MakeWire()
    mid = gp.gp_Pnt(10 - t / sqrt(2), 10 - t / sqrt(2), t)
    for i, a in enumerate(corners):
        b = corners[(i + 1) % len(corners)]
        if i == 3:
            wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(a, mid, b).Value()).Edge())
        else:
            wire.Add(BRepBuilderAPI_MakeEdge(a, b).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return o.extrude(face, 10 - 2 * t)


L_AREA = 30 * 10 + 10 * 15


def l_room_volume(t):
    arm = 10 - 2 * t
    sides = (30 - 2 * t) * arm + (25 - 2 * t - arm) * arm
    return (sides + t * t - pi * t * t / 4) * (10 - 2 * t)


L_SCAD = 'module l() polygon([[0, 0], [30, 0], [30, 10], [10, 10], [10, 25], [0, 25]]);\n'

# The integer matrix of a turned box: its columns are the axes, over the divisor
THIRDS = [[2, -1, 2], [2, 2, -1], [-1, 2, 2]]


def turned(mesh, centre, m=THIRDS, d=3):
    points = [[c + sum(m[i][k] * p[k] for k in range(3)) / d for i, c in enumerate(centre)] for p in mesh[0]]
    return points, mesh[1]


def turned_box(size, centre):
    return turned(box([-s / 2 for s in size], size), centre)


def placed_box(size, centre, m=THIRDS, d=3):
    change = gp.gp_Trsf()
    change.SetValues(*[x for i in range(3) for x in (*[m[i][k] / d for k in range(3)], centre[i])])
    return o.placed(o.box(size, [-s / 2 for s in size]), change)


TURN = ('module turned(size) multmatrix([[2/3, -1/3, 2/3, centre[0]], [2/3, 2/3, -1/3, centre[1]], '
        '[-1/3, 2/3, 2/3, centre[2]]]) cube(size, center = true);\n')

TRI = [[0, 0], [24, 0], [0, 18]]                        # inradius 6, incentre (6, 6)


def tri_prism(factor, z, h):
    """The triangle of 24, 18 and 30 around its incentre, larger or smaller by `factor`, from z upwards."""
    return o.moved(o.extrude(o.polygon([[6 + factor * (x - 6), 6 + factor * (y - 6)] for x, y in TRI]), h), (0, 0, z))


SCAD_TRI = ('module tri(f, z, h) translate([0, 0, z]) linear_extrude(h) '
            'polygon([for (p = [[0, 0], [24, 0], [0, 18]]) [6, 6] + f * (p - [6, 6])]);\n')

RING = square_ring([[0, 0], [20, 0], [20, 20], [0, 20]], [[8.5, 8.5], [11.5, 8.5], [11.5, 11.5], [8.5, 11.5]], 10)


def ring_solid():
    return o.cut(o.box([20, 20, 10]), o.box([3, 3, 12], [8.5, 8.5, -1]))


def bulge(x, out):
    """What the room of one side holds beyond the eroded box: a prism towards the opening of the bar, less the
    cylinders of radius 2 around the four rims of the opening at x = `x`. `out` is 1 towards +x, -1 towards -x."""
    piece = o.box([2, 3, 3], [x - (2 if out > 0 else 0), 3.5, 3.5])
    for at, up in (((x, 3.5, 3.0), (0, 0, 1)), ((x, 6.5, 3.0), (0, 0, 1)), ((x, 3.0, 3.5), (0, 1, 0)),
                   ((x, 3.0, 6.5), (0, 1, 0))):
        piece = o.cut(piece, o.cylinder(2, 4, at, up))
    return piece


def dumbbell_room():
    return o.compound([o.join(o.box([6, 6, 6], [2, 2, 2]), bulge(10, 1)),
                       o.join(o.box([6, 6, 6], [22, 2, 2]), bulge(20, -1))])


DUMBBELL = '''module bulge(x, out) difference() {
  translate([x - (out > 0 ? 2 : 0), 3.5, 3.5]) cube([2, 3, 3]);
  for (at = [[[x, 3.5, 3], [0, 0, 0]], [[x, 6.5, 3], [0, 0, 0]], [[x, 3, 3.5], [-90, 0, 0]], [[x, 3, 6.5], [-90, 0, 0]]])
    translate(at[0]) rotate(at[1]) cylinder(r = 2, h = 4); }
difference() {
  union() { cube(10); translate([9, 3.5, 3.5]) cube([12, 3, 3]); translate([20, 0, 0]) cube(10); }
  translate([2, 2, 2]) cube(6); translate([22, 2, 2]) cube(6);
  bulge(10, 1); bulge(20, -1);
}
'''


def dumbbell():
    whole = o.join(o.box([10, 10, 10]), o.box([12, 3, 3], [9, 3.5, 3.5]), o.box([10, 10, 10], [20, 0, 0]))
    return o.cut(whole, dumbbell_room())


def open_box(size=(20, 16, 12)):
    """A box without its top."""
    points, triangles = box([0, 0, 0], size)
    return points, triangles[:2] + triangles[4:]


def flat_sheet():
    points = [[0.0, 0, 0], [20.0, 0, 0], [20.0, 16.0, 0], [0.0, 16.0, 0]]
    return points, [[0, 1, 2], [0, 2, 3]]


def bent_sheet():
    """A floor that looks down and a wall at x = 0 that looks towards -x."""
    points = [[0.0, 0, 0], [20.0, 0, 0], [20.0, 16.0, 0], [0.0, 16.0, 0], [0.0, 0, 12.0], [0.0, 16.0, 12.0]]
    return points, [[0, 3, 2], [0, 2, 1], [0, 4, 5], [0, 5, 3]]


BENT = [[-2, -2], [20, -2], [20, 0], [0, 0], [0, 12], [-2, 12]]


def bent_solid(t):
    face = o.polygon([(x, 0, z) for x, z in BENT])
    return o.extrude(face, (0, 16, 0))


def flat_block(size):
    """A block with a side of length 0 or less, which OpenCascade does not make."""
    try:
        return o.box(size)
    except Exception as error:
        raise o.Refused('no block of %s: %s' % (size, type(error).__name__)) from None


def open_shell_solid(p):
    """A solid out of an open shell, which is no proper shape."""
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for tri in p.tris:
        sewing.Add(o.polygon([p.points[int(i)] for i in tri]))
    sewing.Perform()
    shape = BRepBuilderAPI_MakeSolid(o.parts(sewing.SewedShape(), TopAbs_SHELL)[0]).Solid()
    o.check(shape)
    return grown(shape, p.distance)


CASES = [
    hollow_case('hollow_box', 'A box with a wall of 2 mm inside: eight sharp inner corners.', [20, 16, 12], 2),
    hollow_case('walls_nearly_touch', 'The two walls of 2 mm are 0.04 mm apart, the room is a thin slot.',
                [20, 16, 4.04], 2, within=0.001),
    hollow_case('tiny_box', 'A cube of 0.125 mm with a wall of 1/32 mm, where an absolute tolerance would fail.',
                [0.125] * 3, 0.03125, within=0.0001, near=1e-9),
    hollow_case('far_box', 'The same hollow box 10 m away: nothing may lose its digits.', [20, 16, 12], 2,
                at=(10000, 10000, 10000)),
    Case('outside_sharp', 'A wall of 2 mm around a box with sharp outer edges.',
         given(box([0, 0, 0], [20, 16, 12]), outside=2.0, size=[20, 16, 12]),
         occt=lambda p: o.cut(o.box([24, 20, 16], [-2, -2, -2]), o.box(p.size)),
         scad='difference() { translate([-2, -2, -2]) cube([24, 20, 16]); cube(size); }',
         formula=lambda p: {'volume': 24 * 20 * 16 - 20 * 16 * 12, 'faces': 12, 'cavities': 1}),
    Case('outside_round', 'A wall of 1 mm around a box with round outer edges: a quarter round at each edge.',
         given(box([0, 0, 0], [40, 30, 20]), outside=1.0, corners='round', within=0.0001, shade='round',
               size=[40, 30, 20]),
         fn=COARSE, occt=lambda p: o.cut(rounded_box(p.size, p.outside), o.box(p.size)),
         scad=BALLS + 'difference() { rounded([0, 0, 0], size, outside); cube(size); }',
         formula=lambda p: {'volume': steiner([40, 30, 20], 1) - 24000,
                            'area': steiner_area([40, 30, 20], 1) + surface(40, 30, 20), 'cavities': 1, 'bodies': 1}),
    Case('both_sides', 'A wall of 1 mm inside and 1.5 mm outside of a box.',
         given(box([0, 0, 0], [20, 16, 12]), inside=1.0, outside=1.5),
         occt=lambda p: o.cut(o.box([23, 19, 15], [-1.5] * 3), o.box([18, 14, 10], [1, 1, 1])),
         scad='difference() { translate([-1.5, -1.5, -1.5]) cube([23, 19, 15]); translate([1, 1, 1]) cube([18, 14, 10]); }',
         formula=lambda p: {'volume': 23 * 19 * 15 - 18 * 14 * 10, 'faces': 12, 'cavities': 1}),
    Case('both_sides_round', 'The same with round outer edges.',
         given(box([0, 0, 0], [20, 16, 12]), inside=1.0, outside=1.5, corners='round', within=0.0001, shade='round',
               size=[20, 16, 12]),
         fn=COARSE, occt=lambda p: o.cut(rounded_box(p.size, p.outside), o.box([18, 14, 10], [1, 1, 1])),
         scad=BALLS + 'difference() { rounded([0, 0, 0], size, outside); translate([1, 1, 1]) cube([18, 14, 10]); }',
         formula=lambda p: {'volume': steiner([20, 16, 12], 1.5) - 18 * 14 * 10, 'cavities': 1}),
    Case('l_inside', 'An L with a wall inside: along its inner edge the room is a quarter round.',
         given(prism(L, 0, 10, L_CAP), inside=1.0, within=0.0001, corners='round', shade='round'),
         occt=lambda p: o.cut(l_solid(), l_room(p.inside)),
         scad=L_SCAD + 'difference() { linear_extrude(10) l(); translate([0, 0, inside]) linear_extrude(10 - 2 * inside) offset(r = -inside) l(); }',
         formula=lambda p: {'volume': L_AREA * 10 - l_room_volume(1.0), 'cavities': 1, 'bodies': 1}),
    Case('l_outside_round', 'An L with a round wall outside; its inner edge stays sharp.',
         given(prism(L, 0, 10, L_CAP), outside=1.0, corners='round', within=0.0001, shade='round'),
         fn=COARSE, occt=lambda p: o.cut(o.join(rounded_box([30, 10, 10], p.outside), rounded_box([10, 25, 10], p.outside)),
                              l_solid()),
         scad=L_SCAD + BALLS + 'difference() { union() { rounded([0, 0, 0], [30, 10, 10], outside); rounded([0, 0, 0], [10, 25, 10], outside); } linear_extrude(10) l(); }'),
    Case('l_outside_sharp', 'An L with a sharp wall outside.',
         given(prism(L, 0, 10, L_CAP), outside=2.0),
         occt=lambda p: o.cut(o.join(o.box([34, 14, 14], [-2, -2, -2]), o.box([14, 29, 14], [-2, -2, -2])), l_solid()),
         scad=L_SCAD + 'difference() { union() { translate([-2, -2, -2]) cube([34, 14, 14]); translate([-2, -2, -2]) cube([14, 29, 14]); } linear_extrude(10) l(); }',
         formula=lambda p: {'volume': (34 * 14 + 14 * 15) * 14 - L_AREA * 10, 'faces': 16, 'cavities': 1}),
    Case('flat_plate', 'An open rectangle becomes a plate, 2 mm above and 1 mm below it.',
         given(flat_sheet(), outside=2.0, inside=1.0),
         occt=lambda p: o.box([20, 16, 3], [0, 0, -1]),
         scad='translate([0, 0, -1]) cube([20, 16, 3]);',
         formula=lambda p: {'volume': 960, 'faces': 6, 'bodies': 1, 'cavities': 0}),
    Case('bent_plate', 'An open sheet bent at a right angle, thickened to the side it looks to: the rims stay straight.',
         given(bent_sheet(), outside=2.0),
         occt=lambda p: bent_solid(p.outside),
         scad='translate([0, 16, 0]) rotate([90, 0, 0]) linear_extrude(16) polygon([[-2, -2], [20, -2], [20, 0], [0, 0], [0, 12], [-2, 12]]);',
         formula=lambda p: {'volume': 16 * (22 * 2 + 12 * 2), 'faces': 8, 'bodies': 1}),
    Case('open_box_plate', 'A box without a top gets a wall outside: the rim is flat.',
         given(open_box(), outside=2.0),
         occt=lambda p: o.cut(o.box([24, 20, 14], [-2, -2, -2]), o.box([20, 16, 14])),
         scad='difference() { translate([-2, -2, -2]) cube([24, 20, 14]); cube([20, 16, 14]); }',
         formula=lambda p: {'volume': 24 * 20 * 14 - 20 * 16 * 12, 'bodies': 1, 'cavities': 0}),
    Case('wedge_outside', 'A prism over a triangle with a slanted side gets a sharp wall outside.',
         given(prism(TRI, 0, 10, [[0, 1, 2]]), outside=2.0),
         occt=lambda p: o.cut(tri_prism(4 / 3, -2, 14), tri_prism(1, 0, 10)),
         scad=SCAD_TRI + 'difference() { tri(4 / 3, -2, 14); tri(1, 0, 10); }',
         formula=lambda p: {'volume': 384 * 14 - 216 * 10, 'faces': 10, 'cavities': 1}),
    Case('wedge_inside', 'The same prism hollow with a wall of 1.5 mm.',
         given(prism(TRI, 0, 10, [[0, 1, 2]]), inside=1.5),
         occt=lambda p: o.cut(tri_prism(1, 0, 10), tri_prism(0.75, 1.5, 7)),
         scad=SCAD_TRI + 'difference() { tri(1, 0, 10); tri(0.75, 1.5, 7); }',
         formula=lambda p: {'volume': 216 * 10 - 121.5 * 7, 'faces': 10, 'cavities': 1}),
    Case('two_boxes', 'Two separate boxes in one mesh: two bodies, each with a hollow.',
         given(heap(box([0, 0, 0], [10, 10, 10]), box([14, 0, 0], [8, 12, 6])), inside=1.0),
         occt=lambda p: o.compound([shell([10, 10, 10], 1), o.moved(shell([8, 12, 6], 1), (14, 0, 0))]),
         scad='difference() { cube(10); translate([1, 1, 1]) cube(8); } translate([14, 0, 0]) difference() { cube([8, 12, 6]); translate([1, 1, 1]) cube([6, 10, 4]); }',
         formula=lambda p: {'volume': 1000 - 512 + 576 - 240, 'bodies': 2, 'cavities': 2, 'faces': 24}),
    Case('bar_between_rooms', 'Two rooms joined by a bar thinner than two walls: two hollows with a bulge at the opening.',
         given(rooms_and_bar(), inside=2.0, within=0.0001, corners='round', shade='round'),
         occt=lambda p: dumbbell(), scad=DUMBBELL),
    Case('hole_closes', 'A square ring whose hole of 3 mm the wall of 2 mm outside closes.',
         given(RING, outside=2.0),
         occt=lambda p: o.cut(o.box([24, 24, 14], [-2, -2, -2]), ring_solid()),
         scad='difference() { translate([-2, -2, -2]) cube([24, 24, 14]); difference() { cube([20, 20, 10]); translate([8.5, 8.5, -1]) cube([3, 3, 12]); } }',
         formula=lambda p: {'volume': 24 * 24 * 14 - (4000 - 90), 'cavities': 1, 'bodies': 1}),
    Case('offset_larger', 'A turned box grows by 3 mm with sharp edges.',
         given(turned_box([12, 18, 24], [1, 2, 3]), op='offset', distance=3.0, centre=[1, 2, 3], size=[12, 18, 24]),
         occt=lambda p: placed_box([s + 6 for s in p.size], p.centre),
         scad=TURN + 'turned([18, 24, 30]);',
         formula=lambda p: {'volume': 18 * 24 * 30, 'faces': 6}),
    Case('offset_smaller', 'The turned box shrinks by 3 mm.',
         given(turned_box([12, 18, 24], [1, 2, 3]), op='offset', distance=-3.0, centre=[1, 2, 3]),
         occt=lambda p: placed_box([6, 12, 18], p.centre),
         scad=TURN + 'turned([6, 12, 18]);',
         formula=lambda p: {'volume': 6 * 12 * 18, 'faces': 6}),
    Case('offset_round', 'A box grows by 2 mm with round edges.',
         given(box([0, 0, 0], [40, 30, 20]), op='offset', distance=2.0, corners='round', within=0.0001, shade='round',
               size=[40, 30, 20]),
         fn=COARSE, occt=lambda p: rounded_box(p.size, p.distance), scad=BALLS + 'rounded([0, 0, 0], size, distance);',
         formula=lambda p: {'volume': steiner([40, 30, 20], 2), 'area': steiner_area([40, 30, 20], 2)}),
    Case('no_hollow', 'A wall of 5 mm inside a cube of 10 mm: the walls meet and no room is left.',
         given(box([0, 0, 0], [10, 10, 10]), inside=5.0), refused=True, occt=lambda p: flat_block([10 - 2 * p.inside] * 3)),
    Case('open_offset', 'An open mesh cannot grow.',
         given(open_box((10, 10, 10)), op='offset', distance=1.0), refused=True, occt=open_shell_solid),
    Case('no_thickness', 'A wall of thickness 0.',
         given(box([0, 0, 0], [10, 10, 10])), refused=True, occt=lambda p: flat_block([10, 10, p.inside])),
]
