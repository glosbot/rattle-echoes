# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: an outline turned about an axis, all the way round or a part of it."""
from math import pi

from judge import Case
from occt import disc, moved, polygon, revolve

# The outline lies in x and y and turns about the y axis, from x towards -z. OpenSCAD turns about z, so it is laid down.
# Its facets fit only when `$fn * angle / 360` is a whole number: 48 facets make 36 for 270 degrees.
SCAD = 'rotate([-90, 0, 0]) rotate_extrude(angle = angle) polygon(outline);'


def turned_polygon(p):
    return revolve(polygon(p.outline), p.angle, axis=(0, 1, 0))


CASES = [
    Case('ring', 'A ring with a square outline, all the way round: four faces and no seam.',
         dict(outline=[[10, 0], [14, 0], [14, 5], [10, 5]], angle=360), occt=turned_polygon, scad=SCAD,
         formula=lambda p: {'volume': pi * (14 ** 2 - 10 ** 2) * 5, 'bodies': 1, 'faces': 4, 'edges': 4}),
    Case('part_of_a_ring', 'Three quarters of a ring with a slanted side: a cone and two flat ends.',
         dict(outline=[[5, 0], [12, 0], [12, 4], [8, 9], [5, 9]], angle=270), occt=turned_polygon, scad=SCAD),
    Case('cone', 'A side of the outline lies on the axis: the tip is a point and the axis gives no face.',
         dict(outline=[[0, 0], [6, 0], [0, 15]], angle=360), occt=turned_polygon, scad=SCAD,
         formula=lambda p: {'volume': pi * 6 ** 2 * 15 / 3, 'faces': 2, 'edges': 1}),
    Case('slice', 'A slice that reaches the axis: the axis becomes an edge.',
         dict(outline=[[0, 0], [6, 0], [6, 4], [0, 4]], angle=90), occt=turned_polygon, scad=SCAD,
         formula=lambda p: {'volume': pi * 6 ** 2, 'faces': 5, 'edges': 9}),
    Case('torus', 'A circle all the way round: one face without an edge.',
         dict(ring=10, tube=3, angle=360),
         occt=lambda p: revolve(moved(disc(p.tube), (p.ring, 0, 0)), p.angle, axis=(0, 1, 0)),
         scad='rotate([-90, 0, 0]) rotate_extrude(angle = angle) translate([ring, 0]) circle(tube);',
         formula=lambda p: {'volume': 2 * pi ** 2 * 10 * 9, 'area': 4 * pi ** 2 * 10 * 3, 'faces': 1, 'edges': 0}),
]
