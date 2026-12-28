# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Webs: nets of ribs across a hollow."""
from math import atan, atan2, degrees, hypot, pi, radians, tan

from judge import Case
from occt import cut, cylinder, extrude, join, moved, polygon, turned
from ops.holes_rib import BODY, SCENE, scene

# The ribs stand below the plane z = `top`. `strips` are their middle lines, led into the walls: x, y, x, y; `patch` is an
# outline in the plane where strips meet in a sharp corner, and `tube` a round rib: x, y, middle radius. Everything reaches
# `down` below the plane, which leads into the floor or is the depth.
NET = SCENE + '''
module strip(s) if (lean == 0) translate([0, 0, top - down]) linear_extrude(down) translate([s[0], s[1]])
  rotate(atan2(s[3] - s[1], s[2] - s[0])) translate([0, -wide / 2])
  square([sqrt(pow(s[2] - s[0], 2) + pow(s[3] - s[1], 2)), wide]);
else translate([s[0], s[1], top]) rotate([0, 0, atan2(s[3] - s[1], s[2] - s[0])]) rotate([90, 0, 90])
  linear_extrude(sqrt(pow(s[2] - s[0], 2) + pow(s[3] - s[1], 2)))
  polygon([[wide / 2, 0], [-wide / 2, 0], [-wide / 2 - down * tan(lean), -down], [wide / 2 + down * tan(lean), -down]]);
module net() {
  for (s = strips) strip(s);
  if (len(patch) > 0) translate([0, 0, top - down]) linear_extrude(down) polygon(patch);
  if (len(tube) > 0) translate([tube[0], tube[1], top - down]) difference() {
    cylinder(r = tube[2] + wide / 2, h = down); translate([0, 0, -1]) cylinder(r = tube[2] - wide / 2, h = down + 2); }
}
union() { scene(); net(); }
'''
LINES = dict(lines=[], arcs=[], strips=[], patch=[], tube=[], wide=3, lean=0, depth=0, extend=0, top=25, down=23)
TRAY = dict(blocks=[[0, 0, 0, 80, 60, 30]], gone=[[4, 4, 4, 72, 52, 30]])
EMPTY = 80 * 60 * 30 - 72 * 52 * 26     # the volume of the tray


def net(p):
    parts, half, low = [], p.wide / 2, p.down * tan(radians(p.lean))
    for a, b, c, d in p.strips:
        side = polygon([(0, half, 0), (0, -half, 0), (0, -half - low, -p.down), (0, half + low, -p.down)])
        one = extrude(side, (hypot(c - a, d - b), 0, 0))
        parts.append(moved(turned(one, degrees(atan2(d - b, c - a))), (a, b, p.top)))
    if p.patch:
        parts.append(extrude(polygon([(x, y, p.top) for x, y in p.patch]), (0, 0, -p.down)))
    if p.tube:
        x, y, r = p.tube
        low = p.top - p.down
        parts.append(cut(cylinder(r + half, p.down, (x, y, low)), cylinder(r - half, p.down + 2, (x, y, low - 1))))
    return parts


def web(name, why, formula=None, **given):
    given = {**BODY, **TRAY, **LINES, **given}
    return Case(name, why, given, occt=lambda p: join(scene(p), *net(p)), scad=NET, formula=formula)


