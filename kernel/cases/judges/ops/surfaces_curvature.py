# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curvature at a point of a surface: the smallest and the largest, their mean and their product, and the normal."""
import os
import sys
from math import cos, pi, sin

import numpy as np
from OCP.Geom import Geom_ConicalSurface, Geom_CylindricalSurface, Geom_Plane, Geom_SphericalSurface, Geom_ToroidalSurface
from OCP.GeomLProp import GeomLProp_SLProps
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_tools import NET, WEIGHTS, point, wave  # noqa: E402

import occt  # noqa: E402
from judge import Case  # noqa: E402

# The numbers count from the normal d/du x d/dv: above 0 where the surface bends towards it. A ball bends away: below 0.
MAKER = {'plane': Geom_Plane, 'cylinder': Geom_CylindricalSurface, 'sphere': Geom_SphericalSurface, 'torus': Geom_ToroidalSurface,
         'cone': lambda axes, r, half: Geom_ConicalSurface(axes, half, r)}


def asked(p):
    if p.kind == 'spline':
        surface, u, v = wave(p), *p.at
    else:
        place = gp_Ax3(gp_Pnt(*p.origin), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
        surface, (u, v) = MAKER[p.kind](place, *(x for x in p.sizes if p.kind != 'plane')), p.at
        if p.kind == 'cone':      # OpenCascade counts along the slanted line, we along the axis
            v /= cos(p.sizes[1])
    found = GeomLProp_SLProps(surface, float(u), float(v), 2, 1e-9)
    if not found.IsCurvatureDefined():
        raise occt.Refused('no curvature there')
    n = found.Normal()
    ends = sorted([found.MinCurvature(), found.MaxCurvature()])
    return numbers(ends[0], ends[1], [n.X(), n.Y(), n.Z()])


def numbers(least, most, normal):
    tightest = max(abs(least), abs(most))
    return {**({'radius': 1 / tightest} if tightest else {}), 'least': least, 'most': most, 'mean': (least + most) / 2, 'gauss': least * most,
            'nx': normal[0], 'ny': normal[1], 'nz': normal[2]}


def by_forms(p):
    """Both main curvatures from the two fundamental forms, with the derivatives from differences of fourth order."""
    f, (u, v), h = (lambda a, b: point(p.net, p.weights, a, b)), p.at, 5e-4
    one = lambda g: (g(-2) - 8 * g(-1) + 8 * g(1) - g(2)) / (12 * h)  # noqa: E731
    two = lambda g: (-g(-2) + 16 * g(-1) - 30 * g(0) + 16 * g(1) - g(2)) / (12 * h * h)  # noqa: E731
    du, dv = one(lambda k: f(u + k * h, v)), one(lambda k: f(u, v + k * h))
    duu, dvv = two(lambda k: f(u + k * h, v)), two(lambda k: f(u, v + k * h))
    duv = one(lambda k: one(lambda m: f(u + k * h, v + m * h)))
    n = np.cross(du, dv)
    n /= np.linalg.norm(n)
    first = np.array([[du @ du, du @ dv], [du @ dv, dv @ dv]])
    second = np.array([[duu @ n, duv @ n], [duv @ n, dvv @ n]])
    least, most = sorted(np.linalg.eigvals(np.linalg.solve(first, second)).real)
    return numbers(float(least), float(most), list(map(float, n)))


NO_SCAD = 'OpenSCAD has flat facets, which have no curvature'


def known(name, why, kind, sizes, at, least, most, normal, origin=(1, 2, 3)):
    return Case(name, why, dict(kind=kind, sizes=sizes, at=at, origin=list(origin)), occt=asked, no_scad=NO_SCAD,
                formula=lambda _: numbers(least, most, normal))


def spline(name, why, at, weights=None):
    return Case(name, why, dict(kind='spline', net=NET, weights=weights or [1.0], at=at), occt=asked, no_scad=NO_SCAD, formula=by_forms)


CASES = [
    known('plane', 'Flat: nothing bends.', 'plane', [0.0], [3.0, -4.0], 0.0, 0.0, [0, 0, 1]),
    known('cylinder', 'Bent one way, straight the other.', 'cylinder', [8.0], [1.0, 5.0], -1 / 8, 0.0, [cos(1), sin(1), 0]),
    known('ball', 'The same in all directions.', 'sphere', [5.0], [0.7, 0.4], -0.2, -0.2,
          [cos(0.4) * cos(0.7), cos(0.4) * sin(0.7), sin(0.4)]),
    known('cone', 'The radius across the slanted line counts, not the one of the circle.', 'cone', [6.0, 0.4], [0.5, 2.0],
          -cos(0.4) / (6 + 2 * sin(0.4) / cos(0.4)), 0.0, [cos(0.4) * cos(0.5), cos(0.4) * sin(0.5), -sin(0.4)]),
    known('ring_outside', 'Outside of a ring: bent away both ways.', 'torus', [12.0, 4.0], [0.3, 0.0], -1 / 4, -1 / 16, [cos(0.3), sin(0.3), 0]),
    known('ring_inside', 'Inside of a ring: a saddle.', 'torus', [12.0, 4.0], [0.3, pi], -1 / 4, 1 / 8, [-cos(0.3), -sin(0.3), 0]),
    known('ring_on_top', 'On top of a ring one of the two is nothing.', 'torus', [12.0, 4.0], [0.3, pi / 2], -1 / 4, 0.0, [0, 0, 1]),
    known('tiny', 'A ball of a hundredth of a millimetre.', 'sphere', [0.01], [2.0, -0.9], -100.0, -100.0,
          [cos(0.9) * cos(2), cos(0.9) * sin(2), -sin(0.9)]),
    known('huge_far_away', 'A cylinder of a kilometre, far away.', 'cylinder', [1e6], [0.001, 7.0], -1e-6, 0.0, [cos(0.001), sin(0.001), 0],
          origin=(1e5, -2e5, 3e4)),
    spline('spline', 'A place inside a spline surface.', [0.3, 0.6]),
    spline('spline_behind', 'A place behind its inner knot.', [0.8, 0.25]),
    spline('weights', 'The same surface with weights.', [0.3, 0.6], WEIGHTS),
    Case('tip', 'The tip of a cone has no tangent plane.', dict(kind='cone', sizes=[6.0, -0.4], at=[0.5, 6 * cos(0.4) / sin(0.4)],
         origin=[1, 2, 3]), occt=asked, refused=True),
]
