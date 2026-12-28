# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extend: a surface made longer at one border, straight, with its curvature, or as its last piece goes on."""
import os
import sys
from math import comb, cos, hypot, radians, sin

import numpy as np
from OCP.Geom import Geom_CylindricalSurface
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import area_of, exactly, face  # noqa: E402
from surfaces_tools import NET, point  # noqa: E402

from judge import Case  # noqa: E402

# How a surface goes on is a matter of choice, and OpenCascade chooses its lengths another way. So the rule itself is the
# formula: behind the border the surface is its own Taylor sum of order 1 (straight), 2 (bent) or 3 (the same polynomial),
# up to the parameter at which the shortest line across the new part is as long as wanted. OpenCascade shows that surface.
# With weights the sum is taken of the points times their weights. The derivatives come from the control points alone.
STRAIGHT = [[12.0 * i, 9.0 * j, [0, 4, 9, 7, 2][i]] for i in range(5) for j in range(4)]
FLAT = [[12.0 * i, 9.0 * j, 5.0] for i in range(5) for j in range(4)]


def whole(p):
    """The net with its weights, turned so that the border is where the first parameter is highest, its knot and what turns
    a point back: the surface is known from its values alone."""
    weights = p.weights if len(p.weights) > 1 else [1.0] * 20
    net = np.column_stack([np.array(p.net) * np.array(weights)[:, None], weights])

    def value(u, v):
        parts = [point([row[3 * k:3 * k + 3] for row in np.column_stack([net, net[:, :2]])], [1.0], u, v) for k in (0, 1)]
        return np.array([*parts[0], parts[1][0]])
    return {'high_u': lambda t, s: value(t, s), 'low_u': lambda t, s: value(1 - t, s),
            'high_v': lambda t, s: value(s, t), 'low_v': lambda t, s: value(s, 1 - t)}[p.border]


def sums(p):
    """The Taylor sum at the border as a function of the step and the place along the border."""
    f, order = whole(p), {'straight': 1, 'bent': 2, 'same': 3}[p.going]
    # The last piece is a polynomial of degree 3: four of its places say all of it
    steps = np.array([0.0, 0.1, 0.2, 0.3])
    solve = np.linalg.inv(np.array([[(-s) ** k for k in range(4)] for s in steps]))
    known = {}

    def at(step, s):
        if s not in known:
            known[s] = solve @ np.array([f(1 - k, s) for k in steps])
        return sum(known[s][k] * step ** k for k in range(order + 1))
    return at


def plain(q):
    return q[:3] / q[3]


def reach(p):
    """The step at which the shortest of 129 lines is as long as wanted."""
    at = sums(p)
    x, w = np.polynomial.legendre.leggauss(24)

    def longest(step):
        lengths = []
        for s in np.linspace(0, 1, 129):
            ends = [np.linalg.norm(plain(at(step * (t + 1e-6), s)) - plain(at(step * (t - 1e-6), s))) / 2e-6 for t in (x + 1) / 2]
            lengths.append(float(np.dot(ends, w / 2)))
        return min(lengths)
    low, high = 0.0, 1e-3
    while longest(high) < p.by:
        low, high = high, high * 2
    for _ in range(45):
        middle = (low + high) / 2
        low, high = (low, middle) if longest(middle) >= p.by else (middle, high)
    return high


def longer(p, step=None):
    """The whole surface over 0 to 1 both ways, and where its border was."""
    step, f, at = step or reach(p), whole(p), sums(p)
    old = 1 / (1 + step)

    def value(t, s):
        t = t * (1 + step)
        return f(t, s) if t <= 1 else at(t - 1, s)
    return value, old


def shown(p):
    value, old = longer(p)
    across = p.border[-1] == 'v'
    inner = [((old / 2, 1), (old, 3)), ()] if not across else [((old, 3),), ((0.5, 1),)]
    # Every way round has to have the normal of ours: u x v
    turn = p.border in ('low_u', 'high_v')

    def right(a, b):
        q = value(a, 1 - b if turn else b)
        return q if len(p.weights) > 1 else plain(q)
    return face(exactly(right, (3, 3), inner))


