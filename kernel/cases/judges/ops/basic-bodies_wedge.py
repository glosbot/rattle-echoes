# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Wedge: a block whose upper end has another size and place."""
import os
import sys
from importlib import import_module
from math import hypot

from judge import Case
from occt import MISSING

if not MISSING:
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeWedge

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

HULL = place.SCAD + '''
function end(s, m, h) = [for (c = [[-1, -1], [1, -1], [1, 1], [-1, 1]]) [m[0] + c[0] * s[0] / 2, m[1] + c[1] * s[1] / 2, h]];
there() hull() polyhedron(concat(end(bottom, [0, 0], 0), end(top, shift, height)),
    [[3, 2, 1, 0], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]]);
'''


def wedge(p):
    (a, b), (c, d), (x, y), h = p.bottom, p.top, p.shift, p.height
    place.wanted(min(a, b, h) > 0 and min(c, d) >= 0, 'a wedge without a size')
    # Its height runs along y and its z against our y.
    there = place.other_ax2(p, (-a / 2, b / 2, 0), (0, -1, 0), (1, 0, 0))
    return BRepPrimAPI_MakeWedge(there, float(a), float(h), float(b), a / 2 + x - c / 2, b / 2 - y - d / 2,
                                 a / 2 + x + c / 2, b / 2 - y + d / 2).Shape()


def by_hand(p):
    """The cross-section at the share t of the height is (a + t (c - a)) (b + t (d - b)), with its middle at t shift."""
    (a, b), (c, d), (x, y), h = p.bottom, p.top, p.shift, p.height
    volume = h * (2 * a * b + 2 * c * d + a * d + b * c) / 6
    first = h * (a * b + a * d + b * c + 3 * c * d) / 12        # the integral of t over the body
    t = first / volume
    sides = sum((a + c) / 2 * hypot(h, end) for end in (y - d / 2 + b / 2, y + d / 2 - b / 2))
    sides += sum((b + d) / 2 * hypot(h, end) for end in (x - c / 2 + a / 2, x + c / 2 - a / 2))
    flat = (c > 0) + (d > 0)
    return {'volume': volume, 'area': a * b + c * d + sides, 'centre': place.world(p, (x * t, y * t, h * t)), 'bodies': 1,
            'faces': 6 if flat == 2 else 5, 'edges': {2: 12, 1: 9, 0: 8}[flat]}


def case(name, why, bottom, top, height, shift=(0, 0), where=place.PLAIN, **more):
    if not more:
        more = dict(scad=HULL, formula=by_hand, scad_is=place.without_counts if where is place.SLANTED else None)
    return Case(name, why, dict(bottom=bottom, top=top, shift=list(shift), height=height, **where), occt=wedge, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
CASES = [
    case('smaller', 'A plinth: the upper end is smaller on all sides.', [40, 30], [24, 10], 15),
    case('larger', 'A hopper: the upper end is larger, all sides lean outwards.', [12, 8], [30, 26], 20),
    case('wider_and_narrower', 'Longer along x and shorter along y at once.', [20, 20], [35, 6], 12),
    case('hangs_over', 'Shifted so far that no point of the upper end lies above the lower one.', [20, 10], [12, 8], 9,
         [31, -17]),
    case('door_stop', 'One upright wall and one slope that ends in an edge at the floor side: a ridge along y.', [60, 25],
         [0, 25], 18, [-30, 0]),
    case('roof', 'A ridge along x that is shorter than the house: a hipped roof.', [50, 30], [22, 0], 14),
    case('long_ridge', 'A ridge that is longer than the lower end.', [10, 16], [34, 0], 9, [0, 3]),
    case('tip', 'Both sizes of the upper end 0: a pyramid over a rectangle.', [30, 18], [0, 0], 25),
    case('tip_beside', 'A tip beyond the lower end: four corners fall together far outside.', [30, 18], [0, 0], 25, [40, 22]),
    case('block', 'The upper end equal to the lower one: a block with six faces and not more.', [17, 11], [17, 11], 7),
    case('sheared', 'Equal ends, one shifted: a sheared block.', [17, 11], [17, 11], 7, [9, -4]),
    case('slanted', 'In a slanted place.', [40, 30], [24, 0], 15, [5, 2], place.SLANTED),
    case('far', '5 m and more from the origin.', [40, 30], [24, 10], 15, [5, 2], place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre: small, but not nothing.', [0.01, 0.008], [0.004, 0.006], 0.01, **FAR),
    case('blade', '0.01 mm thick at the back, a ridge at the edge, 1000 mm long.', [1000, 0.01], [1000, 0], 30, **FAR),
    case('no_height', 'A height of 0 is refused.', [10, 10], [5, 5], 0, refused=True),
    case('no_bottom', 'A lower end of 0 in one direction is refused.', [10, 0], [5, 5], 8, refused=True),
    case('negative', 'A negative size of the upper end is refused.', [10, 10], [5, -5], 8, refused=True),
    case('no_number', 'A size that is not a number is refused.', [10, place.NO_NUMBER], [5, 5], 8, refused=True),
]
