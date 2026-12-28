# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep: paths that lead back to their start, where the outline may come back turned."""
from math import cos, dist, hypot, pi, sin

from ops.sweeps.parts import corners_by_hand, sweep_case

SMALL = [0, -1, -1, 1, -1, 1, 1, -1, 1]
H3 = 3 ** 0.5 / 2
THREE = [0, 1.5, 0, -0.75, 1.5 * H3, -0.75, -1.5 * H3]
RING = [[2, 0, 0, 0, 10, 0, 10, 20, 0, 0], [2, 20, 0, 0, 10, 0, -10, 0, 0, 0]]
STOPS = 'BRepOffsetAPI_MakePipeShell does not finish on such a closed path'
APART = 'BRepOffsetAPI_MakePipeShell leaves the ends of such a path apart'
SPECKS = 'where the many flat sides of two cylinders meet, OpenSCAD leaves specks as bodies of their own'
NO_TURN = 'BRepOffsetAPI_MakePipeShell cannot turn an outline evenly around a bent path'


def lines(points):
    return [[1, *a, *b] for a, b in zip(points, points[1:] + points[:1])]


CUBE = lines([[0, 0, 0], [0, 0, 20], [20, 0, 20], [20, 20, 20], [20, 20, 0], [0, 20, 0]])
KITE = lines([[0, 0, 0], [0, 0, 20], [20, 0, 20], [20, 20, 10]])
# Two halves of a curve that rises and falls, smooth where they meet
WAVE = [[3, 0, 0, 0, 0, 0, 16, 24, 10, 16, 24, 10, 0], [3, 24, 10, 0, 24, 10, -16, 0, 0, -16, 0, 0, 0]]
SADDLE = [[3, 0, 0, 0, 0, 0, 8, 4, 0, 14, 12, 0, 14], [3, 12, 0, 14, 20, 0, 14, 24, 8, 8, 24, 12, 0],
          [3, 24, 12, 0, 24, 16, -8, 20, 20, -12, 12, 20, -12], [3, 12, 20, -12, 4, 20, -12, 0, 0, -8, 0, 0, 0]]


def length(path):
    """Of curves of degree 3, after Simpson."""
    total, n = 0, 2000
    for row in path:
        a, b, c, d = [row[i:i + 3] for i in (1, 4, 7, 10)]
        for i in range(n + 1):
            t = i / n
            s = 1 - t
            rate = [3 * (s * s * (q - p) + 2 * s * t * (r - q) + t * t * (e - r)) for p, q, r, e in zip(a, b, c, d)]
            total += hypot(*rate) * (1 if i in (0, n) else 4 if i % 2 else 2) / 3 / n
    return total


def room(outline, twist):
    """The box around the edges of an outline that turns while it goes around a circle of 10 mm."""
    low, high = [1e9] * 3, [-1e9] * 3
    for a, b in zip(outline[1::2], outline[2::2]):
        for i in range(200000):
            t = 2 * pi * i / 200000
            w = twist * i / 200000 * pi / 180
            x, y = a * cos(w) - b * sin(w), a * sin(w) + b * cos(w)
            at = [10 - (10 - x) * cos(t), y, (10 - x) * sin(t)]
            low, high = [min(p, q) for p, q in zip(low, at)], [max(p, q) for p, q in zip(high, at)]
    return low + high


def ring(area):
    return lambda p: {'volume': area * 20 * pi}


def from_the_middle(p):
    """The same path from the middle of its first line on, so that every corner lies between two pieces."""
    a, b = p.path[0][1:4], p.path[0][4:]
    half = [(u + v) / 2 for u, v in zip(a, b)]
    way = [[1, *half, *b], *p.path[1:], [1, *a, *half]]
    return corners_by_hand(way, p.rings, [*half, 0, 0, 1, 1, 0, 0])


CASES = [
    sweep_case('ring_plain', 'A flat ring brings its outline back as it was.', RING, [SMALL], closed=True, formula=ring(4)),
    sweep_case('ring_three', 'A triangle that comes back turned by a third.', RING, [THREE], twist=120, shift=1 / 3, closed=True,
               no_occt=NO_TURN, formula=lambda p: {'volume': 1.5 ** 3 * H3 * 20 * pi, 'box': room(THREE, p.twist)},
               wider={'box': 6e-3}, wider_why='OpenSCAD measures the box on chords, and its facets miss the farthest points of a twisted wall'),
    sweep_case('ring_back', 'The other way round, by half a turn.', RING, [SMALL], twist=-180, shift=0.5, closed=True,
               no_occt=NO_TURN, formula=ring(4)),
    sweep_case('ring_hole', 'A square with a round hole, turned by a quarter.', RING, [[0, -2, -2, 2, -2, 2, 2, -2, 2], [1, 1, 0, 0]],
               twist=90, shift=0.25, closed=True, no_occt=NO_TURN, formula=ring(16 - pi), fn=(48, 96, 192)),
    sweep_case('ring_beside', 'A square tube beside the path that goes once around it.', RING, [[0, 2, -1, 4, -1, 4, 1, 2, 1]], twist=360,
               closed=True, no_occt=NO_TURN, formula=ring(4), scad_is=lambda m: {'volume': m.volume, 'area': m.area}),
    sweep_case('closed_flat_curve', 'A closed curve that leaves no plane.', [[3, 0, 0, 0, 0, 0, 16, 24, 0, 16, 24, 0, 0],
               [3, 24, 0, 0, 24, 0, -16, 0, 0, -16, 0, 0, 0]], [SMALL], closed=True,
               no_occt=STOPS, formula=lambda p: {'volume': 4 * length(p.path)}),
    sweep_case('closed_tilted', 'The same in a slanted plane.', WAVE, [SMALL], closed=True, no_occt=STOPS,
               formula=lambda p: {'volume': 4 * length(p.path)}),
    sweep_case('closed_saddle', 'A closed curve in space: the missing angle is spread along the way.', SADDLE, [SMALL], closed=True,
               settled=True, no_occt=APART),
    sweep_case('closed_kite', 'Four lines in space with corners that are cut.', KITE, [SMALL], closed=True, settled=True, mode=3, fn=(12, 24, 48),
               no_occt=APART),
    sweep_case('closed_cube', 'Six edges of a cube.', CUBE, [SMALL], closed=True, mode=1, flat=True, no_occt=APART,
               formula=lambda p: {'volume': 480, 'faces': 12, 'edges': 36}),
    sweep_case('closed_round', 'The same four lines with a round outline: nobody sees it turn.', KITE, [[1, 1, 0, 0]], closed=True,
               occt=from_the_middle, no_scad=SPECKS,
               formula=lambda p: {'volume': pi * sum(dist(r[1:4], r[4:]) for r in p.path), 'faces': 4}),
]
