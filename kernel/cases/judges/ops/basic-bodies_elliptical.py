# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Elliptical cone: both ends are ellipses of one shape, with straight lines between them."""
import os
import sys
from importlib import import_module
from math import cos, pi, sin, sqrt, tau

import numpy as np

from judge import Case
from occt import MISSING, parts

if not MISSING:
    from OCP.BRep import BRep_Tool
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder
    from OCP.Geom import Geom_BSplineSurface
    from OCP.TopAbs import TopAbs_FACE
    from OCP.gp import gp_GTrsf

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

KNOTS = 64

SCAD = place.SCAD + '''
there() scale([1, minor / (radii[0] == 0 ? radii[1] : radii[0]), 1]) cylinder(r1 = radii[0], r2 = radii[1], h = height);
'''


def ratio(p):
    return p.minor / (p.radii[0] or p.radii[1])


def squeezed(p):
    """A round cone, squeezed across its long axis."""
    (a, b), h = p.radii, p.height
    place.wanted(a >= 0 and b >= 0 and a + b > 0 and h > 0 and p.minor > 0, 'an elliptical cone without a size')
    place.wanted(ratio(p) <= 1, 'the shorter radius is the longer one')
    there = place.ax2(p)
    if a == b:
        body = BRepPrimAPI_MakeCylinder(there, float(a), float(h)).Shape()
    else:
        body = BRepPrimAPI_MakeCone(there, float(a), float(b), float(h)).Shape()
    if ratio(p) == 1:
        return body
    y = place.axes(p)[1]
    # Towards the plane of x and the axis.
    part = np.eye(3) + (ratio(p) - 1) * np.outer(y, y)
    at = np.array(p.at, float)
    rest = at - part @ at
    squeeze = gp_GTrsf()
    for i in range(3):
        for k in range(3):
            squeeze.SetValue(i + 1, k + 1, float(part[i, k]))
        squeeze.SetValue(i + 1, 4, float(rest[i]))
    return finer(BRepBuilderAPI_GTransform(body, squeeze, True).Shape())


def finer(shape):
    """The same shape with more knots in its side. OpenCascade integrates from knot to knot, and with one for each quarter
    of the ellipse its area is wrong by up to 0.7 %, where the formula and OpenSCAD agree."""
    for face in parts(shape, TopAbs_FACE):
        surface = BRep_Tool.Surface_s(face)
        if not isinstance(surface, Geom_BSplineSurface) or not surface.IsUPeriodic():      # a flat end
            continue
        first, last, _, _ = surface.Bounds()
        for i in range(1, KNOTS):
            surface.InsertUKnot(first + (last - first) * i / KNOTS, 1, 1e-9, False)
    return shape


def by_hand(p):
    """The side by Gauss' rule: at the angle t one length is |dp/dt| and the other the way along the line."""
    (a, b), h, k = p.radii, p.height, ratio(p)
    square = a * a + a * b + b * b

    def strip(t):
        # The cross product of the way around (-sin, k cos, 0) and the way up (d cos, d k sin, h), with d = b - a.
        return sqrt((k * h * cos(t)) ** 2 + (h * sin(t)) ** 2 + (k * (b - a)) ** 2)
    return {'volume': pi * k * h * square / 3, 'bodies': 1, 'faces': 1 + (a > 0) + (b > 0), 'edges': (a > 0) + (b > 0),
            'area': pi * k * (a * a + b * b) + (a + b) / 2 * place.rule(strip, 0, tau, 512),
            'centre': place.world(p, (0, 0, h * (a * a + 2 * a * b + 3 * b * b) / (4 * square)))}


def case(name, why, radii, minor, height, where=place.PLAIN, **more):
    more = more or dict(scad=SCAD, formula=by_hand, scad_is=place.without_box if where is place.SLANTED else None)
    return Case(name, why, dict(radii=radii, minor=minor, height=height, **where), occt=squeezed, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
CASES = [
    case('half_as_wide', 'Ratio 0.5: an oval bucket.', [12, 20], 6, 25),
    case('narrower', 'The wide end below.', [25, 10], 15, 30),
    case('ratio_1', 'Ratio 1: the round cone.', [14, 8], 14, 12),
    case('blade', 'Ratio 0.01: as flat as a knife.', [20, 12], 0.2, 25, scad=SCAD,
         formula=by_hand, fn=(192, 384, 768)),
    case('tip_above', 'A tip at the top.', [20, 0], 12, 28),
    case('tip_below', 'A tip at the bottom: the shorter radius belongs to the top.', [0, 18], 9, 28),
    case('cylinder', 'Equal ends: the elliptical cylinder.', [15, 15], 9, 10),
    case('flat_cone', 'Low and wide: the side is nearly level.', [40, 5], 24, 2),
    case('slanted', 'In a slanted place.', [20, 12], 10, 25, place.SLANTED),
    case('far', '5 m and more from the origin.', [20, 12], 10, 25, place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', [0.01, 0.006], 0.005, 0.01, **FAR),
    case('needle', 'From 100 mm to 0.01 mm: many points at one end and few at the other.', [100, 0.01], 60, 1000, **FAR),
    case('no_minor', 'A shorter radius of 0 is refused.', [10, 5], 0, 10, refused=True),
    case('no_radius', 'Both radii 0 are refused.', [0, 0], 5, 10, refused=True),
    case('turned_over', 'A shorter radius above the longer one is refused: it says which axis is which.', [10, 5], 12, 10,
         refused=True),
    case('no_height', 'A height of 0 is refused.', [10, 5], 4, 0, refused=True),
    case('no_number', 'A radius that is not a number is refused.', [10, place.NO_NUMBER], 4, 10, refused=True),
]
