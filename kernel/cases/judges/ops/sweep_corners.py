# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep on a path with corners: walls that meet, and corners rounded by the outline."""
from math import pi

from ops.sweeps.parts import corners_by_hand, sweep_case

SQUARE = [0, -2, -2, 2, -2, 2, 2, -2, 2]
UP = [1, 0, 0, 0, 0, 0, 20]
SIDE = [1, 0, 0, 20, 20, 0, 20]

D = 50 ** 0.5
ARC = [2, 0, 0, 20, D, 0, 30 - D, 10, 0, 30]        # leaves the end of UP along x and bends upwards
RACE = [0, -1, -1, 3, -1, 3, 1, -1, 1]



def boxes(p):
    return {'volume': 16 * 40, 'faces': 8, 'edges': 18}


CASES = [
    sweep_case('cut_square', 'A right angle between two lines: the walls end half way, front and back are one face.',
               [UP, SIDE], [SQUARE], mode=1, formula=boxes),
    sweep_case('cut_hole', 'A round pipe with a hole that lies beside the path, around a blunt corner.',
               [UP, [1, 0, 0, 20, 12, 0, 29]], [[1, 4, 0, 0], [1, 1.5, 1, 0.5]], mode=1),
    sweep_case('cut_three_ways', 'Two corners whose planes stand across each other.',
               [UP, SIDE, [1, 20, 0, 20, 20, 15, 22]], [[2, 4, 3, 1]], mode=1),
    sweep_case('cut_beside', 'An outline that does not touch the path: the inner wall gets shorter by twice the offset.',
               [UP, SIDE], [[0, 3, -1, 5, -1, 5, 1, 3, 1]], mode=1, formula=lambda p: {'volume': 4 * (40 - 2 * 4)}),
    sweep_case('cut_frame', 'A closed path with four corners, as a frame.',
               [[1, 0, 0, 0, 0, 0, 20], [1, 0, 0, 20, 30, 0, 20], [1, 30, 0, 20, 30, 0, 0], [1, 30, 0, 0, 0, 0, 0]],
               [[0, -2, -2, 2, -2, 2, 2, -2, 2]], mode=1, closed=True, formula=lambda p: {'volume': 16 * 100}),
    sweep_case('cut_sharp', 'A corner of 150 degrees: the tip is almost four times as long as the outline is wide.',
               [UP, [1, 0, 0, 20, 10, 0, 20 - 300 ** 0.5]], [[0, -1, -1, 1, -1, 1, 1, -1, 1]], mode=1,
               formula=lambda p: {'volume': 4 * 40}),
    sweep_case('cut_hair', 'A corner of a single degree on a long path.',
               [[1, 0, 0, 0, 0, 0, 200], [1, 0, 0, 200, 3.5, 0, 400]], [[2, 4, 4, 1]], mode=1),
    sweep_case('cut_far', 'The same right angle ten kilometres away.',
               [[1, 1e4, -1e4, 5e3, 1e4, -1e4, 5020], [1, 1e4, -1e4, 5020, 10020, -1e4, 5020]], [SQUARE],
               place=[1e4, -1e4, 5e3, 0, 0, 1, 1, 0, 0], mode=1, formula=boxes),
    sweep_case('cut_slanted', 'The outline does not stand across the path but keeps its slant to it.',
               [[1, 0, 0, 0, 5, 0, 20], [1, 5, 0, 20, 25, 0, 30]], [[2, 4, 4, 1]], mode=1),
    sweep_case('arc_square', 'A line and an arc that leaves it sideways: the walls go on straight until they meet.',
               [UP, ARC], [SQUARE], mode=2,
               occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('arc_offset', 'The same with an outline that reaches further to one side of the path.', [UP, ARC],
               [RACE], mode=2,
               occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('arc_hole', 'The same with a hole.', [UP, ARC], [SQUARE, [0, -1, -1, 1, -1, 1, 1, -1, 1]], mode=2,
               occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('arc_arc', 'Two arcs with a corner between them.',
               [[2, 0, 0, 0, 10 - D, 0, D, 10, 0, 10], [2, 10, 0, 10, 20 - D, 0, 10 + D, 20, 0, 20]],
               [SQUARE], mode=2, occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('curve_square', 'A line and a curve of degree 3 that leaves it with a corner, in one plane.',
               [UP, [3, 0, 0, 20, 6, 0, 24, 12, 0, 24, 20, 0, 34]], [SQUARE], mode=2,
               occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('arc_round_outline', 'A round outline in the corner between a line and an arc.', [UP, ARC], [[1, 2, 0, 0]],
               mode=2, occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('arc_out_of_plane', 'An arc that leaves the line sideways and bends out of the plane of the corner.',
               [UP, [2, 0, 0, 20, D, 10 - D, 20, 10, 10, 20]], [[0, 0, -1.4, 1.4, 0, 0, 1.4, -1.4, 0]], mode=2,
               occt=lambda p: corners_by_hand(p.path, p.rings)),
    sweep_case('round_square', 'The outer half of the outline turns around the corner of the path.', [UP, SIDE],
               [SQUARE], corners='round', mode=2, formula=lambda p: {'volume': 16 * 40 - 16 + 4 * pi}),
    sweep_case('round_pipe', 'A pipe with an elbow: the outer side of the corner is a piece of a ball.', [UP, SIDE],
               [[1, 2, 0, 0]], corners='round', mode=2),
    sweep_case('round_hollow', 'A square tube around a rounded corner.', [UP, [1, 0, 0, 20, 12, 0, 29]],
               [SQUARE, [0, -1, -1, 1, -1, 1, 1, -1, 1]], corners='round', mode=2),
    sweep_case('round_two', 'Two rounded corners whose planes stand across each other.',
               [UP, SIDE, [1, 20, 0, 20, 20, 15, 20]], [SQUARE], corners='round', mode=2, fn=(12, 24, 48)),
    sweep_case('round_offset', 'An outline of which one third lies on the outer side.', [UP, SIDE], [RACE],
               corners='round', mode=2, fn=(8, 16, 32)),
    sweep_case('round_frame', 'A closed path with four rounded corners.',
               [[1, 0, 0, 0, 0, 0, 20], [1, 0, 0, 20, 30, 0, 20], [1, 30, 0, 20, 30, 0, 0], [1, 30, 0, 0, 0, 0, 0]],
               [SQUARE], corners='round', mode=2, closed=True,
               formula=lambda p: {'volume': 16 * 100 + 4 * (4 * pi - 16)}),
    sweep_case('round_arc', 'A rounded corner between a line and an arc.', [UP, ARC], [SQUARE], corners='round', mode=2),
    sweep_case('round_blunt', 'A rounded corner of thirty degrees.', [UP, [1, 0, 0, 20, 10, 0, 20 + 300 ** 0.5]], [SQUARE],
               corners='round', mode=2, fn=(4, 8, 16)),
    sweep_case('round_sharp', 'A rounded corner of 120 degrees.', [UP, [1, 0, 0, 20, 300 ** 0.5, 0, 10]], [SQUARE],
               corners='round', mode=2, fn=(12, 24, 48)),
    sweep_case('round_far', 'A small elbow a kilometre away.',
               [[1, 1000, 0, 0, 1000, 0, 2], [1, 1000, 0, 2, 1000, 3, 2]],
               [[0, -0.2, -0.2, 0.2, -0.2, 0.2, 0.2, -0.2, 0.2]], place=[1000, 0, 0, 0, 0, 1, 1, 0, 0], corners='round',
               mode=2),
]
