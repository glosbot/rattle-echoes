# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Distance: the smallest one between two bodies."""
from judge import Case
from occt import box, distance, moved, sphere

CASES = [
    Case('corner_to_corner', 'Two blocks that are nearest at their corners.',
         dict(size=[4, 5, 6], other=[3, 3, 3], at=[7, 9, 18]),
         occt=lambda p: {'distance': distance(box(p.size), moved(box(p.other), p.at))},
         no_scad='OpenSCAD measures nothing but volumes', formula=lambda p: {'distance': 13}),
    Case('ball_to_face', 'A ball over a face: the nearest place lies on the round surface, not on its facets.',
         dict(size=[10, 10, 2], r=3, at=[4, 5, 12]),
         occt=lambda p: {'distance': distance(box(p.size), sphere(p.r, p.at))},
         no_scad='OpenSCAD measures nothing but volumes', formula=lambda p: {'distance': 7}),
]
