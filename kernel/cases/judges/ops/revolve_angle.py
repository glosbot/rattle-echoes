# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: solids by a part of a turn, from any start."""
import os
import sys
from math import pi, sqrt
from types import SimpleNamespace

sys.path.append(os.path.dirname(__file__))

import occt  # noqa: E402
from judge import Case  # noqa: E402
from revolve_outline import (ARC, LINE, OVAL, SCAD, SCAD_HOLE, SCAD_START, SPLINE, by_hand, path, polygon,  # noqa: E402
                             turned)

# A part of a turn needs a whole number of facets in OpenSCAD: angle * fn / 360.
FN = (48, 96, 192)


def one_turn_at_most(p):
    """`occt.revolve` takes every angle from 360 on for a full turn, so the refusal is made here."""
    if not 0 < p.angle <= 360:
        raise occt.Refused('revolve: an angle of %g degrees is not more than nothing and at most a turn' % p.angle)
    return turned(p)


def left_by_hand(p):
    """For an outline of lines and arcs at negative x. `by_hand` wants x >= 0: the same body is the mirrored outline,
    turned from half a turn later."""
    mirrored = []
    for piece in p.outline:
        if piece[0] == LINE:
            _, a, b, c, d = piece
            mirrored.append([LINE, -a, b, -c, d])
        else:
            _, x, y, r, begin, end = piece
            mirrored.append([ARC, -x, y, r, 180 - begin, 180 - end])
    return by_hand(SimpleNamespace(outline=mirrored, angle=p.angle, start=getattr(p, 'start', 0) + 180))


# A straight back beside the axis and a half circle outwards.
D = [[LINE, 4, 3, 4, -3], [LINE, 4, -3, 7, -3], [ARC, 7, 0, 3, -90, 90], [LINE, 7, 3, 4, 3]]
# A trapezium with one side on the axis.
STUMP = path((0, 0), (9, 0), (5, 7), (0, 7)) + [[LINE, 0, 7, 0, 0]]


def with_counts(faces, edges, formula=by_hand):
    return lambda p: {**formula(p), 'bodies': 1, 'faces': faces, 'edges': edges}


CASES = [
    Case('quarter', 'A quarter of a turn of a straight back with a half circle: two flat ends.',
         dict(outline=D, angle=90), occt=turned, scad=SCAD, fn=FN, formula=by_hand),
    Case('half_exactly', 'Half a turn of half an ellipse on the axis: the two ends lie in one plane and are one face.',
         dict(outline=[[OVAL, 0, 0, 8, 4, 0, -90, 90], [LINE, 0, 4, 0, -4]], angle=180), occt=turned, scad=SCAD,
         fn=FN, formula=with_counts(2, 1)),
    Case('symmetric', 'As far to one side as to the other: a spline beside the axis from -45 to 45 degrees.',
         dict(outline=[[LINE, 3, 0, 8, 0], [SPLINE, 3, 8, 0, 11, 3, 9, 5, 10, 8, 12, 10], [LINE, 12, 10, 3, 10],
                       [LINE, 3, 10, 3, 0]], angle=90, start=-45), occt=turned, scad=SCAD_START, fn=FN,
         formula=by_hand),
    Case('two_sides', '40 degrees to one side and 70 to the other: a slot of two arcs.',
         dict(outline=[[LINE, 5, -2, 9, -2], [ARC, 9, 0, 2, -90, 90], [LINE, 9, 2, 5, 2], [ARC, 5, 0, 2, 90, 270]],
              angle=110, start=-40), occt=turned, scad=SCAD_START, fn=(72, 144, 288), formula=by_hand),
    Case('three_quarters', 'More than half a turn of a parabola that reaches the axis: the ends meet at the axis only.',
         dict(outline=[[4, 0, 0, 10, 0, 0, 12], [LINE, 0, 12, 0, 0]], angle=270), occt=turned, scad=SCAD, fn=FN,
         formula=by_hand, wider={'inertia': 5e-5}, wider_why='OpenCascade integrates the surface of the turned parabola '
         'roughly: its product of inertia xy is off by 0.14. The formula and OpenSCAD agree on 519.536'),
    Case('almost_full', 'A turn that lacks a tenth of a degree: two flat ends very close to each other.',
         dict(outline=polygon((6, 0), (10, 0), (9, 5), (6, 5)), angle=359.9), occt=turned, scad=SCAD,
         fn=(360, 720, 1440), formula=with_counts(6, 12),
         wider={'inertia': 5e-5}, wider_why='OpenCascade integrates the two moments across the axis roughly, 28836.57 and '
         '28818.55 where the formula and OpenSCAD agree on 28835.09 and 28820.04'),
    Case('tiny_angle', 'Half a degree only: a thin slice whose ends nearly coincide.',
         dict(outline=D, angle=0.5), occt=turned, scad=SCAD, fn=(720, 1440, 2880), formula=with_counts(6, 10)),
    Case('late_start', 'A part of a ring of elliptical section that begins at 200 degrees.',
         dict(outline=[[OVAL, 9, 1, 3, 2, 20, 0, 360]], angle=75, start=200), occt=turned, scad=SCAD_START, fn=FN,
         formula=with_counts(3, 2)),
    Case('with_hole', 'A block with a round hole in its outline, a third of a turn: a curved tunnel open at both ends.',
         dict(outline=polygon((4, -4), (12, -4), (12, 4), (4, 4)), hole=[[ARC, 8, 0, 2, 360, 0]], angle=120),
         occt=turned, scad=SCAD_HOLE, fn=FN, formula=with_counts(7, 14)),
    Case('left_of_axis', 'An outline at negative x turns the same way about the axis, here from +z.',
         dict(outline=[[LINE, -4, -3, -4, 3], [LINE, -4, 3, -7, 3], [ARC, -7, 0, 3, 90, 270],
                       [LINE, -7, -3, -4, -3]], angle=75, start=20), occt=turned, scad=SCAD_START, fn=FN,
         formula=left_by_hand),
    Case('small_and_far', 'A round bead of 1 mm at a radius of 500 mm: rounding must not eat it.',
         dict(outline=[[ARC, 500, 0, 0.5, 0, 360]], angle=30), occt=turned,
         no_scad='it writes six digits, here a thousandth of a millimetre', formula=with_counts(3, 2)),
    Case('full_from_77', 'A full turn that begins at 77 degrees: no ends and no edge from the start.',
         dict(outline=path((0, 0), (7, 0), (4, 5), (0, 5), (0, 0)), angle=360,
              start=77), occt=turned, scad=SCAD_START,
         fn=(360, 720, 1440),  # a facet corner lies at every quarter, so that the box of the facets is exact
         formula=with_counts(3, 2),
         wider={'inertia': 1e-4}, wider_why='OpenCascade integrates flat discs roughly: this body, round about its axis, '
         'gets 5070.02 and 5070.55 across it. The formula and OpenSCAD agree on 5070.29 for both'),
    Case('no_angle', 'A turn by nothing has to be refused.',
         dict(outline=D, angle=0), occt=one_turn_at_most, refused=True),
    Case('over_a_turn', 'More than a full turn has to be refused: the body would run into itself.',
         dict(outline=D, angle=400), occt=one_turn_at_most, refused=True),
]
