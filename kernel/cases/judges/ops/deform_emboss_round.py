# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Emboss on a round face: outlines and reliefs raised from and sunk into cylinders, cones, balls and rings.

`base`, `size` and `at` say the body, `seat` the point of the face where the origin of the stamp lands, `dir` where
its x leads. `areas`, `height`, `slope` (degrees) and `relief` say the stamp, see `ops/deform_wrap_help`.

OpenCascade: rectangles on cylinders and discs on balls are sections of revolution and built exactly; the other stamps
are spline faces through the mapped places. OpenSCAD: polyhedra of the mapped grid.
"""
import math

import numpy as np

import occt
from ops.deform_wrap_help import (DEEP, arr, base_shape, base_surface, by_hand, carried, disc, emboss_case, height_of,
                                  on_surface, plain, rect, simpson, sunk)


def ring_sector(p):
    """A rectangle on a cylinder: a part of a turn of a rectangle."""
    surface, shape = base_surface(p), base_shape(p)
    carried(p, surface, shape)
    h, r = height_of(p), surface.r
    out = r + surface.side * h if not sunk(p) else r - surface.side * h
    back = r - surface.side * DEEP if not sunk(p) else r + surface.side * DEEP
    corners = np.array(p.areas[0][2:]).reshape(-1, 2)
    (x0, y0), (x1, y1) = corners.min(axis=0), corners.max(axis=0)
    w = surface.way(np.array([[x0, y0], [x1, y1]]))
    around = arr(-math.sin(surface.angle), math.cos(surface.angle), 0)
    turns = np.sort(surface.angle + w @ around / r)
    levels = np.sort(surface.p[2] + w[:, 2])
    section = occt.polygon([(back, 0, levels[0]), (out, 0, levels[0]), (out, 0, levels[1]), (back, 0, levels[1])])
    tool = occt.turned(occt.revolve(section, math.degrees(turns[1] - turns[0])), math.degrees(turns[0]))
    tool = occt.moved(tool, (surface.c[0], surface.c[1], 0))
    return (occt.cut if sunk(p) else occt.join)(shape, tool)


def cap(p):
    """A disc in the middle of the seat on a ball: a cap of a shell of the angle r / R around the axis of the seat."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt
    surface, shape = base_surface(p), base_shape(p)
    carried(p, surface, shape)
    h, big = height_of(p), surface.r
    low, high = (big - h, big + DEEP) if sunk(p) else (big - DEEP, big + h)
    t = p.areas[0][4] / big
    at = lambda r, a: (r * math.sin(a), 0, r * math.cos(a))
    arc = lambda r, a, b: BRepBuilderAPI_MakeEdge(
        gp_Circ(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 1, 0), gp_Dir(0, 0, 1)), r), a, b).Edge()
    from ops.deform_wrap_help import face, wire
    edges = [occt.line(at(low, 0), at(high, 0)), arc(high, 0, t), occt.line(at(high, t), at(low, t)), arc(low, 0, t)]
    tool = occt.revolve(face(wire(edges)))
    n = surface.n
    axis = np.cross((0, 0, 1), n)
    if np.linalg.norm(axis) > 1e-9:
        tool = occt.turned(tool, math.degrees(math.acos(n[2])), axis)
    tool = occt.moved(tool, surface.c)
    return (occt.cut if sunk(p) else occt.join)(shape, tool)


PIN = dict(base='pin', size=[10, 30], seat=[0, 10, 15], dir=[-1, 0, 0])
TUBE = dict(base='tube', size=[20, 14, 30], seat=[0, 14, 15], dir=[-1, 0, 0])
CONE = dict(base='cone', size=[16, 6, 24], seat=[0, 11, 12], dir=[-1, 0, 0])
BALL = dict(base='ball', size=[15], seat=[0, 15, 0], dir=[-1, 0, 0])
RING = dict(base='ring', size=[25, 8], seat=on_surface('ring', [25, 8], [0, 0, 0], u=math.pi / 2, v=0.0), dir=[-1,
    0, 0])


def given(base, areas, height, **more):
    return dict(base, areas=areas, height=height, **more)


def case(name, why, params, formula=True, **more):
    return emboss_case(name, why, params, formula=by_hand({'bodies': 1}) if formula is True else formula, **more)


