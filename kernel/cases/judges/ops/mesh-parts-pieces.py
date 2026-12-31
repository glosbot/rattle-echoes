# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pieces: bodies that lie in one mesh are told apart, and some of them are kept or taken away."""
from math import pi

from judge import Case
from occt import Refused, compound, cut
from ops.mesh_parts_help import SCAD, ball, block, less, one, rod


def kept(p):
    """Each row is a piece of the mesh; one with a minus is a cavity in the body before it."""
    rows, chosen = p.parts, [int(n) for n in p.chosen]
    if any(n >= len(rows) for n in chosen):
        raise Refused('there is no such piece')
    stay = [n for n in range(len(rows)) if (n in chosen) != bool(p.away)]
    made = []
    for n in stay:
        if rows[n][0] > 0:
            body = one(rows[n])
            for hole in range(n + 1, len(rows)):
                if rows[hole][0] > 0:
                    break
                if hole in stay:
                    body = cut(body, one(rows[hole]))
            made.append(body)
    return compound(made)


def case(name, why, rows, chosen, away=0, welded=0, formula=None, no_scad=None, **more):
    stay = [n for n in range(len(rows)) if (n in chosen) != bool(away)]
    bodies = []
    for n in stay:
        if rows[n][0] > 0:
            holes = []
            for hole in range(n + 1, len(rows)):
                if rows[hole][0] > 0:
                    break
                if hole in stay:
                    holes.append(rows[hole])
            bodies.append([rows[n], holes])
    # Bodies that touch are never kept together, so that OpenSCAD has nothing to join.
    text = SCAD + ' '.join('built([%s]);' % ', '.join(
        [str([float(x) for x in body])] + [str([float(x) for x in hole]) for hole in holes]) for body, holes in bodies)
    given = dict(parts=rows, chosen=chosen, away=away, welded=welded)
    if more.get('refused'):
        return Case(name, why, given, occt=kept, **more)
    text = None if no_scad else text
    return Case(name, why, given, occt=kept, scad=text, no_scad=no_scad, formula=formula, **more)


CUBE, SMALL = block(0, 0, 0, 20, 20, 20), block(5, 5, 5, 9, 10, 11)
CASES = [
    case('first_of_two', 'Two bodies in one mesh, the first one is kept.', [CUBE, block(30, 0, 0, 34, 5, 6)], [0],
         formula=lambda p: {'volume': 8000, 'faces': 6, 'edges': 12, 'bodies': 1}),
    case('second_of_two', 'The other one of the two, whose points begin in the middle of the list.',
         [CUBE, block(30, 0, 0, 34, 5, 6)], [1], formula=lambda p: {'volume': 120, 'area': 148}),
    case('crumbs_away', 'Two crumbs beside a part are taken away, as after a scan.',
         [block(40, 40, 0, 40.2, 40.1, 0.1), rod(0, 0, 0, 0, 0, 30, 6), ball(12, 9, 3, 0.3)], [0, 2], away=1,
         formula=lambda p: {'volume': pi * 36 * 30, 'faces': 3}),
    case('cavity_kept', 'A body with a cavity: skin and cavity are two pieces, and both are kept.',
         [CUBE, less(SMALL), block(30, 0, 0, 34, 5, 6)], [0, 1],
         formula=lambda p: {'volume': 7880, 'bodies': 1, 'cavities': 1}),
    case('cavity_filled', 'The cavity alone is taken away, which fills the body.', [CUBE, less(SMALL)], [1], away=1,
         formula=lambda p: {'volume': 8000, 'cavities': 0, 'faces': 6}),
    case('body_in_a_cavity', 'A ball that lies loose in a cavity comes out; the cavity around it stays.',
         [ball(0, 0, 0, 10), less(ball(0, 0, 0, 7)), ball(1, 1, 0, 3)], [2],
         formula=lambda p: {'volume': 36 * pi, 'centre': [1, 1, 0]}),
    case('around_the_loose_one', 'The same with the loose ball away.',
         [ball(0, 0, 0, 10), less(ball(0, 0, 0, 7)), ball(1, 1, 0, 3)], [2], away=1,
         formula=lambda p: {'volume': 4 / 3 * pi * (1000 - 343), 'cavities': 1}),
    case('touching_edge', 'Two blocks that touch along an edge, whose points are there once: four triangles meet there.',
         [CUBE, block(20, 20, 0, 30, 35, 20)], [1], welded=1, formula=lambda p: {'volume': 3000, 'bodies': 1}),
    case('touching_corner', 'Two blocks that touch in one corner, whose point is there once.',
         [CUBE, block(20, 20, 20, 30, 35, 27)], [0], welded=1, formula=lambda p: {'volume': 8000, 'bodies': 1}),
    case('touching_face', 'Four blocks around one edge, side by side, so that whole faces lie on each other.',
         [block(0, 0, 0, 10, 10, 10), block(-10, 0, 0, 0, 10, 10), block(-10, -10, 0, 0, 0, 10),
          block(0, -10, 0, 10, 0, 10)], [2], welded=1, formula=lambda p: {'volume': 1000, 'centre': [-5, -5, 5]}),
    case('tiny_on_huge', 'A pin of 0.02 mm stands 0.01 mm above a plate of 2 m.',
         [block(0, 0, 0, 2000, 1500, 20), rod(700, 700, 20.01, 700, 700, 20.05, 0.01)], [1],
         formula=lambda p: {'volume': pi * 1e-4 * 0.04},
         no_scad='it moves corners to steps of 1/1048576 mm, too coarse for a pin of 0.02 mm'),
    case('far_away', 'Two bodies 8 m from the origin.',
         [block(8000, 8000, 0, 8004, 8005, 6), block(8005, 8000, 0, 8007, 8002, 2)], [0],
         formula=lambda p: {'volume': 120}),
    case('no_such_piece', 'A piece is asked for that is not there.', [CUBE], [3], refused=True),
]
