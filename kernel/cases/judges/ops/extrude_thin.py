# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: thin walls along an outline, closed or open, to one side or to both."""
import math

from judge import Case
from occt import box, common, cut, cylinder, extrude, join, line, polygon
from ops.extrude_curves import SCAD, face, frustum, half, leaning, leans, rim, tan
from ops.extrude_events import loop, over, spots

# A wall is `inwards` mm thick to the left of the way along the outline and `outwards` mm to the right.
BOTH = '''linear_extrude(height) difference() {
    offset(delta = outwards) flat();
    offset(delta = -inwards) flat();
}'''


def between(outer, inner, height):
    return extrude(cut(polygon(outer), polygon(inner)), height)


def grown(x0, y0, x1, y1, by):
    return [[x0 - by, y0 - by], [x1 + by, y0 - by], [x1 + by, y1 + by], [x0 - by, y1 + by]]


def ring(p):
    r = p.outline[0][5]
    return cut(cylinder(r + p.outwards, p.height), cylinder(r - p.inwards, p.height))


def plates(*corners, height):
    return extrude(polygon(corners), height)


def leaning_bend(p):
    """An angle of two legs, 10 and 6 mm long. Outwards is right of the way:
    below the first leg, right of the second."""
    s, h, i, o = tan(p.degrees), p.height, p.inwards, p.outwards
    outer = common(half([0, -o], [1, -o], s, h), half([10 + o, 0], [10 + o, 1], s, h))
    inner = common(half([0, i], [1, i], s, h), half([10 - i, 0], [10 - i, 1], s, h))
    return common(cut(outer, inner), extrude(polygon([[0, -50], [50, -50], [50, 6], [0, 6]]), h))


ROUND = [[0, 0, 1, 3, 0, 17, 0], [0, 0, 2, 17, 3, 3, -90, 0], [0, 0, 1, 20, 3, 20, 9], [0, 0, 2, 17, 9, 3, 0, 90],
         [0, 0, 1, 17, 12, 3, 12], [0, 0, 2, 3, 9, 3, 90, 180], [0, 0, 1, 0, 9, 0, 3], [0, 0, 2, 3, 3, 3, 180, 270]]
BEND = [[0, 0, 1, 0, 0, 10, 0], [0, 0, 1, 10, 0, 10, 6]]
HOOK = [[0, 0, 1, 0, 0, 10, 0], [0, 0, 2, 10, 5, 5, -90, 90], [0, 0, 1, 10, 10, 4, 10]]
CIRCLE = [[0, 0, 2, 0, 0, 10, 0, 360]]


def rounded(by, h):
    """The plate with round corners, as wide as its outline moved outwards by `by`."""
    r = 3 + by
    if r <= 0:
        return extrude(polygon(grown(0, 0, 20, 12, by)), h)
    middle = [box([20 + 2 * by, 6, h], [-by, 3, 0]), box([14, 12 + 2 * by, h], [3, -by, 0])]
    return join(*middle, *(cylinder(r, h, (x, y, 0)) for x in (3, 17) for y in (3, 9)))


def hook(by):
    """The area right of the hook: inside of a line and a half circle that lie `by` mm outside of it."""
    return join(box([10, 10 + 2 * by, 4], [0, -by, 0]), cylinder(5 + by, 4, (10, 5, 0)))


