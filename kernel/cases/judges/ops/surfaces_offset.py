# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Offset: the surface at a distance along the normal, exact where there is one, else fitted with a stated distance."""
import os
import sys
from math import cos, pi, sin, tan

import numpy as np
from OCP.Geom import (Geom_ConicalSurface, Geom_CylindricalSurface, Geom_OffsetSurface, Geom_Plane, Geom_SphericalSurface,
                      Geom_ToroidalSurface)
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import face  # noqa: E402
from surfaces_curvature import by_forms  # noqa: E402
from surfaces_tools import NET, WEIGHTS, point, wave  # noqa: E402

import occt  # noqa: E402
from judge import Case  # noqa: E402

MAKER = {'plane': lambda axes, _: Geom_Plane(axes), 'cylinder': Geom_CylindricalSurface, 'sphere': Geom_SphericalSurface,
         'torus': Geom_ToroidalSurface, 'cone': lambda axes, r, half: Geom_ConicalSurface(axes, half, r)}
NO_SCAD = 'OpenSCAD has no offset of a surface, and drawn from the formula it would say the same as the formula'


def shape(p):
    if p.kind == 'spline':
        return face(Geom_OffsetSurface(wave(p), p.by))
    place = gp_Ax3(gp_Pnt(*p.origin), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
    a, b, c, d = p.range
    if p.kind == 'cone':          # OpenCascade counts along the slanted line, we along the axis
        c, d = c / cos(p.sizes[1]), d / cos(p.sizes[1])
    made = Geom_OffsetSurface(MAKER[p.kind](place, *p.sizes), p.by)
    plain = made.Surface()
    if plain is None:
        raise occt.Refused('no offset is left')
    return face(plain, (a, b, c, d))


def round_(name, why, kind, sizes, by, bounds, area=None, origin=(1, 2, 3), **more):
    return Case(name, why, dict(kind=kind, sizes=sizes, by=by, range=bounds, origin=list(origin)), occt=shape,
                **(dict(no_scad=NO_SCAD, formula=lambda _: {'area': area}) if area else {}), **more)


def spline(name, why, by, net=NET, weights=None, within=1e-5, **more):
    weights = weights or [1.0]

    def area(p):
        """The offset has (1 - 2 H d + K d^2) times the area at each place."""
        x, w = np.polynomial.legendre.leggauss(16)
        total = 0.0
        for start in (0.0, 0.5):
            for a, one in zip((x + 1) / 4 + start, w / 4):
                for b, two in zip((x + 1) / 2, w / 2):
                    f, h = (lambda s, t: point(net, weights, s, t)), 1e-4
                    slope = lambda g: (g(-2) - 8 * g(-1) + 8 * g(1) - g(2)) / (12 * h)  # noqa: E731
                    cross = np.cross(slope(lambda k: f(a + k * h, b)), slope(lambda k: f(a, b + k * h)))
                    place = type('Place', (), dict(net=net, weights=weights, at=(a, b)))
                    bend = by_forms(place)
                    total += one * two * np.linalg.norm(cross) * (1 - 2 * bend['mean'] * by + bend['gauss'] * by * by)
        return {'area': float(total)}
    return Case(name, why, dict(kind='spline', net=net, weights=weights, by=by, within=within, exact_area=area(None)['area']), occt=shape, no_scad=NO_SCAD, formula=area, **more)


def rough(by):
    """OpenCascade's sum for the area of an offset surface is not as exact as it says."""
    return dict(wider={'area': by}, wider_why="its routine for the area of a face is inexact on an offset surface: Gauss' rule over "
                "its own derivatives of the same surface gives the formula's number to eleven digits; our area is held to the "
                "formula within 1e-5 in the test")


TILTED = [[10.0 * i, 12.0 * j, 5.0 * i] for i in range(5) for j in range(4)]
WIDE = 1.5 * pi
CASES = [
    round_('plane', 'A plane moves.', 'plane', [0.0], 3.0, [0, 20, 0, 10], 200),
    round_('cylinder', 'Outwards the radius grows.', 'cylinder', [8.0], 2.0, [0, WIDE, 0, 10], 10 * WIDE * 10),
    round_('cylinder_inside', 'Inwards nearly to its axis.', 'cylinder', [8.0], -7.99, [0, WIDE, 0, 10], 0.01 * WIDE * 10),
    round_('cone', 'It stays the same cone and moves along its axis.', 'cone', [6.0, 0.4], 2.0, [0, WIDE, 0, 5],
           WIDE * 5 / cos(0.4) * (6 + 2 * cos(0.4) + 2.5 * tan(0.4))),
    round_('ball', 'A part of a ball.', 'sphere', [5.0], 1.5, [0, WIDE, -1.0, 1.2], 6.5 ** 2 * WIDE * (sin(1.2) + sin(1.0))),
    round_('ring', 'A ring whose tube becomes thinner.', 'torus', [12.0, 4.0], -1.5, [0, WIDE, 0, 2.0], WIDE * 2.5 * (12 * 2 + 2.5 * sin(2.0))),
    spline('spline', 'A wavy surface, above it.', 1.0, **rough(0.00012)),
    spline('spline_below', 'The same below it.', -1.0, **rough(0.00013)),
    spline('spline_hair', 'By a thousandth of a millimetre.', 1e-3, **rough(2e-05)),
    spline('spline_weights', 'A surface with weights.', 1.0, weights=WEIGHTS, **rough(0.00035)),
    spline('spline_near_its_radius', 'So far that the offset nearly folds back.', 3.0, within=1e-4, **rough(0.00032)),
    spline('spline_flat', 'A flat spline surface: exact.', 2.0, net=TILTED),
    round_('nothing_left', 'A ball inwards beyond its middle.', 'sphere', [5.0], -5.0, [0, WIDE, -1.0, 1.2], refused=True),
]
