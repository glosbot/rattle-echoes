# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Screw bosses: posts with holes, ribs and a rounded foot, and the two halves of a joint."""
from math import cos, pi, radians, sin, tan

from judge import Case
from occt import cone, cut, cylinder, edges, extrude, fillet, join, moved, near, polygon, turned
from ops.holes_rib import BODY, SCENE, scene

# The boss stands upright at `at` on a floor whose upper side is `floor`; its upper end is `top`. All depths count from
# there. `hole`: width, depth, or 0 for none. `bore`: the counterbore or countersink at the upper end: width, depth or full angle,
# and 1 or 2 for which. `back`: from below, width of the hole, of the counterbore and its depth. `step`: 1 a collar, 2 a
# recess, with width and height. `ribs`: number, thickness, how far below the end they begin, slope, turn.
NONE = dict(floor=5, top=25, d=10, lean=0, foot=0, hole=[0, 0], bore=[0, 0, 0], back=[0, 0, 0], step=[0, 0, 0],
            ribs=[0, 0, 0, 0, 0])
PLATE = dict(blocks=[[0, 0, 0, 60, 50, 5]], at=[30, 25])

BOSS = SCENE + '''
h = top - floor; r = d / 2; w = sqrt(pow(r + ribs[2] * tan(lean), 2) - pow(ribs[1] / 2, 2));
module plus() translate([at[0], at[1], 0]) {
  translate([0, 0, floor - 2]) cylinder(r1 = r + (h + 2) * tan(lean), r2 = r, h = h + 2);
  if (foot > 0) translate([0, 0, floor]) rotate_extrude() difference() {
    square([r + foot, foot]); translate([r + foot, foot]) circle(r = foot); }
  if (step[0] == 1) translate([0, 0, top - 1]) cylinder(d = step[1], h = step[2] + 1);
  if (ribs[0] > 0) for (i = [0 : ribs[0] - 1]) rotate([0, 0, ribs[4] + i * 360 / ribs[0]])
    translate([0, ribs[1] / 2, 0]) rotate([90, 0, 0]) linear_extrude(ribs[1])
    polygon([[0, floor - 1], [0, top - ribs[2]], [w, top - ribs[2]], [w + (h - ribs[2] + 1) * tan(ribs[3]), floor - 1]]);
}
module minus() translate([at[0], at[1], 0]) {
  if (hole[0] > 0) translate([0, 0, top - hole[1]]) cylinder(d = hole[0], h = hole[1] + 20);
  if (bore[2] == 1) translate([0, 0, top - bore[1]]) cylinder(d = bore[0], h = bore[1] + 1);
  if (bore[2] == 2) translate([0, 0, top - bore[0] / 2 / tan(bore[1] / 2)]) cylinder(d1 = 0, d2 = bore[0], h = bore[0] / 2 / tan(bore[1] / 2));
  if (back[0] > 0) translate([0, 0, -1]) { cylinder(d = back[0], h = 100); cylinder(d = back[1], h = back[2] + 1); }
  if (step[0] == 2) translate([0, 0, top - step[2]]) cylinder(d = step[1], h = step[2] + 1);
}
difference() { union() { scene(); plus(); } minus(); }
'''


def boss(p):
    body, (x, y), h, r = scene(p), p.at, p.top - p.floor, p.d / 2
    low = h + 2
    post = cone(r + low * tan(radians(p.lean)), r, low, (x, y, p.floor - 2)) if p.lean else \
        cylinder(r, low, (x, y, p.floor - 2))
    body = join(body, post)
    if p.foot:
        wide = r + h * tan(radians(p.lean))
        ring = lambda a, b, c: near(c, p.floor) and near(((a - x) ** 2 + (b - y) ** 2) ** .5, wide)
        body = fillet(body, p.foot, edges(body, ring))
    if p.step[0] == 1:
        body = join(body, cylinder(p.step[1] / 2, p.step[2] + 1, (x, y, p.top - 1)))
    count, thick, below, slope, begin = p.ribs
    wall = ((r + below * tan(radians(p.lean))) ** 2 - thick ** 2 / 4) ** .5
    for i in range(count):
        side = [(0, p.floor - 1), (0, p.top - below), (wall, p.top - below),
                (wall + (h - below + 1) * tan(radians(slope)), p.floor - 1)]
        rib = extrude(polygon([(a, -thick / 2, b) for a, b in side]), (0, thick, 0))
        body = join(body, moved(turned(rib, begin + i * 360 / count), (x, y, 0)))
    away = []
    if p.hole[0]:
        away.append(cylinder(p.hole[0] / 2, p.hole[1] + 20, (x, y, p.top - p.hole[1])))
    if p.bore[2] == 1:
        away.append(cylinder(p.bore[0] / 2, p.bore[1] + 1, (x, y, p.top - p.bore[1])))
    if p.bore[2] == 2:
        deep = p.bore[0] / 2 / tan(radians(p.bore[1] / 2))
        away.append(cone(0, p.bore[0] / 2, deep, (x, y, p.top - deep)))
    if p.back[0]:
        away += [cylinder(p.back[0] / 2, 100, (x, y, -1)), cylinder(p.back[1] / 2, p.back[2] + 1, (x, y, -1))]
    if p.step[0] == 2:
        away.append(cylinder(p.step[1] / 2, p.step[2] + 1, (x, y, p.top - p.step[2])))
    return cut(body, *away) if away else body


