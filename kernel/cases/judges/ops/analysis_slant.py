# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Slants: how faces lean, what hangs over, what can be seen and reached, and how far it is down to the next skin."""
import math

from judge import Case
from ops.analysis_help import Spot, add, dot, first_hit, is_free, shape, skin, unit

NO_SCAD = 'OpenSCAD has no normals and no rays'


def numbers(p):
    body = shape(p.shape, p.size)
    faces = skin(body)
    pull = unit(p.pull)
    found = {}
    for i, (point, way) in enumerate(zip(p.points, p.ways)):
        spot = Spot(body, point, way)
        lean = math.asin(max(-1.0, min(1.0, dot(spot.normal, pull))))
        found['slant%d' % i] = lean
        found['over%d' % i] = max(0.0, -lean)
        seen = lean > -1e-7 and first_hit(faces, add(spot.point, spot.normal, 0.01), pull) is None
        found['seen%d' % i] = int(seen)
        found['reach%d' % i] = int(lean > -1e-7 and is_free(faces, spot.point, spot.normal, pull, p.radius))
        down = 0.0
        if dot(spot.normal, pull) < -1e-7:
            hit = first_hit(faces, spot.point, [-x for x in pull], 0.01)
            if hit is None:                     # to the plane on which the body stands
                from OCP.Bnd import Bnd_Box
                from OCP.BRepBndLib import BRepBndLib
                around = Bnd_Box()
                BRepBndLib.AddOptimal_s(body, around, False, False)
                hit = dot(spot.point, pull) - around.CornerMin().Z()
            down = hit
        found['drop%d' % i] = down
    return found


def case(name, why, word, size, places, pull=(0, 0, 1), radius=1.0):
    return Case(name, why, dict(shape=word, size=size, points=[list(map(float, p)) for p, _ in places],
                                ways=[list(map(float, w)) for _, w in places], pull=list(map(float, pull)),
                                radius=radius), occt=numbers, no_scad=NO_SCAD)


def around(r, angle, z, cx=0.0, cy=0.0, out=1):
    return ((cx + r * math.cos(angle), cy + r * math.sin(angle), z),
            (out * math.cos(angle), out * math.sin(angle), 0))


T = math.tan(math.radians(10))

CASES = [
    case('box_aslant', 'A box looked at from aslant.', 'box', [10.0, 20.0, 5.0],
         [((5, 5, 5), (0, 0, 1)), ((10, 5, 2), (1, 0, 0)), ((5, 20, 2), (0, 1, 0)), ((5, 5, 0), (0, 0, -1))],
         pull=(1, 2, 3)),
    case('taper', 'The sides of a frustum lean by their draft.', 'taper', [30.0, 20.0, 10.0],
         [((15, 10 * T, 10), (0, -1, T)), ((30 - 10 * T, 15, 10), (1, 0, T)), ((15, 15, 20), (0, 0, 1))]),
    case('cone', 'A cone that stands on its narrow end hangs over all around.', 'cone', [4.0, 10.0, 12.0],
         [((7 * math.cos(a), 7 * math.sin(a), 6), (math.cos(a), math.sin(a), -0.5)) for a in (0.0, 2.0)]),
    case('sphere', 'A ball has every slant.', 'sphere', [10.0],
         [((10 * math.cos(a), 0, 10 * math.sin(a)), (math.cos(a), 0, math.sin(a))) for a in (1.4, 0.6, 0.0, -0.6, -1.4)]),
    case('ring', 'On a ring the inner half is hidden from above by nothing but itself.', 'torus', [10.0, 3.0],
         [((13, 0, 0), (1, 0, 0)), ((7, 0, 0), (-1, 0, 0)), ((10, 0, -3), (0, 0, -1)), ((10, 0, 3), (0, 0, 1))]),
    case('elliptical_rod', 'A wall along the pull, seen along it.', 'ellipse', [10.0, 4.0, 20.0],
         [((10 * math.cos(t), 4 * math.sin(t), 7), (math.cos(t) / 10, math.sin(t) / 4, 0)) for t in (0.4, 2.0)]),
    case('ledge', 'A leg under a wider top: hidden from above, its drop to the floor.', 'ledge', [0.0],
         [((4, 4, 20), (0, 0, -1)), ((4, 4, 25), (0, 0, 1)), ((10, 15, 5), (-1, 0, 0)), ((27, 15, 20), (0, 0, -1))],
         radius=1.0),
    case('slot_thick_tool', 'A ball as large as the room in a slot touches its floor.', 'slot',
         [40.0, 20.0, 20.0, 10.0, 5.0], [((20, 10, 5), (0, 0, 1)), ((15, 10, 12), (1, 0, 0)), ((18, 10, 5), (0, 0, 1))],
         radius=4.0),
    case('slot_wide_tool', 'A ball a little larger than the slot does not get to its floor.', 'slot',
         [40.0, 20.0, 20.0, 10.0, 5.0], [((20, 10, 5), (0, 0, 1)), ((15, 10, 12), (1, 0, 0))], radius=5.5),
    case('blind_in_plate', 'The wall of a hole through a plate, from above with a tool that fits and aslant.', 'drilled',
         [40.0, 30.0, 10.0, 20.0, 15.0, 5.0], [around(5, 0.0, 3, 20, 15, -1), ((3, 3, 10), (0, 0, 1))], radius=4.0),
    case('blind_slanted', 'The same from aslant: the wall of the hole hides the far side.', 'drilled',
         [40.0, 30.0, 10.0, 20.0, 15.0, 5.0], [around(5, 0.0, 3, 20, 15, -1), ((3, 3, 10), (0, 0, 1))],
         pull=(1, 0, 1), radius=1.0),
    case('l_shape', 'The faces of an L in all six ways.', 'lshape', [40.0, 30.0, 5.0, 20.0],
         [((20, 5, 10), (0, 1, 0)), ((5, 20, 10), (1, 0, 0)), ((20, 0, 10), (0, -1, 0)), ((3, 3, 0), (0, 0, -1))],
         pull=(0, 1, 0)),
]