CASES = [
    Case('ring_inside', 'A wall inside of a circle.', dict(outline=CIRCLE, height=4, inwards=1.5, outwards=0),
         occt=ring, scad=SCAD + BOTH, formula=lambda p: {'volume': math.pi * (100 - 8.5**2) * 4, 'faces': 4}),
    Case('ring_outside', 'A wall outside of a circle.', dict(outline=CIRCLE, height=4, inwards=0, outwards=1.5),
         occt=ring, scad=SCAD + BOTH, formula=lambda p: {'volume': math.pi * (11.5**2 - 100) * 4, 'faces': 4}),
    Case('ring_middle', 'A wall with the circle in its middle.',
         dict(outline=CIRCLE, height=4, inwards=0.75, outwards=0.75),
         occt=ring, scad=SCAD + BOTH, formula=lambda p: {'volume': 2 * math.pi * 10 * 1.5 * 4, 'faces': 4}),
    Case('frame', 'Corners stay sharp on both sides, and the two sides are not equally thick.',
         dict(outline=rim(0, 0, 20, 12), height=4, inwards=1, outwards=2),
         occt=lambda p: between(grown(0, 0, 20, 12, 2), grown(0, 0, 20, 12, -1), 4),
         scad=SCAD + BOTH, formula=lambda p: {'volume': (24 * 16 - 18 * 10) * 4, 'faces': 10}),
    Case('round_corners', 'Round corners get other radii inside and outside.',
         dict(outline=ROUND, height=4, inwards=1, outwards=2),
         occt=lambda p: cut(rounded(2, 4), rounded(-1, 4)), scad=SCAD + BOTH,
         formula=lambda p: {'volume': ((24 * 16 - (4 - math.pi) * 25) - (18 * 10 - (4 - math.pi) * 4)) * 4}),
    Case('thicker_than_the_corners', 'The wall is thicker than the corners are round: they are sharp inside.',
         dict(outline=ROUND, height=4, inwards=4, outwards=0),
         occt=lambda p: cut(rounded(0, 4), rounded(-4, 4)), scad=SCAD + BOTH,
         formula=lambda p: {'volume': ((240 - (4 - math.pi) * 9) - 12 * 4) * 4}),
    Case('wall_with_a_hole', 'An area with a hole gives two walls, each inside of its own border.',
         dict(outline=[*rim(0, 0, 20, 14), [0, 1, 2, 10, 7, 3, 360, 0]], height=4, inwards=1, outwards=0),
         occt=lambda p: join(between(grown(0, 0, 20, 14, 0), grown(0, 0, 20, 14, -1), 4),
                             cut(cylinder(4, 4, (10, 7, 0)), cylinder(3, 4, (10, 7, 0)))),
         scad=SCAD + 'linear_extrude(4) difference() { flat(); offset(delta = -1) flat(); }',
         formula=lambda p: {'volume': (280 - 18 * 12 + math.pi * 7) * 4, 'bodies': 2}),
    Case('open_inside', 'An open outline with a corner; the wall stands left of it and ends straight.',
         dict(outline=BEND, height=5, inwards=2, outwards=0),
         occt=lambda p: plates([0, 0], [10, 0], [10, 6], [8, 6], [8, 2], [0, 2], height=5),
         scad='linear_extrude(5) polygon([[0, 0], [10, 0], [10, 6], [8, 6], [8, 2], [0, 2]]);',
         formula=lambda p: {'volume': (20 + 8) * 5}),
    Case('open_both', 'The same to both sides.', dict(outline=BEND, height=5, inwards=1, outwards=0.5),
         occt=lambda p: plates([0, -0.5], [10.5, -0.5], [10.5, 6], [9, 6], [9, 1], [0, 1], height=5),
         scad='linear_extrude(5) polygon([[0, -0.5], [10.5, -0.5], [10.5, 6], [9, 6], [9, 1], [0, 1]]);'),
    Case('open_hook', 'A line, half a circle and a line that pass smoothly into each other.',
         dict(outline=HOOK, height=4, inwards=1, outwards=0.5),
         occt=lambda p: cut(cut(hook(0.5), hook(-1)), box([4, 2, 4], [0, 8.75, 0])),
         scad='''module hook(by) { translate([0, -by, 0]) cube([10, 10 + 2 * by, 4]);
                                   translate([10, 5, 0]) cylinder(r = 5 + by, h = 4); }
                 module far(by) { translate([-1, -by, -1]) cube([11, 10 + 2 * by, 6]);
                                  translate([10, 5, -1]) cylinder(r = 5 + by, h = 6); }
                 difference() { hook(0.5); far(-1); translate([-1, 8.75, -1]) cube([5, 2, 6]); }''',
         formula=lambda p: {'volume': (1.5 * 16 + math.pi / 2 * (5.5**2 - 16)) * 4}),
    Case('open_line', 'A single line gives a plate.',
         dict(outline=[[0, 0, 1, 2, 1, 12, 1]], height=5, inwards=0.5, outwards=1),
         occt=lambda p: box([10, 1.5, 5], [2, 0, 0]), scad='translate([2, 0, 0]) cube([10, 1.5, 5]);',
         formula=lambda p: {'volume': 75, 'faces': 6}),
    Case('thin_as_foil', 'A sixty-fourth of a millimetre thick and 200 mm long.',
         dict(outline=rim(0, 0, 200, 100), height=2, inwards=0.015625, outwards=0),
         occt=lambda p: between(grown(0, 0, 200, 100, 0), grown(0, 0, 200, 100, -0.015625), 2),
         scad='difference() { cube([200, 100, 2]); translate([1/64, 1/64, -1]) cube([200 - 1/32, 100 - 1/32, 4]); }',
         formula=lambda p: {'volume': (200 * 100 - (200 - 1/32) * (100 - 1/32)) * 2}),
    Case('ring_leans', 'Both walls of the ring lean the same way and stay parallel, as the walls of a cup.',
         dict(outline=CIRCLE, height=4, inwards=1, outwards=0.5, degrees=20),
         occt=lambda p: cut(frustum(0, 0, 10.5, tan(20), 4), frustum(0, 0, 9, tan(20), 4)),
         scad=SCAD + 'difference() { frustum(0, 0, 10.5, tan(20), 4); frustum(0, 0, 9, tan(20), 4); }',
         formula=lambda p: over(lambda h: math.pi * 1.5 * (19.5 + 2 * h * tan(20)), [0, 4])),
    Case('frame_leans', 'The same with corners, inwards.',
         dict(outline=rim(0, 0, 20, 12), height=4, inwards=1, outwards=2, degrees=-15),
         occt=lambda p: cut(leaning(grown(0, 0, 20, 12, 2), 4, -tan(15)), 
                            leaning(grown(0, 0, 20, 12, -1), 4, -tan(15))),
         scad=SCAD + '''difference() {
             leaning([[-2, -2], [22, -2], [22, 14], [-2, 14]], 4, -tan(15));
             leaning([[1, 1], [19, 1], [19, 11], [1, 11]], 4, -tan(15));
         }'''),
    Case('open_leans', 'An open wall leans to the right of its way, and its ends stay upright.',
         dict(outline=BEND, height=4, inwards=1, outwards=0.5, degrees=15), occt=leaning_bend,
         scad=SCAD + '''intersection() {
             difference() {
                 intersection() { half([0, -0.5], [1, -0.5], tan(15), 4); half([10.5, 0], [10.5, 1], tan(15), 4); }
                 intersection() { half([0, 1], [1, 1], tan(15), 4); half([9, 0], [9, 1], tan(15), 4); }
             }
             translate([0, -50, 0]) cube([50, 56, 4]);
         }'''),
]
for case in CASES:
    case.given.setdefault('degrees', 0)
