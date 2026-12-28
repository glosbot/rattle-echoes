# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Mirror, open: a body and its image that meet in one edge.

The judges count the edge in which the two solids meet once, the kernel counts it once for each solid. Everything else is
equal.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from patterns_mirror import case, poly_area, prism  # noqa: E402

CASES = [
    case('joined_edge_touch', 'Body and image meet in one edge only and have no room in common.',
         [prism([[0, 0], [8, -3], [6, 5]], 0, 4)], [0, 0, 0], [1, 0, 0], 'joined',
         lambda p: {'volume': 2 * 4 * poly_area([[0, 0], [8, -3], [6, 5]])}),
]
