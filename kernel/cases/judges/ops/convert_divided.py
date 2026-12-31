# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Divided faces and Bezier patches, counted: how many there are, and the sizes of the largest and the smallest."""
import os
import sys
from math import asin, cos, pi, radians

from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.Geom import Geom_CylindricalSurface, Geom_Plane, Geom_SphericalSurface, Geom_ToroidalSurface
from OCP.TopAbs import TopAbs_FACE
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from convert_whole import BALL, BORED, CONE, FAR, HALF, LEANING, PLATE, RING, ROD, TINY, body, divided  # noqa: E402

from judge import Case  # noqa: E402
from occt import edges, parts, surface_of  # noqa: E402

BLOCK = [[1, 0, 0, 0, 0, 10, 20, 5]]


def counted(shape):
    """`judge.py` joins the neighbours on one surface in a shape. So the parts are counted here."""
    areas = [surface_of(face).Mass() for face in parts(shape, TopAbs_FACE)]
    real = [edge for edge in edges(shape) if not BRep_Tool.Degenerated_s(edge)]
    return {'parts': len(areas), 'lines': len(real), 'whole': sum(areas), 'largest': max(areas), 'smallest': min(areas)}


def patches(surface, us, vs):
    """The second way, for divisions that OpenCascade makes otherwise: each part is a face of its own between two u and two v."""
    return [surface_of(BRepBuilderAPI_MakeFace(surface, a, b, c, d, 1e-7).Face()).Mass()
            for a, b in zip(us, us[1:]) for c, d in zip(vs, vs[1:])]


def summed(areas):
    return {'parts': len(areas), 'whole': sum(areas), 'largest': max(areas), 'smallest': min(areas)}


def even(count, first=0.0, last=2 * pi):
    return [first + (last - first) * k / count for k in range(count + 1)]


def one(name, why, pieces, way, by=(0,), formula=None, other=None):
    occt = (lambda p: summed(other())) if other else lambda p: counted(divided(body(p.pieces), p.way, p.by))
    return Case(name, why, dict(pieces=pieces, way=way, by=list(by)), occt=occt, scad=None, no_scad='it knows no faces',
                formula=(lambda p: formula) if formula else None)


WORLD = gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))
BALL_7, RING_10, ROD_5, FLAT = (Geom_SphericalSurface(WORLD, 7), Geom_ToroidalSurface(WORLD, 10, 3), Geom_CylindricalSurface(WORLD, 5),
                                Geom_Plane(WORLD))


def block_parts(counts):
    """The sides of the block of 10 by 20 by 5, each divided along its first and its second direction."""
    return [area for (a, b), (n, m) in zip(((10, 20), (10, 5), (20, 5)), counts)
            for area in 2 * patches(FLAT, even(n, 0, a), even(m, 0, b))]


# OpenCascade's own division by an angle cuts around the axis only; its division by numbers leaves 34 beside 33 mm² on one side;
# by an area it takes 18 parts where 14 are enough; and its Bezier patches reach around thirds of a turn, ours around quarters.
QUARTERS, ACROSS = even(4), even(2, -pi / 2, pi / 2)
RIM = asin((65 ** 0.5) / 9)
BELT = [2 * pi * 49 * (cos(radians(a)) - cos(radians(b))) for a, b in ((0, 60), (60, 120))]
RING_STRIP = [2 * pi * (10 * pi / 2 * 3 + s * 9) / 4 for s in (1, -1)]

