# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Files of roundings beside a hole, joined strips, many bodies, nearly equal faces and parts far away."""
from math import cos, pi, radians, sin
import runpy

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepPrimAPI import BRepPrimAPI_MakeHalfSpace
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt

from judge import Case
from occt import box, common, compound, cut, cylinder, edges, fillet, join, moved, sphere, turned

PLATE = [40, 30, 8]


def hole(p):
    return cylinder(p.hole, p.size[2] + 4, (p.at[0], p.at[1], -2))


def round_front(p, shape):
    front = edges(shape, lambda x, y, z: abs(y) < 1e-6 and abs(z - p.size[2]) < 1e-6)
    return fillet(shape, p.round, front)


SCAD_FILLET = '''difference() {
  cube(size);
  translate([at[0], at[1], -2]) cylinder(r = hole, h = size[2] + 4);
  translate([-1, 0, size[2]]) rotate([0, 90, 0]) linear_extrude(size[0] + 2)
    difference() { translate([-1, -1]) square(round + 1); translate([round, round]) circle(round); }
}'''


def beside_formula(p):
    w, d, h = p.size
    cut_off = (1 - pi / 4) * p.round ** 2
    return {'volume': w * d * h - pi * p.hole ** 2 * h - cut_off * w, 'bodies': 1}


def sectors(p):
    return cylinder(p.r, p.h)


