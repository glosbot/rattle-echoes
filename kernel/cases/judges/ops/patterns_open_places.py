# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Patterns, open: cases on which the kernel and the judges do not agree.

Two solids of one result touch along a part of one line. The judges cut that line where the other solid begins and count
three edges; the kernel leaves each solid its own whole edge and counts two. Everything else is equal.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from patterns_places import frames_case  # noqa: E402

CASES = [
    frames_case('overlapping_frames', 'Two frames at the same place with another turn: the copies cross.',
                [[0, 0, 0, 0, 0, 60], [0, 0, 0.75, 0, 0, 180]], [0, 0, 0, 0, 0, 0], apart=False),
]
