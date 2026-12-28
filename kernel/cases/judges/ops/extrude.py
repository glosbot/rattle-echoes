# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: an outline pushed along a line, to a solid or a sheet."""
from judge import Case
from occt import extrude, join, line, polygon

CASES = [
    Case('angle', 'An outline with an inner corner.',
         dict(outline=[[0, 0], [30, 0], [30, 6], [8, 6], [8, 25], [0, 25]], height=12),
         occt=lambda p: extrude(polygon(p.outline), p.height),
         scad='linear_extrude(height) polygon(outline);',
         formula=lambda p: {'volume': (30 * 6 + 8 * 19) * 12, 'faces': 8, 'edges': 18}),
    # A sheet has no volume, and OpenSCAD knows only volumes: a plate of 1 mm has as many mm3 as the sheet has mm2.
    Case('bent_sheet', 'An open outline of two lines gives a sheet: two faces, no volume and free borders.',
         dict(outline=[[0, 0], [20, 0], [32, 16]], height=9),
         occt=lambda p: join(*(extrude(line(a, b), p.height) for a, b in zip(p.outline, p.outline[1:]))),
         scad='''cube([20, 1, height]);
                 translate([40, 0, 0]) rotate([0, 0, 90]) cube([20, 1, height]);''',
         scad_is=lambda m: {'area': m.volume},
         formula=lambda p: {'area': (20 + 20) * 9, 'faces': 2, 'edges': 7}),
]
