# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pyramid: regular prisms and pyramids, whole or without their tip."""
import os
import sys
from importlib import import_module
from math import cos, pi, sin, sqrt, tau

from judge import Case
from occt import MISSING, done

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeVertex
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    from OCP.gp import gp_Pnt

sys.path.append(os.path.dirname(__file__))
place = import_module('basic-bodies_place')

SCAD = place.SCAD + 'there() cylinder(r1 = radii[0], r2 = radii[1], h = height, $fn = sides);'


def pyramid(p):
    n, (a, b), h = p.sides, p.radii, p.height
    place.wanted(n >= 3 and h > 0 and min(a, b) >= 0 and max(a, b) > 0, 'a pyramid without a size')
    skin = BRepOffsetAPI_ThruSections(True, True, 1e-7)
    for r, z in ((a, 0), (b, h)):
        if r == 0:
            skin.AddVertex(BRepBuilderAPI_MakeVertex(gp_Pnt(*place.world(p, (0, 0, z)))).Vertex())
            continue
        outline = BRepBuilderAPI_MakePolygon()
        for i in range(n):
            outline.Add(gp_Pnt(*place.world(p, (r * cos(tau * i / n), r * sin(tau * i / n), z))))
        outline.Close()
        skin.AddWire(outline.Wire())
    return done(skin, 'pyramid')


def by_hand(p):
    """The end is n triangles of r^2 sin(2 pi / n) / 2, a side a trapezium over the edges 2 r sin(pi / n)."""
    n, (a, b), h = p.sides, p.radii, p.height
    end = n * sin(tau / n) / 2
    square = a * a + a * b + b * b
    slope = sqrt(h * h + ((a - b) * cos(pi / n)) ** 2)
    ends = (a > 0) + (b > 0)
    return {'volume': end * h * square / 3, 'area': end * (a * a + b * b) + n * (a + b) * sin(pi / n) * slope,
            'centre': place.world(p, (0, 0, h * (a * a + 2 * a * b + 3 * b * b) / (4 * square))), 'bodies': 1,
            'faces': n + ends, 'edges': n + n * ends}


def case(name, why, sides, radii, height, where=place.PLAIN, **more):
    more = more or dict(scad=SCAD, formula=by_hand, scad_is=place.without_counts if sides > 6 or where is place.SLANTED else None)
    return Case(name, why, dict(sides=sides, radii=radii, height=height, **where), occt=pyramid, **more)


FAR = dict(formula=by_hand, no_scad=place.SIX_DIGITS)
CASES = [
    case('triangle', 'The fewest sides: a prism over a triangle.', 3, [10, 10], 14),
    case('hexagon', 'The bar for nuts: a prism with six sides.', 6, [10, 10], 25),
    case('square_tip', 'A pyramid with four sides and a tip.', 4, [16, 0], 20),
    case('tip_below', 'The tip at the bottom.', 5, [0, 12], 18),
    case('stump', 'Eight sides and no tip.', 8, [15, 9], 12),
    case('larger', 'A larger upper end.', 7, [4, 19], 6),
    case('many', '100 sides, nearly a cone; neighbours still meet in edges.', 100, [20, 12], 10),
    case('slanted', 'In a slanted place.', 5, [10, 6], 12, place.SLANTED),
    case('far', '5 m and more from the origin.', 6, [10, 0], 12, place.FAR, **FAR),
    case('tiny', 'A hundredth of a millimetre.', 6, [0.01, 0.005], 0.01, **FAR),
    case('needle', '0.01 mm thick and 1000 mm long.', 3, [0.01, 0.01], 1000, **FAR),
    case('two_sides', 'Two sides hold no body.', 2, [10, 10], 5, refused=True),
    case('no_radius', 'Both radii 0 are refused.', 6, [0, 0], 5, refused=True),
    case('no_height', 'A height of 0 is refused.', 6, [5, 5], 0, refused=True),
]