CASES = [
    one('rod_quarters', 'At most 90 degrees: a whole turn in four.', ROD, 'angle', [90], {'parts': 6, 'largest': 30 * pi, 'smallest': 25 * pi, 'whole': 170 * pi}),
    one('rod_in_five', 'At most 80 degrees: 4.5 parts are five.', ROD, 'angle', [80], {'parts': 7, 'largest': 25 * pi, 'smallest': 24 * pi}),
    one('ball_eighths', 'A ball is cut around and across.', BALL, 'angle', [90], {'parts': 8, 'largest': 49 * pi / 2, 'smallest': 49 * pi / 2},
        other=lambda: patches(BALL_7, QUARTERS, ACROSS)),
    one('ring_sixteenths', 'A ring is cut around and across.', RING, 'angle', [90], {'parts': 16, 'whole': 120 * pi ** 2, 'largest': RING_STRIP[0], 'smallest': RING_STRIP[1]},
        other=lambda: patches(RING_10, QUARTERS, QUARTERS)),
    one('half_ring_angle', 'Half a turn in three, the tube in six.', HALF, 'angle', [60], {'parts': 3 * 6 + 2},
        other=lambda: patches(RING_10, even(3, 0, pi), even(6)) + 2 * [9 * pi]),
    one('bored_angle', 'What is left of a ball beside a bore.', BORED, 'angle', [90], {'parts': 4 * 2 + 4, 'whole': 4 * pi * 65 ** 0.5 * (9 + 4), 'smallest': 4 * pi * 65 ** 0.5},
        other=lambda: patches(Geom_SphericalSurface(WORLD, 9), QUARTERS, even(2, -RIM, RIM))
        + patches(Geom_CylindricalSurface(WORLD, 4), QUARTERS, [0, 2 * 65 ** 0.5])),
    one('block_angle', 'Planes do not turn.', BLOCK, 'angle', [10], {'parts': 6, 'largest': 200, 'smallest': 50}),
    one('leaning_angle', 'No axis of the world.', LEANING, 'angle', [90], {'parts': 6, 'largest': 30 * pi, 'smallest': 16 * pi}),
    one('rod_closed', 'A whole turn in two: no seam any more.', ROD, 'closed', [2], {'parts': 4, 'lines': 6, 'largest': 60 * pi}),
    one('cone_closed', 'In three from the tip.', CONE, 'closed', [3], {'parts': 4, 'lines': 6}),
    one('ring_closed', 'Closed both ways.', RING, 'closed', [2], {'parts': 4, 'lines': 8, 'whole': 120 * pi ** 2}),
    one('plate_closed', 'Only the walls of the holes are closed.', PLATE, 'closed', [2], {'parts': 10}),
    one('far_closed', 'Ten metres away.', FAR, 'closed', [2], {'parts': 8}),
    one('tiny_closed', 'A hole of 1 mm in a plate of 200 mm.', TINY, 'closed', [4], {'parts': 10, 'smallest': 2 * pi}),
    one('block_parts', 'Each side in 2 by 3.', BLOCK, 'parts', [2, 3], {'parts': 36, 'largest': 200 / 6, 'smallest': 50 / 6},
        other=lambda: block_parts([(2, 3)] * 3)),
    one('ball_parts', 'Four around and three across.', BALL, 'parts', [4, 3], {'parts': 12, 'largest': BELT[1] / 4, 'smallest': BELT[0] / 4}),
    one('block_area', 'No part above 50 mm².', BLOCK, 'area', [50], {'parts': 14, 'largest': 50, 'smallest': 50},
        other=lambda: block_parts([(2, 2), (1, 1), (1, 2)])),
    one('rod_beziers', 'Each patch covers a quarter of a turn.', ROD, 'beziers', formula={'parts': 6, 'largest': 30 * pi, 'smallest': 25 * pi},
        other=lambda: patches(ROD_5, QUARTERS, [0, 12]) + 2 * [25 * pi]),
    one('ball_beziers', 'A ball in Bezier patches.', BALL, 'beziers', formula={'parts': 8, 'largest': 49 * pi / 2, 'smallest': 49 * pi / 2},
        other=lambda: patches(BALL_7, QUARTERS, ACROSS)),
    one('ring_beziers', 'A ring in Bezier patches.', RING, 'beziers', formula={'parts': 16, 'largest': RING_STRIP[0], 'smallest': RING_STRIP[1]},
        other=lambda: patches(RING_10, QUARTERS, QUARTERS)),
    one('block_beziers', 'A plane is one patch.', BLOCK, 'beziers', formula={'parts': 6, 'largest': 200, 'smallest': 50},
        other=lambda: block_parts([(1, 1)] * 3)),
]
