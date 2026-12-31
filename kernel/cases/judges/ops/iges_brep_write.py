# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""BREP files that our kernel wrote, read by OpenCascade; OpenSCAD and the formulas know nothing of the files."""
from ops.iges_help import SHAPES, cases

# The edge that two boxes share is written for each: see `iges_write`
CASES = cases([(name, 'brep') for name in SHAPES if name != 'touching'], 'ours')
