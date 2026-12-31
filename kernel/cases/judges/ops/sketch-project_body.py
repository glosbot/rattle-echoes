# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Faces and whole bodies on the plane of a sketch: their edges, and where round faces turn away."""
import importlib
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from judge import Case

help_ = importlib.import_module('sketch-project_help')
X, Y, Z = help_.X, help_.Y, help_.Z


def fallen(p):
    whole = help_.body(p.parts)
    way, eye = help_.look(p)
    if not p.faces:
        return help_.taken(help_.real(whole) + help_.lines(help_.outlines(whole, way if eye is None else -help_.axes(p)[3], eye)), p)
    faces = help_.chosen(whole, p.faces)
    # The outlines of the whole body, and of these those that lie on the faces
    round_ = help_.lines(help_.outlines(whole, way if eye is None else -help_.axes(p)[3], eye))
    own = occt.compound(faces)
    mine = [e for e in round_ if on(own, e)]
    return help_.taken(help_.rims(faces) + mine, p)


def on(faces, e):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.gp import gp_Pnt
    return occt.distance(BRepBuilderAPI_MakeVertex(gp_Pnt(*help_.middle(e))).Vertex(), faces) < 1e-5


def case(name, why, parts, up=Z, along=X, origin=(0, 0, 0), look=None, eye=None, faces=(), **more):
    way = eye or look or [-c for c in up]
    given = dict(parts=parts, faces=[list(f) for f in faces], origin=list(origin), up=up, along=along, look=way,
                 from_point=int(eye is not None))
    return Case(name, why, given, occt=fallen, no_scad='projection() gives the outline of a body, not its lines', **more)


