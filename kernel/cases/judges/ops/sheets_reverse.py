# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Reverse: the other side of a surface body becomes its front."""
from math import pi

import numpy as np

import occt
from judge import Case
from occt import compound, faces
from ops.sheets_help import bore, chosen, solid


def turned(p):
    """Area, middle, and the side to which the front looks: 1 when it looks away from the point `eye`."""
    taken = compound([f.Reversed() for f in chosen(solid(p.body, p.s, (90, 20)), p.take)[0]])
    # On every face each normal has to tell the same
    sides = {1 if n @ (q - np.array(p.eye, dtype=float)) > 0 else -1
             for face in faces(taken) for q, n in occt.points(face, 40)}
    if len(sides) != 1:
        raise occt.Refused('the sheet looks to both sides of the eye')
    x, y, z = occt.centre_of(occt.surface_of(taken))
    return {'area': occt.surface_of(taken).Mass(), 'x': x, 'y': y, 'z': z, 'front': sides.pop()}


def case(name, why, body, s, take, eye, front, area=None, no_scad='OpenSCAD knows no front of a sheet'):
    return Case(name, why, dict(body=body, s=s, take=take, eye=eye), occt=turned, no_scad=no_scad,
                formula=lambda p: {'front': front, **({'area': area} if area else {})})


CASES = [
    case('top', 'The top of a block looks into it afterwards.', 'block', [7, 5, 3], [[3, 2, 3]], [3, 2, 1], -1, 35),
    case('top_from_above', 'The same face, seen from above.', 'block', [7, 5, 3], [[3, 2, 3]], [3, 2, 9], 1, 35),
    case('floor', 'The floor of a block.', 'block', [7, 5, 3], [[3, 2, 0]], [3, 2, 1], -1, 35),
    case('two_sides', 'Two sides that meet at an edge.', 'block', [7, 5, 3], [[3, 2, 3], [7, 2, 1]], [3, 2, 1], -1, 50),
    case('whole_skin', 'All sides of a block: a closed skin that looks inwards.', 'block', [7, 5, 3],
         [[3, 2, 3], [3, 2, 0], [0, 2, 1], [7, 2, 1], [3, 0, 1], [3, 5, 1]], [3, 2, 1], -1, 142),
    case('tube', 'The round wall of a can.', 'can', [5, 8], [[5, 0, 4]], [0, 0, 4], -1, 80 * pi),
    case('ball', 'A face without a border.', 'ball', [5], [[5, 0, 0]], [0, 0, 0], -1, 100 * pi),
    case('lid', 'The lid of a can.', 'can', [5, 8], [[0, 0, 8]], [1, 1, 4], -1, 25 * pi),
    case('stump', 'The side of a cone.', 'cone', [6, 3, 4], [[4.5, 0, 2]], [0, 0, 2], -1, 45 * pi),
    case('hole', 'The inner wall of a pipe looks away from the axis afterwards.', 'pipe', [6, 4, 9], [[4, 0, 4]],
         [0, 0, 4], 1, 72 * pi),
    case('hole_with_windows', 'A hole across a can, with bent ends.', 'crossed', [5, 20, 3], [[0, 3, 10]], [0, 0, 10], 1, bore(5, 3)),
]
