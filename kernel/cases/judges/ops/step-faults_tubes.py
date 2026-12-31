# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Files of wires along closed splines, coils and open splines, and of grooves along them in a plate and in a ball."""
from math import acos, asin, cos, pi, sin, sqrt

from OCP.BRep import BRep_Builder
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
from OCP.BRepLib import BRepLib
from OCP.Geom import Geom_CylindricalSurface
from OCP.Geom2d import Geom2d_Line
from OCP.gp import gp_Ax3, gp_Dir2d, gp_Pnt2d

from judge import Case
from occt import box, cut, moved, sphere, torus
from ops.step_faults_help import RINGS, TUBE, knots_open, length, pipe, scad_tube, wire

FLAT = [[20, 0, 0], [14, 11, 0], [0, 16, 0], [-15, 10, 0], [-21, 0, 0], [-13, -12, 0], [0, -14, 0], [15, -10, 0]]
SPACE = [[20, 0, 0], [14, 14, 6], [0, 18, 0], [-14, 12, -6], [-20, 0, 0], [-13, -13, 6], [0, -17, 0], [13, -13, -6]]
OPEN = [[0, 0, 0], [8, 10, 2], [18, -4, 6], [28, 8, 8], [40, -6, 4], [50, 4, 0]]
EACH = 'one edge of the judge for each piece of the spline; ours is one face for the whole wire'
CUT = 'the judge has pieces of faces where ours has one'


def tube_formula(closed):
    def formula(p):
        long = length(p.poles, closed)
        ends = 0 if closed else 2 * pi * p.r ** 2
        return {'volume': pi * p.r ** 2 * long, 'area': 2 * pi * p.r * long + ends, 'bodies': 1}
    return formula


def tube(name, why, poles, closed, r):
    return Case(name, why, dict(poles=poles, r=r), occt=lambda p: pipe(wire(p.poles, closed), p.r),
                scad=scad_tube(poles, closed, r), formula=tube_formula(closed), pieces=EACH, fn=(24, 48, 96))


def helix(radius, pitch, turns):
    """An exact helix as a straight line on a cylinder."""
    surface = Geom_CylindricalSurface(gp_Ax3(), radius)
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(2 * pi, pitch))
    long = turns * sqrt((2 * pi) ** 2 + pitch ** 2)
    edge = BRepBuilderAPI_MakeEdge(line, surface, 0.0, long).Edge()
    BRepLib.BuildCurves3d_s(edge, 1e-10)
    return BRepBuilderAPI_MakeWire(edge).Wire()


def coil_formula(p):
    long = p.turns * sqrt((2 * pi * p.radius) ** 2 + p.pitch ** 2)
    return {'volume': pi * p.r ** 2 * long, 'area': 2 * pi * p.r * long + 2 * pi * p.r ** 2, 'bodies': 1}


def scad_coil(radius, pitch, turns, r):
    head = 'R = %r; P = %r; r = %r; count = %r; closed = false; n = ceil(count * 2 * $fn) + 1;\n' % (
        radius, pitch, r, turns)
    head += ('function pt(t) = [R * cos(360 * t), R * sin(360 * t), P * t];\n'
             'function way(t) = [-2 * PI * R * sin(360 * t), 2 * PI * R * cos(360 * t), P];\n'
             'function unit(v) = v / norm(v);\n')
    return head + RINGS


def coil(name, why, radius, pitch, turns, r):
    return Case(name, why, dict(radius=radius, pitch=pitch, turns=turns, r=r),
                occt=lambda p: pipe(helix(p.radius, p.pitch, p.turns), p.r),
                scad=scad_coil(radius, pitch, turns, r), formula=coil_formula, pieces=CUT, fn=(24, 48, 96))


def plate(p):
    return box((p.size[0], p.size[1], p.size[2]), (-p.size[0] / 2, -p.size[1] / 2, -p.size[2]))


def grooved_formula(p, long):
    w, d, h = p.size
    return {'volume': w * d * h - pi * p.r ** 2 * long / 2,
            'area': 2 * (w * d + w * h + d * h) - 2 * p.r * long + pi * p.r * long, 'bodies': 1}


PLATE = 'translate([-size[0] / 2, -size[1] / 2, -size[2]]) cube(size);'


