# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Half space as a knife: what a plane leaves of a body on each side, and both sides together."""
import math

import numpy as np
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepPrimAPI import BRepPrimAPI_MakeHalfSpace
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt

from judge import Case
from occt import box, common, cut, cylinder, join, moved, sphere

# kind: 1 block of `size`, middle in the origin; 2 ball of radius size[0]; 3 bar of radius size[0] and height size[1]
# along z; 4 tube with outer and inner radius and height; 5 hollow box: size outside, walls size[3] thick; 6 a U: a
# block with a slot of width size[3] and depth size[4] from above.
# `side` 0 is what lies behind the plane (opposite to `up`), 1 what lies before it.
SCAD = '''
module body() {
    if (kind == 1) translate(-[size[0], size[1], size[2]] / 2) cube([size[0], size[1], size[2]]);
    if (kind == 2) sphere(size[0]);
    if (kind == 3) cylinder(r = size[0], h = size[1], center = true);
    if (kind == 4) difference() { cylinder(r = size[0], h = size[2], center = true);
                                  cylinder(r = size[1], h = size[2] + 1, center = true); }
    if (kind == 5) difference() { cube([size[0], size[1], size[2]], center = true);
                                  cube([size[0] - 2 * size[3], size[1] - 2 * size[3], size[2] - 2 * size[3]], center = true); }
    if (kind == 6) difference() { cube([size[0], size[1], size[2]], center = true);
                                  translate([-size[3] / 2, -size[1], size[2] / 2 - size[4]]) cube([size[3], 2 * size[1], size[4] + 1]); }
}
z = up / norm(up); a = abs(z[0]) > 0.8 ? [0, 1, 0] : [1, 0, 0]; y = cross(z, a) / norm(cross(z, a)); x = cross(y, z);
module below() multmatrix([for (i = [0:2]) [x[i], y[i], z[i], at[i]]]) translate([-200, -200, -400]) cube(400);
if (side == 0) intersection() { body(); below(); } else difference() { body(); below(); }
'''


def body(p):
    s = p.size
    centred = lambda a: moved(box(a), [-x / 2 for x in a])
    if p.kind == 1:
        return centred(s[:3])
    if p.kind == 2:
        return sphere(s[0])
    if p.kind == 3:
        return cylinder(s[0], s[1], (0, 0, -s[1] / 2))
    if p.kind == 4:
        return cut(cylinder(s[0], s[2], (0, 0, -s[2] / 2)), cylinder(s[1], s[2] + 1, (0, 0, -s[2] / 2 - 0.5)))
    if p.kind == 5:
        return cut(centred(s[:3]), centred([s[0] - 2 * s[3], s[1] - 2 * s[3], s[2] - 2 * s[3]]))
    return cut(centred(s[:3]), moved(box([s[3], 2 * s[1], s[4] + 1]), [-s[3] / 2, -s[1], s[2] / 2 - s[4]]))


def occt(p):
    at, up = np.array(p.at, float), np.array(p.up, float)
    face = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(*map(float, at)), gp_Dir(*map(float, up)))).Face()
    below = BRepPrimAPI_MakeHalfSpace(face, gp_Pnt(*map(float, at - up))).Solid()
    return common(body(p), below) if p.side == 0 else cut(body(p), below)


def cap(r, h):
    return {'volume': math.pi * h * h * (3 * r - h) / 3, 'area': 2 * math.pi * r * h + math.pi * h * (2 * r - h)}


CASES = []


def pair(name, why, kind, size, at, up, formulas, **more):
    """Both sides of one cut; `formulas` has one dictionary for each side, or None."""
    given = dict(more)
    for side, word in enumerate(('back', 'front')):
        known = formulas[side]
        params = dict(kind=kind, size=size, at=at, up=up, side=side)
        CASES.append(Case('%s_%s' % (name, word), why, params, occt=occt,
                          formula=known and (lambda p, known=known: known), **given))


def vol(v, **more):
    return {'volume': v, **more}


