# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Reads the SVG files that the kernel writes, `tests/data/outlines/own_*.svg`, with svgelements 1.9.6, and compares the
length of all paths with that of the file by hand: `pip install svgelements`, `python check_outlines.py`."""
import glob
import os

from svgelements import SVG, Path, Shape

FILES = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'tests', 'data', 'outlines')


def length(path):
    # 96 units are an inch
    return sum(abs(Path(e)).length(error=1e-9) for e in SVG.parse(path).elements() if isinstance(e, Shape)) * 25.4 / 96


wrong = 0
for path in sorted(glob.glob(os.path.join(FILES, 'own_*.svg'))):
    ours, wanted = length(path), length(path.replace('own_', ''))
    good = abs(ours - wanted) < 1e-6 * wanted
    wrong += not good
    print('%-20s %s %.8f of %.8f mm' % (os.path.basename(path), 'EQUAL  ' if good else 'DIFFERS', ours, wanted))
raise SystemExit(1 if wrong else 0)
