# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: outlines of arcs, ellipses and splines that touch the axis or run along it."""
import os
import sys
from math import acos, cos, degrees, pi, sin, sqrt

sys.path.append(os.path.dirname(__file__))

from judge import Case  # noqa: E402
from revolve_outline import ROUGH, SCAD, SCAD_HOLE, SCAD_START, WHY_ROUGH, by_hand, turned  # noqa: E402

HALF_LEMON = degrees(acos(3 / 5))
# How far the slanted ellipse reaches from the axis.
SLANTED = 2 + sqrt((7 * cos(pi / 6)) ** 2 + (3 * sin(pi / 6)) ** 2)


def arc_volume(c, r, t):
    """A full turn of the area between the y axis and an arc around (c, 0) from -t to t."""
    return 2 * pi * r * (r * r * (sin(t) - sin(t) ** 3 / 3) + c * r * (t + sin(t) * cos(t)) + c * c * sin(t))


CASES = [
    Case('spheroid', 'Half an ellipse with its shorter radius on the axis: one face with two poles.',
         dict(outline=[[3, 0, 0, 6, 3, 0, -90, 90], [1, 0, 3, 0, -3]], angle=360), occt=turned, scad=SCAD,
         formula=lambda p: {**by_hand(p), 'volume': 4 / 3 * pi * 36 * 3, 'bodies': 1, 'faces': 1, 'edges': 0}),
    Case('long_spheroid', 'The longer radius lies on the axis, and only a part of a turn: the axis becomes an edge.',
         dict(outline=[[3, 0, 0, 3, 8, 0, -90, 90], [1, 0, 8, 0, -8]], angle=150), occt=turned, scad=SCAD,
         formula=lambda p: {**by_hand(p), 'volume': 4 / 3 * pi * 9 * 8 * 150 / 360, 'faces': 3}),
    Case('slanted_oval', 'A piece of a slanted ellipse from the axis to the axis: one end is a tip, the other a dent.',
         dict(outline=[[3, 2, 0, 7, 3, 30, -122.57631223446559, 94.78053973843761],
                       [1, 0, 2.297350238300369, 0, -4.073812605037679]], angle=360),
         occt=turned, scad=SCAD,
         formula=lambda p: {**by_hand(p), 'faces': 1, 'edges': 0, 'box': [-SLANTED, -4.07381260503768, -SLANTED,
                                                                         SLANTED, 4.35889894354067, SLANTED]},
         wider={'box': 0.075}, wider_why="OpenCascade's box is not round: -8.172 along x, 8.245 along z. The formula has "
         'the greatest distance of the ellipse from the axis'),
    Case('spline_tips', 'A parabola from the axis to the axis: a tip at each end.',
         dict(outline=[[4, 0, -2, 8, 0, 0, 2], [1, 0, 2, 0, -2]], angle=360), occt=turned, scad=SCAD,
         formula=lambda p: {**by_hand(p), 'volume': 2 * pi * 256 / 15, 'faces': 1, 'edges': 0}),
    Case('spline_vase', 'A spline of degree 3 with knots over a floor that reaches the axis, three quarters of a turn.',
         dict(outline=[[1, 0, 0, 5, 0], [5, 3, 5, 0, 9, 4, 2, 9, 3, 14, 7, 18, 6, 21], [1, 6, 21, 0, 21],
                       [1, 0, 21, 0, 0]], angle=270), occt=turned, scad=SCAD,
         formula=by_hand),
    Case('spline_pole', 'A spline that reaches the axis square to it at the top: a smooth pole without an edge.',
         dict(outline=[[1, 0, 0, 6, 0], [4, 6, 0, 6, 8, 4, 11, 0, 11], [1, 0, 11, 0, 0]], angle=360), occt=turned,
         scad=SCAD, formula=lambda p: {**by_hand(p), 'faces': 2, 'edges': 1}),
    Case('lemon', 'An arc whose centre lies across the axis, from the axis to the axis: the inner part of a ring.',
         dict(outline=[[2, -3, 0, 5, -HALF_LEMON, HALF_LEMON], [1, 0, 4, 0, -4]], angle=360), occt=turned, scad=SCAD,
         formula=lambda p: {**by_hand(p), 'volume': arc_volume(-3, 5, acos(3 / 5)), 'faces': 1, 'edges': 0}),
    Case('lemon_part', 'A part of a lemon with two flat ends that share an edge on the axis.',
         dict(outline=[[2, -3, 0, 5, -HALF_LEMON, HALF_LEMON], [1, 0, 4, 0, -4]], angle=105, start=30), occt=turned,
         scad=SCAD_START, fn=(48, 96, 192),
         formula=lambda p: {**by_hand(p), 'volume': arc_volume(-3, 5, acos(3 / 5)) * 105 / 360, 'faces': 3}),
    Case('apple', 'More than half a circle from the axis to the axis: the outer part of a ring that crosses itself.',
         dict(outline=[[2, 3, 0, 5, HALF_LEMON - 180, 180 - HALF_LEMON], [1, 0, 4, 0, -4]], angle=360), occt=turned,
         scad=SCAD,
         formula=lambda p: {**by_hand(p), 'volume': arc_volume(3, 5, pi - acos(3 / 5)), 'faces': 1, 'edges': 0}),
    Case('barrel', 'A flat arc far across the axis, cut off at both ends: a barrel with two discs.',
         dict(outline=[[2, -40, 0, 50, -11.536959032815489, 11.536959032815489],
                       [1, sqrt(2400) - 40, 10, 0, 10], [1, 0, 10, 0, -10], [1, 0, -10, sqrt(2400) - 40, -10]],
              angle=360), occt=turned, scad=SCAD, formula=lambda p: {**by_hand(p), 'faces': 3, 'edges': 2},
         wider=ROUGH, wider_why=WHY_ROUGH),
    Case('barrel_hole', 'A barrel with a wall that bulges on both sides, half a turn.',
         dict(outline=[[2, -40, 0, 50, -11.536959032815489, 11.536959032815489],
                       [1, sqrt(2400) - 40, 10, 5, 10], [2, 105, 0, sqrt(10100), 180 - 5.710593137499643,
                                                         180 + 5.710593137499643],
                       [1, 5, -10, sqrt(2400) - 40, -10]], angle=180), occt=turned, scad=SCAD,
         formula=by_hand),
    Case('lens', 'Two arcs whose centres lie on the axis: a lens of two balls with one sharp rim.',
         dict(outline=[[2, 0, 4, 5, -90, -degrees(acos(3 / 5))], [2, 0, -4, 5, degrees(acos(3 / 5)), 90],
                       [1, 0, 1, 0, -1]], angle=360), occt=turned, scad=SCAD,
         formula=lambda p: {**by_hand(p), 'volume': 2 * pi * 1 * (5 - 1 / 3), 'faces': 2, 'edges': 1},
         wider=ROUGH, wider_why=WHY_ROUGH),
    Case('two_tips', 'Two slopes that meet the axis in points, with a slanted inner side: a dent on both sides.',
         dict(outline=[[1, 0, 0, 8, -5], [3, 8, 0, 2, 5, 0, -90, 90], [1, 8, 5, 0, 0]], angle=360), occt=turned,
         scad=SCAD, formula=lambda p: {**by_hand(p), 'box': [-10, -5, -10, 10, 5, 10]},
         wider={**ROUGH, 'box': 0.02}, wider_why=WHY_ROUGH + "; its box is not round: -9.983 along x and 10 along z"),
    Case('hole_in_a_lemon', 'A lemon with a hollow of an ellipse inside: a cavity.',
         dict(outline=[[2, -3, 0, 5, -HALF_LEMON, HALF_LEMON], [1, 0, 4, 0, -4]],
              hole=[[3, 1, 0, 0.5, 1, 0, 360, 0]], angle=360), occt=turned, scad=SCAD_HOLE,
         formula=lambda p: {**by_hand(p), 'volume': arc_volume(-3, 5, acos(3 / 5)) - 2 * pi * pi * 0.5, 'cavities': 1,
                            'faces': 2}),
    Case('tiny_on_huge', 'A small bead at the end of a long thin spindle: the poles lie 400 mm apart.',
         dict(outline=[[4, 0, 0, 0.5, 0, 0.5, 400, 0, 400], [1, 0, 400, 0, 0]], angle=360), occt=turned, scad=SCAD,
         formula=by_hand),
    Case('far_away', 'A spheroid 100 m up on the axis: rounding must not open the poles.',
         dict(outline=[[3, 0, 100000, 6, 3, 0, -90, 90], [1, 0, 100003, 0, 99997]], angle=360), occt=turned,
         no_scad='it writes six digits, here tenths of a millimetre', formula=lambda p: {**by_hand(p), 'volume': 4 / 3 * pi * 36 * 3, 'faces': 1, 'edges': 0}),
    Case('crossing', 'An ellipse that reaches over the axis has to be refused.',
         dict(outline=[[3, 2, 0, 3, 1, 0, 0, 360]], angle=360), occt=turned, refused=True),
]
