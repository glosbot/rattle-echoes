# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Thicken: a sheet becomes a solid.

`kind` and `faces` say which faces of a solid the sheet is, as in shell_offset.py. `by` is the thickness on the side of
the normals, below 0 on the other side; `both` puts all of it on each side. The rims stand square to the sheet.
"""
from math import pi

import numpy as np

from judge import Case
from occt import box, common, cut, cylinder, done, extrude, join, line, polygon
from ops.shell import SIZE, area, bow, bow_beside, ends
from ops.shell_offset import AT, BESIDE, WAVE
from OCP.BRepLib import BRepLib
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeThickSolid
from OCP.TopoDS import TopoDS


def pipe(p):
    low, high = (p.r - p.by, p.r + p.by) if p.both else sorted([p.r, p.r + p.by])
    return cut(cylinder(high, p.h), cylinder(low, p.h))


def wave(p):
    """OpenCascade's own way from a sheet to a solid; for a thickness on both sides two of them, joined."""
    def one(by):
        maker = BRepOffsetAPI_MakeThickSolid()
        maker.MakeThickSolidBySimple(extrude(bow(p.bow), p.h), float(by))
        solid = TopoDS.Solid_s(done(maker, 'thicken'))
        # It can come inside out
        BRepLib.OrientClosedSolid_s(solid)
        return solid
    return join(one(p.by), one(-p.by)) if p.both else one(p.by)


def frame_of(p):
    """The four sides of a block."""
    x, y, z = p.size
    grown = lambda d: box([x + 2 * d, y + 2 * d, z], (-x / 2 - d, -y / 2 - d, 0))
    low, high = sorted([0, p.by])
    return cut(grown(high), grown(low))


AT_LEAF = 'function at(t) = %s;\n' % AT + 'module flat() polygon(concat([for (i = [0 : $fn]) at(i / $fn)], ' \
    '[for (i = [$fn - 1 : -1 : 1]) let(p = at(i / $fn)) [p[0], -p[1]]]));\n'
BAND = BESIDE + 'low = both ? -by : min(by, 0); high = both ? by : max(by, 0); ' \
    'linear_extrude(h) polygon(concat([for (i = [0 : $fn]) at(i / $fn, high)], [for (i = [$fn : -1 : 0]) at(i / $fn, low)]));'
PIPE = 'linear_extrude(h) difference() { circle(both ? r + by : r + max(by, 0)); circle(both ? r - by : r + min(by, 0)); }'
FRAME = 'module grown(d) translate([-size[0] / 2 - d, -size[1] / 2 - d]) square([size[0] + 2 * d, size[1] + 2 * d]);\n' \
        'linear_extrude(size[2]) difference() { grown(max(by, 0)); grown(min(by, 0)); }'
SIDES = [[20, 0, 10], [0, 15, 10], [-20, 0, 10], [0, -15, 10]]


def band(p, low, high):
    """The area between two curves beside the bow."""
    border = np.concatenate([bow_beside(p.bow, low), bow_beside(p.bow, high)[::-1]])
    x, y = border[:, 0], border[:, 1]
    return abs(float((x * np.roll(y, -1) - np.roll(x, -1) * y).sum())) / 2


def steps(p):
    """The outline of a wall behind the way (0, 0), (x, 0), (x, y), (end, y), `by` thick on its left."""
    (x, y, end), d = p.way, p.by
    return [[0, 0], [x, 0], [x, y], [end, y], [end, y + d], [x - d, y + d], [x - d, d], [0, d]]


def mirrored_bow(points):
    return [[x, -y] for x, y in points]


def leaf(p):
    """The leaf between a bow and its mirror image, minus the smaller one between the curves beside them."""
    def inner(points, beside, far):
        side = bow(points, beside)
        a, b = ends(side)
        return extrude(area([side, line(b, [b[0], far]), line([b[0], far], [a[0], far]), line([a[0], far], a)]), p.h)
    whole = extrude(area([bow(p.bow), bow(mirrored_bow(p.bow)[::-1])]), p.h)
    return cut(whole, common(inner(p.bow, -p.by, 50), inner(mirrored_bow(p.bow), p.by, -50)))


def leaf_area(p):
    def half(t):
        places = bow_beside(mirrored_bow(p.bow), t)
        x = np.linspace(0, p.bow[-1][0], 400001)
        y = np.maximum(np.interp(x, places[:, 0], places[:, 1], left=0, right=0), 0)
        return float(((y[1:] + y[:-1]) / 2 * np.diff(x)).sum())
    return 2 * (half(0) - half(p.by))


