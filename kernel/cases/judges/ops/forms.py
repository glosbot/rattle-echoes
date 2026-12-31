# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: the smooth surface of a cage as an exact body."""
from math import cos, sin, tau

import occt
from judge import Case
from ops.forms_help import EVER, NONE, case, net, table


def cage(p):
    return net(p.points, p.faces, p.edges, p.corners)


def given(points, faces, edges=NONE, corners=NONE):
    return dict(points=table(points), faces=[list(f) for f in faces], edges=edges, corners=corners)


BLOCK = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]


def block(a, b, c, at=(0, 0, 0)):
    return [[at[0] + a * (i & 1), at[1] + b * (i >> 1 & 1), at[2] + c * (i >> 2)] for i in range(8)]


def ring(n, r, z, half=0.0):
    return [[r * cos((i + half) * tau / n), r * sin((i + half) * tau / n), z] for i in range(n)]


def star(n):
    """A flat body with n faces with four corners around the middle of the top and as many around that of the bottom."""
    points = [[0, 0, 6], [0, 0, -6], *ring(n, 10, 5), *ring(n, 14, 4, 0.5), *ring(n, 10, -5), *ring(n, 14, -4, 0.5)]
    a, b, c, d, faces = 2, 2 + n, 2 + 2 * n, 2 + 3 * n, []
    for i in range(n):
        j = (i + 1) % n
        faces += [[0, a + i, b + i, a + j], [1, c + j, d + i, c + i], [a + i, c + i, d + i, b + i],
                  [b + i, d + i, c + j, a + j]]
    return points, faces


def prism(n, r, h):
    faces = [list(range(n - 1, -1, -1)), list(range(n, 2 * n))]
    return ring(n, r, 0) + ring(n, r, h), faces + [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]


def torus(n, m, major, minor):
    points = [[(major + minor * cos(j * tau / m)) * cos(i * tau / n), (major + minor * cos(j * tau / m)) * sin(i * tau / n),
               minor * sin(j * tau / m)] for i in range(n) for j in range(m)]
    at = lambda i, j: i % n * m + j % m
    return points, [[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)] for i in range(n) for j in range(m)]


def sheet(n, m, size, height):
    points = [[size * i, size * j, height(i, j)] for i in range(n + 1) for j in range(m + 1)]
    at = lambda i, j: i * (m + 1) + j
    return points, [[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)] for i in range(n) for j in range(m)]


def hollow():
    inner = [[i + 8 for i in reversed(face)] for face in BLOCK]
    return block(30, 30, 30) + block(12, 12, 12, (9, 9, 9)), BLOCK + inner


def two():
    return block(10, 10, 10) + block(8, 8, 8, (20, 0, 0)), BLOCK + [[i + 8 for i in face] for face in BLOCK]


def refused(p):
    raise occt.Refused('a net that is no skin')


TOP = [4, 5], [5, 7], [6, 7], [4, 6]
WAVE = sheet(4, 3, 10, lambda i, j: 6 * sin(i * 1.3) * cos(j * 0.9))
TIPS = [[0, EVER], [3, EVER], [16, EVER], [19, EVER]]
HOUSE = [[0, 0, 0], [20, 0, 0], [20, 14, 0], [0, 14, 0], [0, 0, 10], [20, 0, 10], [20, 14, 10], [0, 14, 10], [4, 7, 18], [16, 7, 18]]
ROOF = [[3, 2, 1, 0], [0, 1, 5, 4], [2, 3, 7, 6], [1, 2, 6, 9, 5], [3, 0, 4, 8, 7], [4, 5, 9, 8], [6, 7, 8, 9]]


def rejected(name, why, points, faces, edges=NONE, corners=NONE):
    return Case(name, why, given(points, faces, edges, corners), occt=refused, refused=True)