pair('block', 'A flat body cut across.', 1, [40, 30, 20], [0, 0, 4], [0, 0, 1],
     [vol(40 * 30 * 14, faces=6, edges=12), vol(40 * 30 * 6, faces=6, edges=12)], scad=SCAD)
pair('block_tilted', 'A slanted plane through the middle: two halves.', 1, [40, 30, 20], [0, 0, 0], [1, 2, 3],
     [vol(12000), vol(12000)], scad=SCAD)
pair('corner', 'A plane through three corners cuts a pyramid off.', 1, [40, 30, 20], [-20, 15, 10], [20, 15, 10],
     [None, None], scad=SCAD)
pair('near_corner', 'A plane just inside a corner leaves a tiny piece.', 1, [20, 20, 20], [10, 10, 9.9], [1, 1, 1],
     [vol(8000 - 0.1 ** 3 / 6), vol(0.1 ** 3 / 6)], scad=SCAD)
pair('far', 'A plane far from the body origin of its frame, the same plane.', 1, [20, 20, 20], [150, -100, 2], [0, 0, 1],
     [vol(400 * 12), vol(400 * 8)], scad=SCAD)
pair('ball', 'A round body through the middle, tilted.', 2, [12], [0, 0, 0], [2, -1, 1],
     [vol(2 / 3 * math.pi * 1728, area=3 * math.pi * 144, faces=2, edges=1)] * 2, fn=(96, 192, 384),
     no_scad='the facets of a ball on a slanted cut give no steady extrapolation')
pair('cap', 'A cap of a ball.', 2, [12], [0, 0, 7], [0, 0, 1],
     [vol(4 / 3 * math.pi * 1728 - cap(12, 5)['volume']), cap(12, 5)],
     no_scad='its ball has a polygon in some height near the plane, not in it, and the cap jumps from one to the next')
pair('bar_across', 'A bar cut across its axis.', 3, [9, 30], [0, 0, -4], [0, 0, 1],
     [vol(math.pi * 81 * 11, faces=3, edges=2), vol(math.pi * 81 * 19, faces=3, edges=2)], scad=SCAD)
pair('bar_slanted', 'A bar cut aslant: an ellipse.', 3, [9, 30], [0, 0, 0], [1, 0, 2],
     [vol(math.pi * 81 * 15), vol(math.pi * 81 * 15)], scad=SCAD)
pair('bar_along', 'A bar cut along its axis, beside it.', 3, [9, 30], [3, 0, 0], [1, 0, 0],
     [None, vol((81 * math.acos(1 / 3) - 3 * math.sqrt(72)) * 30)], scad=SCAD, fn=(192, 384, 768))
pair('tube_across', 'A hollow body across.', 4, [12, 8, 25], [0, 0, 5], [0, 0, 1],
     [vol(math.pi * 80 * 17.5), vol(math.pi * 80 * 7.5)], scad=SCAD)
pair('tube_tilted', 'A hollow body aslant through its middle.', 4, [12, 8, 25], [0, 0, 0], [1, 1, 3],
     [vol(math.pi * 80 * 12.5), vol(math.pi * 80 * 12.5)], scad=SCAD)
pair('hollow_box', 'A box with a cavity, cut through the cavity: two open shells.', 5, [30, 24, 18, 3], [0, 0, 2], [0, 0, 1],
     [None, None], scad=SCAD)
pair('hollow_box_wall', 'The plane lies in the floor of the cavity.', 5, [30, 24, 18, 3], [0, 0, -6], [0, 0, 1],
     [vol(30 * 24 * 3, faces=6), None], no_scad='it leaves a skin without thickness in the plane of the floor')
pair('u_two', 'A U whose arms are cut off: two pieces on one side.', 6, [30, 20, 24, 10, 15], [0, 0, 4], [0, 0, 1],
     [None, vol(2 * 10 * 20 * 8, bodies=2)], scad=SCAD)
pair('u_tilted', 'The same with a slanted plane.', 6, [30, 20, 24, 10, 15], [0, 0, 3], [0.2, 0.1, 1], [None, None], scad=SCAD)
