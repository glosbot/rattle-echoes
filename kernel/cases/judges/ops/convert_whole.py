# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Another form of the same body: as splines and back, faces divided and joined again. The shape stays what it was."""
import os
import sys
from math import pi, radians, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.ShapeUpgrade import ShapeUpgrade_ShapeDivideAngle, ShapeUpgrade_ShapeDivideArea, ShapeUpgrade_ShapeDivideClosed

sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from judge import Case  # noqa: E402
from occt import box, common, cone, cut, cylinder, join, sphere, torus  # noqa: E402

# A body is a list of pieces: what is done with the piece (1 joined, -1 cut away, 0 only the common part is kept), its kind,
# and its sizes: 0 a block (lowest corner, size), 1 a rod or cone (foot, direction, height, both radii), 2 a ball (centre,
# radius), 3 a ring (centre, axis, both radii).
SCAD = '''
module stand(p) { d = [p[5], p[6], p[7]]; translate([p[2], p[3], p[4]]) rotate([0, acos(d[2] / norm(d)), atan2(d[1], d[0])]) children(); }
module piece(p) {
    if (p[1] == 0) translate([p[2], p[3], p[4]]) cube([p[5], p[6], p[7]]);
    if (p[1] == 1) stand(p) cylinder(h = p[8], r1 = p[9], r2 = p[10]);
    if (p[1] == 2) translate([p[2], p[3], p[4]]) rotate_extrude() intersection() { circle(p[5]); translate([0, -p[5]]) square(2 * p[5]); }
    if (p[1] == 3) stand(p) rotate_extrude() translate([p[8], 0]) circle(p[9]);
}
module upto(k) {
    if (k == 0) piece(pieces[0]);
    else if (pieces[k][0] == 1) union() { upto(k - 1); piece(pieces[k]); }
    else if (pieces[k][0] == -1) difference() { upto(k - 1); piece(pieces[k]); }
    else intersection() { upto(k - 1); piece(pieces[k]); }
}
upto(len(pieces) - 1);
'''


def body(pieces):
    whole = None
    for what, kind, *p in pieces:
        at = p[:3]
        one = (box(p[3:6], at) if kind == 0 else sphere(p[3], at) if kind == 2 else torus(p[6], p[7], at, p[3:6]) if kind == 3
               else cylinder(p[7], p[6], at, p[3:6]) if p[7] == p[8] else cone(p[7], p[8], p[6], at, p[3:6]))
        whole = one if whole is None else {1: join, -1: cut, 0: common}[what](whole, one)
    return whole


def divided(shape, way, by):
    """What OpenCascade makes of it."""
    if way == 'angle':
        work = ShapeUpgrade_ShapeDivideAngle(radians(by[0]), shape)
    elif way == 'closed':
        work = ShapeUpgrade_ShapeDivideClosed(shape)
        work.SetNbSplitPoints(int(by[0]) - 1)
    else:
        work = ShapeUpgrade_ShapeDivideArea(shape)
        work.SetSplittingByNumber(True)
        work.SetNumbersUVSplits(int(by[0]), int(by[1]))
    work.Perform()
    return work.Result()


def judged(p):
    """OpenCascade's own body of splines. It has nothing that finds the simple surfaces of a whole body again, and what it
    divides it often finds invalid itself; for these the body as it was before says what has to come out."""
    shape = body(p.pieces)
    return BRepBuilderAPI_NurbsConvert(shape, True).Shape() if p.way == 'splines' else shape


def round_inertia(r, h, m):
    """A rod about its centre."""
    return [m * (3 * r * r + h * h) / 12] * 2 + [m * r * r / 2, 0, 0, 0]


WHY = ('OpenCascade integrates splines with too few points: the two moments across the axis of a round body come out unequal, '
       'the one too large by as much as the other is too small')