CASES = [
    case('cylinder_raised', 'A rectangle raised around a cylinder: its top is wider than its foot.',
         given(PIN, [rect(-6, -4, 6, 4)], 1.5), occt_=ring_sector),
    case('cylinder_sunk', 'A rectangle sunk into a cylinder: its floor is narrower than its mouth.',
         given(PIN, [rect(-6, -4, 6, 4)], 1.5, relief='cut'), occt_=ring_sector),
    case('cylinder_disc', 'A disc around a cylinder is no circle in space.', given(PIN, [disc(0, 0, 5)], 1.0)),
    case('cylinder_turned', 'A rectangle whose sides run at 30 degrees to the axis: its sides are helices.',
         dict(given(PIN, [rect(-6, -3, 6, 3)], 1.0), dir=[-math.cos(0.5236), 0.0, math.sin(0.5236)])),
    case('cylinder_leaning', 'Leaning walls around a cylinder, raised.', given(PIN, [rect(-7, -5, 7, 5)], 1.5,
        slope=15)),
    case('cylinder_leaning_hole', 'A frame with leaning walls sunk into a cylinder: its hole grows.',
         given(PIN, [rect(-7, -6, 7, 6), rect(-3, -2, 3, 2, 1)], 1.0, slope=10, relief='cut')),
    case('cylinder_several', 'Three areas at once, one of them an L.',
         given(PIN, [rect(-9, 2, -3, 8), disc(5, 4, 3), [0, 0, -7, -8, 7, -8, 7, -5, -3, -5, -3, -1, -7, -1]], 1.0)),
    case('cylinder_almost_around', 'A band that ends 4 % of a turn before it would meet itself.',
         given(PIN, [rect(-30.1069, -3, 30.1069, 3)], 1.0), n1=(46, 6)),
    case('cylinder_far', 'The pin lies ten metres from the origin.',
         dict(given(PIN, [rect(-6, -4, 6, 4)], 1.5), at=[10000, -8000, 6000], seat=[10000, -7990, 6015]),
         no_scad='OpenSCAD moves corners to a grid and counts with 24 bits, which leaves too little there'),
    case('tube_inside_raised', 'Raised inside a tube: the heights lead to the axis.', given(TUBE, [rect(-7, -5, 7,
        5)], 1.5)),
    case('tube_inside_sunk', 'A disc sunk into the inner wall of a tube.', given(TUBE, [disc(0, 0, 6)], 2.0,
        relief='cut')),
    case('cone_raised', 'A rectangle on a cone: unrolled it is a piece of a flat sector.',
         given(CONE, [rect(-5, -4, 5, 4)], 1.0)),
    case('cone_sunk_leaning', 'A disc with leaning walls sunk into a cone.',
         given(CONE, [disc(1, 0, 4)], 1.2, slope=20, relief='cut')),
    case('ball_disc', 'A disc on a ball is a cap, whose rim lies r / R from the seat.', given(BALL, [disc(0, 0, 8)],
        2.0),
         occt_=cap),
    case('ball_disc_sunk', 'The same sunk, at a seat away from the axis of the ball.',
         dict(given(BALL, [disc(0, 0, 6)], 1.5, relief='cut'), seat=[9.0, 0.0, 12.0], dir=[0, 1, 0]), occt_=cap),
    case('ball_square', 'A square on a ball: its sides are no great circles.', given(BALL, [rect(-7, -7, 7, 7)], 1.0)),
    case('ball_tiny_on_huge', 'A stamp of half a millimetre on a ball of 400 mm.',
         dict(base='ball', size=[200], seat=[0, 200, 0], dir=[-1, 0, 0], areas=[rect(-0.25, -0.25, 0.25, 0.25)],
             height=0.2),
         no_scad='the facets of so large a ball change far more than the stamp adds'),
    case('ring_raised', 'A rectangle on the outside of a ring: straightest lines bend back to the equator.',
         given(RING, [rect(-8, -4, 8, 4)], 1.0), formula=None),
    case('ring_sunk_disc', 'A disc sunk into the top of a ring, where it curves like a saddle towards the hole.',
         dict(base='ring', size=[25, 8], seat=on_surface('ring', [25, 8], [0, 0, 0], u=math.pi / 2, v=1.9),
              dir=[-1, 0, 0], areas=[disc(0, 0, 5)], height=1.5, relief='cut'), formula=None),
    case('cylinder_relief_frustum', 'A relief of revolution raised around a cylinder.', dict(PIN, frustum=[0, 0, 6,
        3, 2]),
         formula=lambda p: {'volume': plain(p) + simpson(lambda z: math.pi * (6 - 1.5 * z) ** 2 * (1 + z / 10), 0, 2)}),
    case('ball_relief_bowl', 'A cap of a ball hollowed into a ball.', dict(BALL, seat=[9.0, 0.0, 12.0], dir=[0, 1,
        0], dome=[0, 0, 7, 2.5], relief='cut'),
         formula=None, exact=True),

    case('over_the_end', 'The stamp runs over the end of the cylinder.',
         given(PIN, [rect(-4, 10, 4, 18)], 1.0), refused=True),
    case('over_the_tip', 'The stamp runs over the tip of a cone.',
         dict(base='cone', size=[16, 0, 24], seat=[0, 2, 21], dir=[-1, 0, 0], areas=[rect(-3, -4, 3, 4)], height=1.0),
         refused=True),
    case('longer_than_around', 'Longer than once around the cylinder, it would lie on itself.',
         given(PIN, [rect(-33, -3, 33, 3)], 1.0), refused=True),
    case('over_a_hole', 'A hole through the pin lies wholly inside the stamp.',
         dict(given(PIN, [rect(-6, -6, 6, 6)], 1.0), drill=[[0, 0, 19, 0, 1, 0, 1.5, 20]]), refused=True),
    case('height_zero', 'Nothing to raise.', given(PIN, [rect(-4, -4, 4, 4)], 0.0), refused=True),
]
