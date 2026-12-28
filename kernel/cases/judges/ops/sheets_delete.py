# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Delete faces without closing the gap: what is left is a surface body."""
from math import pi

from judge import Case
from occt import compound
from ops.sheets_help import bore, chosen, scad_like, solid, windows


def left(p):
    return compound(chosen(solid(p.body, p.s, (90, 20)), p.take)[1])


def plate(x, y):
    return 'plate', [0, 0, x, y]


def case(name, why, body, s, take, like, area):
    given = dict(body=body, s=s, take=take)
    scad, means = scad_like(*like) if like else (None, None)
    more = {} if scad else dict(no_scad='a wall with windows is not among the shapes that can be laid beside each other')
    return Case(name, why, given, occt=left, scad=scad, scad_is=means, formula=area and (lambda p: {'area': area}), **more)


CASES = [
    case('box_without_lid', 'The top of a block goes.', 'block', [7, 5, 3], [[3, 2, 3]],
         [plate(7, 5), plate(7, 3), plate(7, 3), plate(5, 3), plate(5, 3)], 107),
    case('corner_of_a_block', 'Three sides that meet in a corner go, three stay around the other.', 'block', [7, 5, 3],
         [[3, 2, 3], [7, 2, 1], [3, 5, 1]], [plate(7, 5), plate(7, 3), plate(5, 3)], 71),
    case('one_side_left', 'Five sides of six go.', 'block', [7, 5, 3],
         [[3, 2, 3], [0, 2, 1], [7, 2, 1], [3, 0, 1], [3, 5, 1]], [plate(7, 5)], 35),
    case('falls_apart', 'The four sides between floor and top go: two sheets are left.', 'block', [7, 5, 3],
         [[0, 2, 1], [7, 2, 1], [3, 0, 1], [3, 5, 1]], [plate(7, 5), plate(7, 5)], 70),
    case('cup', 'A can loses its lid.', 'can', [5, 8], [[0, 0, 8]], [('tube', [5, 8]), ('disc', [5])], 105 * pi),
    case('tube', 'A can loses both.', 'can', [5, 8], [[0, 0, 8], [0, 0, 0]], [('tube', [5, 8])], 80 * pi),
    case('hat', 'A cone with a tip loses its floor: the tip stays inside of the only face.', 'cone', [6, 0.5, 4],
         [[0, 0, 0], [0, 0, 4]], [('cone', [6, 0.5, 4])], pi * 6.5 * (5.5 ** 2 + 16) ** 0.5),
    case('pipe_without_its_hole', 'The inner wall goes.', 'pipe', [6, 4, 9], [[4, 0, 4]],
         [('tube', [6, 9]), ('flat_ring', [6, 4]), ('flat_ring', [6, 4])], 148 * pi),
    case('drilled_without_top', 'A side with a hole goes; the wall of the hole stays free at its end.', 'drilled',
         [10, 8, 3, 4, 4, 2], [[9, 7, 3]],
         [('holed', [10, 8, 4, 4, 2]), plate(10, 3), plate(10, 3), plate(8, 3), plate(8, 3), ('tube', [2, 3])],
         80 - 4 * pi + 108 + 12 * pi),
    case('wall_with_windows', 'All but a round wall with two windows goes: its free borders are splines.', 'crossed',
         [5, 20, 3], [[0, 3, 10], [0, 0, 0], [0, 0, 20]], None, 200 * pi - windows(5, 3)),
    case('hole_without_wall', 'Only the hole between the windows stays.', 'crossed', [5, 20, 3],
         [[0, 5, 1], [0, 0, 0], [0, 0, 20]], None, bore(5, 3)),
]
