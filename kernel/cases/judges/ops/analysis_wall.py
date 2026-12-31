# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Walls and gaps: how thick a body is behind a place of its skin, by a ray and by the largest ball."""
import math

from judge import Case
from ops.analysis_help import Spot, ball, first_hit, shape, skin

NO_SCAD = 'OpenSCAD has no distances and no rays'


def numbers(p):
    body = shape(p.shape, p.size)
    faces = skin(body)
    found = {}
    for i, (point, way) in enumerate(zip(p.points, p.ways)):
        spot = Spot(body, point, way)
        along = spot.normal if p.gap else [-x for x in spot.normal]
        hit = first_hit(faces, spot.point, along)
        if hit is not None:
            found['ray%d' % i] = hit
        found['ball%d' % i] = ball(faces, spot.point, along, hit if hit is not None else p.most)
    return found


def case(name, why, word, size, places, gap=0, most=100.0, formula=None):
    """`places` are pairs of a point and the direction in which its face looks."""
    return Case(name, why, dict(shape=word, size=size, points=[list(map(float, p)) for p, _ in places],
                                ways=[list(map(float, w)) for _, w in places], gap=gap, most=most),
                occt=numbers, no_scad=NO_SCAD, formula=formula)


def around(r, angle, z=20.0, cx=0.0):
    return (cx + r * math.cos(angle), r * math.sin(angle), z), (math.cos(angle), math.sin(angle), 0)


def ellipse_at(a, b, t, z):
    return (a * math.cos(t), b * math.sin(t), z), (math.cos(t) / a, math.sin(t) / b, 0)


ANGLE = math.radians(30)

CASES = [
    case('plate', 'Parallel faces: ray and ball are the thickness.', 'box', [100.0, 60.0, 3.0],
         [((40, 30, 3), (0, 0, 1)), ((10, 10, 0), (0, 0, -1))], formula=lambda p: {'ray0': 3.0, 'ball0': 3.0}),
    case('wedge', 'Beside the edge of a wedge the ball is thinner than the ray by the tangent of half the angle.', 'wedge',
         [50.0, 30.0, 100.0], [((s, 0, 50), (0, -1, 0)) for s in (3.0, 17.0, 30.0)],
         formula=lambda p: {'ray0': 3 * math.tan(ANGLE), 'ball1': 34 * math.tan(ANGLE / 2)}),
    case('eccentric_tube', 'A tube whose hole lies beside its axis: the thickness changes round about.', 'tube',
         [10.0, 6.0, 2.0, 40.0], [around(10, a) for a in (0.0, 1.0, 2.0, math.pi)],
         formula=lambda p: {'ball0': 2.0, 'ray0': 2.0}),
    case('cone', 'A solid cone: the ball rests on the other side of the wall or on the base.', 'cone', [10.0, 4.0, 12.0],
         [((7 * math.cos(a), 7 * math.sin(a), 6), (math.cos(a), math.sin(a), 0.5)) for a in (0.0, 2.0)]),
    case('ball_in_cube', 'A ball-shaped hollow under a flat face.', 'cubeball', [10.0, 5.0],
         [((0, 0, 10), (0, 0, 1)), ((2, 0, 10), (0, 0, 1)), ((3, 1, 10), (0, 0, 1))],
         formula=lambda p: {'ball0': 5.0, 'ball1': 79.0 / 15.0, 'ray0': 5.0}),
    case('rod', 'In a rod every direction across is as thick: the ball is its width.', 'rod', [4.0, 40.0],
         [around(4, 0.0), around(4, 1.0)], formula=lambda p: {'ball0': 8.0, 'ray0': 8.0}),
    case('sphere', 'A ball is as thick as it is wide everywhere.', 'sphere', [7.0],
         [((7, 0, 0), (1, 0, 0)), ((0, 7, 0), (0, 1, 0))], formula=lambda p: {'ball0': 14.0, 'ray1': 14.0}),
    case('ring', 'A ring surface from outside, inside and above.', 'torus', [10.0, 3.0],
         [((13, 0, 0), (1, 0, 0)), ((7, 0, 0), (-1, 0, 0)), ((0, 10, 3), (0, 0, 1))],
         formula=lambda p: {'ball0': 6.0, 'ball1': 6.0, 'ray2': 6.0}),
    case('elliptical_rod', 'Away from the ends of its axes the ball of an elliptical rod is not along the normal to the end.',
         'ellipse', [10.0, 4.0, 80.0], [ellipse_at(10, 4, t, 40) for t in (math.pi / 2, 1.2, 0.7)],
         formula=lambda p: {'ball0': 8.0, 'ray0': 8.0}),
    case('drilled_plate', 'A plate with a hole: far from the hole and beside it.', 'drilled',
         [40.0, 30.0, 10.0, 20.0, 15.0, 5.0], [((3, 3, 10), (0, 0, 1)), ((8, 15, 10), (0, 0, 1)),
                                                ((25, 15, 5), (-1, 0, 0))],
         formula=lambda p: {'ray1': 10.0, 'ball1': 10.0, 'ray2': 15.0}),
    case('slot', 'A gap between two walls, and the ball on its floor between them.', 'slot',
         [40.0, 20.0, 20.0, 10.0, 5.0], [((15, 10, 15), (1, 0, 0)), ((20, 10, 5), (0, 0, 1))], gap=1,
         formula=lambda p: {'ray0': 10.0, 'ball0': 10.0, 'ball1': 10.0}),
    case('hole', 'A gap in a round hole: as wide as the hole in every direction.', 'tube', [10.0, 6.0, 0.0, 40.0],
         [((6, 0, 20), (-1, 0, 0)), ((0, 6, 7), (0, -1, 0))], gap=1,
         formula=lambda p: {'ray0': 12.0, 'ball1': 12.0}),
    case('leg_of_l', 'The leg of an L: thin beside the corner of the two legs.', 'lshape', [40.0, 30.0, 5.0, 20.0],
         [((20, 0, 10), (0, -1, 0)), ((3, 0, 10), (0, -1, 0))], formula=lambda p: {'ray0': 5.0, 'ball0': 5.0}),
]
