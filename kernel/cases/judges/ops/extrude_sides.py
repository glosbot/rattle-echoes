# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude with a different taper for single sides."""
import math

from judge import Case
from occt import common, cut
from ops.extrude_curves import SCAD, frustum, half, leaning, rim, tan
from ops.extrude_events import lens, loop, over, spots

# `slopes` holds the taper of every piece of the outline in degrees, in the order of the list.
SIDES = 'leaning([for (r = outline) if (r[1] == 0) [r[3], r[4]]], height, [for (d = degrees) tan(d)]);'


def sides(p):
    return leaning(spots(p.outline), p.height, [tan(d) for d in p.degrees])


def box(p):
    """The volume over a rectangle whose four sides lean each in its own way."""
    a, b, c, d = map(tan, p.degrees)
    x0, y0, x1, y1 = *p.outline[0][3:5], *p.outline[2][3:5]
    return over(lambda h: (x1 - x0 + (b + d) * h) * (y1 - y0 + (a + c) * h), [0, p.height])


CASES = [
    Case('all_different', 'Four sides, four slopes, one of them upright.',
         dict(outline=rim(0, 0, 12, 7), height=4, degrees=[15, -10, 0, 25]),
         occt=sides, scad=SCAD + SIDES, formula=box),
    Case('one_side', 'Only one side leans, and its neighbours stay in their planes.',
         dict(outline=rim(0, 0, 12, 7), height=4, degrees=[0, 0, -30, 0]),
         occt=sides, scad=SCAD + SIDES, formula=box),
    Case('one_side_stays', 'All sides lean but one.',
         dict(outline=rim(0, 0, 12, 7), height=4, degrees=[0, 20, 20, 20]),
         occt=sides, scad=SCAD + SIDES, formula=box),
    Case('wedge', 'Two sides meet in an edge that lies nearer to the steeper one.',
         dict(outline=rim(0, 0, 9, 4), height=12, degrees=[-20, 0, -45, 0]),
         occt=sides, scad=SCAD + SIDES,
         formula=lambda p: {'volume': 9 * 4 * (4 / (1 + tan(20))) / 2, 'faces': 5}),
    Case('triangle', 'Corners that are not square move along other lines when only one side leans.',
         dict(outline=loop([0, 0], [25, 0], [9, 12]), height=5, degrees=[-15, 45, 0]),
         occt=sides, scad=SCAD + SIDES),
    Case('a_side_vanishes', 'A short side stands upright while its neighbours lean inwards over it.',
         dict(outline=loop([0, 0], [14, 0], [16, 2], [16, 10], [0, 10]), height=5, degrees=[-40, 0, -40, 0, 0]),
         occt=sides, scad=SCAD + SIDES),
    Case('a_side_is_covered', 'One side leans inwards over the side beside it, until that is gone.',
         dict(outline=loop([0, 0], [14, 0], [17, 4], [14, 8], [0, 8]), height=5, degrees=[0, -45, 0, 0, 0]),
         occt=sides, scad=SCAD + SIDES),
    Case('arc_alone', 'The arc of a half disc leans, and the line stays.',
         dict(outline=[[0, 0, 2, 0, 0, 6, 0, 180], [0, 0, 1, -6, 0, 6, 0]], height=4, degrees=[20, 0]),
         occt=lambda p: common(frustum(0, 0, 6, tan(20), 4), half([-6, 0], [6, 0], 0, 4)),
         scad=SCAD + 'intersection() { frustum(0, 0, 6, tan(20), 4); translate([-50, 0, 0]) cube([100, 50, 4]); }',
         formula=lambda p: over(lambda h: math.pi * (6 + h * tan(20))**2 / 2, [0, 4])),
    Case('line_alone', 'The line of a half disc leans, and the arc stays upright: the line goes on to the circle.',
         dict(outline=[[0, 0, 2, 0, 0, 6, 0, 180], [0, 0, 1, -6, 0, 6, 0]], height=4, degrees=[0, 35]),
         occt=lambda p: common(frustum(0, 0, 6, 0, 4), half([-6, 0], [6, 0], tan(35), 4)),
         scad=SCAD + 'intersection() { frustum(0, 0, 6, 0, 4); half([-6, 0], [6, 0], tan(35), 4); }'),
    Case('arc_against_line', 'The arc leans outwards, the line inwards.',
         dict(outline=[[0, 0, 2, 0, 0, 6, 0, 180], [0, 0, 1, -6, 0, 6, 0]], height=4, degrees=[25, -35]),
         occt=lambda p: common(frustum(0, 0, 6, tan(25), 4), half([-6, 0], [6, 0], -tan(35), 4)),
         scad=SCAD + 'intersection() { frustum(0, 0, 6, tan(25), 4); half([-6, 0], [6, 0], -tan(35), 4); }'),
    Case('two_arcs', 'A lens from two arcs with two slopes.',
         dict(outline=[[0, 0, 2, 0, 0, 6, -60, 60], [0, 0, 2, 6, 0, 6, 120, 240]], height=3, degrees=[-30, 15]),
         occt=lambda p: common(frustum(0, 0, 6, -tan(30), 3), frustum(6, 0, 6, tan(15), 3)),
         scad=SCAD + 'intersection() { frustum(0, 0, 6, -tan(30), 3); frustum(6, 0, 6, tan(15), 3); }',
         formula=lambda p: over(lambda h: lens(6 + h * tan(15), 6 - h * tan(30), 6), [0, 3])),
    Case('only_the_hole', 'The hole of a plate leans, and its outside stays upright.',
         dict(outline=[*rim(0, 0, 20, 14), [0, 1, 2, 9, 7, 4, 360, 0]], height=5, degrees=[0, 0, 0, 0, -20]),
         occt=lambda p: cut(leaning(spots(p.outline), 5, 0), frustum(9, 7, 4, tan(20), 5)),
         scad=SCAD + 'difference() { cube([20, 14, 5]); frustum(9, 7, 4, tan(20), 5); }',
         formula=lambda p: over(lambda h: 280 - math.pi * (4 + h * tan(20))**2, [0, 5])),
    Case('hole_touches_a_side', 'A side leans inwards into the hole behind it.',
         dict(outline=[*rim(0, 0, 20, 14), [0, 1, 2, 9, 7, 4, 360, 0]], height=5, degrees=[-45, 0, 0, 0, 0]),
         occt=lambda p: cut(leaning(spots(p.outline), 5, [-1, 0, 0, 0]), frustum(9, 7, 4, 0, 5)),
         scad=SCAD + '''difference() {
             leaning([[0, 0], [20, 0], [20, 14], [0, 14]], 5, [-1, 0, 0, 0]);
             translate([9, 7, -1]) cylinder(r = 4, h = 7);
         }'''),
]
