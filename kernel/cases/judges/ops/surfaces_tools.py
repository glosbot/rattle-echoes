# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Tools: a surface cut, extended, raised, with more knots, turned over, as Bezier patches or as a spline."""
import os
import sys
from math import cos, pi, radians, sin, tan

import numpy as np
from OCP.Geom import (Geom_BSplineSurface, Geom_ConicalSurface, Geom_CylindricalSurface, Geom_RectangularTrimmedSurface,
                      Geom_SphericalSurface, Geom_ToroidalSurface)
from OCP.GeomConvert import (GeomConvert, GeomConvert_BSplineSurfaceToBezierSurface,
                             GeomConvert_CompBezierSurfacesToBSplineSurface)
from OCP.TColGeom import TColGeom_Array2OfBezierSurface
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import area_of, face, plate, spline_surface  # noqa: E402

from judge import Case  # noqa: E402

# The surface: a net of 5 by 4 points, degree 3, one inner knot at 0.5 along u. In `ball` it has weights as well.
NET = [[10.0 * i, 12.0 * j, round(3 * sin(1.3 * i) + 2 * cos(1.1 * j + 0.4 * i), 6)] for i in range(5) for j in range(4)]
WEIGHTS = [1.0 + 0.15 * ((3 * i + 2 * j) % 4) for i in range(5) for j in range(4)]
KNOTS = [[(0, 4), (0.5, 1), (1, 4)], [(0, 4), (1, 4)]]


def wave(p):
    net = np.array(p.net).reshape(5, 4, 3)
    return spline_surface(net, (3, 3), KNOTS, None if p.weights == [1.0] else np.array(p.weights).reshape(5, 4))


SHEET = '''
function basis(k, i, n, t) = n == 0 ? ((k[i] <= t && t < k[i + 1]) || (t >= 1 && k[i] < 1 && k[i + 1] == 1) ? 1 : 0)
    : (k[i + n] > k[i] ? (t - k[i]) / (k[i + n] - k[i]) * basis(k, i, n - 1, t) : 0)
    + (k[i + n + 1] > k[i + 1] ? (k[i + n + 1] - t) / (k[i + n + 1] - k[i + 1]) * basis(k, i + 1, n - 1, t) : 0);
function weight(k) = len(weights) == 1 ? 1 : weights[k];
KU = [0, 0, 0, 0, 0.5, 1, 1, 1, 1]; KV = [0, 0, 0, 0, 1, 1, 1, 1];
function whole(u, v) = let (a = [for (i = [0 : 4]) basis(KU, i, 3, u)], b = [for (j = [0 : 3]) basis(KV, j, 3, v)],
    all = [for (i = [0 : 4]) for (j = [0 : 3]) let (k = 4 * i + j, w = weight(k) * a[i] * b[j]) [net[k][0] * w, net[k][1] * w, net[k][2] * w, w]])
    plain(sum3(all));
function s(u, v) = whole(range[0] + (range[1] - range[0]) * u, range[2] + (range[3] - range[2]) * v);
'''


def point(net, weights, u, v):
    """By the sums of Cox and de Boor."""
    def shares(knots, t):
        flat = [k for k, n in knots for _ in range(n)]

        def one(i, n):
            if n == 0:
                return 1.0 if flat[i] <= t < flat[i + 1] or (t >= 1 and flat[i] < 1 == flat[i + 1]) else 0.0
            a = (t - flat[i]) / (flat[i + n] - flat[i]) * one(i, n - 1) if flat[i + n] > flat[i] else 0
            b = (flat[i + n + 1] - t) / (flat[i + n + 1] - flat[i + 1]) * one(i + 1, n - 1) if flat[i + n + 1] > flat[i + 1] else 0
            return a + b
        return np.array([one(i, 3) for i in range(len(flat) - 4)])
    share = np.outer(shares(KNOTS[0], u), shares(KNOTS[1], v)).ravel() * (np.array(weights) if len(weights) > 1 else 1)
    return share @ np.array(net) / share.sum()


def smooth_rows(net, weights, box):
    """The border as curves for the rim of the plate."""
    a, b, c, d = box
    rows = []
    for at in (lambda t: (a + (b - a) * t, c), lambda t: (a + (b - a) * t, d), lambda t: (a, c + (d - c) * t), lambda t: (b, c + (d - c) * t)):
        rows.append(np.array([point(net, weights, *at(k / 600)) for k in range(601)]))
    return rows


def tool(name, why, what, change, box=(0, 1, 0, 1), weights=None, no_scad=None, **given):
    """`change` gives OpenCascade's surface and its bounds; `box` is what is left of the first surface."""
    weights = weights or [1.0]
    def flat_length(row, s):
        return np.hypot(*np.diff(row[::s], axis=0)[:, :2].T).sum()
    around = 0.01 * sum(flat_length(r, 1) + (flat_length(r, 1) - flat_length(r, 2)) / 3 for r in smooth_rows(NET, weights, box))
    judge = plate(SHEET, [])
    judge['scad_is'] = lambda m: {'area': (m.area - around) / 2}
    if no_scad:
        judge = dict(no_scad=no_scad)

    def inner(u, v):
        a, b, c, d = box
        return point(NET, weights, a + (b - a) * u, c + (d - c) * v)
    return Case(name, why, dict(what=what, net=NET, weights=weights, range=list(box), **given), occt=lambda p: change(wave(p)),
                formula=lambda p: {'area': area_of(inner, 20, 2 if box[0] < 0.5 < box[1] else 1)}, **judge)


