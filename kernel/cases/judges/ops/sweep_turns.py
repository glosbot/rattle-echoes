# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep on a path with corners with an outline that turns, grows or leans outwards."""
from math import atan, degrees, pi

from ops.sweeps.parts import corners_by_hand, grown_by_hand, sweep_case, twisted_by_hand

SQUARE = [0, -2, -2, 2, -2, 2, 2, -2, 2]
SMALL = [0, -1, -1, 1, -1, 1, 1, -1, 1]
UP = [1, 0, 0, 0, 0, 0, 20]
SIDE = [1, 0, 0, 20, 20, 0, 20]
D = 50 ** 0.5
LEAN = degrees(atan(1 / 16))
ARC = [2, 0, 0, 20, D, 0, 30 - D, 10, 0, 30]
SCREW = 'BRepOffsetAPI_MakePipeShell cannot turn an outline evenly around its path; its body is another one'
LAW = 'BRepOffsetAPI_MakePipeShell with a law for the size gives no valid body on a path with corners'

SPECKS = 'facets that lie on each other in three bodies leave specks when OpenSCAD joins them'


def hand(p):
    return grown_by_hand(p.path, p.rings, p.scale, p.place)


def turning(p):
    return twisted_by_hand(p.path, p.rings, p.twist)


# Before OpenSCAD counts, it moves every corner to a multiple of 1/1048576 mm, and a wall whose corners were not there falls
# into several faces. So the lengths and sizes of the flat bodies here are such that the drawn corners are there already.
CASES = [
    sweep_case('grow_square', 'A pyramid around a right angle: the walls meet along a slanted line.', [UP, SIDE],
               [SMALL], scale=2.0, mode=2, occt=hand),
    sweep_case('grow_round', 'A cone around a blunt corner.', [[1, 0, 0, 0, 0, 0, 40], [1, 0, 0, 40, 24, 0, 58]],
               [[1, 3, 0, 0]], scale=1.8, mode=2, no_scad=SPECKS, occt=hand),
    sweep_case('shrink_square', 'The outline gets smaller on the way.', [UP, SIDE], [SQUARE], scale=0.25, mode=2, occt=hand),
    sweep_case('grow_hollow', 'A square tube that grows around a corner.', [UP, SIDE], [SQUARE, SMALL], scale=1.625, mode=2,
               occt=hand),
    sweep_case('grow_two', 'Two corners whose planes stand across each other.', [UP, SIDE, [1, 20, 0, 20, 20, 24, 20]],
               [SMALL], scale=2.5, mode=2, fn=(12, 24, 48), occt=hand),
    sweep_case('grow_beside', 'The first one a hundred millimetres beside the origin.',
               [[1, 100, 0, 0, 100, 0, 20], [1, 100, 0, 20, 120, 0, 20]], [SMALL], scale=2.0, mode=2, flat=True,
               place=[100, 0, 0, 0, 0, 1, 1, 0, 0], occt=hand),
    sweep_case('grow_hair', 'The outline grows by 1/1024 only.', [UP, SIDE], [SQUARE], scale=1 + 1 / 1024, mode=2, occt=hand),
    sweep_case('grow_arc', 'A corner between a line and an arc.', [UP, ARC], [SMALL], scale=1.6, mode=2, no_occt=LAW),
    sweep_case('grow_carried', 'An outline that keeps its direction needs no corner.',
               [UP, [1, 0, 0, 20, 4, 8, 28]], [SQUARE], scale=0.5, stand='kept', mode=0, flat=True,
               no_occt=LAW),
    sweep_case('turn_square', 'Almost a quarter turn on the way around a corner.', [UP, SIDE], [SQUARE], twist=80, mode=3, reach=8,
               occt=turning, formula=lambda p: {'volume': 16 * 40}),
    sweep_case('turn_back', 'The other way round, by more than one turn.', [UP, SIDE],
               [[0, -1, -0.6, 1.2, -1, 0.8, 1, -1, 0.7]], twist=-430, mode=3, reach=4, occt=turning),
    sweep_case('turn_hole', 'An outline with a hole beside the path, which turns around the path.', [UP, SIDE],
               [[0, -2, -3, 2, -3, 2, 3, -2, 3], [0, 0, 1, 1, 1, 0, 2]], twist=140, mode=3, reach=8, occt=turning),
    sweep_case('turn_round', 'A round outline shows no turn: the result is the one without it.', [UP, SIDE],
               [[1, 2, 0, 0]], twist=120, mode=3, reach=8, formula=lambda p: {'volume': 4 * pi * 40},
               occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('turn_and_grow', 'Both together, around a blunt corner.', [UP, [1, 0, 0, 20, 12, 0, 29]], [SMALL],
               twist=60, scale=1.5, mode=3, reach=8, no_occt=SCREW),
    sweep_case('lean_square', 'Walls that lean outwards by 1/16 of the way, around a corner.', [UP, SIDE], [SMALL], taper=LEAN,
               mode=2, no_occt='BRepOffsetAPI_MakePipeShell has no taper'),
    sweep_case('lean_rounded', 'An outline with round corners that gets smaller by a taper.', [UP, SIDE], [[2, 6, 4, 1.5]],
               taper=-1, mode=2, no_occt='BRepOffsetAPI_MakePipeShell has no taper'),
    sweep_case('round_grow', 'A rounded corner of a cone: a piece of a ball between two cones.', [UP, SIDE],
               [[1, 1.5, 0, 0]], scale=1.8, corners='round', no_scad=SPECKS,
               occt=lambda p: grown_by_hand(p.path, p.rings, p.scale, rounded=True)),
    sweep_case('round_turn', 'A rounded corner of an outline that turns.', [UP, SIDE], [SQUARE], twist=90, corners='round',
               mode=3, reach=8, no_occt=SCREW),
]
