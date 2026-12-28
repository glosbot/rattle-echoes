# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: up to the next body, whatever comes first, and through all bodies."""
import math

from judge import Case
from occt import Refused, box, cut, cylinder, extrude, join, moved, polygon, solids, sphere, turned
from ops.extrude_curves import SCAD, face, leaning, rim, tan
from ops.extrude_events import spots
from ops.extrude_to import at

# `blocks` are boxes [x, y, z, size x, size y, size z], `ball` is [x, y, z, r], and `bar` is a cylinder of 40 mm with its
# middle, its radius and the direction of its axis in the plane: [x, y, z, r, a, b]. `back` and `ahead` say where it
# ends on the way against z and along z: "none", "next" or "through". `start` is the plane in which the outline lies.
THINGS = '''
module things(by = 0) {
    for (b = blocks) if (b[3] > 0) translate([b[0], b[1], b[2] + by]) cube([b[3], b[4], b[5]]);
    if (ball[3] > 0) translate([ball[0], ball[1], ball[2] + by]) sphere(ball[3], $fn = 2 * $fn);
    if (bar[3] > 0) translate([bar[0], bar[1], bar[2] + by]) rotate([0, 0, atan2(bar[5], bar[4])]) rotate([0, 90, 0])
        cylinder(r = bar[3], h = 40, center = true, $fn = 2 * $fn);
}
'''


def things(p, by=0):
    found = [box(b[3:], [b[0], b[1], b[2] + by]) for b in p.blocks if b[3]]
    if p.ball[3]:
        found.append(sphere(p.ball[3], [p.ball[0], p.ball[1], p.ball[2] + by]))
    if p.bar[3]:
        x, y, z, r, a, b = p.bar
        size = math.hypot(a, b) / 20
        found.append(cylinder(r, 40, (x - a / size, y - b / size, z + by), (a, b, 0)))
    return found


def bar_shadow(p):
    x, y, z, r, a, b = p.bar
    return moved(turned(box([40, 2 * r, 20], [-20, -r, 0]), math.degrees(math.atan2(b, a))), [x, y, z])


def standing(p, bodies, height, behind=()):
    """All that begins in the plane of the outline and goes up to these bodies. `behind` is the room behind them."""
    long = leaning(spots(p.outline), height, tan(p.degrees)) if p.degrees else extrude(face(p.outline), height)
    long = moved(long, [0, 0, p.start])
    found = [s for s in solids(cut(long, *bodies, *behind)) if abs(at(s)[0] - p.start) < 1e-6]
    if not found:
        raise Refused('nothing begins in the plane of the outline')
    return found[0] if len(found) == 1 else join(*found)


def given(blocks, outline=None, ball=(0, 0, 0, 0), bar=(0, 0, 0, 0, 1, 0), mode=('none', 'next'), beyond=0, start=0,
          degrees=0):
    return dict(outline=outline or rim(0, 0, 10, 6), blocks=blocks or [[0] * 6], ball=list(ball), bar=list(bar),
                back=mode[0], ahead=mode[1], beyond=beyond,
                start=start, degrees=degrees)


def high(size):
    return lambda p: {'volume': 60 * size, 'faces': 6, 'bodies': 1}


NEAR, FAR = [-5, -5, 8, 20, 20, 3], [-5, -5, 15, 20, 20, 3]
LEFT, RIGHT = [-5, -5, 5, 9, 20, 20], [4, -5, 11, 20, 20, 20]
FLOOR = [-5, -5, -4, 20, 20, 4]

