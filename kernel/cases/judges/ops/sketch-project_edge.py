# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves on the plane of a sketch: lines, circles, ellipses and splines, along any light."""
import importlib
import os
import sys
from math import cos, pi, radians, sqrt

sys.path.insert(0, os.path.dirname(__file__))
from judge import Case

help_ = importlib.import_module('sketch-project_help')
X, Y, Z = help_.X, help_.Y, help_.Z


def oval(a, b):
    """The length around an ellipse, by the mean of its speed at even angles, which converges at once."""
    import numpy as np
    t = np.linspace(0, 2 * pi, 4096, endpoint=False)
    return float(np.sqrt((a * np.sin(t)) ** 2 + (b * np.cos(t)) ** 2).mean() * 2 * pi)


def case(name, why, curves, up=Z, along=X, origin=(0, 0, 0), look=None, eye=None, **more):
    way = eye or look or [-c for c in up]
    given = dict(curves=curves, origin=list(origin), up=up, along=along, look=way, from_point=int(eye is not None))
    return Case(name, why, given, occt=lambda p: help_.taken(help_.curves(p.curves), p),
                no_scad='OpenSCAD has no curves, only areas and bodies', **more)


BOW = [3, 0, 0, 0, 10, 0, 12, 20, 25, -6, 35, 5, 9]
CASES = [
    case('line', 'A line that rises: shorter on the plane.', [[1, 1, 2, 3, 31, 42, 53]],
         formula=lambda p: {'length': 50, 'centre': [16, 22, 0], 'single': 0}),
    case('line_across', 'A line straight towards the plane: a point.', [[1, 4, 5, 6, 4, 5, 60]],
         formula=lambda p: {'single': 1}),
    case('line_far_away', 'A line two metres away on a slanted plane.', [[1, 2000, 1500, 900, 2010, 1520, 930]],
         [1, 2, 2], [2, 1, -2], [1990, 1500, 890], formula=lambda p: {'length': sqrt(1400 - (110 / 3) ** 2)}),
    case('line_in_the_plane', 'A line in a slanted plane: as long as before.', [[1, 0, 0, 0, 0, 20, -20]], [0, 1, 1], X,
         formula=lambda p: {'length': 20 * sqrt(2), 'centre': [0, 10 * sqrt(2), 0]}),
    case('circle_level', 'A circle beside the plane and level: the same circle.', [[2, 8, 3, 4, 25, *Z, *X, 0, 360]],
         formula=lambda p: {'length': 16 * pi, 'centre': [3, 4, 0], 'box': [-5, -4, 0, 11, 12, 0]}),
    case('circle_slanted', 'A circle that leans by 60 degrees: an ellipse half as wide.',
         [[2, 10, 0, 0, 5, 0, sqrt(3) / 2, 0.5, *X, 0, 360]],
         formula=lambda p: {'length': oval(10, 5), 'centre': [0, 0, 0], 'box': [-10, -5, 0, 10, 5, 0]}),
    case('circle_upright', 'A circle that stands across the plane: a line as long as its diameter, once.',
         [[2, 7, 1, 2, 3, *Y, *Z, 0, 360]], formula=lambda p: {'length': 14, 'centre': [1, 2, 0]}),
    case('arc_upright', 'An upright arc over its top: the line goes to the highest place, not to the ends.',
         [[2, 10, 0, 0, 0, *Y, *X, -100, 40]], formula=lambda p: {'length': 10 + 10 * cos(radians(100)) * -1}),
    case('arc_turned', 'A piece of a circle that leans.', [[2, 12, 5, 0, 5, 1, 2, 3, 3, 0, -1, 20, 250]]),
    case('ellipse_level', 'A level ellipse, turned.', [[4, 12, 5, 1, 1, 9, *Z, 1, 1, 0, 0, 360]],
         formula=lambda p: {'length': oval(12, 5), 'centre': [1, 1, 0]}),
    case('ellipse_to_circle', 'An ellipse that leans just so that it looks round.',
         [[4, 10, 6, 0, 0, 4, 0.8, 0, 0.6, 0.6, 0, -0.8, 0, 360]], formula=lambda p: {'length': 12 * pi}),
    case('ellipse_piece', 'A piece of an ellipse on a slanted plane.', [[4, 14, 6, 1, 2, 3, *Z, *X, 30, 200]], [1, 1, 3],
         [1, -1, 0]),
    case('spline', 'A spline in space from above.', [BOW]),
    case('spline_slanted', 'The same spline on a slanted plane.', [BOW], [1, -2, 2], [2, 1, 0], [5, 5, 5]),
    case('spline_upright', 'A spline in an upright plane that goes to and fro: one line.',
         [[3, 0, 0, 0, 30, 0, 10, -10, 0, 20, 20, 0, 30]]),
    case('coil', 'A coil seen along its axis: one circle, although it goes around three times and a half.',
         [[5, 9, 4, 3.5, 2, 1, 0]], formula=lambda p: {'length': 18 * pi, 'centre': [2, 1, 0]}),
    case('coil_aslant', 'The same coil from aslant: loops.', [[5, 9, 4, 3.5, 2, 1, 0]], [1, 0, 2], Y),
    case('light_aslant', 'A square and a circle in light that falls aslant.',
         [[1, 0, 0, 10, 20, 0, 10], [1, 20, 0, 10, 20, 20, 10], [2, 6, 10, 10, 10, *Z, *X, 0, 360]],
         look=[1, 2, -4], formula=lambda p: {'length': 40 + 12 * pi}),
    case('light_aslant_circle', 'An upright circle in slanted light: an ellipse.', [[2, 6, 0, 0, 10, *X, *Y, 0, 360]],
         look=[2, 1, -3]),
    case('from_point_line', 'A line in light from a point: longer.', [[1, -5, 0, 10, 5, 0, 10]], eye=[0, 0, 30],
         formula=lambda p: {'length': 15, 'centre': [0, 0, 0]}),
    case('from_point_circle', 'A level circle in light from a point: a larger circle.',
         [[2, 6, 4, 0, 10, *Z, *X, 0, 360]], eye=[0, 0, 40], formula=lambda p: {'length': 16 * pi, 'centre': [16 / 3, 0, 0]}),
    case('from_point_leaning', 'A circle that leans in light from a point.', [[2, 6, 4, 0, 10, 1, 1, 3, *X, 0, 360]],
         eye=[3, -5, 40]),
    case('from_point_spline', 'A spline in light from a point beside it.', [BOW], eye=[10, 0, 60]),
    case('covered', 'Three lines above each other: each place once.',
         [[1, 0, 0, 0, 20, 0, 0], [1, 10, 0, 5, 35, 0, 5], [1, 5, 0, 9, 12, 0, 1]],
         formula=lambda p: {'length': 35, 'centre': [17.5, 0, 0]}),
    case('covered_arcs', 'Two arcs of one circle at two heights that cover each other in part.',
         [[2, 10, 0, 0, 0, *Z, *X, 0, 200], [2, 10, 0, 0, 7, 0, 0, -1, *X, -90, 30]],
         formula=lambda p: {'length': 10 * radians(230)}),
    case('covered_whole', 'Two whole circles above each other, begun at other places.',
         [[2, 10, 0, 0, 0, *Z, *X, 0, 360], [2, 10, 0, 0, 7, *Z, *Y, 0, 360]], formula=lambda p: {'length': 20 * pi}),
    case('points_together', 'Two lines above each other and across the plane, and one with its end there.',
         [[1, 4, 5, 6, 4, 5, 60], [1, 4, 5, 70, 4, 5, 80], [1, 9, 9, 0, 9, 9, 8], [1, 9, 9, 8, 20, 9, 8]],
         formula=lambda p: {'length': 11, 'single': 1}),
    case('tiny', 'An arc of 0.02 mm beside a line of 500 mm.',
         [[1, 0, 0, 0, 500, 0, 40], [2, 0.02, 500, 10, 4, 0, 1, 1, *X, 0, 270]]),
]
