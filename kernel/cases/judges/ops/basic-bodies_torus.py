# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Slice of a ring: from the x axis of its place around the axis to an angle."""
import os
import sys
from importlib import import_module
from math import cos, pi, radians, sin

from judge import Case
from occt import MISSING

if not MISSING:
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeTorus

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

SCAD = place.SCAD + 'there() rotate_extrude(angle = angle) translate([major, 0]) circle(minor);'


def slice_(p):
    place.wanted(p.major > p.minor > 0, 'a tube without a size or beyond the axis')
    place.wanted(0 < p.angle <= 360, 'an angle of nothing or of more than a turn')
    return BRepPrimAPI_MakeTorus(place.ax2(p), float(p.major), float(p.minor), radians(p.angle)).Shape()


def by_hand(p):
    a, r, w = p.major, p.minor, radians(p.angle)
    out = (a * a + r * r / 4) / a / w       # the integral of the squared distance over the disc, by its own area
    whole = p.angle == 360
    return {'volume': w * a * pi * r * r, 'area': w * a * 2 * pi * r + (0 if whole else 2 * pi * r * r), 'bodies': 1,
            'centre': place.world(p, (out * sin(w), out * (1 - cos(w)), 0)), 'faces': 1 if whole else 3,
            'edges': 0 if whole else 2}


def case(name, why, major, minor, angle, where=place.PLAIN, **more):
    more = more or dict(scad=SCAD, formula=by_hand, scad_is=place.without_box if where is place.SLANTED else None)
    return Case(name, why, dict(major=major, minor=minor, angle=angle, **where), occt=slice_, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
PART = dict(formula=by_hand, no_scad='a part of its facets would lie beside this angle')
CASES = [
    case('elbow', 'A quarter: a pipe bend.', 20, 5, 90),
    case('handle', 'Half a turn: the two round ends lie in one plane and stay two faces.', 20, 5, 180),
    case('three_quarters', 'Three quarters: a hook.', 14, 4, 270),
    case('a_degree', 'One degree: nearly a disc.', 40, 6, 1, **PART),
    case('nearly_whole', '359.999 degrees: a cut of 0.0003 mm.', 20, 5, 359.999, **PART),
    case('whole', 'A whole turn: the whole ring, one face without an edge.', 20, 5, 360),
    case('thick', 'The tube nearly reaches the axis.', 10, 9.9, 150),
    case('thin', 'A thin wire in a wide bow.', 60, 0.5, 30),
    case('slanted', 'In a slanted place.', 20, 5, 135, place.SLANTED),
    case('far', '5 m and more from the origin.', 20, 5, 135, place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', 0.01, 0.004, 100, **FAR),
    case('hair', 'A wire of 0.01 mm in a bow of 1000 mm.', 1000, 0.01, 20, **FAR),
    case('no_angle', 'An angle of 0 is refused.', 10, 3, 0, refused=True),
    case('beyond_a_turn', 'More than a turn is refused.', 10, 3, 400, refused=True),
    case('no_tube', 'A tube of 0 is refused.', 10, 0, 90, refused=True),
    case('negative', 'A negative tube is refused.', 10, -3, 90, refused=True),
    case('no_number', 'A radius that is not a number is refused.', place.NO_NUMBER, 3, 90, refused=True),
]