ROD = [[1, 1, 0, 0, 0, 0, 0, 1, 12, 5, 5]]
CONE = [[1, 1, 0, 0, 0, 0, 0, 1, 10, 6, 0]]
BALL = [[1, 2, 1, 2, 3, 7]]
RING = [[1, 3, 0, 0, 0, 0, 0, 1, 10, 3]]
PLATE = [[1, 0, 0, 0, 0, 40, 25, 6], [-1, 1, 10, 12, -1, 0, 0, 1, 8, 5, 5], [-1, 1, 28, 12, -1, 0, 0, 1, 8, 3, 7]]
BORED = [[1, 2, 0, 0, 0, 9], [-1, 1, 0, 0, -12, 0, 0, 1, 24, 4, 4]]
CROSSED = [[1, 1, 0, 0, -15, 0, 0, 1, 30, 6, 6], [-1, 1, -10, 0, 0, 1, 0, 0, 20, 3, 3]]
POST = [[1, 0, -10, -8, 0, 20, 16, 5], [1, 1, 0, 0, 4, 0, 0, 1, 14, 6, 4], [1, 2, 0, 0, 18, 5]]
HALF = [[1, 3, 0, 0, 0, 0, 0, 1, 10, 3], [0, 0, 0, -20, -5, 20, 40, 10]]
FAR = [[1, 0, 10000, -3000, 2000, 30, 20, 10], [-1, 1, 10015, -2990, 1999, 0, 0, 1, 12, 6, 6]]
TINY = [[1, 0, 0, 0, 0, 100, 50, 4], [-1, 1, 95, 45, -1, 0, 0, 1, 6, 1, 1]]
LEANING = [[1, 1, 0, 0, 0, 1, 2, 2, 15, 4, 4]]
# Solids of revolution about their centre: a cone of radius r and height h, a ring of radii a and b
CONE_INERTIA = [120 * pi * (3 / 20 * 36 + 3 / 80 * 100)] * 2 + [120 * pi * 0.3 * 36, 0, 0, 0]
RING_INERTIA = [2 * pi ** 2 * 90 * (100 / 2 + 5 / 8 * 9)] * 2 + [2 * pi ** 2 * 90 * (100 + 3 / 4 * 9), 0, 0, 0]


def one(name, why, made_of, way, by=(0,), formula=None, **more):
    return Case(name, why, dict(pieces=made_of, way=way, by=list(by)), occt=judged, scad=SCAD,
                formula=(lambda p: formula) if formula else None, **more)


CASES = [
    one('rod_splines', 'A rod whose three faces are splines.', ROD, 'splines', 
        formula={'volume': 300 * pi, 'area': 170 * pi, 'faces': 3, 'inertia': round_inertia(5, 12, 300 * pi)}, wider={'inertia': 6e-5}, wider_why=WHY),
    one('cone_splines', 'The tip, where all of one side of the spline is one point.', CONE, 'splines',
        formula={'volume': 120 * pi, 'area': 36 * pi + 6 * pi * sqrt(136), 'inertia': CONE_INERTIA}, wider={'inertia': 6e-5}, wider_why=WHY),
    one('ball_splines', 'No border but a seam and two tips.', BALL, 'splines', formula={'volume': 4 / 3 * pi * 343, 'area': 196 * pi}),
    one('ring_splines', 'Closed in both directions.', RING, 'splines', 
        formula={'volume': 2 * pi ** 2 * 90, 'area': 4 * pi ** 2 * 30, 'inertia': RING_INERTIA}, wider={'inertia': 1e-4}, wider_why=WHY),
    one('plate_splines', 'A plate with a bore and a conical hole: planes with holes in them.', PLATE, 'splines'),
    one('crossed_splines', 'Two bores that cross: borders that are splines already.', CROSSED, 'splines'),
    one('rod_back', 'Splines and back: the rod has its cylinder again.', ROD, 'back', formula={'volume': 300 * pi, 'faces': 3}),
    one('ball_back', 'Splines and back: a ball.', BALL, 'back', formula={'volume': 4 / 3 * pi * 343, 'faces': 1}),
    one('ring_back', 'Splines and back: a ring.', RING, 'back', formula={'volume': 2 * pi ** 2 * 90, 'faces': 1}),
    one('post_back', 'Splines and back: planes, a cone and a ball.', POST, 'back'),
    one('bored_back', 'Splines and back: a ball with a bore.', BORED, 'back', formula={'volume': 4 / 3 * pi * (81 - 16) ** 1.5, 'faces': 2}),
    one('half_ring_back', 'Splines and back: a ring that ends in two discs.', HALF, 'back', formula={'volume': pi ** 2 * 90, 'faces': 3},
        pieces='its half ring is cut along the inner seam'),
    one('leaning_back', 'Splines and back: no axis of the world.', LEANING, 'back', formula={'volume': 240 * pi, 'faces': 3}),
    one('far_back', 'Ten metres away.', FAR, 'back', formula={'volume': 6000 - 360 * pi, 'faces': 7}),
    one('tiny_back', 'A hole of 2 mm in the corner of a plate of 100 mm.', TINY, 'back', formula={'volume': 20000 - 4 * pi, 'faces': 7}),
    one('plate_beziers', 'Bezier patches, their simple surfaces found and neighbours joined.', PLATE, 'united'),
    one('post_angle', 'No part turns more than 50 degrees; joined again.', POST, 'angle', [50]),
    one('ring_closed', 'In three both ways; joined again.', RING, 'closed', [3], formula={'volume': 2 * pi ** 2 * 90}),
    one('crossed_parts', 'Each face in 3 by 2; joined again.', CROSSED, 'parts', [3, 2]),
    one('bored_area', 'No part above 30 mm²; joined again.', BORED, 'area', [30], formula={'volume': 4 / 3 * pi * (81 - 16) ** 1.5}),
]
