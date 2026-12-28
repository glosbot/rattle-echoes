# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The two halves of a mould: a block without the part, divided along the parting line, and opened.

The part comes from the lists of `draft_shrink.py`, `block` is a corner and a size. The front half is moved along `pull` by
`open`, the back half stays; both together are the result. The judges have no such operation. They get the space in front of
the parting surface by hand, from the lists with `up_` before their name: the front half is what the block has in common
with it, without the part. `behind` puts walls along the pull into the back half. `own` is the outline, from left to right,
of a parting surface that somebody gives; it runs on along z.
"""
import math

import numpy as np

from judge import Case
from ops.draft_shrink import LISTS, solid, text
from ops.draft_undercut import widest
from occt import Refused, box, common, compound, cut, moved


def halves(p):
    part, block = solid(p), box(p.block[3:], p.block[:3])
    if widest(part, p.pull)['gap'] > 1e-3:
        raise Refused('the part has an undercut')
    up = solid(p, 'up_')
    way = np.array(p.pull, float) / np.linalg.norm(p.pull) * p.open
    front, back = cut(common(block, up), part), cut(block, up, part)
    for half in (front, back):
        if widest(half, p.pull)['gap'] > 1e-3:
            raise Refused('a half holds the part')
    return compound([moved(front, way), back])


def case(name, why, given, volume=None, **more):
    # With `behind` the part only touches the front half, and OpenSCAD would keep its outline there as an edge
    scad = LISTS + text('part', '', given) + text('up', 'up_', given) + '''module block() { translate([block[0], block[1], block[2]])
      cube([block[3], block[4], block[5]]); }
      translate(pull * open / norm(pull)) difference() { intersection() { block(); up(); } %s }
      difference() { block(); up(); part(); }''' % ('' if 'behind' in given else 'part();')
    more.setdefault('scad', None if 'no_scad' in more else scad)
    counts = more.pop('counts', {'bodies': 2})
    if volume is not None:
        counts = dict(counts, volume=given['block'][3] * given['block'][4] * given['block'][5] - volume)
    return Case(name, why, given, occt=halves, formula=lambda p: counts, **more)


pi, UP = math.pi, [0, 0, 1]
# A block of steel around a part that lies between 0 and about 50 in x, 0 and 40 in y
STEEL = [-20, -20, -20, 80, 70, 60]
ABOVE = lambda z: [[-50, -50, z, 200, 200, 100]]
PLATE = dict(boxes=[[0, 0, 0, 40, 30, 10]], block=STEEL, pull=UP, open=100)
FREE = dict(block=STEEL, pull=UP, open=100)
HOLE = [[20, 15, -1, 0, 0, 1, 6, 6, 12]]
SIDE = dict(block=[-20, -20, -10, 80, 70, 50], pull=[0, 1, 0], open=100)
CASES = [
    case('plate', 'Upright walls go to the front, so the line runs around the lower edge.', dict(PLATE, up_boxes=ABOVE(0)), 12000),
    case('plate_behind', 'The same walls in the back half.', dict(PLATE, up_boxes=ABOVE(10), behind=1), 12000),
    case('plate_with_a_hole', 'The hole gets a floor in the plane of its line.', dict(PLATE, no_cones=HOLE, up_boxes=ABOVE(0)),
         12000 - 360 * pi),
    case('ball', 'The line is a silhouette.', dict(FREE, balls=[[20, 15, 8, 12]], up_boxes=ABOVE(8)), 2304 * pi),
    case('ball_aslant', 'The parting surface stands across a pull at an angle.',
         dict(SIDE, balls=[[20, 15, 8, 12]], up_boxes=[[-50, 15, -50, 200, 200, 200]]), 2304 * pi),
    case('ring', 'A silhouette outside and one inside.',
         dict(FREE, rings=[[20, 15, 8, 0, 0, 1, 14, 4]], up_boxes=ABOVE(8)), 2 * pi ** 2 * 14 * 16),
    case('post_lying_down', 'Lines on a round wall and around its flat ends.',
         dict(FREE, cones=[[0, 15, 6, 1, 0, 0, 8, 8, 40]], up_boxes=ABOVE(6)), 2560 * pi),
    case('cap_and_stem', 'A wall below a ledge can only belong to the back.',
         dict(FREE, cones=[[20, 15, -10, 0, 0, 1, 5, 5, 12], [20, 15, 2, 0, 0, 1, 14, 11, 10]], up_boxes=ABOVE(2)),
         300 * pi + 10 * pi / 3 * (14 ** 2 + 14 * 11 + 121)),
    case('cup', 'A deep hollow that opens downwards: a core.',
         dict(PLATE, boxes=[[0, 0, -10, 40, 30, 30]], no_boxes=[[3, 3, -11, 34, 24, 28]], up_boxes=ABOVE(-10),
              no_up_boxes=[[3, 3, -11, 34, 24, 28]]), 36000 - 34 * 24 * 27),
    case('hole_from_both_sides', 'The line in the hole lies higher than the one outside.',
         dict(PLATE, no_cones=[[20, 15, 0, 0, 0, 1, 9, 5, 4], [20, 15, 4, 0, 0, 1, 5, 11, 6]], up_boxes=ABOVE(0),
              no_up_cones=[[20, 15, 0, 0, 0, 1, 9, 5, 4]]),
         12000 - 4 * pi / 3 * (81 + 45 + 25) - 6 * pi / 3 * (25 + 55 + 121)),
    case('up_and_down_a_slope', 'The lower side has a slope, and the parting surface goes along with it on all sides.',
         dict(SIDE, outline=[[0, 0], [20, 0], [25, 8], [40, 8], [40, 20], [0, 20]], height=30,
              up_outline=[[-90, 0], [20, 0], [25, 8], [90, 8], [90, 90], [-90, 90]], up_height=90, block=[-20, -20, 0, 80, 70, 50]),
         30 * (400 + 5 * 16 + 15 * 12)),
    case('up_and_down_a_slot', 'A slot through the lower side: the line goes up its walls, which only the back can form.',
         dict(SIDE, outline=[[0, 0], [15, 0], [15, 6], [25, 6], [25, 0], [40, 0], [40, 20], [0, 20]], height=30,
              up_outline=[[-90, 0], [15, 0], [15, 6], [25, 6], [25, 0], [90, 0], [90, 90], [-90, 90]], up_height=90,
              block=[-20, -20, 0, 80, 70, 50]), 30 * (800 - 60)),
    case('cut_off_at_a_slope', 'A lower side in a plane at a slope is continued in that plane.',
         dict(SIDE, outline=[[0, 0], [40, 10], [40, 25], [0, 25]], height=30,
              up_outline=[[-80, -20], [120, 30], [120, 90], [-80, 90]], up_height=90, block=[-20, -20, 0, 80, 70, 50]), 30 * 800),
    case('own_surface', 'A parting surface of ones own that lies higher.',
         dict(SIDE, outline=[[0, 0], [40, 0], [36, 20], [4, 20]], height=30, own=[[-90, -4], [0, 0], [40, 0], [90, -4]],
              up_outline=[[-90, -4], [0, 0], [40, 0], [90, -4], [90, 90], [-90, 90]], up_height=90, block=[-20, -20, 0, 80, 70, 50]),
         30 * 720),
    case('small_part_in_a_large_block', 'A pin of 0.4 mm in a block of 800 mm.',
         dict(cones=[[1, 1, 0, 0, 0, 1, 0.2, 0.1, 0.5]], block=[-300, -300, -100, 800, 700, 200], pull=UP, open=300,
              up_boxes=[[-500, -500, 0, 2000, 2000, 900]]), 0.5 * pi / 3 * 0.07,
         no_scad='the facets of the small pin change so little of the volume that the tool takes the body for flat'),
    case('far_away', 'Ten metres from the origin.',
         dict(cones=[[10000, 5000, 0, 0, 0, 1, 6, 4, 8]], block=[9980, 4980, -10, 40, 40, 30], pull=UP, open=50,
              up_boxes=[[9900, 4900, 0, 200, 200, 90]]), 8 * pi / 3 * 76,
         no_scad='OpenSCAD writes places with six digits, which leaves 0.1 mm there'),
    Case('undercut', 'A part with a groove does not come out.',
         dict(PLATE, no_boxes=[[30, -1, 3, 20, 40, 4]], up_boxes=ABOVE(0)), occt=halves, refused=True),
    Case('own_surface_too_high', 'A surface above the widest place of a ball: the back half would hold it.',
         dict(SIDE, balls=[[20, 10, 15, 8]], own=[[-90, 14], [90, 14]], up_boxes=[[-90, 14, -90, 200, 200, 200]]), occt=halves, refused=True),
]
