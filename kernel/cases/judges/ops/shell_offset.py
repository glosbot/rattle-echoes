# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Offset: faces of a solid as a sheet, moved along their normals.

`kind` names the solid as in shell.py, `faces` holds a place on each face, `by` is how far they move out of the solid.
A free border goes along the normals of its face.
"""
from math import pi, radians

import numpy as np

from judge import Case
from occt import extrude, frame, join, line, moved, polygon, revolve
from ops.shell import SIZE, bow, bow_beside
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.gp import gp_Circ

# A sheet has no volume. A plate with half a millimetre on each side of it has as many mm3 as the sheet has mm2: for
# flat and round faces, and for a curve and those beside it.
AREA = dict(scad_is=lambda m: {'area': m.volume})


WAVE = [[0, 24], [12, 29], [26, 21], [40, 26]]
AT = '(1-t)*(1-t)*(1-t) * bow[0] + 3*(1-t)*(1-t)*t * bow[1] + 3*(1-t)*t*t * bow[2] + t*t*t * bow[3]'
WAY = '(1-t)*(1-t) * (bow[1]-bow[0]) + 2*(1-t)*t * (bow[2]-bow[1]) + t*t * (bow[3]-bow[2])'
BESIDE = 'function at(t, d) = let(p = %s, w = %s) p + d * [-w[1], w[0]] / norm(w);\n' % (AT, WAY)


def arc(r, centre, start, end, up=(0, 0, 1), along=(1, 0, 0)):
    """A part of a circle; angles in degrees from `along`."""
    circle = gp_Circ(frame(centre, up, along), float(r))
    return BRepBuilderAPI_MakeEdge(circle, radians(start), radians(end)).Edge()


def long(bow, t):
    """The length of the curve beside a bow."""
    places = bow_beside(bow, t)
    return float(np.linalg.norm(np.diff(places, axis=0), axis=1).sum())


def slanted(p):
    """The side of the cone in the plane y = 0, moved."""
    way = np.array([p.h, p.r - p.top], float)
    (a, b), (c, d) = (np.array([[p.r, 0], [p.top, p.h]]) + p.by * way / np.linalg.norm(way)).tolist()
    return line([a, 0, b], [c, 0, d])


def three(p):
    """The top, the right side and the front of a block."""
    (x, y, z), d = p.size, p.by
    low, high = [-x / 2, -y / 2 - d, 0], [x / 2 + d, y / 2, z + d]
    (a, b, c), (e, f, g) = low, high
    top = polygon([[a, b, g], [e, b, g], [e, f, g], [a, f, g]])
    side = polygon([[e, b, c], [e, f, c], [e, f, g], [e, b, g]])
    front = polygon([[a, b, c], [e, b, c], [e, b, g], [a, b, g]])
    return join(top, side, front)


def corner(p):
    """The top, the right side and the rounding between them."""
    (x, y, z), d, r = p.size, p.by, p.r
    right, top, round_ = x / 2 + d, z + d, r + d
    sides = [line([right, 0, 0], [right, 0, z - r]), arc(round_, [x / 2 - r, 0, z - r], 0, 90, (0, -1, 0)),
             line([x / 2 - r, 0, top], [-x / 2, 0, top])]
    return moved(join(*(extrude(side, [0, y, 0]) for side in sides)), (0, -y / 2, 0))


CASES = [
    Case('top', 'One flat face, moved outwards as it is.', dict(kind='box', size=SIZE, faces=[[0, 0, 20]], by=3),
         occt=lambda p: polygon([[-20, -15, 23], [20, -15, 23], [20, 15, 23], [-20, 15, 23]]),
         scad='translate([-size[0] / 2, -size[1] / 2, size[2] + by]) cube([size[0], size[1], 1]);',
         formula=lambda p: {'area': 1200, 'faces': 1, 'edges': 4}, **AREA),
    Case('corner_outwards', 'Three flat faces around a corner, moved outwards: they go on until they meet again.',
         dict(kind='box', size=SIZE, faces=[[0, 0, 20], [20, 0, 10], [0, -15, 10]], by=4), occt=three,
         scad='x = size[0] + by; y = size[1] + by; z = size[2] + by; cube([x, y, 1]); '
              'translate([0, 0, 2]) cube([y, z, 1]); translate([0, 0, 4]) cube([x, z, 1]);',
         formula=lambda p: {'area': 44 * 34 + 34 * 24 + 44 * 24, 'faces': 3, 'edges': 9}, **AREA),
    Case('corner_inwards', 'The same faces moved into the solid: they end where they meet.',
         dict(kind='box', size=SIZE, faces=[[0, 0, 20], [20, 0, 10], [0, -15, 10]], by=-4), occt=three,
         scad='x = size[0] + by; y = size[1] + by; z = size[2] + by; cube([x, y, 1]); '
              'translate([0, 0, 2]) cube([y, z, 1]); translate([0, 0, 4]) cube([x, z, 1]);',
         formula=lambda p: {'area': 36 * 26 + 26 * 16 + 36 * 16, 'faces': 3, 'edges': 9}, **AREA),
    Case('rounded_edge', 'A flat face, a rounding and another flat face, moved together.',
         dict(kind='round_edge', size=SIZE, r=6, faces=[[0, 0, 20], [20, 0, 5], [18.242640687119284, 0, 18.242640687119284]], by=5), occt=corner,
         scad='rotate([90, 0, 0]) linear_extrude(size[1]) { x = size[0] - r; z = size[2] - r; square([x, 1]); '
              'translate([0, 2]) square([z, 1]); translate([0, 20]) intersection() { difference() '
              '{ circle(r + by + 0.5); circle(r + by - 0.5); } square(100); } }',
         formula=lambda p: {'area': (34 + 14 + pi / 2 * 11) * 30, 'faces': 3}, **AREA),
    Case('cylinder', 'The side of a cylinder, moved inwards: a smaller one.',
         dict(kind='cylinder', r=10, h=20, faces=[[10, 0, 10]], by=-3),
         occt=lambda p: extrude(arc(p.r + p.by, [0, 0, 0], 0, 360), p.h),
         scad='linear_extrude(h) difference() { circle(r + by + 0.5); circle(r + by - 0.5); }',
         formula=lambda p: {'area': 2 * pi * 7 * 20, 'faces': 1, 'edges': 2}, **AREA),
    Case('cone', 'The side of a cone: its borders move square to it, up on one side and down on the other.',
         dict(kind='cone', r=6, top=14, h=24, faces=[[10, 0, 12]], by=2), occt=lambda p: revolve(slanted(p)),
         # Between two turned lines half a millimetre beside each other lie as many mm3 as the middle one has mm2
         scad='w = [h, r - top] / norm([h, r - top]); a = [r, 0] + by * w; b = [top, h] + by * w; '
              'rotate_extrude() polygon([a - w / 2, b - w / 2, b + w / 2, a + w / 2]);',
         formula=lambda p: {'faces': 1, 'edges': 2}, **AREA),
    Case('ball', 'Half a ball becomes half a larger one.', dict(kind='bowl', r=12, faces=[[0, 0, -12]], by=3),
         occt=lambda p: revolve(arc(p.r + p.by, [0, 0, 0], 270, 360, (0, -1, 0))),
         no_scad='its facets around a ball give no thickness that stands for an area',
         formula=lambda p: {'area': 2 * pi * 15 ** 2, 'faces': 1, 'edges': 1}),
    Case('wave_outwards', 'A side that hangs in a bow, moved outwards.',
         dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], by=3), occt=lambda p: extrude(bow(p.bow, p.by), p.h),
         scad=BESIDE + 'linear_extrude(h) polygon(concat([for (i = [0 : $fn]) at(i / $fn, by + 0.5)], '
                       '[for (i = [$fn : -1 : 0]) at(i / $fn, by - 0.5)]));',
         formula=lambda p: {'area': long(p.bow, 3) * 20, 'faces': 1, 'edges': 4}, **AREA),
    Case('wave_inwards', 'A side that hangs in a bow, moved into the solid.',
         dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], by=-2), occt=lambda p: extrude(bow(p.bow, p.by), p.h),
         scad=BESIDE + 'linear_extrude(h) polygon(concat([for (i = [0 : $fn]) at(i / $fn, by + 0.5)], '
                       '[for (i = [$fn : -1 : 0]) at(i / $fn, by - 0.5)]));',
         formula=lambda p: {'area': long(p.bow, -2) * 20, 'faces': 1, 'edges': 4}, **AREA),
]
