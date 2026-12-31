# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves of bodies in a sketch as they lie in space: their places are those of the frame of the sketch."""
import importlib
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case

help_ = importlib.import_module('sketch-project_help')
X, Y, Z = help_.X, help_.Y, help_.Z


def there(p):
    if p.curves:
        edges = help_.curves(p.curves)
    else:
        whole = help_.body(p.parts)
        edges = help_.rims(help_.chosen(whole, p.faces)) if p.faces else help_.real(whole)
    if not edges:
        return occt.compound([])
    return help_.measured(help_.flat(occt.compound(edges), p.origin, p.up, p.along))


def case(name, why, parts=(), up=Z, along=X, origin=(0, 0, 0), faces=(), curves=(), **more):
    given = dict(parts=[list(r) for r in parts], curves=[list(r) for r in curves], faces=[list(f) for f in faces],
                 origin=list(origin), up=up, along=along)
    return Case(name, why, given, occt=there, no_scad='OpenSCAD has no edges to take', **more)


DRILLED = [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]]
CASES = [
    case('line', 'A line beside the plane.', curves=[[1, 1, 2, 3, 11, 12, 13]], origin=[1, 2, 0],
         formula=lambda p: {'length': 10 * sqrt(3), 'box': [0, 0, 3, 10, 10, 13]}),
    case('circle', 'A circle that leans over a leaning plane.', curves=[[2, 8, 3, 4, 25, 1, 2, 3, 3, 0, -1, 0, 360]],
         up=[1, 1, 1], along=[1, -1, 0], formula=lambda p: {'length': 16 * pi}),
    case('ellipse', 'A piece of an ellipse.', curves=[[4, 14, 6, 1, 2, 3, 0, 1, 1, *X, 30, 200]], up=[1, 1, 3],
         along=[1, -1, 0], origin=[4, 4, 4]),
    case('spline', 'A spline in space.', curves=[[3, 0, 0, 0, 10, 0, 12, 20, 25, -6, 35, 5, 9]], up=[1, -2, 2],
         along=[2, 1, 0], origin=[5, 5, 5]),
    case('coil', 'A coil stays a coil.', curves=[[5, 9, 4, 3.5, 2, 1, 0]], up=X, along=Y,
         formula=lambda p: {'length': 3.5 * sqrt((18 * pi) ** 2 + 16)}),
    case('body', 'All edges of a drilled block.', DRILLED, [0, 1, 3], X, [20, 15, 10],
         formula=lambda p: {'length': 4 * 90 + 24 * pi, 'chains': 3}),
    case('saddle', 'The rim of a hole through a round bar: a free curve on both.',
         [[2, 15, 15, 60, 0, 0, 0, *X], [-2, 6, 6, 60, 30, 0, -30, *Z]], Z, X, [30, 0, 0]),
    case('face', 'A face on a plane that holds it.', DRILLED, origin=[0, 0, 20], faces=[[20, 15, 20]],
         formula=lambda p: {'length': 140 + 12 * pi, 'box': [0, 0, 0, 40, 30, 0]}),
    case('faces', 'Two faces that share an edge.', DRILLED, X, Y, [40, 0, 0], faces=[[40, 15, 10], [20, 30, 10]],
         formula=lambda p: {'length': 100 + 100, 'chains': 1}),
    case('far', 'A block two metres away.', [[1, 40, 30, 20, 2000, -900, 700]], [1, 2, 2], [2, 1, -2], [1990, -890, 690],
         formula=lambda p: {'length': 360}),
    case('ball', 'A ball has no edges: nothing.', [[3, 10, 0, 0, 0]]),
]
