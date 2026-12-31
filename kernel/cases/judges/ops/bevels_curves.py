# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bevels along curves: rims of prisms and holes over ellipses, splines and open pieces of them."""
import math

from judge import Case
from ops.bevels_help import (BEZIER, ELLIPSE, LINE, SPLINE, area_of, judged, number, rect, scad, taken)


# ---- the cases ----

def case(name, why, pieces, sizes, height=10.0, mode='equal', body='rim', formula=True, occt=judged,
         scad_text=None, fn=(48, 96, 192), **more):
    """One case. `sizes` is one pair for all pieces or one for each; [0, 0] is a piece without a bevel."""
    pieces = number(pieces)
    if sizes and not isinstance(sizes[0], (list, tuple)):
        sizes = [sizes] * len(pieces)
    given = dict(pieces=pieces, sizes=[[float(a), float(b)] for a, b in sizes], height=float(height), mode=mode,
                 body=body, **more)
    if 'plate' in given:
        given['plate'] = number(given['plate'])
    data = type('P', (), given)
    known = None
    if formula is True:
        def known(p):
            low = p.low if p.body == 'boss' else 0
            whole = area_of(p) * (p.height - low)
            if p.body == 'boss':
                whole += area_of(type('Q', (), dict(pieces=p.plate))) * p.low
                return {'volume': whole + taken(p, -1), 'bodies': 1}
            return {'volume': whole - (2 if p.body == 'both' else 1) * taken(p), 'bodies': 1}
    elif formula:
        known = formula
    return Case(name, why, given, occt=occt, scad=scad_text or (lambda: scad(data)), formula=known, fn=fn)


def refused_case(name, why, pieces, sizes, height=10.0, mode='equal', occt=judged, **more):
    pieces = number(pieces)
    if sizes and not isinstance(sizes[0], (list, tuple)):
        sizes = [sizes] * len(pieces)
    given = dict(pieces=pieces, sizes=[[float(a), float(b)] for a, b in sizes], height=float(height), mode=mode,
                 body='rim', **more)
    return Case(name, why, given, occt=occt, refused=True)


def ellipse(major, minor, border=0, way=360):
    return [border, ELLIPSE, 0, 0, major, minor, 0 if way > 0 else 360, 360 if way > 0 else 0]


def closed_spline(points):
    return [0, SPLINE] + [v for p in points for v in p]


ROUND = closed_spline([(18, 0), (13, 11), (0, 13), (-13, 11), (-18, 0), (-13, -10), (0, -12), (13, -10)])
BEAN = closed_spline([(16, 0), (14, 13), (0, 3), (-14, 13), (-18, 0), (-13, -11), (0, -12), (13, -11)])
HALF = [[0, ELLIPSE, 0, 0, 16, 10, 0, 180], [0, LINE, -16, 0, 16, 0]]


def chord(a, b, major=16, minor=10):
    def at(d):
        return major * math.cos(math.radians(d)), minor * math.sin(math.radians(d))
    return [[0, ELLIPSE, 0, 0, major, minor, a, b], [0, LINE, *at(b), *at(a)]]


ARCH = [[0, BEZIER, 16, 0, 16, 24, -16, 24, -16, 0], [0, LINE, -16, 0, 16, 0]]
LOW_ARCH = [[0, BEZIER, 16, 0, 16, 16, -16, 16, -16, 0], [0, LINE, -16, 0, 16, 0]]
HOLE = [0, ELLIPSE, 0, 0, 12, 7, 360, 0]
PLATE_HOLE = rect(40, 30) + [[1, ELLIPSE, 0, 0, 12, 7, 360, 0]]
BOARD = rect(44, 34)


def only(pieces, size, which=0):
    """A size for the pieces of one kind or border, and none for the rest."""
    return [list(size) if which in (k, 'all') else [0, 0] for k in range(len(pieces))]


def bean_hole():
    """The bean walked the other way round, as a hole in a plate."""
    n = BEAN[2:]
    points = [n[i:i + 2] for i in range(0, len(n), 2)]
    return rect(50, 40) + [[1] + closed_spline(points[::-1])[1:]]


