# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Construction: a plane by a point and a direction, an axis by a line, where two planes meet, and square to a face."""
import math

import numpy as np
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepPrimAPI import BRepPrimAPI_MakeHalfSpace
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt

from judge import Case
from occt import box, common, cone, cut, cylinder, join, moved, polygon, sphere, turned

# `frame` turns z onto a direction: the judges find any turn that does it, since only round things stand on it.
ALONG = '''
module along(a, d) translate(a) rotate(a = acos(d[2] / norm(d)), v = d[0] == 0 && d[1] == 0 ? [1, 0, 0] : [-d[1], d[0], 0])
    children();
'''


def block(size):
    return moved(box(size), [-s / 2 for s in size])


def unit(v):
    v = np.array(v, float)
    return v / np.linalg.norm(v)


def below(at, up):
    at, up = np.array(at, float), unit(up)
    face = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(*map(float, at)), gp_Dir(*map(float, up)))).Face()
    return BRepPrimAPI_MakeHalfSpace(face, gp_Pnt(*map(float, at - up))).Solid()


CASES = []


# 1: a disc standing on the plane, and the plane cutting a block
def plane_disc(p):
    return cylinder(p.r, p.height, p.at, p.up)


def plane_cut(p):
    return common(block(p.size), below(p.at, p.up))


for name, why, at, up in (('level', 'The plane z = 5.', [0, 0, 5], [0, 0, 1]),
                          ('tilted', 'A slanted direction of any length.', [3, -2, 4], [2, -3, 6]),
                          ('down', 'A direction straight down, on the far side.', [1, 1, -8], [0, 0, -7]),
                          ('sideways', 'A direction along x.', [500, -300, 200], [1e-3, 0, 0])):
    CASES.append(Case('plane_disc_' + name, why + ' A disc stands on it.', dict(at=at, up=up, r=6, height=4),
                      occt=plane_disc, scad=ALONG + 'along(at, up) cylinder(r = r, h = height);',
                      formula=lambda p: {'volume': math.pi * p.r ** 2 * p.height, 'faces': 3, 'edges': 2}, fn=(96, 192, 384)))
for name, at, up in (('tilted', [1, -2, 3], [2, -3, 6]), ('steep', [0, 0, 1], [1, 0.1, 0.1])):
    CASES.append(Case('plane_cut_' + name, 'The plane cuts a block: what lies behind it.',
                      dict(at=at, up=up, size=[40, 30, 20]), occt=plane_cut,
                      scad=ALONG + 'intersection() { translate(-size / 2) cube(size); along(at, up) translate([-200, -200, -400]) cube(400); }'))


# 2: an axis by a line from a to b: a block or a post turned around it, and a ring around it
def axis_turn(p):
    a, b = np.array(p.a, float), np.array(p.b, float)
    solid = moved(block(p.size), p.at) if p.round == 0 else cylinder(p.size[0], p.size[2], p.at)
    return turned(solid, p.degrees, unit(b - a), a)


def axis_ring(p):
    from occt import torus
    return torus(p.ring, p.tube, p.a, np.array(p.b, float) - np.array(p.a, float))


TURN = """
module turning() translate(a) rotate(a = degrees, v = b - a) translate(-a) children();
turning() if (round == 0) translate(at - size / 2) cube(size); else translate(at) cylinder(r = size[0], h = size[2]);
"""
for name, why, a, b, degrees, round_ in (
        ('along_z', 'The line along z beside the body.', [20, 0, 0], [20, 0, 10], 90, 0),
        ('diagonal', 'A third of a turn about a slanted line.', [2, -3, 1], [7, 2, 6], 120, 0),
        ('backwards', 'The line the other way round turns the other way.', [7, 2, 6], [2, -3, 1], 120, 1),
        ('far', 'A short line far from the origin.', [800, 0, 0], [800, 0, 0.01], 270, 0),
        ('slanted', 'Any line and angle: a post is turned.', [2, -3, 1], [9, 4, 12], 137, 1)):
    params = dict(a=a, b=b, degrees=degrees, size=[5, 6, 9] if round_ else [10, 6, 4], at=[1, 2, 3], round=round_)
    more = dict(fn=(96, 192, 384)) if round_ else {}
    CASES.append(Case('axis_turn_' + name, why, params, occt=axis_turn, scad=TURN,
                      formula=lambda p: {'volume': math.pi * 25 * 9} if p.round else {'volume': 240, 'faces': 6, 'edges': 12},
                      **more))
for name, a, b in (('slanted', [2, -3, 1], [9, 4, 12]), ('along_x', [0, 5, 0], [30, 5, 0])):
    CASES.append(Case('axis_ring_' + name, 'A ring around the axis through the line.', dict(a=a, b=b, ring=12, tube=3),
                      occt=axis_ring, scad=ALONG + 'along(a, b - a) rotate_extrude() translate([ring, 0]) circle(tube);',
                      formula=lambda p: {'volume': 2 * math.pi ** 2 * p.ring * p.tube ** 2, 'faces': 1, 'edges': 0},
                      fn=(96, 192, 384)))


