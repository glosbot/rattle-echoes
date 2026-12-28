# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Copies of faces: pockets, holes and bosses that are known only by their faces, in rows, around an axis, mirrored."""
from math import asin, pi, sqrt

from judge import Case
from occt import box, cone, cut, cylinder, extrude, join, mirrored, moved, polygon, sphere, turned

# `base`, `joins` and `cuts` are lists of simple solids, told apart by how many numbers they have:
#   4: ball, x y z radius            6: block, from corner to corner
#   7: cylinder from point to point with a radius        8: cone, with two radii
# `outline` with `heights` is one more solid, a prism; `prism` says whether it is joined, cut, or not there.
# The original is `base` with the joins and then the cuts. Our kernel sees only that body and the faces that `base` does
# not have, but for the level ones at the height `leave`. The judges copy the tools themselves.
# `place` is row [step x y z, count], circle [count, angle] around the z axis, symmetric with a third number that is not
# 0, or mirror [normal x y z, point x y z].


def solid(s):
    if len(s) == 4:
        return sphere(s[3], s[:3])
    if len(s) == 6:
        return box([b - a for a, b in zip(s[:3], s[3:])], s[:3])
    way = [b - a for a, b in zip(s[:3], s[3:6])]
    height = sum(x * x for x in way) ** 0.5
    if len(s) == 7:
        return cylinder(s[6], height, s[:3], way)
    return cone(s[6], s[7], height, s[:3], way)


