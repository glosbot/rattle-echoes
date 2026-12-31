# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""IGES files that OpenCascade wrote, read by our kernel; the judges build the same shape themselves."""
from ops.iges_help import cases

#: Shape and way of the files
CHOSEN = [(name, 'solids') for name in ('box', 'bar', 'cone', 'tip', 'ball', 'ring', 'plate', 'crossed', 'bead', 'hollow', 'sector',
                                        'vase', 'wave', 'oval', 'hopper', 'touching', 'places', 'sheet', 'rounded')]
CHOSEN += [(name, 'faces') for name in ('box', 'tip', 'ball', 'ring', 'plate', 'crossed', 'bead', 'hollow', 'sector', 'vase', 'wave',
                                        'oval', 'hopper', 'far', 'tiny', 'mirror', 'sheet')]
CHOSEN += [('plate', 'inch'), ('crossed', 'inch_faces')]
CASES = cases(CHOSEN, 'occt')