def changed(surface, *steps):
    for name, *words in steps:
        getattr(surface, name)(*words)
    return face(surface)


def bezier_patches(surface):
    made = GeomConvert_BSplineSurfaceToBezierSurface(surface)
    array = TColGeom_Array2OfBezierSurface(1, made.NbUPatches(), 1, made.NbVPatches())
    made.Patches(array)
    return array


def joined(surface):
    made = GeomConvert_CompBezierSurfacesToBSplineSurface(bezier_patches(surface))
    lists = [made.UKnots().Array1(), made.VKnots().Array1(), made.UMultiplicities().Array1(), made.VMultiplicities().Array1()]
    return face(Geom_BSplineSurface(made.Poles().Array2(), *lists, made.UDegree(), made.VDegree()))


def axes():
    return gp_Ax3(gp_Pnt(1, 2, 3), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))


def as_spline(name, why, kind, sizes, bounds, area):
    """A piece of a round surface that is a spline; OpenCascade converts its own."""
    maker = {'cylinder': Geom_CylindricalSurface, 'sphere': Geom_SphericalSurface, 'torus': Geom_ToroidalSurface,
             'cone': lambda a, r, half: Geom_ConicalSurface(a, half, r)}[kind]

    def shape(_):
        a, b, c, d = bounds
        if kind == 'cone':          # OpenCascade counts along the slanted line, we along the axis
            c, d = c / cos(sizes[1]), d / cos(sizes[1])
        piece = Geom_RectangularTrimmedSurface(maker(axes(), *sizes), a, b, c, d)
        return face(GeomConvert.SurfaceToBSplineSurface_s(piece))
    return Case(name, why, dict(what=kind, sizes=sizes, range=bounds, origin=[1, 2, 3]), occt=shape,
                no_scad='a round piece: the formula says it', formula=lambda _: {'area': area})


CASES = [
    tool('piece', 'Cut to a range that holds the inner knot.', 'piece', lambda s: changed(s, ('Segment', 0.2, 0.9, 0.1, 0.65, 1e-9, 1e-9)),
         (0.2, 0.9, 0.1, 0.65)),
    tool('piece_at_knot', 'Cut exactly at the inner knot.', 'piece', lambda s: changed(s, ('Segment', 0.5, 1.0, 0.0, 1.0, 1e-9, 1e-9)),
         (0.5, 1.0, 0.0, 1.0)),
    tool('piece_with_weights', 'Cut where the surface has weights.', 'piece',
         lambda s: changed(s, ('Segment', 0.3, 0.7, 0.25, 1.0, 1e-9, 1e-9)), (0.3, 0.7, 0.25, 1.0), WEIGHTS),
    tool('thin_piece', 'A strip of a thousandth of the surface.', 'piece',
         lambda s: changed(s, ('Segment', 0.6, 0.601, 0.0, 1.0, 1e-9, 1e-9)), (0.6, 0.601, 0.0, 1.0),
         no_scad='a strip 0.04 mm wide, and its files keep only six digits'),
    tool('split', 'Divided at 0.35: the second part.', 'split', lambda s: changed(s, ('Segment', 0.35, 1.0, 0.0, 1.0, 1e-9, 1e-9)),
         (0.35, 1.0, 0.0, 1.0)),
    tool('raised', 'Degrees 5 and 4 instead of 3.', 'raised', lambda s: changed(s, ('IncreaseDegree', 5, 4))),
    tool('raised_with_weights', 'The same with weights.', 'raised', lambda s: changed(s, ('IncreaseDegree', 5, 4)), weights=WEIGHTS),
    tool('knots', 'Knots at 0.3 twice along u and at 0.8 along v.', 'knots',
         lambda s: changed(s, ('InsertUKnot', 0.3, 2, 1e-9), ('InsertVKnot', 0.8, 1, 1e-9))),
    tool('swapped', 'u and v change places: the normal turns over.', 'swapped', lambda s: changed(s, ('ExchangeUV',))),
    tool('reversed', 'u runs the other way.', 'reversed', lambda s: changed(s, ('UReverse',))),
    tool('patches', 'Into Bezier patches and back to one surface.', 'patches', joined),
    as_spline('tube', 'A part of a cylinder over 250 degrees.', 'cylinder', [7.0], [0.5, 0.5 + radians(250), -3.0, 9.0], 7 * radians(250) * 12),
    as_spline('cone', 'A cone up to its tip.', 'cone', [6.0, -0.4], [0.0, 2 * pi, 0.0, 6 / tan(0.4)], pi * 6 * 6 / sin(0.4)),
    as_spline('ball', 'Three quarters of a ball from pole to pole: two borders are points.', 'sphere', [5.0],
              [0.0, 1.5 * pi, -pi / 2, pi / 2], 75 * pi),
    as_spline('ring', 'A whole ring, closed both ways.', 'torus', [12.0, 4.0], [0.0, 2 * pi, 0.0, 2 * pi], 4 * pi * pi * 48),
]
