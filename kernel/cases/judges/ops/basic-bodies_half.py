# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Half space: a body cut by everything on one side of a plane, or what it has in common with it."""
import os
import sys
from importlib import import_module
from math import pi

import numpy as np

from judge import Case
from occt import MISSING, box, common, cut, moved, sphere, torus

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeHalfSpace
    from OCP.gp import gp_Dir, gp_Pln, gp_Pnt

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')
BLOCK, BALL, RING = 1, 2, 3
SCAD = '''
module body() { if (kind == 1) translate(-size / 2) cube(size); else if (kind == 2) sphere(size[0]);
    else rotate_extrude() translate([size[0], 0]) circle(size[1]); }
z = up / norm(up); a = abs(z[0]) > 0.8 ? [0, 1, 0] : [1, 0, 0]; y = cross(z, a) / norm(cross(z, a)); x = cross(y, z);
module below() { multmatrix([for (i = [0:2]) [x[i], y[i], z[i], at[i]]]) translate([-200, -200, -400]) cube(400); }
if (keep == 1) intersection() { body(); below(); } else difference() { body(); below(); }
'''


def halved(p):
    body = {BLOCK: lambda: moved(box(p.size), [-s / 2 for s in p.size]), BALL: lambda: sphere(p.size[0]),
            RING: lambda: torus(*p.size[:2])}[p.kind]()
    at, up = np.array(p.at, float), np.array(p.up, float)
    face = BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(*map(float, at)), gp_Dir(*map(float, up)))).Face()
    below = BRepPrimAPI_MakeHalfSpace(face, gp_Pnt(*map(float, at - up))).Solid()
    return common(body, below) if p.keep else cut(body, below)


def case(name, why, kind, size, at, up, keep, formula, **more):
    given = dict(kind=kind, size=size, at=at, up=up, keep=keep)
    more = more or dict(scad=SCAD)
    return Case(name, why, given, occt=halved, formula=formula and (lambda p: formula), **more)


def cap(r, h):
    return {'volume': pi * h * h * (3 * r - h) / 3, 'area': 2 * pi * r * h + pi * h * (2 * r - h)}


CASES = [
    case('block_below', 'The common part of a block with the room below a plane across it.', BLOCK, [40, 30, 20], [0, 0, 4],
         [0, 0, 1], 1, {'volume': 40 * 30 * 14, 'faces': 6}),
    case('block_above', 'The same plane, the room cut off: both parts together are the block.', BLOCK, [40, 30, 20],
         [0, 0, 4], [0, 0, 1], 0, {'volume': 40 * 30 * 6, 'faces': 6}),
    case('block_middle', 'A slanted plane through the middle leaves a half.', BLOCK, [40, 30, 20], [0, 0, 0], [1, 2, 3], 1,
         {'volume': 40 * 30 * 10}),
    case('block_corner', 'A corner cut off.', BLOCK, [20, 20, 20], [10, 10, 4], [-1, -1, -1], 0,
         {'volume': 8000 - 36, 'faces': 7, 'edges': 15}),
    case('along_a_face', 'The plane lies in the upper face: nothing is cut off.', BLOCK, [40, 30, 20], [0, 0, 10],
         [0, 0, -1], 0, {'volume': 24000, 'faces': 6, 'edges': 12}),
    case('on_an_edge', 'The plane touches the block in one edge only.', BLOCK, [20, 20, 20], [10, 0, 10], [-1, 0, -1], 0,
         {'volume': 8000, 'faces': 6, 'edges': 12}),
    case('beside', 'The plane lies beside the body: cutting changes nothing.', BLOCK, [20, 20, 20], [0, 0, -50], [0, 0, 1],
         0, {'volume': 8000, 'faces': 6, 'edges': 12}),
    case('all_below', 'The whole body lies below: the common part is the body.', BLOCK, [20, 20, 20], [3, 0, 50], [0, 0, 1],
         1, {'volume': 8000, 'faces': 6, 'edges': 12}),
    case('ball_half', 'A ball through its centre.', BALL, [12, 0, 0], [0, 0, 0], [2, -1, 1], 1,
         {'volume': 2 / 3 * pi * 1728, 'area': 3 * pi * 144, 'faces': 2, 'edges': 1}, scad=SCAD, scad_is=place.without_box),
    case('ball_cap', 'A cap of a ball.', BALL, [12, 0, 0], [0, 0, 7], [0, 0, 1], 0,
         {**cap(12, 5), 'faces': 2, 'edges': 1, 'centre': [0, 0, 0.75 * 19 ** 2 / 31]},
         no_scad='its ball has a polygon in some height near the plane, not in it, and the cap jumps from one to the next'),
    case('ball_touched', 'A plane that touches the ball in one point.', BALL, [12, 0, 0], [0, 0, 12], [0, 0, -1], 0,
         {'volume': 4 / 3 * pi * 1728, 'faces': 1}),
    case('ring_across', 'A ring across its axis: two flat rings.', RING, [20, 5, 0], [0, 0, 0], [0, 0, 1], 1,
         {'volume': pi * pi * 20 * 25, 'faces': 2, 'edges': 2}),
    case('ring_along', 'Half a ring, cut through its axis: two round ends.', RING, [20, 5, 0], [0, 0, 0], [1, 0, 0], 1,
         {'volume': pi * pi * 20 * 25, 'faces': 3, 'edges': 2}),
    case('ring_slanted', 'A slanted plane through the middle of a ring: a half, too.', RING, [20, 5, 0], [0, 0, 0],
         [1, 0, 2], 1, {'volume': pi * pi * 20 * 25}),
]
