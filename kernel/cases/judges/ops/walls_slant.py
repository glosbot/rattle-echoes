# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Offset of a sheet whose free borders come to a sharp fold at a slant.

Every face moves along its normals by `by` and keeps its own moved border; it ends on the line in which the two moved
faces cross. The fold is common to both faces as far as both reach, beyond that the longer face keeps a piece of free
border on the fold line. `corners` and `sides` give a sheet of flat faces (corner numbers, counter-clockwise seen from
the side of the normal). kind='pipe' is a quarter cylinder of radius r around the y axis with the flat face x = 0,
0 <= z <= r, both as long as `wide`; the cylinder begins in the plane y = x * cot(slant).
"""
from math import asin, cos, pi, radians, sin, sqrt, tan

import numpy as np

from judge import Case
from occt import common, extrude, frame, join, moved, polygon
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
from OCP.gp import gp_Circ, gp_Vec

# A plate of 1 mm on each face has as many mm3 as the face has mm2; the plates lie apart from each other.
AREA = dict(scad_is=lambda m: {'area': m.volume})


def rule(p):
    """Every face moved, its corners on the fold drawn along their free border to the other moved plane."""
    spots = np.array(p.corners, float)
    normals = []
    for side in p.sides:
        at = spots[side]
        n = np.cross(at, np.roll(at, -1, axis=0)).sum(axis=0)
        normals.append(n / np.linalg.norm(n))
    faces = []
    for i, side in enumerate(p.sides):
        other = p.sides[1 - i]
        n, m = normals[i], normals[1 - i]
        level = spots[other[0]] @ m + p.by           # the other moved face: x . m = level
        found = []
        for k, c in enumerate(side):
            here = spots[c] + p.by * n
            if c in other:
                free = next(side[j] for j in ((k - 1) % len(side), (k + 1) % len(side)) if side[j] not in other)
                way = spots[free] - spots[c]
                here = here + way * (level - here @ m) / (way @ m)
            found.append(here.tolist())
        faces.append(polygon(found))
    return join(*faces)


def fold(angle, long, wide, slant):
    """The sheet: face one in z = 0 towards -x, face two bent down by `angle`; slant: the angles of its two borders
    with the fold at y = 0 and at y = wide."""
    d = (cos(radians(angle)), 0.0, -sin(radians(angle)))
    k = [[1 / tan(radians(a)) if a != 90 else 0.0 for a in two] for two in slant]
    one = [[-long[0], wide - k[0][1] * long[0], 0.0], [-long[0], k[0][0] * long[0], 0.0]]
    two = [[long[1] * d[0], k[1][0] * long[1], long[1] * d[2]],
           [long[1] * d[0], wide - k[1][1] * long[1], long[1] * d[2]]]
    return [[0.0, 0.0, 0.0], [0.0, float(wide), 0.0]] + one + two


SIDES = [[0, 1, 2, 3], [0, 4, 5, 1]]
FLAT = ('e = by * tan(angle / 2);\n'
        'function k(a) = a == 90 ? 0 : 1 / tan(a);\n'
        'for (i = [0, 1]) translate([i * 200, 0, 0]) linear_extrude(1) polygon([[-e, -k(slant[i][0]) * e], '
        '[long[i], k(slant[i][0]) * long[i]], [long[i], wide - k(slant[i][1]) * long[i]], '
        '[-e, wide + k(slant[i][1]) * e]]);')


def folded(name, why, angle, long, wide, slant, by):
    e = by * tan(radians(angle) / 2)
    k = [[1 / tan(radians(a)) if a != 90 else 0.0 for a in two] for two in slant]
    area = sum(wide * (l + e) - (a + b) * (l * l - e * e) / 2 for l, (a, b) in zip(long, k))
    steps = sum(k[0][end] != k[1][end] for end in (0, 1))
    return Case(name, why, dict(kind='fold', angle=angle, long=long, wide=wide, slant=slant,
                                corners=fold(angle, long, wide, slant), sides=SIDES, by=by),
                occt=rule, scad=FLAT, formula=lambda p: {'area': area, 'faces': 2, 'edges': 7 + steps}, **AREA)


PRISM = [[0, 0, 10], [20, 5, 10], [20, 30, 10], [0, 30, 10], [20, 5, 0], [20, 30, 0]]


def block(by):
    x, z = 20 + by, 10 + by
    top = 30 * x - x * x / 8
    return Case('block_%s' % ('out' if by > 0 else 'in'),
                'The top and a side of a block whose end is slanted: only the top comes to the fold at a slant.',
                dict(kind='fold', corners=PRISM, sides=[[0, 1, 2, 3], [4, 5, 2, 1]], by=by), occt=rule,
                scad='x = 20 + by; linear_extrude(1) polygon([[0, 0], [x, x / 4], [x, 30], [0, 30]]);\n'
                     'translate([100, 0, 0]) cube([25, 10 + by, 1]);',
                formula=lambda p: {'area': top + 25 * z, 'faces': 2, 'edges': 8}, **AREA)


def pipe(p):
    """The moved flat face and the moved cylinder, cut off in the fold and in the slanted plane."""
    big = p.r + p.by
    top = sqrt(big * big - p.by * p.by)
    s = 1 / tan(radians(p.slant))
    end = pi / 2 + asin(p.by / big)
    circle = gp_Circ(frame((0, 0, 0), (0, -1, 0), (1, 0, 0)), float(big))
    arc = BRepBuilderAPI_MakeEdge(circle, 0.0, end).Edge()
    # The border y = s r cos(phi) lies in the plane y = s r / (r + by) x of the moved cylinder.
    m = s * p.r / big
    low = -p.wide
    # A prism along z of the outline y >= m x keeps the right side of that plane.
    keep = extrude(polygon([[-2 * big, -2 * big * m, -big], [2 * big, 2 * big * m, -big], [2 * big, p.wide, -big],
                            [-2 * big, p.wide, -big]]), 3 * big)
    skin = BRepPrimAPI_MakePrism(arc, gp_Vec(0, float(p.wide - low), 0)).Shape()
    skin = common(moved(skin, (0, low, 0)), keep)
    flat = polygon([[-p.by, 0, 0], [-p.by, p.wide, 0], [-p.by, p.wide, top], [-p.by, 0, top]])
    return join(skin, flat)


# The cylinder plate: a ring of 0.1 mm, cut by the plane of its moved border; volume / 0.1 is the area. The flat plate
# is exact.
T = 0.1
PIPE_SCAD = ('big = r + by; end = 90 + asin(by / big); top = sqrt(big * big - by * by); s = 1 / tan(slant);\n'
             'm = s * r / big;\n'
             'intersection() {\n'
             '  rotate([90, 0, 0]) mirror([0, 0, 1]) translate([0, 0, -wide])\n'
             '  linear_extrude(2 * wide) intersection() {\n'
             '    difference() { circle(big + 0.05); circle(big - 0.05); }\n'
             '    polygon([[0, 0], [3 * big, 0], [3 * big, 3 * big], 3 * big * [cos(end), sin(end)]]); }\n'
             '  translate([0, 0, -big]) linear_extrude(3 * big) polygon([[-2 * big, -2 * big * m], '
             '[2 * big, 2 * big * m], [2 * big, wide], [-2 * big, wide]]);\n'
             '}\n'
             'translate([200, 0, 0]) cube([top, wide, 0.1]);')


def piped(name, why, slant, by, r=20, wide=60):
    big = r + by
    top = sqrt(big * big - by * by)
    area = big * wide * (pi / 2 + asin(by / big)) - r / tan(radians(slant)) * top + top * wide
    return Case(name, why, dict(kind='pipe', r=r, wide=wide, slant=slant, by=by), occt=pipe, scad=PIPE_SCAD,
                scad_is=lambda m: {'area': m.volume / T}, formula=lambda p: {'area': area, 'faces': 2, 'edges': 8})


DIFFERENT = [[45, 80], [80, 45]]
CASES = [
    folded('square_out', 'A square fold, borders at 45 and 80 degrees: the moved borders end at different places.',
           90, [20, 20], 60, DIFFERENT, 2),
    folded('square_in', 'The same moved the other way: the faces are trimmed, with a step at both ends.',
           90, [20, 20], 60, DIFFERENT, -2),
    folded('slight_out', 'A fold of 30 degrees with the same borders: the step is small.',
           30, [20, 20], 60, DIFFERENT, 2),
    folded('slight_in', 'A fold of 30 degrees moved inwards.', 30, [20, 20], 60, DIFFERENT, -2),
    folded('mirrored', 'Both borders at 45 degrees on both faces: they meet at one place, no step.',
           90, [20, 20], 60, [[45, 45], [45, 45]], 2),
    folded('one_slant', 'Only one border of one face is slanted.', 90, [20, 15], 40, [[45, 90], [90, 90]], 2),
    folded('widening', 'Borders that open towards the free side (135 and 100 degrees): the step turns round.',
           90, [20, 20], 40, [[135, 90], [100, 90]], 3),
    block(2),
    block(-2),
    piped('pipe_out', 'A flat face and a quarter cylinder at a sharp edge, the cylinder cut at 45 degrees.', 45, 2),
    piped('pipe_in', 'The same moved inwards.', 45, -2),
    piped('pipe_steep', 'A border at 80 degrees on the cylinder, a wider move.', 80, 4),
]
