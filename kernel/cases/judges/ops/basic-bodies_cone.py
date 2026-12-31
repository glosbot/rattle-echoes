# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Slice of a cylinder or cone: from the x axis of its place around the axis to an angle."""
import os
import sys
from importlib import import_module
from math import cos, hypot, pi, radians, sin

from judge import Case
from occt import MISSING

if not MISSING:
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

SCAD = place.SCAD + '''
there() rotate_extrude(angle = angle) polygon([[0, 0], [radii[0], 0], [radii[1], height], [0, height]]);
'''


def slice_(p):
    (a, b), h, w = p.radii, p.height, radians(p.angle)
    place.wanted(a >= 0 and b >= 0 and a + b > 0 and h > 0, 'a slice without a size')
    place.wanted(0 < p.angle <= 360, 'an angle of nothing or of more than a turn')
    if a == b:
        return BRepPrimAPI_MakeCylinder(place.ax2(p), float(a), float(h), w).Shape()
    return BRepPrimAPI_MakeCone(place.ax2(p), float(a), float(b), float(h), w).Shape()


def by_hand(p):
    (a, b), h, w = p.radii, p.height, radians(p.angle)
    square = a * a + a * b + b * b
    volume = w * h * square / 6
    out = h * (a ** 3 + a * a * b + a * b * b + b ** 3) / 12 / volume      # the integral of r^2 over r and the height
    area = w * (a + b) * hypot(a - b, h) / 2 + w * (a * a + b * b) / 2 + (h * (a + b) if p.angle < 360 else 0)
    ends = (a > 0) + (b > 0) + 1
    return {'volume': volume, 'area': area, 'bodies': 1,
            'centre': place.world(p, (out * sin(w), out * (1 - cos(w)), h * (a * a + 2 * a * b + 3 * b * b) / (4 * square))),
            'faces': ends + (0 if p.angle == 360 else 1 if p.angle == 180 else 2)}


def case(name, why, radii, height, angle, where=place.PLAIN, **more):
    more = more or dict(scad=SCAD, formula=by_hand, scad_is=place.without_box if where is place.SLANTED else None)
    return Case(name, why, dict(radii=radii, height=height, angle=angle, **where), occt=slice_, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
PART = dict(formula=by_hand, no_scad='a part of its facets would lie beside this angle')
CASES = [
    case('quarter', 'A quarter of a cylinder: five faces.', [12, 12], 8, 90),
    case('a_degree', 'One degree: a blade whose flat faces nearly touch.', [30, 30], 10, 1, **PART),
    case('half', 'Half a cylinder: the flat side is one face through the axis, not two.', [12, 12], 20, 180),
    case('three_quarters', 'A cake with a quarter missing: an inward edge along the axis.', [12, 12], 8, 270),
    case('nearly_whole', '359.999 degrees: a cut of 0.0003 mm.', [20, 20], 6, 359.999, **PART),
    case('whole', 'A whole turn: the whole cylinder, without a seam.', [12, 12], 8, 360),
    case('cone', 'A slice of a cone with two radii.', [15, 6], 10, 75),
    case('to_the_tip', 'A slice of a cone up to its tip, where all faces but the bottom meet.', [15, 0], 22, 60),
    case('from_the_tip', 'The tip below, more than half a turn.', [0, 9], 14, 240),
    case('whole_cone', 'A whole turn of a cone with a tip.', [10, 0], 7, 360),
    case('slanted', 'In a slanted place: the angle counts from its x axis.', [15, 6], 10, 120, place.SLANTED),
    case('far', '5 m and more from the origin.', [15, 6], 10, 120, place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', [0.01, 0.006], 0.01, 100, **FAR),
    case('wire', '0.01 mm thick and 1000 mm long.', [0.01, 0.01], 1000, 200, **FAR),
    case('foil', '1000 mm wide and 0.01 mm thick.', [1000, 1000], 0.01, 35, **FAR),
    case('no_angle', 'An angle of 0 is refused.', [5, 5], 5, 0, refused=True),
    case('backwards', 'A negative angle is refused.', [5, 5], 5, -90, refused=True),
    case('beyond_a_turn', 'More than a turn is refused.', [5, 5], 5, 361, refused=True),
    case('no_radius', 'Both radii 0 are refused.', [0, 0], 5, 90, refused=True),
    case('negative', 'A negative radius is refused.', [5, -5], 5, 90, refused=True),
    case('no_height', 'A height of 0 is refused.', [5, 5], 0, 90, refused=True),
    case('no_number', 'A radius that is not a number is refused.', [5, place.NO_NUMBER], 5, 90, refused=True),
]
