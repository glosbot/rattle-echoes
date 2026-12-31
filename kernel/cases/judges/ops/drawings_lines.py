# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Views with hidden lines: the lengths of what is visible and hidden, and the box and centre of what is visible."""
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
from judge import Case
import drawings_second as second
from drawings_parts import view
from sections_parts import body

X, Y, Z = [1, 0, 0], [0, 1, 0], [0, 0, 1]
FRONT, TOP = ([0, -1, 0], X), (Z, X)
ISO = ([1, -1, 1], [1, 1, 0])
WHY = 'OpenSCAD knows no lines of a view; drawings_inside compares the area inside of them'


def ask(p):
    split = [i for i, row in enumerate(p.parts) if row[0] == 0]
    bodies, from_ = [], 0
    for i in [*split, len(p.parts)]:
        bodies.append(body(p.parts[from_:i]))
        from_ = i + 1
    return view(bodies, p.up, p.along, p.eye if p.eye else None)


def case(name, why, parts, look, eye=0, **more):
    """Bodies are lists of parts, as in sections_parts; a row [0] begins the next body."""
    return Case(name, why, dict(parts=parts, up=look[0], along=look[1], eye=eye), occt=ask, no_scad=WHY, **more)


BLOCK = [1, 40, 30, 20, 0, 0, 0]
R3 = sqrt(2 / 3)
ROUGH = 'the outline that OpenCascade gives lies up to 0.001 mm and more beside the true curve on a ring or a free face'
BENT = 'OpenCascade bends circles in perspective by up to 1 % of their size'
CASES = [
    case('block_front', 'A block from the front: the four edges behind lie right under the four before them.', [BLOCK],
         FRONT, formula=lambda p: {'visible': 120, 'box': [0, 0, 0, 40, 20, 0], 'centre': [20, 10, 0]}),
    case('block_iso', 'A block in isometric view: nine edges visible, three hidden.', [BLOCK], ISO,
         formula=lambda p: {'visible': 3 * 90 * R3, 'hidden': 90 * R3}),
    case('step_top', 'A step on a plate from above.', [BLOCK, [1, 10, 12, 8, 5, 6, 20]], TOP,
         formula=lambda p: {'visible': 140 + 44}),
    case('step_below', 'The same from below: the step is hidden.', [BLOCK, [1, 10, 12, 8, 5, 6, 20]],
         ([0, 0, -1], X), formula=lambda p: {'visible': 140, 'hidden': 44}),
    case('bore_front', 'A bored block from the front: the two outlines of the bore are hidden.',
         [BLOCK, [-2, 5, 5, 30, 20, 15, -5, *Z]], FRONT, formula=lambda p: {'visible': 120, 'hidden': 40}),
    case('bore_iso', 'The same in isometric view: a part of the lower rim shows through the bore.',
         [BLOCK, [-2, 9, 9, 30, 20, 15, -5, *Z]], ISO),
    case('cylinder_front', 'A cylinder from the side: outlines and the rims from their side.', [[2, 8, 8, 20, 0, 0, 0, *Z]],
         FRONT, formula=lambda p: {'visible': 72}),
    case('cylinder_aslant', 'A cylinder from aslant above: a half of the lower rim is hidden.',
         [[2, 8, 8, 20, 0, 0, 0, *Z]], ISO),
    case('cone_aslant', 'A blunt cone from aslant.', [[2, 12, 4, 20, 0, 0, 0, *Z]], ISO),
    case('ball', 'A ball: one circle.', [[3, 10, 1, 2, 3]], ISO, formula=lambda p: {'visible': 20 * pi}),
    case('ball_on_plate', 'A ball that sinks into a plate: its circle ends at the plate, and the seam is partly hidden.',
         [[1, 40, 40, 6, -20, -20, 0], [3, 10, 0, 0, 12]], ISO),
    case('ring_aslant', 'A ring from aslant: the inner outline has cusps and hides itself.', [[4, 20, 6, 0, 0, 0, *Z]],
         ([2, 0, 1], Y), formula=lambda p: second.view([second.Ring(20, 6)], p.up, p.along),
         wider={'visible': 1e-2, 'hidden': 2e-3, 'centre': 1e-2}, wider_why=ROUGH),
    case('ring_steep', 'A ring from steep above: both outlines are wholly visible.', [[4, 20, 5, 0, 0, 0, *Z]],
         ([1, 0, 3], Y), formula=lambda p: second.view([second.Ring(20, 5)], p.up, p.along)),
    case('two_posts', 'One post before another one, joined by a plate: outlines behind outlines.',
         [[1, 60, 40, 5, -30, -20, 0], [2, 8, 8, 30, -5, -8, 0, *Z], [2, 8, 8, 40, 5, 8, 0, *Z]], FRONT),
    case('cross_bores', 'Two bores that cross in a block, from aslant.',
         [[1, 40, 40, 40, -20, -20, -20], [-2, 10, 10, 60, 0, 0, -30, *Z], [-2, 7, 7, 60, -30, 0, 0, *X]], ISO),
    case('pipe_cross', 'A thin pipe through a thick one: a curve of degree four.',
         [[2, 10, 10, 40, 0, 0, -20, *Z], [2, 6, 6, 40, -20, 0, 0, *X]], ([1, -2, 1], [2, 1, 0])),
    case('vase', 'A body turned from a free curve, from aslant.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], ISO,
         wider={'centre': 2e-3}, wider_why=ROUGH + '; sections_silhouette/vase shows that ours lies on the true curve'),
    case('free_profile', 'A free profile from aslant.', [[7, 10, -20, 12, -3, 16, 18, -8, 22, -12, 0]], ISO),
    case('wedge', 'A prism over a triangle, from the front, along no edge.', [[6, 12, 0, 0, 0, 30, 4, 11, 22]],
         ([-1, -3, 2], [3, -1, 0])),
    case('two_blocks', 'A small block before a large one, two bodies that do not touch.',
         [BLOCK, [0], [1, 10, 5, 30, 15, -20, -5]], FRONT,
         formula=lambda p: {'visible': 120 + 80 - 20, 'hidden': 20}),
    case('touching', 'Two blocks on each other. 10 mm of the edge behind lie right under the edge at the top in front.',
         [BLOCK, [0], [1, 40, 30, 10, 0, 0, 20]], ISO, formula=lambda p: {'visible': 370 * R3, 'hidden': 160 * R3}),
    case('ball_behind_block', 'A ball half behind a block.', [BLOCK, [0], [3, 12, 40, 60, 14]], FRONT),
    case('capsule', 'A bar with a round end: the edge between them is smooth.',
         [[2, 8, 8, 20, 0, 0, 0, *Z], [3, 8, 0, 0, 20]], ISO),
    case('lens', 'A cylinder that passes smoothly into two balls, lying aslant to all axes, before a block.',
         [[2, 6, 6, 24, 0, 0, 0, 1, 2, 2], [3, 6, 0, 0, 0], [3, 6, 8, 16, 16], [0], [1, 30, 6, 40, -10, 30, -10]], FRONT),
    case('hollow', 'A closed hollow: all of it is hidden.', [[1, 30, 30, 30, 0, 0, 0], [-3, 9, 15, 15, 15]], ISO,
         formula=lambda p: {'visible': 270 * R3, 'hidden': 90 * R3 + 18 * pi}),
    case('lamp_block', 'A block in perspective.', [[1, 20, 20, 20, -10, -10, -10]], ([3, -4, 2], [4, 3, 0]), 80),
    case('lamp_face', 'A cube before the eye: the face behind is smaller and hidden.', [[1, 20, 20, 20, -10, -10, -20]],
         TOP, 60, formula=lambda p: {'visible': 80, 'hidden': 60 + 4 * sqrt(2) * (10 - 7.5)}),
    case('lamp_ball', 'A ball in perspective, in the middle: a circle.', [[3, 10, 0, 0, 0]], TOP, 50,
         formula=lambda p: {'visible': 2 * pi * 10 * 50 / sqrt(50 ** 2 - 100),
                            'box': [-500 / sqrt(2400), -500 / sqrt(2400), 0, 500 / sqrt(2400), 500 / sqrt(2400), 0]},
         wider={'visible': 0.6, 'box': 0.3, 'centre': 1e-2}, wider_why=BENT),
    case('lamp_cylinder', 'A cylinder in perspective.', [[2, 8, 8, 20, 0, 0, -10, *Z]], ISO, 90,
         formula=lambda p: second.round_bar(8, -10, 10, p.up, p.eye),
         wider={'visible': 0.1, 'hidden': 0.06, 'box': 6e-3, 'centre': 6e-3}, wider_why=BENT),
    case('far_away', 'A bored block ten metres from the origin.',
         [[1, 40, 30, 20, 10000, 10000, 0], [-2, 5, 5, 30, 10020, 10015, -5, *Z]], FRONT,
         formula=lambda p: {'visible': 120, 'hidden': 40, 'box': [10000, 0, 0, 10040, 20, 0]}),
    case('ball_and_ring', 'A ball in a ring, not touching: the ring hides a part of the ball.',
         [[4, 20, 5, 0, 0, 0, *Z], [0], [3, 9, 0, 0, 0]], ([3, 0, 1], Y),
         formula=lambda p: second.view([second.Ring(20, 5), second.Ball(9, [0, 0, 0])], p.up, p.along),
         wider={'visible': 6e-2, 'hidden': 6e-2, 'centre': 1e-2}, wider_why=ROUGH),
]
