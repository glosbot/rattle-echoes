# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Holes as a drill makes them: to a depth, through, up to a face, with a counterbore, a countersink or a point."""
from math import atan, pi, radians, tan

from OCP.BRepFeat import BRepFeat_MakeCylindricalHole, BRepFeat_NoError
from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt
from judge import Case
from occt import Refused, box, cone, cut, cylinder, extrude, join, moved, polygon

FLAT = dict(tip=0, bore=[0, 0], sink=[0, 0, 0], lean=0)


def drill(p, end=None):
    """The tool with its place in the origin, going down. A little of it stands above the place."""
    r, over = p.d / 2, 1.0
    end = p.depth if end is None else end
    low = r - end * tan(radians(p.lean))
    parts = [cone(r, low, end, up=(0, 0, -1)) if p.lean else cylinder(r, end, up=(0, 0, -1))]
    if p.tip:
        parts.append(cone(low, 0, low / tan(radians(p.tip / 2)), (0, 0, -end), (0, 0, -1)))
    wide = r
    if p.bore[0]:
        wide = p.bore[0] / 2
        parts.append(cylinder(wide, p.bore[1], up=(0, 0, -1)))
    if p.sink[0]:
        wide, slope, recess = p.sink[0] / 2, tan(radians(p.sink[1] / 2)), p.sink[2]
        # Down to where the cone is as wide as the hole
        parts.append(cone(wide, r, (wide - r) / slope, (0, 0, -recess), (0, 0, -1)))
        if recess:
            parts.append(cylinder(wide, recess, up=(0, 0, -1)))
    return join(cylinder(wide, over), *parts)


def drilled(p):
    body, tool = box(p.size), drill(p)
    return cut(body, *[moved(tool, (*at, p.size[2])) for at in p.at])


# The same in OpenSCAD. `cylinder` with two radii is the cone.
TOOL = '''
module tool(end) {
  r = d / 2; low = r - end * tan(lean); wide = max(r, bore[0] / 2, sink[0] / 2);
  cylinder(r = wide, h = 1);
  mirror([0, 0, 1]) {
    cylinder(r1 = r, r2 = low, h = end);
    if (tip > 0) translate([0, 0, end]) cylinder(r1 = low, r2 = 0, h = low / tan(tip / 2));
    if (bore[0] > 0) cylinder(r = bore[0] / 2, h = bore[1]);
    if (sink[0] > 0) {
      if (sink[2] > 0) cylinder(r = sink[0] / 2, h = sink[2]);
      translate([0, 0, sink[2]]) cylinder(r1 = sink[0] / 2, r2 = r, h = (sink[0] / 2 - r) / tan(sink[1] / 2));
    }
  }
}
'''
DRILLED = TOOL + 'difference() { cube(size); for (a = at) translate([a[0], a[1], size[2]]) tool(depth); }'


def plain(name, why, formula=None, **given):
    return Case(name, why, {**FLAT, **given}, occt=drilled, scad=DRILLED, formula=formula)


def feature(body, at, way, r, how, *more):
    """The hole of OpenCascade itself."""
    maker = BRepFeat_MakeCylindricalHole()
    maker.Init(body, gp_Ax1(gp_Pnt(*map(float, at)), gp_Dir(*map(float, way))))
    getattr(maker, how)(float(r), *more)
    if maker.Status() != BRepFeat_NoError:
        raise Refused('BRepFeat_MakeCylindricalHole: %s' % maker.Status())
    maker.Build()
    if maker.Status() != BRepFeat_NoError:
        raise Refused('BRepFeat_MakeCylindricalHole: %s' % maker.Status())
    return maker.Shape()


def channel(p):
    """A pipe with a square opening: two walls one above the other."""
    (x, y, z), t = p.size, p.wall
    return cut(box(p.size), box((x + 2, y - 2 * t, z - 2 * t), (-1, t, t)))


CHANNEL = '''module channel() difference() { cube(size);
  translate([-1, wall, wall]) cube([size[0] + 2, size[1] - 2 * wall, size[2] - 2 * wall]); }
'''


def ramp(p):
    """A block whose upper face rises along x."""
    (x, y, z) = p.size
    side = polygon([(0, 0, 0), (x, 0, 0), (x, 0, z + p.rise), (0, 0, z)])
    return extrude(side, (0, y, 0))


