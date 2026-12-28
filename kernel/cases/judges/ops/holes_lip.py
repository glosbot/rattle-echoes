# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lips along the rim of a housing, and the grooves for them."""
from math import pi

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.gp import gp_Circ
from judge import Case
from occt import box, cone, common, cut, done, extrude, frame, join, line

# A tray with length, width, height, radius of its outer corners, wall and floor, or a round one, `cup`, with radius,
# height, wall and floor. The strip lies between two outlines, `outer` and `inner`, each so many millimetres inside of the
# border of the tray, first at the rim and then at the end of the strip, `rise` above the rim, or below it for a groove.
# `part` is a box that keeps only a piece of the strip.
TEXT = '''
high = len(tray) > 0 ? tray[2] : cup[1]; wall = len(tray) > 0 ? tray[4] : cup[2]; floor = len(tray) > 0 ? tray[5] : cup[3];
module solid(a, b, h) if (len(tray) == 0) cylinder(r1 = cup[0] - a, r2 = cup[0] - b, h = h);
  else if (tray[3] > a) hull() for (x = [tray[3], tray[0] - tray[3]], y = [tray[3], tray[1] - tray[3]])
    translate([x, y, 0]) cylinder(r1 = tray[3] - a, r2 = tray[3] - b, h = h);
  else translate([tray[0] / 2, tray[1] / 2, 0]) linear_extrude(h, scale = [(tray[0] - 2 * b) / (tray[0] - 2 * a),
    (tray[1] - 2 * b) / (tray[1] - 2 * a)]) square([tray[0] - 2 * a, tray[1] - 2 * a], center = true);
module body() difference() { solid(0, 0, high); translate([0, 0, floor]) solid(wall, wall, high); }
module strip() translate([0, 0, high]) mirror([0, 0, rise > 0 ? 0 : 1]) difference() {
  solid(outer[0], outer[1], abs(rise)); solid(inner[0], inner[1], abs(rise)); }
module piece() if (len(part) == 0) strip(); else intersection() {
  strip(); translate([part[0], part[1], part[2]]) cube([part[3], part[4], part[5]]); }
'''


def outline(p, inside, z):
    """The border of the tray moved inwards, as a wire."""
    if p.cup:
        edge = BRepBuilderAPI_MakeEdge(gp_Circ(frame((0, 0, z), (0, 0, 1), (1, 0, 0)), float(p.cup[0] - inside))).Edge()
        return BRepBuilderAPI_MakeWire(edge).Wire()
    x, y, r = p.tray[0], p.tray[1], p.tray[3]
    maker = BRepBuilderAPI_MakeWire()
    if r <= inside:
        i = inside
        corners = [(i, i, z), (x - i, i, z), (x - i, y - i, z), (i, y - i, z)]
        for a, b in zip(corners, corners[1:] + corners[:1]):
            maker.Add(line(a, b))
        return maker.Wire()
    own = r - inside
    for k, (cx, cy) in enumerate([(x - r, r), (x - r, y - r), (r, y - r), (r, r)]):
        way = [(0, -1), (1, 0), (0, 1), (-1, 0)][k]
        on = [(1, 0), (0, 1), (-1, 0), (0, -1)][k]
        nx, ny = [(x - r, y - r), (r, y - r), (r, r), (x - r, r)][k]
        circle = gp_Circ(frame((cx, cy, z), (0, 0, 1), (*way, 0)), float(own))
        maker.Add(BRepBuilderAPI_MakeEdge(circle, 0.0, pi / 2).Edge())
        maker.Add(line((cx + on[0] * own, cy + on[1] * own, z), (nx + on[0] * own, ny + on[1] * own, z)))
    return maker.Wire()


def solid(p, ends, z, height):
    a, b = ends
    if a == b:
        return extrude(BRepBuilderAPI_MakeFace(outline(p, a, z), True).Face(), height)
    if p.cup:
        up = (0, 0, 1 if height > 0 else -1)
        return cone(p.cup[0] - a, p.cup[0] - b, abs(height), (0, 0, z), up)
    maker = BRepOffsetAPI_ThruSections(True, True)
    maker.AddWire(outline(p, a, z))
    maker.AddWire(outline(p, b, z + height))
    return done(maker, 'loft')


def made(p):
    high, wall, floor = (p.tray[2], p.tray[4], p.tray[5]) if p.tray else p.cup[1:]
    body = cut(solid(p, (0, 0), 0, high), solid(p, (wall, wall), floor, high))
    strip = cut(solid(p, p.outer, high, p.rise), solid(p, p.inner, high, p.rise))
    if p.part:
        strip = common(strip, box(p.part[3:], p.part[:3]))
    return (join if p.rise > 0 else cut)(body, strip)