def spread(p, tools):
    """The tools at all places."""
    if p.place == 'row':
        x, y, z, count = p.numbers
        return [moved(t, (x * k, y * k, z * k)) for k in range(count) for t in tools]
    if p.place == 'circle':
        count, angle, symmetric = p.numbers
        step = angle / (count if angle == 360 else count - 1)
        first = -((count - 1) // 2) if symmetric else 0
        return [turned(t, step * (first + k)) for k in range(count) for t in tools]
    return tools + [mirrored(t, p.numbers[:3], p.numbers[3:]) for t in tools]


def together(p):
    prism = [moved(extrude(polygon(p.outline), p.heights[1] - p.heights[0]), (0, 0, p.heights[0]))
             for _ in range(p.prism != 'none')]
    joins = [solid(s) for s in p.joins] + (prism if p.prism == 'join' else [])
    cuts = [solid(s) for s in p.cuts] + (prism if p.prism == 'cut' else [])
    whole = join(*(solid(s) for s in p.base))
    if joins:
        whole = join(whole, *spread(p, joins))
    if cuts:
        whole = cut(whole, *spread(p, cuts))
    return whole


SCAD = '''
module rod(a, b, r1, r2) {
    way = b - a; flat = norm([way.x, way.y]);
    translate(a) rotate([0, atan2(flat, way.z), flat == 0 ? 0 : atan2(way.y, way.x)]) cylinder(r1 = r1, r2 = r2, h = norm(way));
}
module solid(s) {
    if (len(s) == 4) translate([s[0], s[1], s[2]]) sphere(r = s[3]);
    else if (len(s) == 6) translate([s[0], s[1], s[2]]) cube([s[3] - s[0], s[4] - s[1], s[5] - s[2]]);
    else rod([s[0], s[1], s[2]], [s[3], s[4], s[5]], s[6], len(s) == 8 ? s[7] : s[6]);
}
module prism() translate([0, 0, heights[0]]) linear_extrude(heights[1] - heights[0]) polygon(outline);
module spread() {
    if (place == "row") for (k = [0 : numbers[3] - 1]) translate([numbers[0], numbers[1], numbers[2]] * k) children();
    else if (place == "circle") {
        step = numbers[1] / (numbers[1] == 360 ? numbers[0] : numbers[0] - 1);
        first = numbers[2] ? -floor((numbers[0] - 1) / 2) : 0;
        for (k = [0 : numbers[0] - 1]) rotate([0, 0, step * (first + k)]) children();
    } else {
        children();
        at = [numbers[3], numbers[4], numbers[5]];
        translate(at) mirror([numbers[0], numbers[1], numbers[2]]) translate(-at) children();
    }
}
difference() {
    union() {
        for (s = base) solid(s);
        spread() { for (s = joins) solid(s); if (prism == "join") prism(); }
    }
    spread() { for (s = cuts) solid(s); if (prism == "cut") prism(); }
}
'''

PLATE = [[0, 0, 0, 60, 20, 10]]
SHAFT = [[0, 0, 0, 0, 0, 40, 20]]
ROW = ('row', [20, 0, 0, 3])
MIRROR = ('mirror', [1, 0, 0, 30, 0, 0])


def case(name, why, base, place, joins=(), cuts=(), outline=((0, 0), (1, 0), (0, 1)), heights=(0, 1), prism='none',
         leave=-1000, **more):
    given = dict(base=base, joins=list(joins), cuts=list(cuts), outline=[list(p) for p in outline],
                 heights=list(heights), prism=prism, place=place[0], numbers=place[1], leave=leave)
    return Case(name, why, given, occt=together, scad=SCAD, **more)


def size(volume, **more):
    return lambda p: {'volume': volume, **more}


def teeth(p):
    """Each gap is a strip from x = 15 to the circle, between two heights in y."""
    below = [(y * sqrt(400 - y * y) + 400 * asin(y / 20)) / 2 for y in (2.5, 5.5)]
    end = 400 * pi - 16 * (below[1] - below[0] - 15 * 3)
    around = 40 * pi - 16 * 20 * (asin(5.5 / 20) - asin(2.5 / 20))
    walls = 16 * (sum(sqrt(400 - y * y) - 15 for y in (2.5, 5.5)) + 3)
    return {'volume': 40 * end, 'area': 2 * end + 40 * (around + walls), 'faces': 2 + 16 * 4}


CASES = [
    # In a row
    case('row_pockets', 'Three-cornered pockets: a wrong hand or a wrong way shows.', PLATE, ROW, prism='cut',
         outline=[[3, 3], [15, 3], [3, 14]], heights=[6, 12], formula=size(12000 - 3 * 66 * 4, faces=6 + 3 * 4)),
    case('row_through', 'Round holes right through: a single face each, closed on two sides.', PLATE, ROW,
         cuts=[[8, 8, -1, 8, 8, 11, 3]], formula=size(12000 - 3 * 90 * pi, faces=9)),
    case('row_drilled', 'Blind holes with the tip of a drill.', PLATE, ROW,
         cuts=[[8, 8, 5, 8, 8, 11, 3], [8, 8, 3, 8, 8, 5, 0, 3]], formula=size(12000 - 3 * (45 + 6) * pi, faces=12)),
    case('row_slanted_hole', 'Holes that go through aslant: their borders are ellipses.', PLATE, ROW,
         cuts=[[6, 6, -4, 14, 12, 14, 2]]),
    case('row_slots', 'Slots that are open at the top and at one side.', PLATE, ROW, cuts=[[3, -1, 6, 9, 12, 12]],
         formula=size(12000 - 3 * 6 * 12 * 4, faces=6 + 12)),
    case('row_grooves', 'Grooves across the whole plate: its top falls into four faces.', PLATE, ROW,
         cuts=[[3, -1, 6, 9, 21, 12]], formula=size(12000 - 3 * 6 * 20 * 4, faces=5 + 4 + 9)),
    case('row_notches', 'Round notches in the side, right through the plate.', PLATE, ROW,
         cuts=[[10, 0, -1, 10, 0, 11, 5]], formula=size(12000 - 3 * 12.5 * pi * 10)),
    case('row_walls_only', 'Half round pockets of which only the wall is chosen, not the floor.', PLATE, ROW,
         cuts=[[10, 0, 6, 10, 0, 14, 5]], leave=6, formula=size(12000 - 3 * 12.5 * pi * 4)),
    case('row_bosses', 'Slanted round bosses.', PLATE, ROW, joins=[[9, 9, 10, 9, 9, 15, 6, 4]],
         formula=size(12000 + 3 * pi * 5 / 3 * (36 + 24 + 16), faces=12)),
    case('row_flush', 'Bosses in one plane with the side of the plate, which has no face of theirs.', PLATE, ROW,
         joins=[[3, 0, 10, 9, 12, 15]], formula=size(12000 + 3 * 360, faces=6 + 12)),
    case('row_bosses_with_holes', 'Bosses with a hole through boss and plate: made by two steps.', PLATE, ROW,
         joins=[[9, 9, 10, 9, 9, 16, 6]], cuts=[[9, 9, -1, 9, 9, 17, 3]],
         formula=size(12000 + 3 * pi * (36 * 6 - 9 * 16), faces=6 + 9)),
    case('row_boss_blind', 'Bosses with a hole that ends in the plate.', PLATE, ROW,
         joins=[[2, 3, 10, 14, 17, 16]], cuts=[[9, 9, 4, 9, 9, 17, 3]],
         formula=size(12000 + 3 * (12 * 14 * 6 - 9 * pi * 12), faces=6 + 21)),
    case('row_two_groups', 'A pocket and a boss beside it, chosen together: two features.', PLATE, ('row', [14, 0, 0, 4]),
         joins=[[6, 15, 10, 6, 15, 13, 2]], cuts=[[3, 3, 6, 9, 9, 12]],
         formula=size(12000 + 4 * (12 * pi - 144), faces=6 + 4 * 7)),
    case('row_overlapping', 'Pockets that run into each other: one long pocket.', PLATE, ('row', [7, 0, 0, 5]),
         cuts=[[3, 3, 6, 12, 9, 12]], formula=size(12000 - 37 * 6 * 4, faces=11)),
    case('row_touching', 'Pockets side by side without a wall between them.', PLATE, ('row', [9, 0, 0, 5]),
         cuts=[[3, 3, 6, 12, 9, 12]], formula=size(12000 - 45 * 6 * 4, faces=11)),
    case('row_far', 'Far from the origin.', [[9000, -7000, 5000, 9060, -6980, 5010]], ROW,
         cuts=[[9003, -7001, 5006, 9009, -6988, 5012]], formula=size(12000 - 3 * 6 * 12 * 4)),
    case('row_tiny', 'Tiny pins on a large plate.', [[0, 0, 0, 500, 300, 10]], ('row', [60, 25, 0, 8]),
         joins=[[20, 20, 10, 20.3, 20.4, 10.5]], formula=size(1500000 + 8 * 0.06, faces=6 + 40)),
    case('row_across_shaft', 'Holes across a shaft, moved along it: both ends of one hole lie on one round face.', SHAFT,
         ('row', [0, 0, 12, 3]), cuts=[[-21, 0, 8, 21, 0, 8, 4]]),
    case('row_collars', 'Collars around a shaft: rings that end twice around a round face.', SHAFT,
         ('row', [0, 0, 12, 3]), joins=[[0, 0, 5, 0, 0, 10, 24]], formula=size(16000 * pi + 3 * 880 * pi, faces=2 + 4 + 9)),
    # Around an axis
    case('circle_teeth', 'Gaps in the rim of a disc: closed by the round rim and both flat sides.', SHAFT,
         ('circle', [16, 360, 0]), cuts=[[15, 2.5, -1, 25, 5.5, 41]],
         fn=(384, 768, 1536), formula=teeth),
    case('circle_keyways', 'Grooves in a shaft that end before its end.', SHAFT, ('circle', [7, 360, 0]),
         cuts=[[16, -2, 10, 25, 2, 41]]),
    case('circle_blind_holes', 'Blind holes from the side.', SHAFT, ('circle', [5, 200, 0]),
         cuts=[[12, 1, 20, 25, 1, 20, 3]]),
    case('circle_pins', 'Slanted pins that stand on a shaft, symmetric with an even number.', SHAFT,
         ('circle', [4, 150, 1]), joins=[[10, 1, 18, 30, 4, 26, 2.5]]),
    case('circle_cone', 'Holes in a cone.', [[0, 0, 0, 0, 0, 40, 14, 26]], ('circle', [7, 360, 0]),
         cuts=[[10, 1, 20, 30, 1, 20, 3]]),
    case('circle_ball', 'Holes in a ball.', [[0, 0, 0, 20]], ('circle', [5, 360, 0]), cuts=[[11, 0, 6, 25, 0, 6, 3]]),
    case('circle_flange', 'Bosses with holes on a round flange.', [[0, 0, 0, 0, 0, 6, 40]], ('circle', [6, 360, 0]),
         joins=[[28, 0, 6, 28, 0, 11, 7]], cuts=[[28, 0, -1, 28, 0, 12, 3]],
         formula=size(9600 * pi + 6 * pi * (49 * 5 - 9 * 11), faces=3 + 18)),
    case('circle_rim', 'Bites out of the upper rim: closed by a round and a flat face.', SHAFT, ('circle', [9, 360, 0]),
         cuts=[[19, 0, 33, 19, 0, 41, 4]]),
    # Mirrored
    case('mirror_corner', 'The corner of a plate: three planes meet in the corner that is gone.', PLATE, MIRROR,
         cuts=[[-1, -1, 6, 4, 5, 11]], formula=size(12000 - 2 * 4 * 5 * 4, faces=6 + 6)),
    case('mirror_step', 'A step across the whole end of a plate: four planes around it.', PLATE, MIRROR,
         cuts=[[-1, -1, 6, 5, 21, 11]], formula=size(12000 - 2 * 5 * 20 * 4, faces=10)),
    case('mirror_corner_boss', 'A boss in a corner, flush with two sides.', PLATE, MIRROR,
         joins=[[0, 0, 10, 9, 12, 15]], formula=size(12000 + 2 * 9 * 12 * 5, faces=6 + 6)),
    case('mirror_slanted', 'A three-cornered pocket mirrored at a slanted plane.', PLATE,
         ('mirror', [2, 1, 0, 30, 10, 0]), prism='cut', outline=[[16, 2], [27, 4], [18, 9]], heights=[7, 12],
         formula=size(12000 - 2 * 3 * 36.5, faces=6 + 8)),
    case('mirror_across', 'A pocket on the top comes to the bottom.', PLATE, ('mirror', [0, 0, 1, 0, 0, 5]),
         prism='cut', outline=[[3, 3], [35, 3], [3, 14]], heights=[7, 12],
         formula=size(12000 - 2 * 3 * 176, faces=6 + 8)),
]
