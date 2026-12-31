# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""BREP files that OpenCascade wrote, read by our kernel; the judges build the same shape themselves."""
from ops.iges_help import SHAPES, cases

CASES = cases([(name, 'brep') for name in SHAPES], 'occt')
