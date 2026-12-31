# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The same factor along every axis: curved bodies get new, finer facets when they grow.

Every length from the point `centre` is multiplied by `factor`, which is above 0. The lists of the part are those of
`deform_help`.
"""
import math

import numpy as np

from judge import Case
from occt import Refused, done
from ops.deform_help import part_module, solid

pi = math.pi


def scaled(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCP.gp import gp_Pnt, gp_Trsf
    if not 0 < p.factor < 1e300:
        raise Refused('a factor of 0, below 0 or without an end')
    change = gp_Trsf()
    change.SetScale(gp_Pnt(*map(float, p.centre)), float(p.factor))
    return done(BRepBuilderAPI_Transform(solid(p), change, True), 'scale')


def case(name, why, part, factor, volume, counts=None, centre=(0, 0, 0), middle=None, **more):
    given = dict(part, factor=factor, centre=list(centre))
    more.setdefault('scad', None if 'no_scad' in more else
                    part_module(given) + 'translate(centre) scale(factor) translate(-centre) part();')

    def formula(p):
        found = dict(counts or {}, volume=volume * factor ** 3)
        if middle is not None:
            found['centre'] = [c + factor * (m - c) for c, m in zip(centre, middle)]
        return found
    return Case(name, why, given, occt=scaled, formula=formula, **more)


ROD = dict(cones=[[0, 0, 0, 0, 0, 1, 3, 3, 8]])
CONE = dict(cones=[[1, 0, 0, 0, 0, 1, 5, 2, 7]])
BALL = dict(balls=[[2, 1, 0, 4]])
RING = dict(rings=[[0, 0, 0, 0, 0, 1, 6, 1.5]])
HOLED = dict(boxes=[[0, 0, 0, 30, 20, 8]], no_cones=[[8, 10, -1, 0, 0, 1, 4, 4, 10], [22, 10, -1, 0, 0, 1, 3, 3, 10]])
HOLED_VOLUME = 4800 - 200 * pi
# The arc ends at the flat face whatever the number of facets is: a ball that is cut has its rings elsewhere each time
CAP = '''translate(centre) scale(factor) translate(-centre) rotate_extrude()
polygon(concat([[0, 2]], [for (i = [0:$fn / 4]) let (a = acos(0.4) * i / ($fn / 4)) 5 * [sin(a), cos(a)]]));'''
ROUND = dict(faces=3, edges=2)
ONE = dict(faces=1)
CASES = [
    case('rod_a_fifth', 'Just below the factor from which facets are made anew.', ROD, 1.2, 72 * pi, ROUND, middle=[0, 0, 4]),
    case('rod_over_the_step', 'Just above it: new facets on the same cylinder.', ROD, 1.26, 72 * pi, ROUND, middle=[0, 0, 4]),
    case('cone_ten_times', 'A cone of 10 times the size.', CONE, 10.0, pi * 7 / 3 * 39, ROUND),
    case('ball_thousand_times', 'A ball of under a millimetre becomes one of 400 mm.', dict(balls=[[2, 1, 0, 0.4]]), 1000.0, 0.256 * pi / 3, ONE,
         centre=(2, 1, 0), middle=[2, 1, 0], scad='translate(centre) scale(factor) translate(-centre) translate([2, 1, 0]) sphere(0.4);'),
    case('ring_ten_times', 'A ring of 10 times the size.', RING, 10.0, 27 * pi * pi, ONE, middle=[0, 0, 0]),
    case('holes_a_quarter', 'A plate with two holes, over the step.', HOLED, 1.26, HOLED_VOLUME, dict(faces=8, edges=16)),
    case('holes_thousand_times', 'The same, 30 metres long.', HOLED, 1000.0, HOLED_VOLUME, dict(faces=8, edges=16)),
    case('around_a_point', 'The place that stays is not the origin.', HOLED, 1.26, HOLED_VOLUME, dict(faces=8, edges=16),
         centre=(30, 20, 8)),
    case('small', 'A thousandth of the size.', HOLED, 0.001, HOLED_VOLUME, dict(faces=8, edges=16)),
    case('far_away', 'A part ten metres from the origin, scaled about a point there.',
         dict(boxes=[[10000, 5000, -2000, 20, 20, 10]], no_cones=[[10010, 5010, -2001, 0, 0, 1, 5, 5, 12]]), 2.0,
         4000 - 250 * pi, dict(faces=7, edges=14), centre=(10000, 5000, -2000),
         no_scad='OpenSCAD writes places with six digits, which leaves 0.1 mm there'),
    case('small_pin_far', 'A pin of 0.6 mm, a thousand times as large.', dict(cones=[[0, 0, 0, 0, 0, 1, 0.3, 0.3, 1]]),
         1000.0, 0.09 * pi, ROUND, middle=[0, 0, 0.5]),
    case('cap_grows', 'A cap of a ball over a flat face.',
         dict(balls=[[0, 0, 0, 5]], no_cones=[[0, 0, -6, 0, 0, 1, 7, 7, 8]]), 10.0, pi * 9 * (15 - 3) / 3, dict(faces=2, edges=1), scad=CAP),
    Case('factor_zero', 'A factor of 0 leaves nothing.', dict(ROD, factor=0.0, centre=[0, 0, 0]), occt=scaled, refused=True),
    Case('factor_below_zero', 'A factor below 0.', dict(ROD, factor=-2.0, centre=[0, 0, 0]), occt=scaled, refused=True),
    Case('factor_without_end', 'A factor that is infinite.', dict(ROD, factor=float('inf'), centre=[0, 0, 0]),
         occt=scaled, refused=True),
]
