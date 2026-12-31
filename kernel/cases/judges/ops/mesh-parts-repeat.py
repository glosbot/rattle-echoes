# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repeat: many copies of a periodic cell as one body. The judges take whole bodies at every step and cut one large cell
out of them, so nothing of our way through a single cell is in their answer."""
from importlib import import_module
from itertools import product
from math import pi, sqrt

from judge import Case
from occt import Refused, common, join, merged, moved, solids
from ops.mesh_parts_help import SCAD, ball, block, built, less, rod

periodic = import_module('ops.mesh-parts-periodic')
X, Y, Z, SLANTED = periodic.X, periodic.Y, periodic.Z, periodic.SLANTED


def large(edges, counts):
    return [[n * x for x in e] for e, n in zip(edges, list(counts) + [1, 1])]


def places(rows, corner, edges, counts):
    """The shifts of all copies that reach into the large cell."""
    own = periodic.shifts(rows, corner, edges, len(counts), 1)
    back = list(product(*[range(n) for n in counts], *[[0]] * (3 - len(counts))))
    return sorted({tuple(a - b for a, b in zip(shift, less_)) for shift in own for less_ in back})


def made(p):
    if any(n < 1 for n in p.counts) or len(p.counts) != len(p.steps):
        raise Refused('a count for each step, from 1 on')
    corner, edges = periodic.along(p.low, p.steps, p.far)
    whole, body = built(p.rows), None
    room = periodic.cell(corner, large(edges, p.counts))
    for shift in places(p.rows, corner, edges, p.counts):
        part = common(moved(whole, periodic.way(edges, shift)), room)
        if solids(part):
            body = part if body is None else join(body, part)
    return merged(body)


CELL = periodic.CELL.replace('module all() for (s = shifts) translate(-s[0] * edges[0] - s[1] * edges[1] - s[2] * edges[2])',
                             'module all() for (s = shifts) translate(-s[0] * own[0] - s[1] * own[1] - s[2] * own[2])')


def case(name, why, rows, low, steps, counts, formula=None, far=200.0, **more):
    given = dict(rows=rows, low=low, steps=steps, back=1, counts=counts, far=far)
    if more.get('refused'):
        return Case(name, why, given, occt=made, **more)
    corner, own = periodic.along(low, steps, far)
    given.update(corner=corner, own=own, edges=large(own, counts),
                 shifts=[list(s) for s in places(rows, corner, own, counts)])
    return Case(name, why, given, occt=made, scad=SCAD + CELL + 'intersection() { cell(); all(); }', formula=formula, **more)


WEAVE = [rod(-1, 2.5, 5, 11, 2.5, 5, 1), rod(2.5, -1, 5.5, 2.5, 11, 5.5, 1)]
CASES = [
    case('one_block', 'A block larger than its cell becomes one long bar without a face inside.',
         [block(-2, 1, 1, 13, 7, 5)], [0, 0, 0], [X], [5],
         formula=lambda p: {'volume': 50 * 24, 'faces': 6, 'edges': 12, 'bodies': 1}),
    case('grid_of_bars', 'Bars along x and y: a grid in one piece, with its joints inside of the cells.',
         [block(-1, 3, 0, 11, 5, 4), block(3, -1, 1, 5, 11, 3)], [0, 0, 0], [X, Y], [3, 2],
         formula=lambda p: {'volume': 6 * (80 + 40 - 8), 'bodies': 1}),
    case('frame_in_space', 'Bars along all three axes, 2 x 2 x 2 cells.',
         [block(-1, 3, 3, 11, 5, 5), block(3, -1, 3, 5, 11, 5), block(3, 3, -1, 5, 5, 11)], [0, 0, 0], [X, Y, Z],
         [2, 2, 2], formula=lambda p: {'volume': 8 * (3 * 40 - 2 * 8), 'bodies': 1}),
    case('balls_on_the_sides', 'A ball cut in two by its cell is whole again between two cells, and half at both ends.',
         [ball(0, 5, 5, 3)], [0, 0, 0], [X], [3], formula=lambda p: {'volume': 3 * 36 * pi, 'bodies': 4}),
    case('pillars', 'Round pillars in the corners of the cell: quarters, halves and whole ones.',
         [rod(0, 0, 0, 0, 0, 6, 3)], [0, 0, 0], [X, Y], [2, 2], formula=lambda p: {'volume': 4 * 54 * pi, 'bodies': 9}),
    case('sheet_with_holes', 'Rings that overlap make a sheet with staggered holes; the steps have 60 degrees between them.',
         [rod(0, 0, 0, 0, 0, 2, 6), less(rod(0, 0, -1, 0, 0, 3, 3))], [-7.5, -2.5 * sqrt(3), 0], SLANTED[:2], [3, 2],
         formula=lambda p: {'volume': 6 * (100 * sqrt(3) - 18 * pi), 'bodies': 1}),
    case('slanted_cells', 'A block that fills slanted cells is one slanted block.',
         [block(-13, -14, -15, 21, 24, 19)], [1, 2, 3], SLANTED, [2, 3, 2],
         formula=lambda p: {'volume': 12 * 450 * sqrt(3), 'faces': 6, 'edges': 12}),
    case('apart', 'Bodies that do not reach the sides stay apart.', [block(2, 2, 2, 7, 6, 5)], [0, 0, 0], [X, Y], [3, 3],
         formula=lambda p: {'volume': 9 * 60, 'bodies': 9, 'faces': 54}),
    case('crossed_rods', 'Two layers of round rods that go into each other.', WEAVE, [0, 0, 0], [X, Y], [2, 2],
         formula=lambda p: {'bodies': 1}),
    case('once', 'One copy is the cell itself.', [block(-2, 1, 1, 13, 7, 5)], [0, 0, 0], [X, Y], [1, 1],
         formula=lambda p: {'volume': 240, 'faces': 6}),
    case('thin_joint', 'Neighbours hang together by a rib of 0.05 mm only.',
         [block(1, 1, 0, 9, 9, 5), block(-1, 4, 0, 11, 4.05, 5)], [0, 0, 0], [X], [4],
         formula=lambda p: {'volume': 4 * (320 + 2 * 0.05 * 5), 'bodies': 1}),
    case('far_away', 'Cells that stand 4 m from the origin.', [block(3998, 4001, 1, 4013, 4007, 5)], [4000, 4000, 0], [X],
         [3], formula=lambda p: {'volume': 720, 'faces': 6}),
    case('none', 'No copy at all is no body.', [block(-2, 1, 1, 13, 7, 5)], [0, 0, 0], [X], [0], refused=True),
    case('one_count_too_few', 'Two steps need two counts.', [block(-2, 1, 1, 13, 7, 5)], [0, 0, 0], [X, Y], [2],
         refused=True),
]