def case(name, why, formula=None, occt=boss, **given):
    return Case(name, why, {**BODY, **PLATE, **NONE, **given}, occt=occt, scad=BOSS, formula=formula)


CASES = [
    case('post', 'A round post on a plate.', formula=lambda p: {'volume': 15000 + 500 * pi, 'faces': 8}),
    case('blind_hole', 'With a hole that ends above the floor.', hole=[4, 12],
         formula=lambda p: {'volume': 15000 + 500 * pi - 48 * pi, 'faces': 10}),
    case('hole_into_the_floor', 'The hole goes deeper than the post is high, but not through the plate.', hole=[4, 22],
         formula=lambda p: {'volume': 15000 + 500 * pi - 88 * pi}),
    case('counterbore', 'A counterbore at its upper end and a hole through all.', hole=[4, 40], bore=[7, 4, 1],
         formula=lambda p: {'volume': 15000 + 500 * pi - 100 * pi - 4 * pi * (12.25 - 4)}),
    case('countersink', 'A countersink at its upper end.', d=12, hole=[4, 15], bore=[8, 90, 2]),
    case('from_below', 'The head of the screw comes from the other side of the plate.', d=12, back=[4.5, 8, 9],
         formula=lambda p: {'volume': 15000 + 720 * pi - 25 * pi * 2.25 ** 2 - 9 * pi * (16 - 2.25 ** 2)}),
    case('foot', 'A rounded foot.', foot=3, formula=lambda p: {
        'volume': 15000 + 500 * pi + 2 * pi * (9 * 6.5 - (2.25 * pi) * (8 - 4 / pi)), 'faces': 9}),
    case('draft', 'A side that leans.', lean=2, hole=[4, 15]),
    case('ribs', 'Four ribs that lean against the post.', ribs=[4, 2, 6, 30, 0], hole=[4, 15]),
    case('ribs_turned', 'Three ribs, turned, one of them not along an axis of the body.', ribs=[3, 1.5, 4, 25, 20]),
    case('ribs_and_foot', 'Ribs on a rounded foot: they end in the rounding of the post.', ribs=[4, 2, 6, 30, 45], foot=2),
    case('ribs_on_a_leaning_post', 'Ribs and a post that leans.', lean=1, ribs=[4, 2, 5, 30, 0]),
    case('collar', 'A collar that centres the other half, with a hole through both.', d=12, step=[1, 7, 2], hole=[4, 15],
         formula=lambda p: {'volume': 15000 + 720 * pi + 2 * pi * 12.25 - 17 * pi * 4}),
    case('recess', 'The recess for it, with the hole from the other side.', d=12, step=[2, 7.2, 2.5], back=[4.5, 8, 9],
         formula=lambda p: {'volume': 15000 + 720 * pi - 22.5 * pi * 2.25 ** 2 - 9 * pi * (16 - 2.25 ** 2)
                            - 2.5 * pi * 12.96}),
    case('everything', 'Ribs, foot, collar and a hole at once.', d=12, step=[1, 7, 2], hole=[4, 18], foot=2,
         ribs=[4, 2, 6, 25, 0]),
    case('over_a_step', 'The post stands half on a block of the floor.', blocks=[[0, 0, 0, 60, 50, 5], [30, 0, 0, 30, 50, 12]],
         hole=[4, 10], formula=lambda p: {'volume': 15000 + 30 * 50 * 7 + 12.5 * pi * 33 - 40 * pi}),
    case('beside_a_wall', 'The post runs into a wall.', blocks=[[0, 0, 0, 60, 50, 5], [0, 0, 0, 27, 50, 40]], hole=[4, 10]),
]
