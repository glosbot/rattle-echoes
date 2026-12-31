# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Patterns of features, open: bodies that touch themselves in a line.

The judges have one edge where the walls touch, and it divides a round or flat face through which it runs. The kernel
counts that line once for each wall and leaves such a face whole. Volume, area, moments and points are equal.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from patterns_features import TOUCH, block, case, hole, pi, pocket, row, sqrt, volume_is, CUT, JOIN  # noqa: E402

CASES = [
    case('touching_holes', 'Two round holes that touch in a line.', [block([40, 20, 6], [0, 0, 0])],
         [hole(12, 10, 4, -1, 7)], 'row', row((1, 0, 0), 2, 8),
         formula=volume_is(4800 - 2 * pi * 16 * 6, faces=8, edges=17), no_scad=TOUCH),
    case('touching_square_holes', 'Square holes that share one upright edge.', [block([40, 30, 6], [0, 0, 0])],
         [pocket(8, 6, 7, 7, -1, 7)], 'row', row((1, 1, 0), 2, sqrt(98)), formula=volume_is(7200 - 2 * 49 * 6, faces=14, edges=35)),
    case('touching_bosses', 'Two round bosses that touch in a line.', [block([40, 20, 6], [0, 0, 0])],
         [hole(12, 10, 4, 6, 10, JOIN)], 'row', row((1, 0, 0), 2, 8),
         formula=volume_is(4800 + 2 * pi * 16 * 4, bodies=1, faces=10, edges=17),
         no_scad=TOUCH),
    case('hole_touches_border', 'The last hole touches the side of the plate in a line.',
         [block([40, 20, 6], [0, 0, 0])], [hole(12, 10, 4, -1, 7)], 'row', row((1, 0, 0), 2, 24),
         formula=volume_is(4800 - 2 * pi * 16 * 6, bodies=1, faces=9, edges=19), no_scad=TOUCH),
]
