# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: a flat face of a body, turned around one of its edges.

The body is `plan` raised by `height`. Its upper face turns around the piece `edge` of the plan, right-handed around the
way along the plan, which lifts it out of the body, from the first of `angles` to the second. `body` is 1 when both are
joined, -1 when the turned one is cut out, and 0 when it is taken alone.
"""
import os
import sys
from math import hypot
from types import SimpleNamespace

sys.path.append(os.path.dirname(__file__))

from judge import Case  # noqa: E402
from occt import Refused, cut, extrude, join, moved, revolve  # noqa: E402
from revolve_outline import ARC, LINE, SCAD_POINTS, SCAD_QUARTERS, SPLINE, area, by_hand, polygon  # noqa: E402

RECTANGLE = polygon((0, 0), (10, 0), (10, 6), (0, 6))


def frame(p):
    """The point where the edge begins, and its direction."""
    _, x, y, u, v = p.plan[p.edge]
    size = hypot(u - x, v - y)
    return (x, y), ((u - x) / size, (v - y) / size)


def lifted(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
    from occt import turned as turn
    if p.plan[p.edge][0] != LINE:
        raise Refused('the edge is no line')
    (x, y), (dx, dy) = frame(p)
    for row in p.plan:
        if row[0] == LINE and (row[2] - y) * dx - (row[1] - x) * dy < -1e-9:
            raise Refused('the face reaches over the axis')
    at, along = (x, y, p.height), (dx, dy, 0)
    low, high = p.angles
    face = moved(area(p.plan), (0, 0, p.height))
    alone = BRepBuilderAPI_NurbsConvert(revolve(face, high - low, at, along), True).Shape()
    alone = turn(alone, low, along, at) if low else alone
    if not p.body:
        return alone
    whole = extrude(area(p.plan), (0, 0, p.height))
    return (join if p.body > 0 else cut)(whole, alone)


SCAD = SCAD_POINTS + SCAD_QUARTERS + """
e = plan[edge];
d = [e[3] - e[1], e[4] - e[2]] / norm([e[3] - e[1], e[4] - e[2]]);
l = [-d[1], d[0]];
module lifted() {
    multmatrix([[l[0], 0, d[0], e[1]], [l[1], 0, d[1], e[2]], [0, 1, 0, height], [0, 0, 0, 1]])
        scale(1 / 256) quarters(angles[0], angles[1])
        polygon([for (p = points(plan)) let (q = p - [e[1], e[2]], r = q * l) 256 * [abs(r) < 1e-9 ? 0 : r, q * d]]);
}
module whole() { scale(1 / 256) linear_extrude(256 * height) polygon(256 * points(plan)); }
if (body == 0) lifted();
if (body > 0) union() { whole(); lifted(); }
if (body < 0) difference() { whole(); lifted(); }
"""


def by_moments(p):
    """Pappus: the angle times the first moment of the face about the edge, with or without the body."""
    (x, y), (dx, dy) = frame(p)

    def seen(row):
        # Lines and circles only: the distance from the edge and the way along it.
        spot = lambda u, v: [(v - y) * dx - (u - x) * dy, (u - x) * dx + (v - y) * dy]  # noqa: E731
        return [LINE, *spot(*row[1:3]), *spot(*row[3:5])]
    plan = [seen(row) for row in p.plan]
    low, high = p.angles
    alone = by_hand(SimpleNamespace(outline=plan, angle=high - low))
    if not p.body:
        return {'volume': alone['volume'], 'area': alone['area']}
    return {'volume': alone['volume'] + size(p.plan) * p.height}


def size(plan):
    return sum(r[1] * r[4] - r[3] * r[2] for r in plan) / 2


def given(plan, edge, angles, height=4, body=0):
    return dict(plan=plan, edge=edge, height=height, angles=angles, body=body)


def case(name, why, params, **more):
    return Case(name, why, params, **{**dict(occt=lifted, scad=SCAD, formula=by_moments), **more})


CASES = [
    case('lid', 'A rectangle lifted by a quarter: a wedge with a round back.', given(RECTANGLE, 0, [0, 90])),
    case('lid_on_its_box', 'The same, joined to the body: the face that has turned is gone.',
         given(RECTANGLE, 0, [0, 90], body=1)),
    case('other_edge', 'Around the short side, by 40 degrees.', given(RECTANGLE, 1, [0, 40]), fn=(72, 144, 288)),
    case('more_than_half', 'By 220 degrees: the turned face runs into its own body, which is joined.',
         given(RECTANGLE, 0, [0, 220], height=9, body=1), formula=None),
    case('pressed_in', 'By an angle below 0, cut out of the body: a round hollow.',
         given(RECTANGLE, 0, [-30, 0], height=9, body=-1), formula=None),
    case('both_sides', 'Out of the body and into it, alone.', given(RECTANGLE, 2, [-25, 65])),
    case('slanted_edge', 'Around an edge that lies along no axis.',
         given(polygon((0, 0), (8, 3), (5, 9), (-1, 5)), 0, [0, 70]), fn=(72, 144, 288)),
    case('triangle', 'The far side is a corner: a cone on both sides.',
         given(polygon((0, 0), (9, 0), (4, 7)), 0, [0, 120])),
    case('rounded', 'A face with an arc opposite the edge: the arc leaves a part of a ring.',
         given([[LINE, 0, 0, 8, 0], [LINE, 8, 0, 8, 3], [ARC, 4, 3, 4, 0, 180], [LINE, 0, 3, 0, 0]], 0, [0, 100]),
         formula=None, fn=(72, 144, 288)),
    case('half_disc', 'An arc from one end of the edge to the other: a part of a ball.',
         given([[LINE, -5, 0, 5, 0], [ARC, 0, 0, 5, 0, 180]], 0, [0, 75]),
         formula=lambda p: {'volume': 4 / 3 * 3.141592653589793 * 125 * 75 / 360, 'faces': 3, 'edges': 3}),
    case('spline_side', 'A face with a spline: a turned spline surface.',
         given([[LINE, 0, 0, 9, 0], [LINE, 9, 0, 9, 4], [SPLINE, 3, 9, 4, 7, 9, 3, 3, 0, 6], [LINE, 0, 6, 0, 0]], 0,
               [0, 90]), formula=None),
    case('tiny', 'By one degree: a thin wedge.', given(RECTANGLE, 0, [0, 1]), scad=None,
         no_scad='it writes six digits, too few for a wedge of 0.1 mm'),
    case('bent_edge', 'An arc is no axis.',
         given([[LINE, -5, 0, 5, 0], [ARC, 0, 0, 5, 0, 180]], 1, [0, 75]), refused=True, scad=None, formula=None),
    case('inner_corner', 'The face reaches over the line of the edge on the other side.',
         given(polygon((0, 0), (10, 0), (10, 8), (5, 8), (5, 3), (0, 3)), 4, [0, 60]), refused=True, scad=None,
         formula=None),
]
