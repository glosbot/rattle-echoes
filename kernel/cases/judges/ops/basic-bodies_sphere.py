# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Part of a ball: caps, zones and slices between two planes across the axis."""
import os
import sys
from importlib import import_module
from math import asin, cos, pi, radians, sin

from judge import Case
from occt import MISSING

if not MISSING:
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeSphere

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

SCAD = place.SCAD + '''
n = $fn / 2; low = asin(heights[0] / radius); high = asin(heights[1] / radius);
there() rotate_extrude(angle = angle) polygon(concat([[0, heights[0]]],
    [for (i = [0:n]) let (v = low + (high - low) * i / n) [radius * max(0, cos(v)), radius * sin(v)]], [[0, heights[1]]]));
'''


def part(p):
    r, (low, high), w = p.radius, p.heights, radians(p.angle)
    place.wanted(r > 0 and -r <= low < high <= r, 'heights beyond the ball or without a distance')
    place.wanted(0 < p.angle <= 360, 'an angle of nothing or of more than a turn')
    return BRepPrimAPI_MakeSphere(place.ax2(p), float(r), asin(low / r), asin(high / r), w).Shape()


def by_hand(p):
    r, (low, high), w = p.radius, p.heights, radians(p.angle)
    square = r * r * (high - low) - (high ** 3 - low ** 3) / 3        # the integral of the squared radius

    def side(z):
        return (z * max(0, r * r - z * z) ** 0.5 + r * r * asin(z / r)) / 2

    def cube(v):        # the integral of cos^4
        return 3 * v / 8 + sin(2 * v) / 4 + sin(4 * v) / 32
    volume = w * square / 2
    out = r ** 4 * (cube(asin(high / r)) - cube(asin(low / r))) / 3 / volume
    up = w * (r * r * (high ** 2 - low ** 2) / 2 - (high ** 4 - low ** 4) / 4) / 2 / volume
    discs = [r * r - z * z for z in (low, high) if abs(z) < r]
    turned = p.angle == 360
    return {'volume': volume, 'bodies': 1, 'centre': place.world(p, (out * sin(w), out * (1 - cos(w)), up)),
            'area': w * r * (high - low) + w * sum(discs) / 2 + (0 if turned else 2 * (side(high) - side(low))),
            'faces': 1 + len(discs) + (0 if turned else 1 if p.angle == 180 else 2)}


def case(name, why, radius, heights, angle, where=place.PLAIN, **more):
    more = more or dict(scad=SCAD, formula=by_hand, scad_is=place.without_box if where is place.SLANTED else None)
    return Case(name, why, dict(radius=radius, heights=heights, angle=angle, **where), occt=part, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
PART = dict(formula=by_hand, no_scad='a part of its facets would lie beside this angle')
CASES = [
    case('cap', 'A cap: one height touches the pole.', 20, [12, 20], 360),
    case('zone', 'Between two planes on both sides of the centre.', 20, [-8, 13], 360),
    case('zone_beside', 'Between two planes on one side of the centre.', 20, [5, 16], 360),
    case('upper_half', 'Half a ball: one height is the centre.', 15, [0, 15], 360),
    case('lower_cap', 'The lower pole, more than half of the ball.', 15, [-15, 6], 360),
    case('orange', 'A slice from pole to pole: three faces that meet in two points.', 18, [-18, 18], 45),
    case('half_round', 'Half a turn from pole to pole: the two flat faces are one disc.', 18, [-18, 18], 180),
    case('sliced_zone', 'A slice of a zone.', 20, [-8, 13], 90),
    case('sliced_cap', 'Three quarters of a cap.', 20, [10, 20], 270),
    case('whole', 'Pole to pole and a whole turn: the whole ball, one face.', 9, [-9, 9], 360),
    case('a_degree', 'One degree from pole to pole.', 30, [-30, 30], 1, **PART),
    case('nearly_whole', '359.999 degrees.', 20, [-8, 20], 359.999, **PART),
    case('slanted', 'In a slanted place.', 20, [-8, 13], 120, place.SLANTED),
    case('far', '5 m and more from the origin.', 20, [-8, 13], 120, place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', 0.01, [-0.004, 0.007], 250, **FAR),
    case('lens', 'A slip 0.01 mm high of a ball of 1000 mm.', 1000, [999.99, 1000], 360, **FAR),
    case('equal', 'Two equal heights are refused.', 10, [4, 4], 360, refused=True),
    case('beyond', 'A height above the ball is refused.', 10, [4, 11], 360, refused=True),
    case('no_radius', 'A radius of 0 is refused.', 0, [0, 0], 360, refused=True),
    case('no_angle', 'An angle of 0 is refused.', 10, [0, 5], 0, refused=True),
    case('no_number', 'A height that is not a number is refused.', 10, [place.NO_NUMBER, 5], 90, refused=True),
]