def case(name, why, formula=None, **given):
    """`own` holds what our lip is asked for: outside or not, width, height, leaning in millimetres, room beside, below."""
    given = {**dict(tray=[60, 40, 15, 0, 4, 3], cup=[], part=[], edges=[]), **given}
    kind = 'union' if given['rise'] > 0 else 'difference'
    return Case(name, why, given, occt=made, scad=TEXT + kind + '() { body(); piece(); }', formula=formula)


TRAY = 60 * 40 * 15 - 52 * 32 * 12
CASES = [
    case('outside', 'A lip along the outer border of a square tray.', own=[1, 1.5, 2, 0, 0, 0], outer=[0, 0],
         inner=[1.5, 1.5], rise=2, formula=lambda p: {'volume': TRAY + 2 * (2400 - 57 * 37)}),
    case('inside', 'A lip along the opening.', own=[0, 1.5, 2, 0, 0, 0], outer=[2.5, 2.5], inner=[4, 4], rise=2,
         formula=lambda p: {'volume': TRAY + 2 * (55 * 35 - 52 * 32)}),
    case('round_corners', 'The corners are round, and the free side of the lip has smaller radii.',
         tray=[60, 40, 15, 8, 4, 3], own=[1, 1.5, 2, 0, 0, 0], outer=[0, 0], inner=[1.5, 1.5], rise=2),
    case('round_corners_inside', 'The same along the opening.', tray=[60, 40, 15, 8, 4, 3], own=[0, 2, 3, 0, 0, 0],
         outer=[2, 2], inner=[4, 4], rise=3),
    case('corners_that_vanish', 'The strip is wider than the radius of the corners: its free side has sharp ones.',
         tray=[60, 40, 15, 2, 4, 3], own=[1, 2.5, 2, 0, 0, 0], outer=[0, 0], inner=[2.5, 2.5], rise=2),
    case('cup', 'Around a round housing.', tray=[], cup=[25, 20, 4, 3], own=[1, 1.5, 2, 0, 0, 0], outer=[0, 0],
         inner=[1.5, 1.5], rise=2, formula=lambda p: {
             'volume': pi * (625 * 20 - 441 * 17 + 2 * (625 - 23.5 ** 2)), 'faces': 7}),
    case('draft_outside', 'The free side leans, so the lip becomes thinner on its way up.',
         own=[1, 2, 2, 0.5, 0, 0], outer=[0, 0], inner=[2, 1.5], rise=2),
    case('draft_inside', 'The same along the opening.', own=[0, 2, 2, 0.5, 0, 0], outer=[2, 2.5], inner=[4, 4], rise=2),
    case('draft_round', 'A leaning side around round corners: cones.', tray=[60, 40, 15, 8, 4, 3],
         own=[1, 2, 2, 0.5, 0, 0], outer=[0, 0], inner=[2, 1.5], rise=2),
    case('draft_cup', 'A leaning side around a round housing.', tray=[], cup=[25, 20, 4, 3], own=[0, 2, 2, 0.5, 0, 0],
         outer=[2, 2.5], inner=[4, 4], rise=2),
    case('one_edge', 'Only along one of four edges, square at both ends.', own=[1, 1.5, 2, 0, 0, 0], edges=[0, -1],
         outer=[0, 0], inner=[3, 3], rise=2, part=[0, 0, 0, 60, 1.5, 50],
         formula=lambda p: {'volume': TRAY + 180}),
    case('groove', 'The groove for the first lip, with room beside and below.', own=[1, 1.5, 2, 0, 0.1, 0.3],
         outer=[0, 0], inner=[1.6, 1.6], rise=-2.3, formula=lambda p: {
             'volume': TRAY - 2.3 * (2400 - 56.8 * 36.8)}),
    case('groove_inside', 'The groove along the opening, with round corners.', tray=[60, 40, 15, 8, 4, 3],
         own=[0, 1.5, 2, 0, 0.1, 0], outer=[2.4, 2.4], inner=[4, 4], rise=-2),
    case('groove_draft', 'The groove for a lip that leans, without room: it fits exactly.', own=[1, 2, 2, 0.5, 0, 0],
         outer=[0, 0], inner=[2, 1.5], rise=-2),
    case('groove_cup', 'The groove in a round housing.', tray=[], cup=[25, 20, 4, 3], own=[1, 1.5, 2, 0, 0.1, 0.2],
         outer=[0, 0], inner=[1.6, 1.6], rise=-2.2, formula=lambda p: {
             'volume': pi * (625 * 20 - 441 * 17 - 2.2 * (625 - 23.4 ** 2))}),
]