def ball_great(p):
    big, r = p.ball, p.r
    turn = 2 * asin(r / (2 * big))
    a0 = acos(-r / (2 * big))
    return {'volume': 4 * pi * big ** 3 / 3 - (pi ** 2 * big * r ** 2 - 2 * pi * r ** 3),
            'area': 4 * pi * big ** 2 * (1 - sin(turn)) + 2 * pi * r * (big * (2 * pi - 2 * a0) - 2 * r * sin(a0)),
            'bodies': 1, 'faces': 3, 'edges': 2}


def tilted_torus(p, ring, high):
    up = p.axis
    long = sqrt(sum(x * x for x in up))
    return torus(ring, p.r, [high * x / long for x in up], up)


# A circle of the radius `ring` around the axis `axis`, `high` from the origin along it, as an OpenSCAD torus.
SCAD_TORUS = ('a = axis / norm(axis); translate(a * %s) rotate([0, acos(a[2]), atan2(a[1], a[0])]) '
              'rotate_extrude() translate([%s, 0]) circle(r);')

CASES = [
    tube('tube_closed_flat', 'A wire along a closed spline in a plane: the file has a face closed both ways.',
         FLAT, True, 1),
    tube('tube_closed_space', 'A wire along a closed spline in space, whose seam runs through its beginning.',
         SPACE, True, 1.5),
    tube('tube_open_space', 'An open wire along a spline with two flat ends.', OPEN, False, 1),
    coil('coil_three_turns', 'A round wire wound three times: a long face on a spline surface.', 6, 3, 3, 0.8),
    coil('coil_eight_turns', 'A longer spring, which once needed millions of triangles to be read back.',
         6, 2.5, 8, 0.5),
    Case('tube_cut_level', 'An open wire along a spline cut by a level plane: edges on a spline face.',
         dict(poles=OPEN, r=1.5, z=3),
         occt=lambda p: cut(pipe(wire(p.poles, False), p.r), box((200, 200, 100), (-100, -100, p.z))),
         scad=scad_tube(OPEN, False, 1.5).replace('polyhedron(points, concat(sides, ends), 10);',
             'difference() { polyhedron(points, concat(sides, ends), 10); '
             'translate([-100, -100, z]) cube([200, 200, 100]); }'),
         pieces=CUT, fn=(24, 48, 96), wider={'box': 2e-3},
         wider_why='the box is that of the facets, which can be 0.002 mm too small'),
    Case('groove_plate_spline', 'A half round groove along a closed spline in a flat plate.',
         dict(poles=FLAT, r=1.5, size=[60, 50, 8]),
         occt=lambda p: cut(plate(p), pipe(wire(p.poles, True), p.r)),
         scad=scad_tube(FLAT, True, 1.5).replace('polyhedron(points, concat(sides, ends), 10);',
             'difference() { %s polyhedron(points, concat(sides, ends), 10); }' % PLATE),
         formula=lambda p: grooved_formula(p, length(p.poles, True)), pieces=EACH, fn=(24, 48, 96)),
    Case('groove_plate_circle', 'A half round groove along a circle in a flat plate.',
         dict(ring=15, r=1.5, size=[60, 50, 8]),
         occt=lambda p: cut(plate(p), torus(p.ring, p.r)),
         scad='difference() { %s rotate_extrude() translate([ring, 0]) circle(r); }' % PLATE,
         formula=lambda p: grooved_formula(p, 2 * pi * p.ring)),
    Case('groove_ball_great', 'A round groove along a great circle of a ball.',
         dict(ball=10, r=1, axis=[0.3, 0.2, 1]),
         occt=lambda p: cut(sphere(p.ball), tilted_torus(p, p.ball, 0)),
         scad='difference() { sphere(ball); %s }' % (SCAD_TORUS % ('0', 'ball')),
         formula=ball_great, fn=(96, 192, 384)),
    Case('groove_ball_small', 'A round groove along a small circle of a ball, away from its middle.',
         dict(ball=10, r=1.2, high=6, ring=8, axis=[0.3, 0.2, 1]),
         occt=lambda p: cut(sphere(p.ball), tilted_torus(p, p.ring, p.high)),
         scad='difference() { sphere(ball); %s }' % (SCAD_TORUS % ('high', 'ring')), fn=(96, 192, 384)),
]