def area(p):
    value, old = longer(p)
    across = p.border[-1] == 'v'
    ranges = [(0, old), (old, 1)] if across else [(0, old / 2), (old / 2, old), (old, 1)]
    return sum(area_of(lambda a, b, low=low, high=high: plain(value(low + (high - low) * a, b)), 20, 2 if across else 1) for low, high in ranges)


def case(name, why, net, border, going, by, weights=None, **more):
    given = dict(what='extended', net=net, weights=weights or [1.0], border=border, going=going, by=by)
    return Case(name, why, given, occt=shown, formula=lambda p: {'area': area(p)}, **more)


NO_SCAD = 'the step comes from a length that has no formula in closed form; OpenSCAD would only draw the numbers of the formula'


def tube(name, why, going, r=7.0, high=12.0, angle=radians(80), by=6.0, **more):
    """A part of a cylinder: as itself it goes on around, straight it leaves along the tangent."""
    def shape(p):
        if going == 'same':
            return face(Geom_CylindricalSurface(gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), r), (0, angle + by / r, 0, high))
        h = angle / 2
        net = [np.array([r, 0, 1.0]), np.array([r * cos(h), r * sin(h), cos(h)]), np.array([r * cos(angle), r * sin(angle), 1.0])]
        end, way = net[2], 2 * (net[2] - net[1])

        # The weights make the way along the tangent uneven, so the step is looked for
        def gone(step):
            q = end + step * way
            return hypot(*(q[:2] / q[2] - end[:2]))
        low, high_ = 0.0, 1e-3
        while gone(high_) < by:
            low, high_ = high_, 2 * high_
        for _ in range(60):
            middle = (low + high_) / 2
            low, high_ = (low, middle) if gone(middle) >= by else (middle, high_)
        step = high_

        def value(u, v):
            t = u * (1 + step)
            q = sum(comb(2, k) * t ** k * (1 - t) ** (2 - k) * net[k] for k in range(3)) if t <= 1 else end + (t - 1) * way
            return [q[0], q[1], q[2] * high * v, q[2]]
        return face(exactly(value, (2, 1), (((1 / (1 + step), 2),), ())))
    return Case(name, why, dict(what='tube', r=r, high=high, angle=angle, going=going, by=by), occt=shape,
                formula=lambda _: {'area': high * (r * angle + by)}, no_scad='a tube that goes on by a length: the formula says it', **more)


CASES = [
    case('straight', 'Along the tangents: each line grows by the same length.', STRAIGHT, 'high_u', 'straight', 5.0, no_scad=NO_SCAD),
    case('straight_low', 'At the other end, where the parameters go below 0.', STRAIGHT, 'low_u', 'straight', 5.0, no_scad=NO_SCAD),
    case('straight_wavy', 'The lines grow by different lengths; the slowest by just the given one.', NET, 'high_u', 'straight', 8.0, no_scad=NO_SCAD),
    case('bent', 'With the curvature at the border.', STRAIGHT, 'high_u', 'bent', 5.0, no_scad=NO_SCAD),
    case('bent_wavy', 'With the curvature, along v.', NET, 'high_v', 'bent', 8.0, no_scad=NO_SCAD),
    case('bent_low', 'With the curvature, below the lowest v.', NET, 'low_v', 'bent', 8.0, no_scad=NO_SCAD),
    case('same', 'The last piece goes on as the same polynomial.', NET, 'high_u', 'same', 6.0, no_scad=NO_SCAD),
    case('same_low', 'The first piece goes on the other way.', NET, 'low_u', 'same', 6.0, no_scad=NO_SCAD),
    case('flat', 'A flat surface stays flat.', FLAT, 'high_v', 'same', 10.0, no_scad=NO_SCAD),
    case('hair', 'Longer by a thousandth of a millimetre.', NET, 'high_u', 'bent', 1e-3, no_scad=NO_SCAD),
    case('far', 'Straight, by twenty times its length.', STRAIGHT, 'high_u', 'straight', 1000.0, no_scad=NO_SCAD),
    tube('tube', 'A part of a cylinder goes on as the same cylinder.', 'same'),
    tube('tube_straight', 'A part of a cylinder goes on along its tangent plane.', 'straight'),
]
