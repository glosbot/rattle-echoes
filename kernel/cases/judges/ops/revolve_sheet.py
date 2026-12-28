# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve: surfaces from outlines that need not be closed, without end faces."""
import os
import sys
from math import cos, radians, sin, sqrt

sys.path.append(os.path.dirname(__file__))

import occt  # noqa: E402
from judge import Case  # noqa: E402
from revolve_outline import ARC, LINE, OVAL, SPLINE, polygon, samples, skin, turned_wire  # noqa: E402

NO_SCAD = 'it makes only solids'


def by_pappus(p):
    """Area and centre of the surface that the outline sweeps, for x >= 0."""
    angle, start = radians(p.angle), radians(getattr(p, 'start', 0))
    end = start + angle
    along = [(point, sqrt(way @ way)) for piece in p.outline for point, way in samples(piece)]
    first = sum(q[0] * d for q, d in along)
    second = sum(q[0] * q[0] * d for q, d in along)
    height = sum(q[0] * q[1] * d for q, d in along)
    return {'area': skin(p.outline, angle),
            'centre': [second * (sin(end) - sin(start)) / (angle * first), height / first,
                       -second * (cos(start) - cos(end)) / (angle * first)]}


def with_counts(faces, edges):
    return lambda p: {**by_pappus(p), 'faces': faces, 'edges': edges}


def on_one_side(p):
    """OpenCascade turns a wire across the axis into a surface that runs through itself, so the refusal is made here."""
    xs = [point[0] for piece in p.outline for point, _way in samples(piece)]
    if min(xs) < 0 < max(xs):
        raise occt.Refused('revolve: the outline crosses the axis')
    return turned_wire(p)


def sheet(name, why, faces, edges, **given):
    return Case(name, why, given, occt=turned_wire, no_scad=NO_SCAD, formula=with_counts(faces, edges))


CASES = [
    sheet('cylinder', 'A line beside the axis and parallel to it: a tube with two open rims.', 1, 2,
          outline=[[LINE, 6, 0, 6, 10]], angle=360),
    sheet('cone_part', 'A slanted line over a part of a turn: a piece of a cone with four borders.', 1, 4,
          outline=[[LINE, 9, 0, 4, 8]], angle=135, start=20),
    sheet('disc', 'A line from the axis and square to it: a flat disc with one rim and nothing at the middle.', 1, 1,
          outline=[[LINE, 0, 3, 8, 3]], angle=360),
    sheet('arc', 'Half a circle beside the axis, more than half a turn: the inner half of a ring.', 1, 4,
          outline=[[ARC, 9, 0, 4, 90, 270]], angle=200),
    sheet('ball', 'Half a circle from the axis to the axis: a whole sphere without an edge and without a volume.', 1, 0,
          outline=[[ARC, 0, 0, 5, -90, 90]], angle=360),
    sheet('bowl', 'A floor, a round corner and a wall that pass smoothly into each other: only the top rim is an edge.',
          3, 1, outline=[[LINE, 0, 0, 5, 0], [ARC, 5, 3, 3, -90, 0], [LINE, 8, 3, 8, 10]], angle=360),
    sheet('chain_part', 'A line, an arc and a line with corners between them, a quarter of a turn.', 3, 10,
          outline=[[LINE, 4, 1, 8, 0], [ARC, 8, 3, 3, -90, 0], [LINE, 11, 3, 6, 9]], angle=90, start=-30),
    sheet('oval_part', 'A piece of a slanted ellipse over a part of a turn.', 1, 4,
          outline=[[OVAL, 10, 0, 5, 3, 25, -60, 130]], angle=160),
    sheet('spline', 'A spline of degree 3 with knots beside the axis, all the way round.', 1, 2,
          outline=[[SPLINE, 3, 5, 0, 9, 4, 2, 9, 3, 14, 7, 18, 6, 21]], angle=360),
    sheet('spline_tip', 'A spline that reaches the axis at one end: a pointed hood with three borders.', 1, 3,
          outline=[[SPLINE, 2, 8, 0, 8, 6, 3, 8, 0, 13]], angle=250, start=45),
    sheet('torus', 'A full circle all the way round: a closed surface without an edge that is not a body.', 1, 0,
          outline=[[ARC, 10, 0, 3, 0, 360]], angle=360),
    sheet('tube_bend', 'A full circle over a part of a turn: a bent pipe without end faces.', 1, 2,
          outline=[[ARC, 10, 0, 3, 0, 360]], angle=150),
    sheet('square_tube', 'A closed outline of four lines: a ring of four faces that is not a body.', 4, 4,
          outline=polygon((5, 0), (9, 0), (9, 3), (5, 3)), angle=360),
    sheet('small_and_far', 'A quarter circle of 0.5 mm at a radius of 500 mm: a thin band far from the axis.', 1, 4,
          outline=[[ARC, 500, 0, 0.5, 0, 90]], angle=45),
    Case('crossing', 'An outline that reaches over the axis has to be refused.',
         dict(outline=[[LINE, -3, 0, 5, 10]], angle=360), occt=on_one_side, refused=True),
]
