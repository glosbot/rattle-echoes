# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""`projection()` of OpenSCAD: the shadow of a body on z = 0, and its cut there, pushed up 1 mm as a body again."""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from openscad_stretched import divided
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt

X = (1, 0, 0)


def ellipse(centre, along_x, along_y):
    """A flat face in z = 0 with half axes along x and along y."""
    if abs(along_x - along_y) < 1e-12:
        return occt.disc(along_x, (centre[0], centre[1], 0))
    big, small, x = (along_x, along_y, (1, 0, 0)) if along_x >= along_y else (along_y, along_x, (0, 1, 0))
    round = gp_Elips(gp_Ax2(gp_Pnt(centre[0], centre[1], 0), gp_Dir(0, 0, 1), gp_Dir(*x)), big, small)
    wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(round).Edge()).Wire()
    return BRepBuilderAPI_MakeFace(wire, True).Face()


def rectangle(x0, y0, x1, y1):
    return occt.polygon([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])


def up(*faces):
    """Flat faces pushed up 1 mm and joined."""
    whole = occt.extrude(faces[0], 1)
    for face in faces[1:]:
        whole = occt.join(whole, occt.extrude(face, 1))
    return whole


def case(name, why, cut, body, flat, area, faces=None, fn=(48, 96, 192), **given):
    """`body` is the OpenSCAD text, `flat` the faces of the answer by hand, `area` their total by hand."""
    scad = 'linear_extrude(1) projection(cut=%s) %s' % ('true' if cut else 'false', body)
    given = dict(given, cut=int(cut))
    def known(p):
        found = {'volume': area(p)}
        if faces:
            found.update(faces=faces[0], edges=faces[1])
        return found

    if faces:
        return Case(name, why, given, occt=lambda p: divided(up(*flat(p))), scad=scad, formula=known, fn=fn,
                    pieces='OpenCascade has to divide an elliptic face to measure it')
    return Case(name, why, given, occt=lambda p: up(*flat(p)), scad=scad, formula=known, fn=fn)


def tilted(p):
    """The shadow of a cylinder that leans by `lean` degrees about y: two ellipses and a rectangle between their centres."""
    a, r, h = math.radians(p.lean), p.r, p.h
    reach = h * math.sin(a)
    return [ellipse((0, 0), r * math.cos(a), r), ellipse((reach, 0), r * math.cos(a), r), rectangle(0, -r, reach, r)]


CASES = [
    case('box_shadow', 'The shadow of a box away from the origin is its footprint.', False,
         'translate(at) cube(size);', lambda p: [rectangle(p.at[0], p.at[1], p.at[0] + p.size[0], p.at[1] + p.size[1])],
         lambda p: p.size[0] * p.size[1], size=[12, 7, 5], at=[3, -2, 8]),
    case('drilled_shadow', 'A hole that goes through stays a hole in the shadow.', False,
         'difference() { cube(size); translate([size[0]/2, size[1]/2, -1]) cylinder(r=r, h=size[2]+2); }',
         lambda p: [occt.cut(rectangle(0, 0, *p.size[:2]), ellipse((p.size[0] / 2, p.size[1] / 2), p.r, p.r))],
         lambda p: p.size[0] * p.size[1] - math.pi * p.r ** 2, size=[20, 14, 4], r=4),
    case('leaning_shadow', 'A leaning cylinder: two half ellipses and two straight sides that touch them, so that only the rims are sharp.', False,
         'rotate([0, lean, 0]) cylinder(r=r, h=h);', tilted,
         lambda p: 2 * p.r * p.h * math.sin(math.radians(p.lean)) + math.pi * p.r ** 2 * math.cos(math.radians(p.lean)),
         r=4, h=20, lean=30, faces=(6, 8)),
    case('leaning_cut', 'The cut through a leaning cylinder is a full ellipse.', True,
         'translate([0, 0, -10]) rotate([0, lean, 0]) cylinder(r=r, h=h);',
         lambda p: [ellipse((10 * math.tan(math.radians(p.lean)), 0), p.r / math.cos(math.radians(p.lean)), p.r)],
         lambda p: math.pi * p.r ** 2 / math.cos(math.radians(p.lean)), r=4, h=30, lean=25, faces=(3, 2)),
    case('ball_shadow', 'The shadow of a ball is a disc of its radius.', False, 'translate(at) sphere(r);',
         lambda p: [ellipse(p.at[:2], p.r, p.r)], lambda p: math.pi * p.r ** 2, r=9, at=[1, 2, 30]),
    case('ball_cut', 'A cut beside the middle of a ball is a smaller disc.', True, 'translate([0, 0, d]) sphere(r);',
         lambda p: [ellipse((0, 0), math.sqrt(p.r ** 2 - p.d ** 2), math.sqrt(p.r ** 2 - p.d ** 2))],
         lambda p: math.pi * (p.r ** 2 - p.d ** 2), r=10, d=6, fn=(96, 192, 384)),
    case('ring_shadow', 'A ring from above is a disc with a hole.', False,
         'rotate_extrude() translate([ring, 0]) circle(tube);',
         lambda p: [occt.cut(ellipse((0, 0), p.ring + p.tube, p.ring + p.tube),
                             ellipse((0, 0), p.ring - p.tube, p.ring - p.tube))],
         lambda p: 4 * math.pi * p.ring * p.tube, ring=12, tube=3),
    case('ring_cut_across', 'A cut through the axis of a ring gives two discs.', True,
         'rotate([90, 0, 0]) rotate_extrude() translate([ring, 0]) circle(tube);',
         lambda p: [ellipse((-p.ring, 0), p.tube, p.tube), ellipse((p.ring, 0), p.tube, p.tube)],
         lambda p: 2 * math.pi * p.tube ** 2, ring=12, tube=3),
    case('step_cut', 'A cut above a step holds only what is high enough.', True,
         'translate([0, 0, -6]) union() { cube([20, 10, 4]); translate([12, 0, 0]) cube([8, 10, 10]); }',
         lambda p: [rectangle(12, 0, 20, 10)], lambda p: 80),
    case('posts_shadow', 'Two posts that overlap only in the shadow become one area.', False,
         'union() { cylinder(r=r, h=4); translate([r, 0, 20]) cylinder(r=r, h=3); }',
         lambda p: [ellipse((0, 0), p.r, p.r), ellipse((p.r, 0), p.r, p.r)],
         lambda p: (4 * math.pi / 3 + math.sqrt(3) / 2) * p.r ** 2, r=5),
    case('tube_cut', 'A cut through a tube is a ring.', True,
         'translate([0, 0, -3]) difference() { cylinder(r=r, h=8); translate([0, 0, -1]) cylinder(r=inner, h=10); }',
         lambda p: [occt.cut(ellipse((0, 0), p.r, p.r), ellipse((0, 0), p.inner, p.inner))],
         lambda p: math.pi * (p.r ** 2 - p.inner ** 2), r=8, inner=5),
    case('cone_shadow', 'A cone seen from its tip is the disc of its base.', False,
         'translate([0, 0, 5]) cylinder(r1=r, r2=0, h=12);', lambda p: [ellipse((0, 0), p.r, p.r)],
         lambda p: math.pi * p.r ** 2, r=7),
    case('slot_cut_tiny', 'A thin slot of 0.05 mm stays open in the cut.', True,
         'translate([0, 0, -1]) difference() { cube([30, 10, 2]); translate([14.975, -1, -1]) cube([0.05, 12, 4]); }',
         lambda p: [rectangle(0, 0, 14.975, 10), rectangle(15.025, 0, 30, 10)], lambda p: 300 - 0.5),
]
