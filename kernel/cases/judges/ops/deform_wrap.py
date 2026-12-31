# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Wrap: a flat body laid around a face, along its geodesics, as a body of its own.

`base`, `size` and `at` say the body whose face is wrapped around, `seat` the point of that face where the origin of
the flat body lands, `dir` where its x leads. The flat body is `areas` between the heights `z`, or `frustum` [cx, cy,
a, b, h] or `dome` [cx, cy, radius of the ball, height], see `ops/deform_wrap_help`.

OpenCascade: spline faces through the mapped places. OpenSCAD: polyhedra of the mapped grid.
"""
import math

from ops.deform_wrap_help import disc, on_surface, rect, volume_of, wrap_case

HILL = [-20.0, 6.0, -7.0, 16.0, 7.0, 8.0, 20.0, 10.0, 0.0, 12.0]
VASE = [10.0, 0.0, 18.0, 8.0, 6.0, 16.0, 12.0, 24.0]
SADDLE = [-18.0, 10.0, -6.0, 14.0, 6.0, 14.0, 18.0, 10.0, -18.0, 10.0, -6.0, 6.0, 6.0, 8.0, 18.0, 12.0, 0.0, 30.0]


def seat(base, size, u, v=0.0, **more):
    return dict(base=base, size=size, seat=on_surface(base, size, [0, 0, 0], u=u, v=v), **more)


BLOCK = dict(base='block', size=[40, 30, 8], seat=[20, 15, 8], dir=[math.cos(0.5236), math.sin(0.5236), 0.0])
PIN = dict(base='pin', size=[10, 30], seat=[0, 10, 15], dir=[-1, 0, 0])
TUBE = dict(base='tube', size=[20, 14, 30], seat=[0, 14, 15], dir=[-1, 0, 0])
CONE = dict(base='cone', size=[16, 6, 24], seat=[0, 11, 12], dir=[-1, 0, 0])
BALL = dict(base='ball', size=[15], seat=[0, 15, 0], dir=[-1, 0, 0])
RING = seat('ring', [25, 8], math.pi / 2, 0.0, dir=[-1, 0, 0])
ON_HILL = seat('hill', HILL, 0.5, 0.5, dir=[1.0, 0.0, 0.0])
ON_VASE = seat('vase', VASE, 0.5, math.pi / 2, dir=[-1.0, 0.0, 0.0])
ON_SADDLE = seat('saddle', SADDLE, 0.5, 0.5, dir=[1.0, 0.0, 0.0])
L = [0, 0, -7, -5, 7, -5, 7, -1, -2, -1, -2, 6, -7, 6]


def of(base, areas, z0=0.0, z1=1.5, **more):
    return dict(base, areas=areas, z=[z0, z1], **more)


def case(name, why, params, exact=True, **more):
    if exact:
        counts = exact if isinstance(exact, dict) else {}
        more['formula'] = lambda p: dict(counts, volume=volume_of(p))
    return wrap_case(name, why, params, **more)


CASES = [
    case('on_a_plane', 'On a flat face the body is only moved there and turned.', of(BLOCK, [L]), exact=False),
    case('bar_on_a_pin', 'A block around a cylinder is a piece of a tube.', of(PIN, [rect(-8, -3, 8, 3)], 0.0, 2.0),
         exact={'bodies': 1}),
    case('holed_plate_on_a_pin', 'An outline with a round hole, which is no circle in space afterwards.',
         of(PIN, [rect(-9, -7, 9, 7), disc(1, 0, 4, 1)])),
    case('almost_around', 'A band that ends 4 % of a turn before it would meet itself.',
         of(PIN, [rect(-30.1069, -3, 30.1069, 3)], 0.0, 1.0), n1=(46, 6)),
    case('astride_the_face', 'The flat body reaches below its plane: it goes into the pin, too.',
         of(PIN, [rect(-6, -4, 6, 4)], -2.0, 1.0)),
    case('inside_a_tube', 'On the inner wall the heights lead to the axis.', of(TUBE, [rect(-9, -5, 9, 5)], 0.0, 2.0)),
    case('disc_on_a_cone', 'A disc around a cone, seen from the tip it gets narrower and wider.',
         of(CONE, [disc(0, 1, 5)])),
    case('l_on_a_cone', 'An L unrolled backwards onto a cone.', of(CONE, [L])),
    case('coin_on_a_ball', 'A disc on a ball is a cap.', of(BALL, [disc(0, 0, 9)])),
    case('frame_on_a_ball', 'A square frame on a ball, whose sides are no great circles.',
         of(BALL, [rect(-8, -8, 8, 8), rect(-4, -4, 4, 4, 1)], 0.0, 1.0)),
    case('tiny_on_a_huge_ball', 'Half a millimetre on a ball of 400 mm.',
         dict(base='ball', size=[200], seat=[0, 200, 0], dir=[-1, 0, 0], areas=[rect(-0.25, -0.25, 0.25, 0.25)],
             z=[0, 0.2]),
         exact={'bodies': 1},
         no_scad='OpenSCAD of 2025 makes one flat face of facets that are so nearly in one plane, 0.0003 mm beside them'),
    case('small_on_a_huge_ball', 'Two millimetres on the same ball.',
         dict(base='ball', size=[200], seat=[0, 200, 0], dir=[-1, 0, 0], areas=[rect(-1.0, -1.0, 1.0, 1.0)], z=[0, 0.2]),
         exact={'bodies': 1}, n1=2),
    case('bar_on_a_ring', 'A bar around a ring: straightest lines beside the equator bend back to it.',
         of(RING, [rect(-12, -3, 12, 3)]), exact=False),
    case('plate_on_a_hill', 'On a spline face that bends one way.', of(ON_HILL, [rect(-10, -6, 10, 6)]), exact=False),
    case('plate_on_a_vase', 'On a turned cubic, which curves both ways.', of(ON_VASE, [rect(-7, -5, 7, 5)], 0.0, 1.0),
         exact=False),
    case('several_on_a_saddle', 'Three areas at once make three bodies on a twisted face.',
         of(ON_SADDLE, [rect(-12, -10, -5, -3), disc(6, 6, 4), [0, 0, 2, -10, 10, -10, 6, -3]], 0.0, 1.0),
         exact=False),
    case('turned_on_a_saddle', 'An L turned by 40 degrees.',
         dict(of(ON_SADDLE, [L], 0.0, 1.0), dir=[math.cos(0.6981), math.sin(0.6981), 0.0]), exact=False),
    case('astride_a_saddle', 'Half below the saddle.', of(ON_SADDLE, [disc(0, 0, 7)], -1.0, 1.0), exact=False),
    case('frustum_on_a_pin', 'A relief of revolution around a cylinder.', dict(PIN, frustum=[0, 0, 6, 3, 2])),
    case('dome_on_a_saddle', 'A cap of a ball with its flat side on a twisted face.',
         dict(ON_SADDLE, dome=[1, 0, 7, 3]), exact=False),
    case('far_from_the_origin', 'Ten metres away.',
         dict(of(PIN, [rect(-8, -3, 8, 3)], 0.0, 2.0), at=[10000, -8000, 6000], seat=[10000, -7990, 6015]),
         no_scad='OpenSCAD moves corners to a grid and writes them with 24 bits, which leaves too little there'),

    case('longer_than_around', 'Longer than once around, it would lie on itself.', of(PIN, [rect(-33, -3, 33, 3)]),
         refused=True),
    case('over_the_tip', 'It reaches over the tip of a cone.',
         dict(of(dict(base='cone', size=[16, 0, 24], seat=[0, 2, 21], dir=[-1, 0, 0]), [rect(-3, -5, 3, 5)])),
         refused=True),
    case('down_to_the_axis', 'So deep below the face that the rays out of the pin cross.',
         of(PIN, [rect(-3, -3, 3, 3)], -10.5, 1.0), refused=True),
    case('beyond_the_end', 'Longer than the face: its surface ends.', of(ON_SADDLE, [rect(-30, -5, 30, 5)]),
        refused=True),
]