DRILLED = [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]]
STEPS = [[1, 40, 30, 10, 0, 0, 0], [1, 20, 30, 10, 0, 0, 10]]
TEE = [[2, 10, 10, 60, -30, 0, 0, *X], [2, 6, 6, 30, 0, 0, 0, *Y]]
CASES = [
    case('block', 'A block from above: its bottom and its top lie on each other.', [[1, 40, 30, 20, 0, 0, 0]],
         formula=lambda p: {'length': 140, 'centre': [20, 15, 0], 'single': 0}),
    case('block_aslant', 'A block along its diagonal: nine of its twelve edges, and three in the middle.',
         [[1, 10, 10, 10, 0, 0, 0]], [1, 1, 1], [1, -1, 0], formula=lambda p: {'length': 12 * 10 * sqrt(2 / 3)}),
    case('steps', 'A step: long edges below, short ones above; what they share comes once.', STEPS,
         formula=lambda p: {'length': 140 + 30, 'single': 0}),
    case('drilled', 'A drilled block: a rectangle and one circle.', DRILLED,
         formula=lambda p: {'length': 140 + 12 * pi}),
    case('drilled_side', 'The same from the side: the hole shows its two sides.', DRILLED, Y, X,
         formula=lambda p: {'length': 120 + 40}),
    case('drilled_aslant', 'The same from aslant.', DRILLED, [1, 0, 4], Y),
    case('cylinder', 'A cylinder from its side: a rectangle.', [[2, 5, 5, 20, 1, 2, 0, *Z]], X, Y,
         formula=lambda p: {'length': 60, 'centre': [2, 10, 0]}),
    case('cylinder_aslant', 'A cylinder from aslant: two ellipses and two lines.', [[2, 5, 5, 20, 0, 0, 0, *Z]], [3, 0, 4],
         Y, formula=lambda p: {'length': 24 + 2 * ellipse(5, 4)}),
    case('cone_aslant', 'A blunt cone from aslant.', [[2, 9, 4, 14, 0, 0, 0, 1, 0, 1]], Z, X),
    case('ball', 'A ball: a circle, although it has no edge.', [[3, 10, 4, 5, 6]],
         formula=lambda p: {'length': 20 * pi, 'centre': [4, 5, 0]}),
    case('ball_from_point', 'A ball in light from a point above its middle.', [[3, 10, 0, 0, 15]], eye=[0, 0, 41],
         formula=lambda p: {'length': 2 * pi * 41 * 10 / 24}),
    case('ring', 'A ring from above.', [[4, 20, 5, 0, 0, 0, *Z]], formula=lambda p: {'length': 80 * pi}),
    case('ring_aslant', 'A ring from aslant: both contours.', [[4, 20, 5, 0, 0, 0, *Z]], [1, 0, 2], Y),
    case('vase', 'A body turned from a free curve, from its side.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], Y, X),
    case('vase_aslant', 'The same from aslant.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], [0, 2, 1], X),
    case('oval_bar', 'A bar over an ellipse in light that falls aslant.', [[5, 12, 7, 18, 0, 0, 3]], look=[1, 1, -2]),
    case('block_from_point', 'A block in light from a point: a small top and a large bottom side.',
         [[1, 20, 20, 10, -10, -10, 10]], eye=[0, 0, 40], formula=lambda p: {
             'length': 4 * 20 * 40 / 30 + 80 * 40 / 20 + 4 * sqrt(2) * 10 * (40 / 20 - 40 / 30)}),
    case('tee_from_above', 'Two pipes with their axes in one level plane: the edge between them covers a hyperbola twice.', TEE,
         formula=lambda p: {'length': tee(), 'single': 0}),
    case('tee_aslant', 'The same from aslant: the edge is a loop.', TEE, [1, 2, 3], X),
    case('face_flat', 'The top of a drilled block alone.', DRILLED, faces=[[20, 15, 20]],
         formula=lambda p: {'length': 140 + 12 * pi, 'centre': [20, 15, 0]}),
    case('face_across', 'A side of a block across the plane: one line.', DRILLED, faces=[[40, 15, 10]],
         formula=lambda p: {'length': 30, 'centre': [40, 15, 0], 'single': 0}),
    case('face_far', 'A face on a slanted plane two metres away.', [[1, 40, 30, 20, 2000, -900, 700]], [1, 2, 2], [2, 1, -2],
         [1990, -890, 690], faces=[[2020, -885, 720]]),
    case('face_round', 'The round side of a cylinder from aslant: both rims and both sides.',
         [[2, 5, 5, 20, 0, 0, 0, *Z]], [3, 0, 4], Y, faces=[[0, 0, 10]],
         formula=lambda p: {'length': 24 + 2 * ellipse(5, 4)}),
    case('face_hole', 'The wall of a hole along the look: one circle.', DRILLED, faces=[[20, 15, 10]],
         formula=lambda p: {'length': 12 * pi, 'centre': [20, 15, 0]}),
    case('faces_two', 'Two sides of a block that share an edge, from aslant: the edge comes once.', [[1, 40, 30, 20, 0, 0, 0]],
         [0, 1, 1], X, faces=[[20, 15, 20], [20, 30, 10]],
         formula=lambda p: {'length': 3 * 40 + 2 * 30 / sqrt(2) + 2 * 20 / sqrt(2)}),
    case('face_tangent', 'A cylinder lies on a line of the plane and touches it.', [[2, 5, 5, 20, 0, 0, 5, *X]],
         formula=lambda p: {'length': 60, 'centre': [10, 0, 0]}),
]


def tee():
    """The outlines of both pipes, the ends, and the hyperbola y² = 100 - 36 + x²."""
    x = np.linspace(-6, 6, 20001)
    y = np.sqrt(64 + x * x)
    hyperbola = np.hypot(np.diff(x), np.diff(y)).sum()
    return float(2 * 60 + 2 * 20 + 2 * (30 - 10) + 12 + hyperbola - 12)


def ellipse(a, b):
    t = np.linspace(0, 2 * pi, 4096, endpoint=False)
    return float(np.sqrt((a * np.sin(t)) ** 2 + (b * np.cos(t)) ** 2).mean() * 2 * pi)