CASES = [
    case('cube', 'A cube of 20 mm: only special points with three faces, and the whole skin hangs on them.',
         given(block(20, 20, 20), BLOCK), cage),
    case('sharp_top', 'The rim of the top stays sharp for ever, and only one face lies between two sharp edges in each of '
         'its corners.', given(block(30, 20, 12), BLOCK, [[*e, EVER] for e in TOP]), cage),
    case('half_sharp', 'Sharp for one step, for two and a half, and less than one step at all: roundings of different size.',
         given(block(30, 20, 12), BLOCK, [[4, 5, 1], [5, 7, 2.5], [6, 7, 1], [4, 6, 0.4]]), cage),
    case('one_sharp_edge', 'One sharp edge that ends in two smooth points: it fades out there.',
         given(block(30, 20, 12), BLOCK, [[4, 5, EVER]]), cage),
    case('sharp_points', 'Two points that the skin has to reach, one for ever and one for two steps.',
         given(block(30, 20, 12), BLOCK, NONE, [[7, EVER], [0, 2]]), cage),
    case('all_sharp', 'All edges sharp for ever: the cage itself, exactly.',
         given(block(30, 20, 12), BLOCK, [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]), cage,
         formula=lambda p: {'volume': 7200, 'area': 2400, 'faces': 6, 'edges': 12}),
    case('five', 'Special points with five faces.', given(*star(5)), cage),
    case('seven', 'Special points with seven faces: the pieces beside them shrink more slowly.', given(*star(7)), cage),
    case('triangles', 'Four triangles: no face has four corners.',
         given([[0, 0, 0], [30, 0, 0], [0, 30, 0], [0, 0, 30]], [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]), cage),
    case('prism', 'Lids with six corners beside walls with four.', given(*prism(6, 12, 15)), cage),
    case('house', 'Faces with four and with five corners, a sharp ridge between two special points.',
         given(HOUSE, ROOF, [[8, 9, EVER], [0, 1, EVER], [1, 2, EVER], [2, 3, EVER], [0, 3, EVER]]), cage),
    case('ring', 'No special point at all: every face is one exact cubic piece.', given(*torus(8, 6, 30, 10)), cage),
    case('hollow', 'A cage inside a cage that looks inwards: a cavity.', given(*hollow()), cage),
    case('two_bodies', 'Two cages beside each other.', given(*two()), cage),
    case('far_away', 'A small cage a metre from the origin.', given(block(8, 6, 5, (1e3, -1e3, 5e2)), BLOCK), cage),
    case('very_far_away', 'A small cage 100 m from the origin.', given(block(8, 6, 5, (1e5, -1e5, 5e4)), BLOCK), cage,
         no_scad='OpenSCAD hands its bodies on in single numbers, which are 0.008 mm apart there'),
    case('tiny', 'A cage of 0.2 mm: the triangles of a body are a hundredth of it.', given(block(0.2, 0.2, 0.2), BLOCK), cage),
    case('large', 'A cage of two metres.', given(block(2000, 1500, 900), BLOCK), cage),
    case('open_sheet', 'An open net: its border is a cubic spline that rounds the four corners.',
         given(*WAVE), cage, open_=True, formula=lambda p: {'faces': 12, 'edges': 10}),
    case('open_sheet_with_corners', 'The same with four points that stay corners.', given(*WAVE, NONE, TIPS), cage, open_=True),
    rejected('two_ways', 'Two faces that look to different sides.', block(9, 9, 9), [BLOCK[0][::-1], *BLOCK[1:]]),
    rejected('three_at_an_edge', 'Three faces at one edge.', [*block(9, 9, 9), [4, 4, 4]], [*BLOCK, [0, 1, 8]]),
    rejected('only_a_point_shared', 'Two cages that hang together in one point.', block(9, 9, 9) + block(9, 9, 9, (9, 9, 9))[1:],
             BLOCK + [[7 if i == 0 else i + 7 for i in face] for face in BLOCK]),
    rejected('sharp_edge_that_is_none', 'A sharp edge across a face.', block(9, 9, 9), BLOCK, [[0, 3, EVER]]),
]