RAMP = '''module ramp() translate([0, size[1], 0]) rotate([90, 0, 0]) linear_extrude(size[1])
  polygon([[0, 0], [size[0], 0], [size[0], size[2] + rise], [0, size[2]]]);
'''


def on_ramp(p):
    x, y, z = p.size
    up = (-p.rise, 0, x)
    return cut(ramp(p), cylinder(p.d / 2, p.depth + 20, (x / 2 - up[0] * p.depth / (x * x + p.rise ** 2) ** .5, y / 2,
                                                       z + p.rise / 2 - up[2] * p.depth / (x * x + p.rise ** 2) ** .5), up))


def leaning(p):
    try:
        return cut(box(p.size), cone(p.d / 2, p.d / 2 - p.depth * tan(radians(p.lean)), p.depth, (*p.at, 10), (0, 0, -1)))
    except Exception as error:      # the maker of the cone does not raise what `occt` knows
        raise Refused('BRepPrimAPI_MakeCone: %s' % error) from None


CASES = [
    plain('straight_blind', 'A flat-bottomed hole to a depth: the simplest one.', size=[30, 20, 12], at=[[10, 9]], d=6,
          depth=7, formula=lambda p: {'volume': 7200 - 63 * pi, 'faces': 8}),
    plain('straight_row', 'Three equal holes at once, at points.', size=[60, 20, 10], at=[[10, 10], [30, 10], [50, 10]],
          d=5, depth=4, formula=lambda p: {'volume': 12000 - 75 * pi, 'faces': 12}),
    plain('straight_hair', 'A hole that leaves a floor of a hundredth of a millimetre.', size=[20, 20, 10], at=[[10, 10]],
          d=8, depth=9.99, formula=lambda p: {'volume': 4000 - 16 * pi * 9.99, 'faces': 8}),
    plain('straight_at_the_side', 'The axis runs in a side face: half a hole.', size=[20, 20, 10], at=[[0, 10]], d=8,
          depth=6, formula=lambda p: {'volume': 4000 - 48 * pi}),
    plain('straight_overlap', 'Two holes that run into each other.', size=[30, 20, 10], at=[[12, 10], [17, 10]], d=8,
          depth=6),
    Case('straight_tiny', 'A hole of a tenth of a millimetre in a plate of half a metre.',
         {**FLAT, **dict(size=[500, 400, 10], at=[[2, 3]], d=0.1, depth=1)}, occt=drilled,
         no_scad='judge.py takes the body for flat: beside this plate the facets of the hole change its volume too little',
         formula=lambda p: {'volume': 2e6 - 0.0025 * pi, 'faces': 8}),
    plain('through_all', 'Deeper than the plate: through.', size=[30, 20, 12], at=[[10, 9]], d=6, depth=15,
          formula=lambda p: {'volume': 7200 - 108 * pi, 'faces': 7}),
    Case('through_both_walls', 'Through all: both walls of a square pipe, as OpenCascade makes its endless hole.',
         dict(size=[40, 20, 20], wall=3, d=6, at=[18, 11]),
         occt=lambda p: feature(channel(p), (*p.at, 20), (0, 0, -1), p.d / 2, 'Perform'),
         scad=CHANNEL + 'difference() { channel(); translate([at[0], at[1], -1]) cylinder(d = d, h = 30); }',
         formula=lambda p: {'volume': 40 * (400 - 196) - 9 * pi * 6}),
    Case('next_first_wall', 'Through the first wall only: the lower wall stays whole.',
         dict(size=[40, 20, 20], wall=3, d=6, at=[18, 11]),
         occt=lambda p: feature(channel(p), (*p.at, 20), (0, 0, -1), p.d / 2, 'PerformThruNext'),
         scad=CHANNEL + 'difference() { channel(); translate([at[0], at[1], 10]) cylinder(d = d, h = 30); }',
         formula=lambda p: {'volume': 40 * (400 - 196) - 9 * pi * 3}),
    Case('next_bent_wall', 'Through one wall of a round tube, from outside to its axis: both ends are bent.',
         dict(r=12, inner=9, length=40, d=5),
         occt=lambda p: cut(cylinder(p.r, p.length), cylinder(p.inner, p.length + 2, (0, 0, -1)),
                            cylinder(p.d / 2, 20, (0, 0, 20), (1, 0, 0))),
         scad='''difference() { cylinder(r = r, h = length); translate([0, 0, -1]) cylinder(r = inner, h = length + 2);
                 translate([0, 0, 20]) rotate([0, 90, 0]) cylinder(d = d, h = 20); }'''),
    Case('face_flat', 'Up to the floor of a square pipe: the wall below the floor stays.',
         dict(size=[40, 20, 20], wall=3, d=16, at=[18, 10]),
         occt=lambda p: cut(channel(p), cylinder(p.d / 2, 18, (*p.at, 3))),
         scad=CHANNEL + 'difference() { channel(); translate([at[0], at[1], wall]) cylinder(d = d, h = 30); }'),
    Case('face_slanted', 'Up to a slanted face of a cavity, which goes on below it: the hole ends in a slanted oval.',
         dict(size=[30, 20, 20], d=6, at=[15, 10], low=4, high=9),
         # The body has a slit from side to side; its lower face is slanted. The upper wall is drilled, the floor is not.
         occt=lambda p: cut(box(p.size), slit(p), cylinder(p.d / 2, 10, (*p.at, 12))),
         scad='''difference() { cube(size); translate([at[0], at[1], 12]) cylinder(d = d, h = 10);
                 translate([0, size[1] + 1, 0]) rotate([90, 0, 0]) linear_extrude(size[1] + 2)
                   polygon([[-1, low], [31, high], [31, 14], [-1, 14]]); }'''),
    Case('face_round', 'Up to the bent wall of a cross hole that is wider: the hole ends in the cylinder.',
         dict(size=[40, 20, 20], cross=6, d=6, at=[20, 10]),
         occt=lambda p: cut(box(p.size), cylinder(p.cross, 42, (-1, 10, 8), (1, 0, 0)), cylinder(p.d / 2, 13, (*p.at, 8))),
         scad='''difference() { cube(size); translate([-1, 10, 8]) rotate([0, 90, 0]) cylinder(r = cross, h = 42);
                 translate([at[0], at[1], 8]) cylinder(d = d, h = 13); }'''),
    plain('bore', 'A counterbore for a screw head over a hole through all.', size=[30, 20, 12], at=[[12, 10]], d=6.6,
          depth=14, bore=[11, 6.4],
          formula=lambda p: {'volume': 7200 - pi * (3.3 ** 2 * 5.6 + 5.5 ** 2 * 6.4), 'faces': 9}),
    plain('bore_blind', 'A counterbore over a blind hole with a point.', size=[30, 20, 20], at=[[12, 10]], d=5, depth=12,
          tip=118, bore=[10, 4], formula=lambda p: {'faces': 6 + 4}),
    plain('bore_two', 'Two counterbores that run into each other over separate holes.', size=[40, 20, 12],
          at=[[14, 10], [23, 10]], d=5, depth=14, bore=[10, 3]),
    plain('bore_shallow', 'A counterbore of a hundredth of a millimetre: only a mark on the face.', size=[20, 20, 10],
          at=[[10, 10]], d=5, depth=12, bore=[9, 0.01]),
    plain('sink', 'A countersink of 90 degrees over a hole through all.', size=[30, 20, 12], at=[[12, 10]], d=5.5,
          depth=14, sink=[10.4, 90, 0], formula=lambda p: {'faces': 8}),
    plain('sink_inch', 'A countersink of 82 degrees with a short cylinder above it.', size=[30, 20, 12], at=[[12, 10]],
          d=6.7564, depth=14, sink=[13, 82, 0.5], formula=lambda p: {'faces': 9}),
    plain('sink_at_the_side', 'A countersink that is cut by a side face in a hyperbola.', size=[30, 20, 12], at=[[4, 10]],
          d=5, depth=14, sink=[11, 90, 0]),
    plain('sink_to_the_floor', 'A countersink as deep as the plate: nothing is left of the straight hole.',
          size=[30, 20, 3], at=[[15, 10]], d=4, depth=5, sink=[10, 90, 0], formula=lambda p: {'faces': 7}),
    plain('tip', 'The point of a common drill of 118 degrees.', size=[30, 20, 20], at=[[12, 10]], d=6, depth=10, tip=118,
          formula=lambda p: {'volume': 12000 - pi * (90 + 9 * 3 / tan(radians(59)) / 3), 'faces': 8}),
    plain('tip_sharp', 'A sharp point of 60 degrees.', size=[30, 20, 20], at=[[12, 10]], d=6, depth=10, tip=60,
          formula=lambda p: {'volume': 12000 - pi * (90 + 9 * 3 / tan(radians(30)) / 3), 'faces': 8}),
    plain('tip_blunt', 'A point of 179 degrees, nearly flat.', size=[30, 20, 20], at=[[12, 10]], d=6, depth=10, tip=179),
    plain('tip_breaks_through', 'Only the point comes out below: the wall ends above the floor.', size=[30, 20, 12],
          at=[[12, 10]], d=8, depth=11, tip=118),
    plain('tip_to_the_end', 'The depth counts to the end of the point.', size=[30, 20, 20], at=[[12, 10]], d=8,
          depth=11, tip=90, to_tip=15),
    plain('lean', 'The wall of a tapered pipe thread leans by 1 in 32.', size=[40, 40, 25], at=[[20, 20]], d=18.5,
          depth=20, lean=float(atan(1 / 32) * 180 / pi), formula=lambda p: {'faces': 8}),
    plain('lean_point', 'A strongly leaning wall with a point.', size=[30, 30, 20], at=[[15, 15]], d=14, depth=10, lean=15,
          tip=118),
    Case('on_a_slope', 'Square to a slanted face.', dict(size=[40, 20, 10], rise=12, d=7, depth=6),
         occt=on_ramp,
         scad=RAMP + '''difference() { ramp(); translate([size[0] / 2, size[1] / 2, size[2] + rise / 2])
                 rotate([0, -atan2(rise, size[0]), 0]) translate([0, 0, -depth]) cylinder(d = d, h = depth + 9); }''',
         formula=lambda p: {'volume': 40 * 20 * 16 - 3.5 ** 2 * pi * 6}),
    Case('upright_in_a_slope', 'Upright into a slanted face: the drill clears what stands above its place.',
         dict(size=[40, 20, 10], rise=12, d=7, depth=6),
         occt=lambda p: cut(ramp(p), cylinder(p.d / 2, 30, (20, 10, 10))),
         scad=RAMP + 'difference() { ramp(); translate([20, 10, 10]) cylinder(d = d, h = 30); }',
         formula=lambda p: {'volume': 40 * 20 * 16 - 3.5 ** 2 * pi * 6}),
    Case('under_a_roof', 'A blind hole in the floor of a slit: the roof above it stays whole.',
         dict(size=[40, 20, 20], wall=5, d=6, at=[18, 11], depth=3),
         occt=lambda p: cut(channel(p), cylinder(p.d / 2, 5, (*p.at, 2))),
         scad=CHANNEL + 'difference() { channel(); translate([at[0], at[1], 2]) cylinder(d = d, h = 5); }',
         formula=lambda p: {'volume': 40 * 300 - 27 * pi}),
    Case('into_a_round_bar', 'Square to the bent side of a bar, with a countersink there.',
         dict(r=15, length=40, d=6, depth=9, sink=[10, 90]),
         occt=lambda p: cut(cylinder(p.r, p.length), cylinder(p.d / 2, 20, (6, 0, 20), (1, 0, 0)),
                            cone(p.d / 2, p.sink[0] / 2, 2, (13, 0, 20), (1, 0, 0)),
                            cylinder(p.sink[0] / 2, 5, (15, 0, 20), (1, 0, 0))),
         scad='''difference() { cylinder(r = r, h = length); translate([r - depth, 0, 20]) rotate([0, 90, 0]) {
                 cylinder(d = d, h = 20); translate([0, 0, depth - 2]) cylinder(d1 = d, d2 = sink[0], h = 2);
                 translate([0, 0, depth]) cylinder(d = sink[0], h = 5); } }'''),
    Case('at_the_centre', 'In the middle of a round boss, found by its edge.',
         dict(size=[30, 30, 5], r=8, high=10, at=[13, 16], d=5, depth=12),
         occt=lambda p: cut(join(box(p.size), cylinder(p.r, p.high + 1, (*p.at, 4))),
                            cylinder(p.d / 2, p.depth, (*p.at, 15 - p.depth))),
         scad='''difference() { union() { cube(size); translate([at[0], at[1], 4]) cylinder(r = r, h = high + 1); }
                 translate([at[0], at[1], 15 - depth]) cylinder(d = d, h = depth + 1); }''',
         formula=lambda p: {'volume': 4500 + 640 * pi - 6.25 * 12 * pi, 'faces': 10}),
    Case('by_two_edges', 'At distances from two edges of a face that do not meet at a right angle.',
         dict(outline=[[0, 0], [40, 0], [30, 25], [5, 20]], high=8, from_edges=[6, 9], d=5),
         occt=lambda p: cut(extrude(polygon(p.outline), p.high), cylinder(p.d / 2, 10, (*beside_edges(p), -1))),
         # The inwards distance from the first edge is y; from the second one it is (x - 40) (-25) + y (-10) over its length.
         scad='''x = 40 - (10 * from_edges[0] + from_edges[1] * sqrt(725)) / 25;
                 difference() { linear_extrude(high) polygon(outline);
                 translate([x, from_edges[0], -1]) cylinder(d = d, h = high + 2); }'''),
    Case('on_an_edge', 'In the middle of an edge: a groove of half a circle.', dict(size=[30, 20, 12], d=6, depth=5),
         occt=lambda p: cut(box(p.size), cylinder(p.d / 2, 9, (15, 0, 7))),
         scad='difference() { cube(size); translate([15, 0, size[2] - depth]) cylinder(d = d, h = 9); }',
         formula=lambda p: {'volume': 7200 - 22.5 * pi}),
    Case('far_away', 'Ten metres from the origin.', dict(size=[30, 20, 12], at=[10000, -8000, 5000], d=6, depth=7),
         occt=lambda p: cut(box(p.size, p.at), cylinder(p.d / 2, 9, (p.at[0] + 15, p.at[1] + 10, p.at[2] + 5))),
         no_scad='its answer comes with 24 bits for each number: at 10000 mm that is 0.001 mm, too rough for the points',
         formula=lambda p: {'volume': 7200 - 63 * pi}),
    Case('clearance_screw', 'The hole for a socket head screw of 6 mm, medium fit: 6.6 mm by ISO 273, 11 mm by DIN 974-1.',
         {**FLAT, **dict(size=[30, 30, 20], at=[[15, 15]], d=6.6, depth=21, bore=[11, 6.4])}, occt=drilled, scad=DRILLED),
    Case('tapped_thread', 'The hole for a thread of 8 mm, 12 mm of it in use: 6.8 mm wide, three pitches deeper.',
         {**FLAT, **dict(size=[30, 30, 25], at=[[15, 15]], d=6.8, depth=15.75, tip=118)}, occt=drilled, scad=DRILLED),
    Case('refused_beside', 'A hole beside the body is refused.', dict(size=[20, 20, 10], at=[30, 10], d=5),
         occt=lambda p: feature(box(p.size), (*p.at, 10), (0, 0, -1), p.d / 2, 'PerformThruNext'), refused=True),
    Case('refused_no_depth', 'A hole without a depth is refused.', dict(size=[20, 20, 10], at=[10, 10], d=5, depth=0),
         occt=lambda p: cut(box(p.size), cylinder(p.d / 2, p.depth, (*p.at, 10))), refused=True),
    Case('refused_leaning', 'A wall that leans so much that it meets itself above the end is refused.',
         dict(size=[20, 20, 10], at=[10, 10], d=4, depth=8, lean=20),
         occt=leaning, refused=True),
]


def slit(p):
    side = polygon([(-1, -1, p.low), (31, -1, p.high), (31, -1, 14), (-1, -1, 14)])
    return extrude(side, (0, p.size[1] + 2, 0))


def beside_edges(p):
    """Where the distance to y = 0 is the first number and that to the second edge the other one."""
    y = p.from_edges[0]
    return 40 - (10 * y + p.from_edges[1] * 725 ** .5) / 25, y