CASES = [
    case('ellipse_equal', 'The upper rim of a prism over an ellipse: the bevel is no cone, its border on top no ellipse.',
         [ellipse(15, 9)], [1.5, 1.5]),
    case('ellipse_two_top', 'Two distances, the larger one on top.', [ellipse(15, 9)], [2.5, 1], mode='two'),
    case('ellipse_two_wall', 'The same distances the other way round, the larger one on the wall.', [ellipse(15, 9)],
         [1, 2.5], mode='two'),
    case('ellipse_angle', 'A distance on top and an angle against the top.', [ellipse(15, 9)],
         [1.2, 1.2 * math.tan(math.radians(58))], mode='angle', angle=58.0),
    case('spline_equal', 'The rim over a closed smooth spline: one edge without a corner anywhere.', [ROUND], [1.5, 1.5]),
    case('bean_equal', 'A closed spline that bends both ways: the bevel is narrower where it bends in.', [BEAN],
         [1.2, 1.2]),
    case('bean_two', 'The bean with two distances.', [BEAN], [1.5, 0.8], mode='two'),
    case('ellipse_hole', 'The rim of an elliptic hole in a plate, a different size on the wall.', PLATE_HOLE,
         only(PLATE_HOLE, [1.5, 2], 4), mode='two', body='rim'),
    case('bean_hole', 'The rim of a bean-shaped hole with an angle.', bean_hole(),
         only(bean_hole(), [1, math.tan(math.radians(50))], 4), mode='angle', angle=50.0),
    case('ellipse_both_rims', 'Both rims of an elliptic prism at once.', [ellipse(15, 9)], [1.5, 1.5], body='both'),
    case('boss_foot', 'The foot of an elliptic boss on a plate is an inner edge: it gets material.', [ellipse(12, 7)],
         [2, 1.5], mode='two', body='boss', plate=BOARD, low=4.0),
    case('half_ellipse_square', 'Half an ellipse whose ends stand square on a flat side: the chain is open.', HALF,
         [[1.5, 1.5], [0, 0]]),
    case('half_ellipse_slanted', 'A part of an ellipse cut off by a chord: the bevel ends at a face that is not square '
         'to the curve.', chord(30, 150), [[1.2, 1.2], [0, 0]], formula=None),
    case('arch_spline_tall', 'A tall arch of a Bezier curve over a line, the spline alone bevelled.', ARCH, [[1.5, 1], [0, 0]],
         mode='two'),
    case('arch_spline', 'A lower arch: from its crown to each foot the edge turns by a right angle.', LOW_ARCH,
         [[1.5, 1], [0, 0]], mode='two'),
    case('slender_ellipse', 'A slender ellipse: the radius at its ends is 0.83 mm and the size is close below it.',
         [ellipse(30, 5)], [0.7, 0.7]),
    case('tiny_on_large', 'A bevel of 0.01 mm on a body of 120 mm: a face as narrow as they may be.',
         [ellipse(60, 35)], [0.01, 0.01]),
    case('far_and_turned', 'The same ellipse far from the origin and turned about a slanted axis.', [ellipse(15, 9)],
         [1.5, 1], mode='two', formula=None, fn=(192, 384, 768), at=[850.0, -420.0, 1230.0], turn=37.0, axis=[0.48, 0.6, 0.64]),
    case('near_smallest_radius', 'A size close below the smallest radius of the outline, 5.4 mm: the border on top '
         'nearly gets a tip.', [ellipse(15, 9)], [5.2, 3], mode='two'),
    refused_case('size_zero', 'A size of 0 is refused.', [ellipse(15, 9)], [0, 0], mode='zero'),
    refused_case('beyond_the_wall', 'A distance down the wall that is larger than the wall is high.', [ellipse(15, 9)],
                 [1, 11], mode='two'),
    refused_case('angle_never_reaches', 'An angle of 100 degrees against the top: the bevel never reaches the wall.',
                 [ellipse(15, 9)], [1, 1], mode='angle', angle=100.0),
]
