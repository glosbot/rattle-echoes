# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Split a surface body by a plane, a solid or another surface body: one of the pieces, back first, then the largest."""
from math import pi, sqrt

from judge import Case
from occt import common, cut
from ops.sheets_help import connected, scad_trimmed, sheet, tool, windows


def split(p, seams):
    whole, knife = sheet(p.sheet, p.s, seams[0]), tool(p.tool, p.t, seams[1])
    pieces = connected(common(whole, knife)) + connected(cut(whole, knife))
    if len(pieces) != p.pieces:
        raise ValueError('there are %d pieces' % len(pieces))
    return pieces[p.piece]


def case(name, why, sheet, s, tool, t, pieces, piece, keep, room, area=None, seams=(0, 0), **more):
    given = dict(sheet=sheet, s=s, tool=tool, t=t, pieces=pieces, piece=piece, keep=keep, room=room)
    if 'no_scad' not in more:
        more['scad'], more['scad_is'] = scad_trimmed(given)
    return Case(name, why, given, occt=lambda p: split(p, seams), formula=area and (lambda p: {'area': area}),
                **more)


PLATE = 'plate', [-10, -8, 10, 8]
ALL = [-30, -30, -30, 60, 60, 60]
WALLS = 'walls', [10, 0, 6, 0, 0, 8, 0, 8, 6]

CASES = [
    case('plate_back', 'A plate in two parts: the one behind the plane comes first.', *PLATE, 'plane', [3, 0, 0, 1, 0, 0],
         2, 0, 'back', ALL, 13 * 16),
    case('plate_front', 'The other part.', *PLATE, 'plane', [3, 0, 0, 1, 0, 0], 2, 1, 'front', ALL, 7 * 16),
    case('plate_aslant', 'A plane that leans and does not run along the sides.', *PLATE, 'plane', [1, 2, 0, 3, 4, 5], 2,
         0, 'back', ALL),
    case('walls_floor', 'A plane beside the middle wall: behind it one piece over two edges, before it two alike.',
         *WALLS, 'plane', [0, 2, 0, 0, 1, 0], 3, 0, 'back', ALL, 80 + 40),
    case('walls_in_the_plane', 'The plane lies in the middle wall, which counts to its back.', *WALLS,
         'plane', [0, 0, 0, 0, 1, 0], 3, 0, 'back', ALL, 80,
         no_scad='a solid that is cut in the plane of its face is whole or gone there'),
    case('tube_by_a_block', 'A block parts a tube into the ring inside of it and two ends.', 'tube', [5, 20],
         'block', [-6, -6, 4, 12, 12, 7], 3, 0, 'inside', ALL, 70 * pi),
    case('tube_long_end', 'The longer end.', 'tube', [5, 20], 'block', [-6, -6, 4, 12, 12, 7], 3, 1, 'outside',
         [-9, -9, 10, 18, 18, 30], 90 * pi),
    case('tube_short_end', 'The shorter end comes last.', 'tube', [5, 20], 'block', [-6, -6, 4, 12, 12, 7], 3, 2,
         'outside', [-9, -9, -9, 18, 18, 14], 40 * pi),
    case('ball_by_a_tube', 'A surface by a surface: the belt of a ball between two caps.', 'ball', [5],
         'drill_skin', [0, 0, -10, 0, 0, 1, 3, 20], 3, 2, 'front', ALL, 80 * pi),
    case('tube_by_a_tube', 'Two tubes that cross: what is left of the wall has two windows.', 'tube', [5, 20],
         'drill_skin', [-20, 0, 10, 1, 0, 0, 3, 40], 3, 2, 'front', ALL, 200 * pi - windows(5, 3), seams=(90, 20)),
    case('disc_by_a_ball', 'A disc by a ball around its border.', 'disc', [6], 'ball', [6, 0, 0, 6], 2, 1, 'outside', ALL,
         36 * pi - (24 * pi - 18 * sqrt(3))),
    case('missed', 'A plane beside the sheet: it stays whole.', *PLATE, 'plane', [11, 0, 0, 1, 0, 0], 1, 0, 'back', ALL,
         320),
    case('ring_in_four', 'A ring by a slab through its middle: two bows in it, two caps left and right.', 'ring', [8, 2],
         'block', [-4, -20, -20, 7, 40, 40], 4, 3, 'outside', [-44, -20, -20, 40, 40, 40]),
]
