# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Draft, 3: a wall leans around one of its edges. `edges` are places on the edges that stay.

OpenCascade only knows planes, so there each wall gets a plane through its edge: `planes`, one for each place in `on`.
"""
import math

from ops.draft import BLOCK, FLOOR, UP, WALL, WALLS, T, body, flat, frustum, lean, trimmed
from judge import Case
from occt import moved


def around(p):
    solid = body(p)
    for on, plane in zip(p.on, p.planes):
        solid = lean(solid, [on], p.pull, p.angle, plane)
    return moved(solid, p.far) if 'far' in vars(p) else solid


TOP = [[0, 0, 10], [0, 0, 1]]
ONE = dict(part='block', size=[40, 20, 10], on=[[40, 9, 5]], edges=[[40, 10, 0]], planes=[FLOOR], pull=UP, angle=10)
LOW = [[0, 10, 0], [40, 10, 0], [20, 0, 0], [20, 20, 0]]
HIGH = [[0, 10, 10], [40, 10, 10], [20, 0, 10], [20, 20, 10]]
# A wedge whose upper side rises along x: its end walls have an upper edge at a slope
WEDGE = dict(part='outline', outline=[[0, 0], [30, 0], [30, 20], [0, 12]], height=15, pull=[0, 1, 0], angle=10,
             on=[[15, 8, 15]], edges=[[15, 16, 15]], planes=[[[0, 12, 15], [-8, 30, 9]]])

CASES = [
    Case('lower_edge', 'Around the lower edge of one wall.', ONE, occt=around,
         scad=WALL + 'difference() { cube(size); wall([40, 0, 0], 0, angle); }',
         formula=lambda p: {'volume': 8000 - T(10) * 100 / 2 * 20, 'faces': 6, 'edges': 12}),
    Case('upper_edge', 'Around the upper one: the wall gets thicker below.', dict(ONE, edges=[[40, 10, 10]], planes=[TOP]),
         occt=around, scad=WALL + 'difference() { cube([60, 20, 10]); wall([40, 0, 10], 0, angle); }',
         formula=lambda p: {'volume': 8000 + T(10) * 100 / 2 * 20, 'faces': 6, 'edges': 12}),
    Case('four_lower_edges', 'Each wall around its own lower edge.', dict(ONE, on=WALLS, edges=LOW, planes=[FLOOR] * 4),
         occt=around, scad=BLOCK + 'block(size, angle, 0);',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(10)), 'faces': 6, 'edges': 12}),
    Case('four_upper_edges', 'Each wall around its own upper edge.', dict(ONE, on=WALLS, edges=HIGH, planes=[TOP] * 4),
         occt=around, scad=BLOCK + 'block(size, angle, 10);',
         formula=lambda p: {'volume': frustum(40, 20, 10, T(10), 10), 'faces': 6, 'edges': 12}),
    Case('one_low_one_high', 'Two walls that stay at different heights.',
         dict(ONE, on=[[40, 9, 5], [0, 9, 5]], edges=[[40, 10, 0], [0, 10, 10]], planes=[FLOOR, TOP]), occt=around,
         scad=WALL + 'difference() { translate([-20, 0, 0]) cube([60, 20, 10]); wall([40, 0, 0], 0, angle); '
                     'wall([0, 0, 10], 180, angle); }',
         formula=lambda p: {'volume': 8000, 'faces': 6, 'edges': 12}),
    Case('outwards', 'An angle below 0.', dict(ONE, angle=-25), occt=around,
         scad=WALL + 'difference() { cube([60, 20, 10]); wall([40, 0, 0], 0, angle); }',
         formula=lambda p: {'volume': 8000 + T(25) * 100 / 2 * 20, 'faces': 6, 'edges': 12}),
    Case('edge_at_a_slope', 'The edge that stays does not stand across the pull.', WEDGE, occt=around,
         scad='''// n stands across the edge e and has n * y = sin(angle); the wall is a large triangle of a tetrahedron
           e = [30, 8, 0] / norm([30, 8, 0]); k = [0, 1, 0] - e * e[1]; u = k / norm(k); q = sin(angle) / norm(k);
           n = u * q + [0, 0, 1] * sqrt(1 - q * q); m = cross(n, e); h = [0, 12, 15];
           difference() { linear_extrude(60) polygon(outline); polyhedron([h - 400 * e - 300 * m, h + 400 * e - 300 * m,
             h + 500 * m, h + 900 * n], [[0, 1, 2], [1, 0, 3], [2, 1, 3], [0, 2, 3]]); }''',
         formula=lambda p: {'faces': 6, 'edges': 12}),
    Case('rim_of_a_pocket', 'The upper edges of a pocket stay, and its floor gets smaller.',
         dict(part='pocket', size=[40, 30, 20], hole=[20, 10, 15], at=[10, 10, 5], pull=UP, angle=7,
              on=[[10, 15, 10], [30, 15, 10], [20, 10, 10], [20, 20, 10]],
              edges=[[10, 15, 20], [30, 15, 20], [20, 10, 20], [20, 20, 20]], planes=[[[0, 0, 20], [0, 0, 1]]] * 4),
         occt=around, scad=WALL + '''difference() { cube(size); difference() { translate([-50, -50, 5]) cube([200, 200, 50]);
                        wall([30, 0, 20], 0, -angle); wall([10, 0, 20], 180, -angle);
                        wall([0, 20, 20], 90, -angle); wall([0, 10, 20], -90, -angle); } }''',
         formula=lambda p: {'volume': 24000 - frustum(20, 10, 15, -T(7), 15), 'faces': 11, 'edges': 24}),
    Case('ridge', 'Four walls so steep that the top vanishes.',
         dict(ONE, on=WALLS, edges=LOW, planes=[FLOOR] * 4, angle=60), occt=trimmed, scad=BLOCK + 'block(size, angle, 0);',
         formula=lambda p: {'volume': 10 / T(60) * 20 * 100 / 6, 'faces': 5, 'edges': 9}),
    Case('tiny_on_huge', 'A step of 0.05 mm in a plate of a metre.',
         dict(part='outline', outline=[[0, 0], [1000, 0], [1000, 5], [10, 5], [10, 4.95], [0, 4.95]], height=800,
              pull=[0, 1, 0], angle=30, on=[[10, 4.97, 400]], edges=[[10, 4.95, 400]], planes=[[[0, 4.95, 0], [0, 1, 0]]]),
         occt=around, scad='''linear_extrude(height) polygon([[0, 0], [1000, 0], [1000, 5], [10 + 0.05 * tan(angle), 5],
                                                 [10, 4.95], [0, 4.95]]);''', formula=lambda p: {'faces': 8, 'edges': 18}),
    Case('far_away', 'Ten metres from the origin.',
         dict(ONE, size=[4, 2, 1], on=[[4, 1, .5]], edges=[[4, 1, 0]], far=[10000, -8000, 6000]), occt=around,
         scad=WALL + 'translate(far) difference() { cube(size); wall([4, 0, 0], 0, angle); }',
         formula=lambda p: {'volume': 8 - T(10) / 2 * 2}),
    Case('edge_along_the_pull', 'Around an edge that runs along the pull a wall cannot get this slant.',
         dict(ONE, edges=[[40, 0, 5]], planes=[[[40, 0, 0], [1, 1, 0]]]), refused=True, occt=around, scad=None,
         no_scad='OpenSCAD cannot refuse'),
]