# 3: an axis where two planes meet. A bar along it, `length` long, about the place nearest to `middle`.
def meet_line(p):
    n1, n2 = unit(p.up1), unit(p.up2)
    d = unit(np.cross(n1, n2))
    m = np.array([n1, n2, d])
    q = np.linalg.solve(m, [n1 @ np.array(p.at1, float), n2 @ np.array(p.at2, float), d @ np.array(p.middle, float)])
    return q, d


def meet_bar(p):
    q, d = meet_line(p)
    return cylinder(p.r, p.length, q - d * p.length / 2, d)


for name, why, at1, up1, at2, up2 in (
        ('square', 'Two planes at a right angle.', [0, 0, 3], [0, 0, 1], [5, 0, 0], [1, 0, 0]),
        ('roof', 'Two roof planes: their line is the ridge.', [-20, 0, 10], [-0.6, 0, 0.8], [20, 0, 10], [0.6, 0, 0.8]),
        ('slanted', 'Two planes of any direction.', [1, 2, 3], [1, 2, -1], [-2, 1, 4], [2, -1, 3]),
        ('flat_angle', 'Planes that meet at 3 degrees.', [0, 0, 0], [0, 0, 1], [0, 0, 1], [0.0524, 0, 0.9986])):
    params = dict(at1=at1, up1=up1, at2=at2, up2=up2, middle=[0, 0, 0], r=2, length=30)
    CASES.append(Case('meet_' + name, why, params, occt=meet_bar,
                      scad=ALONG + '''
n1 = up1 / norm(up1); n2 = up2 / norm(up2); d = cross(n1, n2) / norm(cross(n1, n2));
function det(a, b, c) = a * cross(b, c);
h = [n1 * at1, n2 * at2, d * middle];
q = (h[0] * cross(n2, d) + h[1] * cross(d, n1) + h[2] * cross(n1, n2)) / det(n1, n2, d);
along(q - d * length / 2, d) cylinder(r = r, h = length);''',
                      formula=lambda p: {'volume': math.pi * p.r ** 2 * p.length}, fn=(96, 192, 384)))


# 4: an axis square to a face at a point: a hole there, `deep` deep.
# target 1: a block turned by `tilt` around `spin`, the point on its upper face; 2: a ball; 3: a bar along y.
def face_hole(p):
    if p.target == 1:
        solid = turned(block(p.size), p.tilt, p.spin)
        up = turned(cylinder(p.r, p.deep + 5, [p.point[0], p.point[1], p.size[2] / 2 - p.deep]), p.tilt, p.spin)
        return cut(solid, up)
    if p.target == 2:
        solid, centre = sphere(p.size[0]), np.zeros(3)
        n = unit(p.point)
    else:
        solid = cylinder(p.size[0], p.size[1], (0, -p.size[1] / 2, 0), (0, 1, 0))
        n = unit([p.point[0], 0, p.point[2]])
    on = (n * p.size[0]) + (0 if p.target == 2 else np.array([0, p.point[1], 0]))
    return cut(solid, cylinder(p.r, p.deep + 5, on - n * p.deep, n))


HOLE = ALONG + '''
if (target == 1) rotate(a = tilt, v = spin) difference() {
    translate(-size / 2) cube(size); translate([point[0], point[1], size[2] / 2 - deep]) cylinder(r = r, h = deep + 5); }
else {
    n = target == 2 ? point / norm(point) : [point[0], 0, point[2]] / norm([point[0], 0, point[2]]);
    on = n * size[0] + (target == 2 ? [0, 0, 0] : [0, point[1], 0]);
    difference() {
        if (target == 2) sphere(size[0]); else rotate([-90, 0, 0]) cylinder(r = size[0], h = size[1], center = true);
        along(on - n * deep, n) cylinder(r = r, h = deep + 5);
    }
}
'''


def square_case(name, why, target, size, point, **more):
    params = dict(target=target, size=size, point=point, r=3, deep=6, tilt=more.pop('tilt', 0), spin=more.pop('spin', [1, 0, 0]))
    CASES.append(Case(name, why, params, occt=face_hole, scad=HOLE, fn=(96, 192, 384), **more))


square_case('square_flat', 'A hole square to the top of a block at a point off its middle.', 1, [40, 30, 20], [7, -5, 10],
            formula=lambda p: {'volume': 24000 - math.pi * 9 * 6})
square_case('square_tilted', 'The same on a tilted block.', 1, [40, 30, 20], [-8, 4, 10], tilt=38, spin=[1, -2, 0.5],
            formula=lambda p: {'volume': 24000 - math.pi * 9 * 6})
square_case('square_ball', 'Square to a ball: the axis goes to its centre.', 2, [20], [2, -3, 6])
square_case('square_bar', 'Square to a bar: the axis meets its axis at a right angle.', 3, [15, 40], [3, 8, 4])