# Summed over a million places of the border `wave_both_sides` has the moments 113066.38, 545628.34 and 442843.14 mm5.
# OpenSCAD says the same; OpenCascade says 545622.18 for the second one, 0.0011 % less.
ROUGH = dict(wider={'inertia': 5e-5},
             wider_why='OpenCascade adds up the moments of a bowed face too roughly: 545622.2, by its border 545628.3')

CASES = [
    Case('plate', 'A flat face with its thickness on one side.', dict(kind='box', size=SIZE, faces=[[0, 0, 20]], by=3, both=0),
         occt=lambda p: box([40, 30, 3], (-20, -15, 20)),
         scad='translate([-size[0] / 2, -size[1] / 2, size[2]]) cube([size[0], size[1], by]);',
         formula=lambda p: {'volume': 3600, 'faces': 6, 'edges': 12}),
    Case('plate_both_sides', 'The whole thickness on each side.', dict(kind='box', size=SIZE, faces=[[0, 0, 20]], by=3, both=1),
         occt=lambda p: box([40, 30, 6], (-20, -15, 17)),
         scad='translate([-size[0] / 2, -size[1] / 2, size[2] - by]) cube([size[0], size[1], 2 * by]);',
         formula=lambda p: {'volume': 7200, 'faces': 6, 'edges': 12}),
    Case('pipe', 'The side of a cylinder becomes a pipe, thick outwards.',
         dict(kind='cylinder', r=10, h=20, faces=[[10, 0, 10]], by=2, both=0), occt=pipe, scad=PIPE,
         formula=lambda p: {'volume': pi * (144 - 100) * 20, 'faces': 4, 'edges': 4}),
    Case('pipe_inwards', 'The same, thick inwards.',
         dict(kind='cylinder', r=10, h=20, faces=[[10, 0, 10]], by=-2, both=0), occt=pipe, scad=PIPE,
         formula=lambda p: {'volume': pi * (100 - 64) * 20, 'faces': 4, 'edges': 4}),
    Case('pipe_both_sides', 'The same, the whole thickness on each side.',
         dict(kind='cylinder', r=10, h=20, faces=[[10, 0, 10]], by=2, both=1), occt=pipe, scad=PIPE,
         formula=lambda p: {'volume': pi * (144 - 64) * 20, 'faces': 4, 'edges': 4}),
    Case('wave', 'A sheet that hangs in a bow becomes a bent plate.',
         dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], by=2, both=0), occt=wave, scad=BAND,
         formula=lambda p: {'volume': band(p, 0, 2) * 20, 'faces': 6, 'edges': 12}, **ROUGH),
    Case('wave_both_sides', 'The same, the whole thickness on each side.',
         dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], by=2, both=1), occt=wave, scad=BAND,
         formula=lambda p: {'volume': band(p, -2, 2) * 20, 'faces': 6, 'edges': 12}, **ROUGH),
    Case('closed_ring', 'Four flat faces in a ring with sharp folds, thick outwards: the folds stay sharp.',
         dict(kind='box', size=SIZE, faces=SIDES, by=2, both=0), occt=frame_of, scad=FRAME,
         formula=lambda p: {'volume': (44 * 34 - 40 * 30) * 20, 'faces': 10, 'edges': 24}),
    Case('closed_ring_inwards', 'The same, thick inwards.',
         dict(kind='box', size=SIZE, faces=SIDES, by=-2, both=0), occt=frame_of, scad=FRAME,
         formula=lambda p: {'volume': (40 * 30 - 36 * 26) * 20, 'faces': 10, 'edges': 24}),
    Case('open_folds', 'Three walls in a row that turn to one side and to the other.',
         dict(kind='steps', way=[20, 15, 45], h=12, by=3, both=0, faces=[[10, 0, 6], [20, 7, 6], [30, 15, 6]]),
         occt=lambda p: extrude(polygon(steps(p)), p.h),
         scad='x = way[0]; y = way[1]; e = way[2]; linear_extrude(h) polygon([[0, 0], [x, 0], [x, y], [e, y], '
              '[e, y + by], [x - by, y + by], [x - by, by], [0, by]]);',
         formula=lambda p: {'volume': (17 * 3 + 3 * 18 + 25 * 3) * 12, 'faces': 10, 'edges': 24}),
    Case('bows_with_folds', 'Two sides that hang in bows and meet at two sharp folds: a closed ring, thick inwards.',
         dict(kind='leaf', bow=[[0, 0], [12, -9], [28, -9], [40, 0]], h=12, by=-2, both=0,
              faces=[[20, -6.75, 6], [20, 6.75, 6]]),
         occt=leaf, scad=AT_LEAF + 'linear_extrude(h) difference() { flat(); offset(delta = by) flat(); }',
         formula=lambda p: {'volume': leaf_area(p) * 12, 'faces': 6, 'edges': 12}, fn=(96, 192, 384)),
]
