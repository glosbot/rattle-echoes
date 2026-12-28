# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Fillet: rounded edges."""
from math import pi

from judge import Case
from occt import box, cut, cylinder, edges, fillet, near


def one_edge(p):
    body, (x, y, _z) = box(p.size), p.size
    return fillet(body, p.r, edges(body, lambda a, b, c: near(a, x) and near(b, y)))


def all_edges(p):
    body = box(p.size)
    return fillet(body, p.r, edges(body))


def rim(p):
    body = cut(box(p.size), cylinder(p.hole, p.size[2] + 2, (*p.at, -1)))
    return fillet(body, p.r, edges(body, lambda a, b, c: near(c, p.size[2]) and near(abs(a - p.at[0]), p.hole)))


CASES = [
    Case('one_edge', 'One upright edge of a block: the rounding ends at two flat faces.',
         dict(size=[20, 15, 10], r=3), occt=one_edge,
         no_scad='OpenSCAD has no roundings, and one made by hand would only repeat the formula',
         formula=lambda p: {'volume': 3000 - (9 - 9 * pi / 4) * 10, 'bodies': 1, 'faces': 7}),
    Case('all_edges', 'All twelve edges: a piece of a ball in each corner, and no sharp edge is left.',
         dict(size=[20, 15, 10], r=2), occt=all_edges,
         scad='hull() for (x = [r, size[0] - r], y = [r, size[1] - r], z = [r, size[2] - r]) '
              'translate([x, y, z]) sphere(r);',
         formula=lambda p: {'volume': 16 * 11 * 6 + 2 * 2 * (16 * 11 + 11 * 6 + 6 * 16) + pi * 4 * (16 + 11 + 6) +
                            4 / 3 * pi * 8, 'faces': 26, 'edges': 0}),
    Case('rim_of_a_hole', 'The rim of a round hole, rounded outwards: a part of a ring that touches flat and round.',
         dict(size=[20, 15, 10], hole=4, at=[10, 7.5], r=1.5), occt=rim,
         no_scad='OpenSCAD has no roundings, and one made by hand would only repeat the formula',
         # The square corner beside the arc, turned about the axis of the hole.
         formula=lambda p: {'volume': 3000 - pi * 16 * 10 - 2 * pi * (1.5 ** 2 * (4 + 0.75) - pi * 1.5 ** 2 / 4 *
                                                                     (4 + 1.5 - 4 * 1.5 / (3 * pi)))}),
    Case('too_large', 'A radius for which the faces beside the edge have no room is refused.',
         dict(size=[20, 15, 10], r=16), occt=one_edge, refused=True),
]