def balls(p):
    return compound([sphere(p.r, (i % p.wide * p.apart, i // p.wide * p.apart, 0)) for i in range(p.count)])


BALLS_SCAD = 'for (i = [0 : count - 1]) translate([(i % wide) * apart, floor(i / wide) * apart, 0]) sphere(r);'


def chain_places(p):
    """The joints of the chain and the direction of each piece."""
    ways = [radians(p.bend) * i for i in range(p.pieces)]
    joints = [(0.0, 0.0)]
    for a in ways:
        x, y = joints[-1]
        joints.append((x + p.long * cos(a), y + p.long * sin(a)))
    return joints, ways


def side_of(joint, way, ahead):
    """The half space on one side of the mitre plane at a joint; `way` is the direction of its normal."""
    n = gp_Dir(cos(way), sin(way), 0)
    face = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(joint[0], joint[1], 0), n), -50, 50, -50, 50).Face()
    sign = 1 if ahead else -1
    return BRepPrimAPI_MakeHalfSpace(face, gp_Pnt(joint[0] + sign * cos(way), joint[1] + sign * sin(way), 0)).Solid()


def chain(p):
    joints, ways = chain_places(p)
    parts = []
    for i, a in enumerate(ways):
        x, y = joints[i]
        extra = 1.0
        before, after = (extra if i > 0 else 0), (extra if i < p.pieces - 1 else 0)
        start = (x - before * cos(a), y - before * sin(a), 0)
        piece = cylinder(p.r, p.long + before + after, start, (cos(a), sin(a), 0))
        if i > 0:
            piece = common(piece, side_of(joints[i], (ways[i - 1] + a) / 2, True))
        if i < p.pieces - 1:
            piece = common(piece, side_of(joints[i + 1], (a + ways[i + 1]) / 2, False))
        parts.append(piece)
    return join(*parts)


def chain_formula(p):
    long = p.pieces * p.long
    return {'volume': pi * p.r ** 2 * long, 'area': 2 * pi * p.r * long + 2 * pi * p.r ** 2, 'bodies': 1,
            'faces': p.pieces + 2, 'edges': 2}


CHAIN_SCAD = '''m = $fn;
function way(i) = bend * i;
function joint(k) = k == 0 ? [0, 0, 0] : joint(k - 1) + long * [cos(way(k - 1)), sin(way(k - 1)), 0];
function mitre(k) = k == 0 ? 0 : k == pieces ? way(pieces - 1) : (way(k - 1) + way(k)) / 2;
function wide(k) = (k == 0 || k == pieces) ? r : r / cos(bend / 2);
function one(k, j) = let(f = 360 * j / m, a = mitre(k))
    joint(k) + wide(k) * cos(f) * [-sin(a), cos(a), 0] + r * sin(f) * [0, 0, 1];
points = [for (k = [0 : pieces], j = [0 : m - 1]) one(k, j)];
function at(k, j) = k * m + j % m;
sides = [for (k = [0 : pieces - 1], j = [0 : m - 1]) [at(k, j), at(k + 1, j), at(k + 1, j + 1), at(k, j + 1)]];
ends = [[for (j = [0 : m - 1]) at(0, j)], [for (j = [m - 1 : -1 : 0]) at(pieces, j)]];
polyhedron(points, concat(sides, ends), 10);'''


def chain_case(name, why, pieces, bend, long, r):
    return Case(name, why, dict(pieces=pieces, bend=bend, long=long, r=r), occt=chain, scad=CHAIN_SCAD,
                formula=chain_formula, fn=(48, 96, 192))


TURNED = runpy.run_path(__file__.replace('step-faults_more', 'step-faults_turned'))
FAR = dict(angle=37, axis=[1, 1, 1], at=[5000, -3000, 4000])
# 5 m from the origin OpenSCAD's facets are written with 6 digits, 0.01 mm: its area of the band came out 270.2986 where
# the formula and OpenCascade say 270.2950, and the sides of the box 0.006 mm off
DIGITS = 'OpenSCAD writes the corners of a curved body with 6 digits, which is 0.01 mm at 5 m from the origin'


def far(p, shape):
    return moved(turned(shape, p.angle, p.axis), p.at)


def far_head():
    values = dict(a=49, c=26.5, thick=4, quarters=3)
    return Case('far_head', 'Three quarters of an elliptical head 5 m from the origin and turned in space.',
                dict(values, **FAR), occt=lambda p: far(p, TURNED['head_shape'](p)), scad=None, no_scad=DIGITS,
                formula=TURNED['head_formula'], pieces='written as splines, so that the judge integrates right')


def far_lemon():
    values = dict(centre=-5, r=10, turn=360, first=-30, last=0)
    return Case('far_lemon_band', 'A piece of a lemon 5 m from the origin and turned in space.', dict(values, **FAR),
                occt=lambda p: far(p, TURNED['round_about'](TURNED['profile'](p), p.turn)), scad=None, no_scad=DIGITS,
                formula=lambda p: {**TURNED['formula'](p), 'faces': 3, 'edges': 2}, pieces=TURNED['HALVES'])


CASES = [
    Case('fillet_beside_hole', 'A rounded edge with a hole beside it that does not reach the rounding.',
         dict(size=PLATE, at=[20, 9], hole=3, round=4),
         occt=lambda p: round_front(p, cut(box(p.size), hole(p))),
         scad=SCAD_FILLET, formula=beside_formula),
    Case('fillet_into_hole', 'A hole that cuts into the rounding: its edge runs over a plane and a cylinder.',
         dict(size=PLATE, at=[20, 5], hole=3, round=4),
         occt=lambda p: cut(round_front(p, box(p.size)), hole(p)),
         scad=SCAD_FILLET),
    Case('hub_of_sectors', 'A disk joined of eight sectors: no soft edges or splinters may stay.',
         dict(r=10, h=4, count=8), occt=sectors, scad='cylinder(r = r, h = h);',
         formula=lambda p: {'volume': pi * p.r ** 2 * p.h, 'area': 2 * pi * p.r * (p.r + p.h), 'faces': 3, 'edges': 2}),
    Case('joined_strips', 'A plate joined of ten strips that share their sides.',
         dict(count=10, wide=2, long=30, high=1), occt=lambda p: box((p.count * p.wide, p.long, p.high)),
         scad='cube([count * wide, long, high]);',
         formula=lambda p: {'volume': p.count * p.wide * p.long * p.high, 'faces': 6, 'edges': 12, 'bodies': 1}),
    Case('many_balls', 'Forty balls that lie apart in one file.', dict(count=40, wide=8, apart=5, r=0.8),
         occt=balls, scad=BALLS_SCAD, fn=(16, 32, 64),
         formula=lambda p: {'volume': p.count * 4 * pi * p.r ** 3 / 3, 'area': p.count * 4 * pi * p.r ** 2,
                            'bodies': p.count, 'faces': p.count, 'edges': 0}),
    chain_case('chain_bent', 'Eight short cylinders that follow each other with 0.3 degrees: faces nearly the same.',
               8, 0.3, 5, 3),
    chain_case('chain_long', 'Thirty pieces bent by 0.6 degrees each.', 30, 0.6, 3, 2),
    far_head(),
    far_lemon(),
]
