# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Twisted wedge: a body between two rectangles that are turned to each other."""
import os
import sys
from importlib import import_module
from math import cos, pi, radians, sin, sqrt

import numpy as np

from judge import Case
from occt import MISSING, Refused, polygon

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.BRepFill import BRepFill
    from OCP.BRepLib import BRepLib
    from OCP.TopAbs import TopAbs_SHELL
    from occt import line, parts

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

# Each side in n x n cells of two triangles; n doubles with $fn.
NET = place.SCAD + '''
n = $fn / 4;
function end(s, m, h, w) = [for (c = [[-1, -1], [1, -1], [1, 1], [-1, 1]]) let (u = c[0] * s[0] / 2, v = c[1] * s[1] / 2)
    [m[0] + u * cos(w) - v * sin(w), m[1] + u * sin(w) + v * cos(w), h]];
low = end(bottom, [0, 0], 0, 0); high = end(top, shift, height, turn);
function mix(a, b, t) = a * (1 - t) + b * t;
points = [for (j = [0:n]) for (k = [0:3]) for (i = [0:n-1])
    mix(mix(low[k], low[(k + 1) % 4], i / n), mix(high[k], high[(k + 1) % 4], i / n), j / n)];
m = 4 * n;
there() polyhedron(points, concat([[for (i = [0:m-1]) i]], [[for (i = [0:m-1]) n * m + m - 1 - i]],
    [for (j = [0:n-1]) for (i = [0:m-1]) let (k = (i + 1) % m) each
        [[j * m + i, (j + 1) * m + k, j * m + k], [j * m + i, (j + 1) * m + i, (j + 1) * m + k]]]));
'''


def corners(p):
    w, found = radians(p.turn), []
    for (a, b), (x, y), h, (c, s) in ((p.bottom, (0, 0), 0, (1, 0)), (p.top, p.shift, p.height, (cos(w), sin(w)))):
        ways = [(-a / 2, -b / 2), (a / 2, -b / 2), (a / 2, b / 2), (-a / 2, b / 2)]
        found.append([place.world(p, (x + u * c - v * s, y + u * s + v * c, h)) for u, v in ways])
    return found


def ruled(p):
    (a, b), (c, d) = p.bottom, p.top
    place.wanted(min(a, b, c + d, p.height) > 0 and min(c, d) >= 0, 'a wedge without a size')
    place.wanted(abs(p.turn) < 180 and (a * d + b * c) * cos(radians(p.turn)) > -2 * sqrt(a * b * c * d) - 1e-12,
                 'the sides run through each other')
    low, high = corners(p)
    sewing = BRepBuilderAPI_Sewing(1e-6)
    sewing.Add(polygon(low))
    if min(c, d) > 0:
        sewing.Add(polygon(high))
    for i in range(4):
        k = (i + 1) % 4
        if np.linalg.norm(np.subtract(high[i], high[k])) < 1e-9:
            sewing.Add(polygon([low[i], low[k], high[k]]))
        else:
            sewing.Add(BRepFill.Face_s(line(low[i], low[k]), line(high[i], high[k])))
    sewing.Perform()
    shells = parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise Refused('the faces do not close')
    solid = BRepBuilderAPI_MakeSolid(shells[0]).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def by_hand(p):
    """Every cross-section is a parallelogram of the area (1-t)^2 ab + t^2 cd + t (1-t) (ad + bc) cos w. The sides by
    Gauss' rule over the length of the cross product of both ways."""
    (a, b), (c, d), (x, y), h = p.bottom, p.top, p.shift, p.height
    mixed = (a * d + b * c) * cos(radians(p.turn))
    volume = h * (2 * a * b + 2 * c * d + mixed) / 6
    t = h * (a * b + mixed + 3 * c * d) / 12 / volume
    low, high = (np.array(end) for end in corners(p))
    area = a * b + c * d
    for i in range(4):
        k = (i + 1) % 4
        one, two, skew = low[k] - low[i], high[i] - low[i], high[k] - high[i] - low[k] + low[i]
        area += place.rule(lambda v: place.rule(
            lambda u: np.linalg.norm(np.cross(one + v * skew, two + u * skew)), 0, 1, 4), 0, 1, 8)
    flat = min(c, d) > 0
    return {'volume': volume, 'area': area, 'centre': place.world(p, (x * t, y * t, h * t)), 'bodies': 1,
            'faces': 6 if flat else 5}


def case(name, why, bottom, top, height, turn, shift=(0, 0), where=place.PLAIN, **more):
    more = more or dict(scad=NET, formula=by_hand, fn=(32, 64, 128))
    given = dict(bottom=bottom, top=top, shift=list(shift), height=height, turn=turn, **where)
    return Case(name, why, given, occt=ruled, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
RIDGE = dict(formula=by_hand, no_scad='its polyhedron would need corners that fall together at the ridge')
CASES = [
    case('eighth', 'Two equal squares, an eighth of a turn apart.', [20, 20], [20, 20], 30, 45),
    case('back', 'The other way round: the sides are hollow all the same.', [20, 20], [20, 20], 30, -30),
    case('quarter', 'A long rectangle over the same one across it.', [30, 10], [30, 10], 25, 90),
    case('beyond_a_quarter', 'More than a quarter: the waist is narrow.', [20, 20], [20, 20], 30, 120),
    case('other_size', 'Another size, turned and shifted.', [24, 14], [12, 18], 16, 35, [6, -9]),
    case('a_degree', 'Hardly turned: sides that are nearly flat.', [20, 12], [15, 9], 18, 1),
    case('ridge', 'A ridge across the longer side: a chisel, twisted.', [20, 12], [16, 0], 22, 40, **RIDGE),
    case('slanted', 'In a slanted place.', [24, 14], [12, 18], 16, -50, [2, 3], place.SLANTED),
    case('far', '5 m and more from the origin.', [24, 14], [12, 18], 16, 35, [2, 3], place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', [0.01, 0.01], [0.008, 0.006], 0.01, 30, **FAR),
    case('through', 'Half a turn: all lines would meet in one point.', [20, 20], [20, 20], 30, 180, refused=True),
    case('narrow', 'Long where the other end is narrow, 130 degrees apart: the sides run through each other.', [30, 5], [5, 30], 30, 130,
         refused=True),
    case('no_height', 'A height of 0 is refused.', [10, 10], [5, 5], 0, 20, refused=True),
]
