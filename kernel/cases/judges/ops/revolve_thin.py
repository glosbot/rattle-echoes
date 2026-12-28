# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: a thin wall along an outline, open or closed.

`sides` are the thicknesses to the left and to the right of the way. The judges turn the finished wall, `wall` and
`hole`, which is worked out here with corners that stay sharp; we get the outline alone.
"""
import os
import sys
from math import acos, cos, degrees, pi, sin, sqrt
from types import SimpleNamespace

sys.path.append(os.path.dirname(__file__))

from judge import Case  # noqa: E402
from occt import Refused  # noqa: E402
from revolve_outline import ARC, LINE, ROUGH, SCAD, SCAD_HOLE, WHY_ROUGH, by_hand, path, polygon, turned  # noqa: E402


def beside(corners, distance, closed=False):
    """A polygon at a distance to its left. An end on the axis goes on, or gives way, until it lies on the axis."""
    count = len(corners)
    lines = []
    for (x, y), (u, v) in zip(corners, corners[1:] + corners[:1]):
        size = sqrt((u - x) ** 2 + (v - y) ** 2)
        dx, dy = (u - x) / size, (v - y) / size
        lines.append((x - dy * distance, y + dx * distance, dx, dy))

    def meet(one, two):
        (x, y, dx, dy), (u, v, ex, ey) = one, two
        t = ((u - x) * ey - (v - y) * ex) / (dx * ey - dy * ex)
        return (x + t * dx, y + t * dy)
    found = [meet(lines[i - 1], lines[i]) if closed or 0 < i < count - 1 else None for i in range(count)]
    if not closed:
        for at, line in ((0, lines[0]), (count - 1, lines[count - 2])):
            x, y, dx, dy = line
            size = 0 if at == 0 else sqrt(sum((a - b) ** 2 for a, b in zip(corners[-1], corners[-2])))
            found[at] = (0, y - x / dx * dy) if corners[at][0] == 0 else (x + size * dx, y + size * dy)
    return found


def open_wall(corners, sides, angle=360):
    wall = beside(corners, -sides[1]) + beside(corners, sides[0])[::-1]
    return dict(outline=path(*corners), sides=sides, wall=polygon(*wall), angle=angle)


def closed_wall(corners, sides, angle=360):
    inside = polygon(*beside(corners, sides[0], True))
    hole = [[LINE, *row[3:], *row[1:3]] for row in inside[::-1]]
    return dict(outline=polygon(*corners), sides=sides, wall=polygon(*beside(corners, -sides[1], True)), hole=hole,
                angle=angle)


def as_wall(p):
    return SimpleNamespace(outline=p.wall, angle=p.angle, **({'hole': p.hole} if hasattr(p, 'hole') else {}))


def case(name, why, given, **more):
    if given['angle'] == 360 and not more:
        more = dict(wider={'inertia': 2e-4}, wider_why=WHY_ROUGH)
    scad = (SCAD_HOLE if 'hole' in given else SCAD).replace('points(outline)', 'points(wall)')
    return Case(name, why, given, **{**dict(occt=lambda p: turned(as_wall(p)), scad=scad,
                                            formula=lambda p: by_hand(as_wall(p))), **more})


def no_wall(p):
    raise Refused('there is no such wall')


# A ball of 10 mm, from its lowest point up to 60 degrees beside it.
def cap(r, way=1):
    ends = [-90, -30]
    return [ARC, 0, 10, r, *ends[::way]]


def on_cap(r):
    return [r * cos(pi / 6), 10 - r * sin(pi / 6)]


# An arc around a point across the axis, from the axis on.
def lemon(r):
    return [ARC, -3, 0, r, -degrees(acos(3 / r)), 0]


CASES = [
    case('tube', 'A line beside the axis, with its wall to the outside.', open_wall([(5, 0), (5, 10)], [0, 1])),
    case('cone', 'A slanted line: the wall ends square to it, not level.', open_wall([(4, 0), (9, 8)], [1.5, 0])),
    case('cup', 'From the axis to the outside and up: a floor without a hole.',
         open_wall([(0, 0), (8, 0), (10, 12)], [1, 0])),
    case('funnel', 'A line that meets the axis at a slope: both sides of the wall go on to the axis.',
         open_wall([(0, 0), (7, 5), (7, 12)], [0.5, 0.75])),
    case('zigzag', 'Sharp corners to both sides, half a turn.',
         open_wall([(6, 0), (10, 3), (6, 6), (10, 9)], [0.5, 0.5], 180)),
    case('frame', 'A closed outline with its wall outside: a ring with a cavity all the way round.',
         closed_wall([(6, 0), (12, 0), (12, 5), (6, 5)], [0, 1])),
    case('triangle', 'A closed outline with sharp corners and a wall to both sides, a part of a turn.',
         closed_wall([(6, 0), (14, 1), (8, 7)], [0.4, 0.6], 120)),
    case('can', 'A closed outline of which one side lies on the axis: this side gets no wall.',
         dict(open_wall([(0, 0), (6, 0), (6, 9), (0, 9)], [1, 0]), outline=polygon((0, 0), (6, 0), (6, 9), (0, 9)))),
    case('bowl', 'An arc that begins on the axis: two balls and a flat rim square to them.',
         dict(outline=[cap(10)], sides=[1, 0], angle=360,
              wall=[cap(10), [LINE, *on_cap(10), *on_cap(9)], cap(9, -1), [LINE, 0, 1, 0, 0]]),
         wider=ROUGH, wider_why=WHY_ROUGH),
    case('hose', 'A circle: a ring that is hollow.',
         dict(outline=[[ARC, 9, 0, 3, 0, 360]], sides=[1, 0], wall=[[ARC, 9, 0, 3, 0, 360]],
              hole=[[ARC, 9, 0, 2, 360, 0]], angle=360)),
    case('lemon_peel', 'An arc whose centre lies across the axis: both skins end on the axis with a tip.',
         dict(outline=[lemon(5)], sides=[0.5, 0], angle=360,
              wall=[lemon(5), [LINE, 2, 0, 1.5, 0], [ARC, -3, 0, 4.5, 0, -degrees(acos(3 / 4.5))],
                    [LINE, 0, -4.5 * sin(acos(3 / 4.5)), 0, -4]]), wider=ROUGH, wider_why=WHY_ROUGH),
    case('bent_pipe', 'A line, an arc that goes on smoothly, and a line, a quarter of a turn.',
         dict(outline=[[LINE, 6, 0, 6, 5], [ARC, 9, 5, 3, 180, 90], [LINE, 9, 8, 14, 8]], sides=[0, 1], angle=90,
              wall=[[LINE, 7, 0, 7, 5], [ARC, 9, 5, 2, 180, 90], [LINE, 9, 7, 14, 7], [LINE, 14, 7, 14, 8],
                    [LINE, 14, 8, 9, 8], [ARC, 9, 5, 3, 90, 180], [LINE, 6, 5, 6, 0], [LINE, 6, 0, 7, 0]])),
    case('foil', 'A wall of 0.05 mm at a radius of 50 mm, half a turn.', open_wall([(50, 0), (50, 10)], [0.05, 0], 180), scad=None,
         no_scad='its facets are farther from the circle than the wall is thick'),
    case('no_thickness', 'A wall without a thickness has to be refused.',
         dict(outline=path((5, 0), (5, 10)), sides=[0, 0], angle=360), occt=no_wall, scad=None, formula=None,
         refused=True),
    case('over_the_axis', 'A wall that is thicker than its distance from the axis.',
         dict(outline=path((1, 0), (1, 10)), sides=[2, 0], angle=360), occt=no_wall, scad=None, formula=None,
         refused=True),
]
