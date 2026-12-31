# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""IGES files that our kernel wrote, read by OpenCascade; OpenSCAD and the formulas know nothing of the files."""
from ops.iges_help import cases
from ops.iges_read import CHOSEN

# The edge that two boxes share is written for each: `io` keeps bodies apart. OpenCascade reads it, and calls two edges at one place
# a crossing
CASES = cases([one for one in CHOSEN if one[0] != "touching"], 'ours')