CASES = [
    Case('first_of_two', 'Two plates behind each other: it ends at the first one.', given([FAR, NEAR]),
         occt=lambda p: standing(p, things(p), 12), scad='cube([10, 6, 8]);', formula=high(8)),
    Case('beyond', 'It goes 1.5 mm into the plate.', given([FAR, NEAR], beyond=1.5),
         occt=lambda p: standing(p, things(p, 1.5), 12), scad='cube([10, 6, 9.5]);', formula=high(9.5)),
    Case('stops_before', 'It leaves a gap of 0.25 mm.', given([NEAR], beyond=-0.25),
         occt=lambda p: standing(p, things(p, -0.25), 12), scad='cube([10, 6, 7.75]);', formula=high(7.75)),
    Case('two_heights', 'Each part of the outline ends at the block above it.', given([LEFT, RIGHT]),
         occt=lambda p: standing(p, things(p), 20),
         scad='cube([4, 6, 5]); translate([4, 0, 0]) cube([6, 6, 11]);',
         formula=lambda p: {'volume': 6 * (4 * 5 + 6 * 11), 'faces': 8}),
    Case('a_window', 'One part goes through a window in the first plate and ends at the second.',
         given([[-5, -5, 8, 9, 20, 3], [7, -5, 8, 9, 20, 3], FAR]),
         occt=lambda p: standing(p, things(p), 17, [box([9, 20, 9], [x, -5, 8]) for x in (-5, 7)]),
         scad='cube([10, 6, 8]); translate([4, 0, 7]) cube([3, 6, 8]);',
         formula=lambda p: {'volume': 60 * 8 + 18 * 7, 'faces': 10}),
    Case('ball', 'A ball stands in the way.', given([], outline=rim(-3, -2, 3, 4), ball=(0, 1, 15, 8)),
         occt=lambda p: standing(p, things(p), 15),
         scad=SCAD + THINGS + 'difference() { translate([-3, -2, 0]) cube([6, 6, 15]); things(); }'),
    Case('ball_before_a_plate', 'A part ends at the ball, the rest at the plate behind it.',
         given([[-20, -20, 14, 40, 40, 9]], outline=rim(-6, -6, 6, 6), ball=(0, 0, 14, 4)),
         occt=lambda p: standing(p, things(p), 20),
         scad=SCAD + THINGS + 'difference() { translate([-6, -6, 0]) cube([12, 12, 20]); things(); }',
         formula=lambda p: {'volume': 144 * 14 - math.pi * 4**3 * 2 / 3}),
    Case('around_a_ball', 'A ball in the way of the middle; the rest goes past it up to a plate far behind.',
         given([[-20, -20, 20, 40, 40, 9]], outline=rim(-6, -6, 6, 6), ball=(0, 0, 9, 4)),
         occt=lambda p: standing(p, things(p), 25, [cylinder(4, 16, (0, 0, 9))]),
         scad=SCAD + THINGS + '''difference() {
             translate([-6, -6, 0]) cube([12, 12, 20]);
             translate([0, 0, 9]) hull() { sphere(4, $fn = 2 * $fn); translate([0, 0, 30]) sphere(4, $fn = 2 * $fn); }
         }''',
         formula=lambda p: {'volume': 144 * 20 - math.pi * (16 * 11 + 4**3 * 2 / 3)}),
    Case('around_a_bar', 'The same with a round bar that lies aslant.',
         given([[-20, -20, 20, 40, 40, 9]], outline=rim(-6, -6, 6, 6), bar=(0, 0, 9, 3, 1, 1)),
         occt=lambda p: standing(p, things(p), 25, [bar_shadow(p)]),
         scad=SCAD + THINGS + '''difference() {
             translate([-6, -6, 0]) cube([12, 12, 20]);
             things();
             rotate([0, 0, 45]) translate([-20, -3, 9]) cube([40, 6, 20]);
         }'''),
    Case('from_a_floor', 'It begins on a body, which stands behind it and does not stop it.',
         given([FLOOR, NEAR]), occt=lambda p: standing(p, things(p), 12), scad='cube([10, 6, 8]);', formula=high(8)),
    Case('from_a_floor_beyond', 'The same, 1 mm into the plate: the floor stays where it is.',
         given([FLOOR, NEAR], beyond=1), occt=lambda p: standing(p, things(p, 1)[1:], 12),
         scad='cube([10, 6, 9]);', formula=high(9)),
    Case('downwards', 'The next body below.', given([[-5, -5, -9, 20, 20, 2], NEAR], mode=('next', 'none')),
         occt=lambda p: moved(box([10, 6, 7]), [0, 0, -7]), scad='translate([0, 0, -7]) cube([10, 6, 7]);',
         formula=high(7)),
    Case('both_ways', 'Up to the next body on both sides.',
         given([[-5, -5, -9, 20, 20, 2], NEAR], mode=('next', 'next')),
         occt=lambda p: moved(box([10, 6, 15]), [0, 0, -7]), scad='translate([0, 0, -7]) cube([10, 6, 15]);',
         formula=high(15)),
    Case('leaning', 'With sides that lean outwards.', given([LEFT, RIGHT], degrees=10),
         occt=lambda p: standing(p, things(p), 20),
         scad=SCAD + THINGS + '''difference() {
             leaning([[0, 0], [10, 0], [10, 6], [0, 6]], 11, tan(10));
             translate([-20, -20, 5]) cube([24, 50, 20]);
         }'''),
    Case('through_all', 'Through both plates and 1 mm out of the last one.',
         given([FAR, NEAR], mode=('none', 'through')),
         occt=lambda p: box([10, 6, 19]), scad='cube([10, 6, 19]);', formula=high(19)),
    Case('through_all_both_ways', 'The outline lies inside of a body.',
         given([[-5, -5, -4, 20, 20, 9]], mode=('through', 'through')),
         occt=lambda p: moved(box([10, 6, 11]), [0, 0, -5]), scad='translate([0, 0, -5]) cube([10, 6, 11]);',
         formula=high(11)),
    Case('not_covered', 'The body is smaller than the outline, and a part would never end.',
         given([[2, 2, 8, 3, 2, 4]]), refused=True, occt=lambda p: never(p)),
]


def never(p):
    """OpenCascade's own way to extrude up to a face that does not cover the outline."""
    from OCP.BRepFeat import BRepFeat_MakePrism
    from OCP.gp import gp_Dir
    from occt import done, faces
    floor, target = box([40, 40, 2], [-15, -15, -2]), things(p)[0]
    ground = faces(floor, lambda x, y, z: abs(z) < 1e-9)[0]
    maker = BRepFeat_MakePrism(floor, polygon([r[3:5] for r in p.outline]), ground, gp_Dir(0, 0, 1), 1, True)
    maker.Perform(faces(target, lambda x, y, z: abs(z - 8) < 1e-9)[0])
    return done(maker, 'the prism up to a face')