CASES = [
    web('cross', 'Two ribs that cross, from wall to wall.', lines=[[4, 20, 76, 20], [30, 4, 30, 56]],
        strips=[[2, 20, 78, 20], [30, 2, 30, 58]], formula=lambda p: {'volume': EMPTY + 21 * (72 * 3 + 52 * 3 - 9)}),
    web('tee', 'One rib ends on another one.', lines=[[4, 30, 76, 30], [40, 30, 40, 56]],
        strips=[[2, 30, 78, 30], [40, 30, 40, 58]], formula=lambda p: {'volume': EMPTY + 21 * (216 + 24.5 * 3)}),
    web('tee_aslant', 'The same at 45 degrees: the end may not stick out on the other side.',
        lines=[[4, 30, 76, 30], [40, 30, 60, 50]], extend=1, strips=[[2, 30, 78, 30], [40, 30, 68, 58]]),
    web('extended', 'Lines that end in the air go on to the walls.', lines=[[20, 20, 60, 20], [40, 10, 40, 50]], extend=1,
        strips=[[2, 20, 78, 20], [40, 2, 40, 58]], formula=lambda p: {'volume': EMPTY + 21 * (216 + 156 - 9)}),
    web('extended_aslant', 'A single slanted line goes on to two walls that it does not meet squarely.',
        lines=[[30, 25, 50, 35]], extend=1, strips=[[2, 11, 78, 49]], wide=4),
    web('corner', 'Two ribs that meet at their ends: the outer side is sharp.', lines=[[30, 4, 30, 30], [30, 30, 76, 30]],
        strips=[[30, 2, 30, 30], [30, 30, 78, 30]], patch=[[28.5, 30], [28.5, 31.5], [30, 31.5], [30, 30]],
        formula=lambda p: {'volume': EMPTY + 21 * (27.5 * 3 + 44.5 * 3)}),
    web('star', 'Three ribs that meet in one point.', lines=[[40, 30, 70, 30], [40, 30, 31, 42], [40, 30, 31, 18]],
        extend=1, wide=2.5, strips=[[40, 30, 78, 30], [40, 30, 19, 58], [40, 30, 19, 2]],
        formula=lambda p: {'faces': 20}),
    web('lattice', 'Six ribs, nine crossings.',
        lines=[[4, y, 76, y] for y in (15, 30, 45)] + [[x, 4, x, 56] for x in (20, 40, 60)], wide=2,
        strips=[[2, y, 78, y] for y in (15, 30, 45)] + [[x, 2, x, 58] for x in (20, 40, 60)],
        formula=lambda p: {'volume': EMPTY + 21 * (3 * 144 + 3 * 104 - 36)}),
    web('draft', 'Ribs that become thicker on the way down.', lines=[[4, 20, 76, 20], [30, 4, 30, 56]], lean=degrees(atan(0.5 / 23)),
        strips=[[2, 20, 78, 20], [30, 2, 30, 58]]),
    web('depth', 'Ribs that hang between the walls, with air below them.', lines=[[4, 20, 76, 20], [30, 4, 30, 56]],
        depth=8, down=8, strips=[[2, 20, 78, 20], [30, 2, 30, 58]],
        formula=lambda p: {'volume': EMPTY + 8 * (72 * 3 + 52 * 3 - 9)}),
    web('ring', 'A closed round rib that touches no wall.', arcs=[[40, 30, 12, 0, 360]], tube=[40, 30, 12],
        formula=lambda p: {'volume': EMPTY + 21 * 72 * pi}),
    web('ring_with_spokes', 'Straight ribs end on a round one.', arcs=[[40, 30, 12, 0, 360]], tube=[40, 30, 12],
        lines=[[52, 30, 76, 30], [4, 30, 28, 30], [40, 42, 40, 56]],
        strips=[[52, 30, 78, 30], [2, 30, 28, 30], [40, 42, 40, 58]]),
    web('to_a_step', 'The floor has a step, so the ribs end at two heights.', gone=[[4, 4, 4, 40, 52, 30], [44, 4, 12, 32, 52, 30]],
        lines=[[4, 30, 76, 30], [44, 4, 44, 56]], strips=[[2, 30, 78, 30], [44, 2, 44, 58]],
        formula=lambda p: {'volume': EMPTY + 32 * 52 * 8 + 3 * (40 * 21 + 32 * 13) + (52 - 3) * (1.5 * 21 + 1.5 * 13)}),
    web('round_tray', 'Ribs in a round hollow: their ends are bent.', blocks=[], gone=[], posts=[[0, 0, 0, 30, 30]],
        bores=[[0, 0, 4, 26, 30]], lines=[[-20, 5, 20, 5], [3, -20, 3, 20]], extend=1,
        strips=[[-28, 5, 28, 5], [3, -28, 3, 28]]),
    web('hair', 'Two hundredths of a millimetre thick.', lines=[[4, 20, 76, 20]], wide=0.02, strips=[[2, 20, 78, 20]],
        formula=lambda p: {'volume': EMPTY + 21 * 72 * 0.02}),
]
