# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Files of bodies whose borders run through the place where a surface or a curve begins."""
from math import acos, pi, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepPrimAPI import BRepPrimAPI_MakeTorus
from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt

from judge import Case
from occt import box, common, cone, cut, cylinder, extrude, frame, join, moved, sphere, torus
from ops.step_faults_help import area_above, area_face, inside_area, length, scad_area

FAR = 200
EXTRUDED = 'intersection() { linear_extrude(h) scale([a, b]) circle(1); translate(%s) cube([400, 400, 40]); }'


def oval(a, b):
    """The face of an ellipse whose long axis runs along x."""
    edge = BRepBuilderAPI_MakeEdge(gp_Elips(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), a, b)).Edge()
    return BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()


def half(shape, axis, sign):
    """The part with x or y of this sign."""
    low = [-FAR, -FAR, -FAR]
    low[axis] = 0 if sign > 0 else -2 * FAR
    return common(shape, box([2 * FAR] * 3, low))


def ellipse_scad(a, b, h, extra):
    return 'intersection() { linear_extrude(%r) scale([%r, %r]) circle(1); %s }' % (h, a, b, extra)


def segment(a, b, y):
    """The area of an ellipse with half axes a and b above the line y."""
    t = y / b
    return a * b * (acos(t) - t * sqrt(1 - t * t))


SPLINE = [[20, 0, 0], [14, 11, 0], [0, 16, 0], [-15, 10, 0], [-21, 0, 0], [-13, -12, 0], [0, -14, 0], [15, -10, 0]]

CASES = [
    Case('ellipse_right_half', 'Half an elliptic prism; its border runs through angle 0 of the ellipse.',
         dict(a=20, b=15, h=2, sign=1),
         occt=lambda p: half(extrude(oval(p.a, p.b), p.h), 0, p.sign),
         scad=EXTRUDED % '[0, -200, -5]',
         formula=lambda p: {'volume': pi * p.a * p.b * p.h / 2, 'faces': 4, 'edges': 6}),
    Case('ellipse_left_half', 'The other half: angle 0 lies in the part that is cut away.',
         dict(a=20, b=15, h=2, sign=-1),
         occt=lambda p: half(extrude(oval(p.a, p.b), p.h), 0, p.sign),
         scad=EXTRUDED % '[-400, -200, -5]',
         formula=lambda p: {'volume': pi * p.a * p.b * p.h / 2, 'faces': 4, 'edges': 6}),
    Case('ellipse_wall_cut', 'An elliptic disk cut lengthwise a little above angle 0.',
         dict(a=92, b=72, h=8, y=2),
         occt=lambda p: common(extrude(oval(p.a, p.b), p.h), box((400, 400, 40), (-200, p.y, -5))),
         scad=EXTRUDED % '[-200, y, -5]',
         formula=lambda p: {'volume': segment(p.a, p.b, p.y) * p.h, 'faces': 4},
         fn=(256, 512, 1024)),
    Case('ellipse_ring_half', 'An elliptic ring cut in halves through angle 0 of both ellipses.',
         dict(a=30, b=20, c=24, d=14, h=5),
         occt=lambda p: half(cut(extrude(oval(p.a, p.b), p.h), extrude(oval(p.c, p.d), p.h)), 1, 1),
         scad='intersection() { linear_extrude(h) difference() { scale([a, b]) circle(1); scale([c, d]) circle(1); } '
              'translate([-200, 0, -5]) cube([400, 400, 40]); }',
         formula=lambda p: {'volume': pi * (p.a * p.b - p.c * p.d) * p.h / 2, 'faces': 6, 'edges': 12}),
    Case('spline_prism_half', 'A prism over a closed spline cut through the place where the spline begins.',
         dict(poles=SPLINE, h=2),
         occt=lambda p: half(extrude(area_face(p.poles), p.h), 1, 1),
         scad=scad_area(SPLINE, 2, 'intersection() { polygon(outline); translate([-200, 0]) square(400); }'),
         formula=lambda p: {'volume': area_above(p.poles) * p.h},
         pieces='one edge of the judge for each piece of the spline; ours is one face for the side'),
    Case('spline_prism_whole', 'The same prism whole: its border is one closed spline.',
         dict(poles=SPLINE, h=2),
         occt=lambda p: extrude(area_face(p.poles), p.h),
         scad=scad_area(SPLINE, 2),
         formula=lambda p: {'volume': inside_area(p.poles) * p.h,
                            'area': 2 * inside_area(p.poles) + length(p.poles, True) * p.h, 'faces': 3, 'edges': 2},
         pieces='one edge of the judge for each piece of the spline; ours is one face for the side'),
    Case('ball_half_seam', 'Half a ball whose flat face holds the seam of the sphere.',
         dict(r=10),
         occt=lambda p: half(sphere(p.r), 1, 1),
         scad='intersection() { sphere(r); translate([-200, 0, -200]) cube(400); }',
         formula=lambda p: {'volume': 2 * pi * p.r ** 3 / 3, 'area': 3 * pi * p.r ** 2, 'faces': 2, 'edges': 1}),
    Case('cylinder_half_seam', 'A cylinder cut lengthwise along its seam.',
         dict(r=8, h=20),
         occt=lambda p: half(cylinder(p.r, p.h), 1, 1),
         scad='intersection() { cylinder(r = r, h = h); translate([-200, 0, -200]) cube(400); }',
         formula=lambda p: {'volume': pi * p.r ** 2 * p.h / 2,
                            'area': pi * p.r ** 2 + pi * p.r * p.h + 2 * p.r * p.h, 'faces': 4, 'edges': 6}),
    Case('cone_half_seam', 'A cut cone halved along its seam.',
         dict(r=9, s=4, h=14),
         occt=lambda p: half(cone(p.r, p.s, p.h), 1, 1),
         scad='intersection() { cylinder(r1 = r, r2 = s, h = h); translate([-200, 0, -200]) cube(400); }',
         formula=lambda p: {'volume': pi * p.h * (p.r ** 2 + p.r * p.s + p.s ** 2) / 6, 'faces': 4, 'edges': 6}),
    Case('torus_half_seam', 'A ring cut in halves through its beginning: the seam runs on the flat faces.',
         dict(ring=20, tube=4),
         occt=lambda p: half(torus(p.ring, p.tube), 1, 1),
         scad='intersection() { rotate_extrude() translate([ring, 0]) circle(tube); '
              'translate([-200, 0, -200]) cube(400); }',
         formula=lambda p: {'volume': pi ** 2 * p.tube ** 2 * p.ring,
                            'area': 2 * pi ** 2 * p.tube * p.ring + 2 * pi * p.tube ** 2, 'faces': 3, 'edges': 2}),
    Case('ring_with_arms', 'A ring with two flat arms that cross the place where the ring begins.',
         dict(ring=32, tube=4, z=4, reach=31, half=2.5),
         occt=lambda p: join(moved(torus(p.ring, p.tube), (0, 0, p.z)),
                             box((2 * p.reach, 2 * p.half, 2 * p.half), (-p.reach, -p.half, p.z - p.half)),
                             box((2 * p.half, 2 * p.reach, 2 * p.half), (-p.half, -p.reach, p.z - p.half))),
         scad='translate([0, 0, z]) rotate_extrude() translate([ring, 0]) circle(tube); '
              'translate([-reach, -half, z - half]) cube([2 * reach, 2 * half, 2 * half]); '
              'translate([-half, -reach, z - half]) cube([2 * half, 2 * reach, 2 * half]);'),
]
