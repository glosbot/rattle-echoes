# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Unstitch: faces of a body as surface bodies of their own, or what the others leave."""
from math import pi

from OCP.BRepBuilderAPI import BRepBuilderAPI_Copy

from judge import Case
from occt import compound
from ops.sheets_help import bore, chosen, scad_like, solid, windows


def apart(p):
    taken, rest = chosen(solid(p.body, p.s, (90, 20)), p.take)
    # Copies share no edges
    return compound([BRepBuilderAPI_Copy(f).Shape() for f in taken] if p.keep == 'taken' else rest)


def plate(x, y):
    return 'plate', [0, 0, x, y]


def case(name, why, body, s, take, keep, like, area):
    given = dict(body=body, s=s, take=take, keep=keep)
    scad, means = scad_like(*like) if like else (None, None)
    more = {} if scad else dict(no_scad='a wall with windows is not among the shapes that can be laid beside each other')
    return Case(name, why, given, occt=apart, scad=scad, scad_is=means,
                formula=area and (lambda p: {'area': area}), **more)


PRISM = [5, 0, 0, 8, 0, 8, 3, 3, 3, 3, 7, 0, 7]
CASES = [
    case('block_top', 'One side of a block.', 'block', [7, 5, 3], [[3, 2, 3]], 'taken', [plate(7, 5)], 35),
    case('block_rest', 'What stays of the block is a box without a lid.', 'block', [7, 5, 3], [[3, 2, 3]], 'rest',
         [plate(7, 5), plate(7, 3), plate(7, 3), plate(5, 3), plate(5, 3)], 107),
    case('block_all', 'All six sides, each by itself.', 'block', [7, 5, 3],
         [[3, 2, 3], [3, 2, 0], [0, 2, 1], [7, 2, 1], [3, 0, 1], [3, 5, 1]], 'taken',
         [plate(7, 5), plate(7, 5), plate(7, 3), plate(7, 3), plate(5, 3), plate(5, 3)], 142),
    case('block_opposite', 'Two sides that do not touch: the ring between them stays in one piece.', 'block', [7, 5, 3],
         [[3, 2, 3], [3, 2, 0]], 'rest', [plate(7, 3), plate(7, 3), plate(5, 3), plate(5, 3)], 72),
    case('can_wall', 'The round wall of a can, without the seam that others have.', 'can', [5, 8], [[5, 0, 4]], 'taken',
         [('tube', [5, 8])], 80 * pi),
    case('can_lids', 'What the wall leaves: two discs.', 'can', [5, 8], [[5, 0, 4]], 'rest',
         [('disc', [5]), ('disc', [5])], 50 * pi),
    case('ball', 'The skin of a ball: a face without a border.', 'ball', [5], [[5, 0, 0]], 'taken', [('ball', [5])],
         100 * pi),
    case('ring', 'The skin of a ring.', 'ring', [8, 2], [[10, 0, 0]], 'taken', [('ring', [8, 2])], 64 * pi ** 2),
    case('stump_side', 'The side of a cone without its tip.', 'cone', [6, 3, 4], [[4.5, 0, 2]], 'taken',
         [('cone', [6, 3, 4])], 45 * pi),
    case('cone_floor', 'The floor of a cone with its tip.', 'cone', [6, 0, 8], [[1, 1, 0]], 'taken', [('disc', [6])],
         36 * pi),
    case('pipe_inside', 'The inner wall of a pipe looks to the axis.', 'pipe', [6, 4, 9], [[4, 0, 4]], 'taken',
         [('tube', [4, 9])], 72 * pi),
    case('pipe_rest', 'A flat ring at each end and the outer wall.', 'pipe', [6, 4, 9], [[4, 0, 4]], 'rest',
         [('tube', [6, 9]), ('flat_ring', [6, 4]), ('flat_ring', [6, 4])], 148 * pi),
    case('holed_top', 'A side with a hole in it.', 'drilled', [10, 8, 3, 4, 4, 2], [[9, 7, 3]], 'taken',
         [('holed', [10, 8, 4, 4, 2])], 80 - 4 * pi),
    case('prism_floor', 'A floor with a corner that goes inwards.', 'prism', PRISM, [[1, 1, 0]], 'taken',
         [('outline', PRISM[1:])], 36),
    case('crossed_wall', 'A round wall with two windows, whose borders are splines.', 'crossed', [5, 20, 3], [[0, 5, 1]],
         'taken', None, 200 * pi - windows(5, 3)),
    case('crossed_hole', 'The hole between the windows: a piece of a tube with two bent ends.', 'crossed', [5, 20, 3],
         [[0, 3, 10]], 'taken', None, bore(5, 3)),
]
