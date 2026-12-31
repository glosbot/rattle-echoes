# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Threads that are data, open: a case on which the kernel and the judges do not agree.

The grooves of a taper pipe thread end 0.0005 mm away from the published shape. `examples/made/faults/thread.md` says why.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers_thread import TAPER, data  # noqa: E402

CASES = [data('r_half', 'The taper pipe thread R 1/2: wall and grooves grow along the axis.', TAPER)]
