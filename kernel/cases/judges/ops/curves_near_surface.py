# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""All places where the distance of a curve and a surface is stationary, and where they are nearest."""
import math

import numpy as np

from ops.curves_near import (case, circle, cone, curve_at, cylinder, ellipse, known, line, patch, plane, refused, sphere,
                             spline, torus)

ROOT = math.sqrt
# The line y = 0, z = 8 over a ring of radius 10 with a tube of radius 3: the square places lie over the tube's middle,
# at x = 10 and -10, and over the axis, at x = 0, from the near and the far side of the tube.
RING = line([-20, 0, 8], [20, 0, 8]), torus(10, 3)
OVER = ROOT(164)
TILT = dict(z=(0, 0.6, 0.8), x=(1, 0, 0))
BALL = sphere(4, **TILT)
RIM = circle(3, c=(10, 0, 2))
CAN = cylinder(4, (-20, 20), z=(0, 1, 0), x=(0, 0, 1))
OVAL = ellipse(6, 3, c=(12, 1, 2), z=(0, 0.3, 1), x=(1, 0, 0))
FUNNEL = cone(3, 20, (-2, 10))
PAST = line([9, -20, 3], [7, 20, 5])
SHELL = sphere(2.5, c=(0, 0, 0), **TILT)
WAVE = spline(3, (-12, -3, 6), (-6, 2, 12), (0, -2, 3), (6, 3, 11), (12, 0, 7))
TENT = patch(2, 2, [[(-10, -10, 0), (-10, 0, 1), (-10, 10, 0)],
                    [(0, -10, 2), (0, 0, 9), (0, 10, 2)],
                    [(10, -10, 0), (10, 0, 1), (10, 10, 0)]])


def revolved(curve, surface):
    """The formula for a plane and for surfaces around an axis: in the half plane through the axis and a point of the
    curve, the surface is a line or a circle on the near side and one on the far side, with a distance known in closed
    form. Its stationary values and zeros along the curve, found by sampling densely, are the places."""
    kind, d = surface
    origin, z, x = (np.array(d[i:i + 3], dtype=float) for i in (0, 3, 6))
    z = z / np.linalg.norm(z)

    def branches(points):
        way = points - origin
        h = way @ z
        out = np.linalg.norm(way - h[:, None] * z, axis=1)
        if kind == 'plane':
            return [h]
        if kind == 'sphere':
            return [sign * np.linalg.norm(way, axis=1) - d[9] for sign in (1, -1)]
        if kind == 'cylinder':
            return [sign * out - d[9] for sign in (1, -1)]
        half = math.radians(d[10])
        return [(sign * out - d[9] - h * math.tan(half)) * math.cos(half) for sign in (1, -1)]

    def formula(p):
        f, (first, last) = curve_at(curve)
        found = []
        for g in branches(f(np.linspace(first, last, 400001))[0]):
            if math.isclose(last - first, 2 * math.pi):
                g = np.concatenate([g, g[1:2]])     # a closed curve: a turn may lie at its seam
            step = np.diff(g)
            for i in np.nonzero(step[:-1] * step[1:] < 0)[0]:
                low, mid, high = g[i:i + 3]
                # The top of the parabola through three samples
                found.append(float(abs(mid - (high - low) ** 2 / (8 * (high - 2 * mid + low)))))
            found += [0.0 for _ in np.nonzero(g[:-1] * g[1:] < 0)[0]]
        d_ = sorted(found)
        return {'n': len(d_), **{'d%d' % i: x for i, x in enumerate(d_)}}
    return formula


def only(formula, *listed):
    """The part of a formula that belongs to a case with these numbers."""
    return lambda p: {k: v for k, v in formula(p).items() if k in ['d%d' % i for i in listed]}


CASES = [
    case('line_beside_sphere', 'A line past a sphere: the nearest and the farthest place.',
         line([8, -20, 0], [8, 20, 0]), sphere(5, **TILT), 2, point=True, formula=known(3, 13, min=3)),
    case('line_through_sphere', 'A line through a sphere: two crossings beside two other places.',
         line([3, -20, 1], [3, 20, 1]), sphere(5, **TILT), 4,
         formula=known(0, 0, 5 - ROOT(10), 5 + ROOT(10), min=0)),
    case('line_over_torus', 'A line over a ring. OpenCascade lists only the nearest place.', *RING, 8, listed=[0],
         formula=lambda p: {'min': 5, 'd0': 5}),
    case('line_over_torus_all', 'All eight places of the same line and ring.', *RING, 8,
         no_occt='OpenCascade lists 1 of the 8 places',
         formula=known(5, 5, OVER - 3, OVER - 3, 11, 11, OVER + 3, OVER + 3, min=5)),
    case('line_beside_cylinder', 'A line across the axis of a cylinder, outside of it.', line([10, -20, 1], [10, 20, 1]),
         cylinder(4, (-5, 5)), 2, point=True, formula=known(6, 14, min=6)),
    case('line_through_plane', 'A line that crosses a tilted plane: one place, at 0.', line([1, 2, -5], [3, 1, 5]),
         plane(z=(0.1, 0.2, 1), x=(1, 0, -0.1)), 1),
    case('line_short_of_plane', 'The line ends before the plane: no square place, the end is nearest. OpenCascade '
         'lists the end with a slanting way of 4.199 as a place, which is none.',
         line([1, 2, 9], [3, 1, 4]), plane(), only_min=True, point=True, formula=lambda p: {'min': 4}),
    case('line_short_of_plane_all', 'The same: no square place at all.', line([1, 2, 9], [3, 1, 4]), plane(), 0,
         no_occt='OpenCascade lists a place that is none', formula=known(min=4)),
    case('line_along_plane', 'A line parallel to a plane: level all along.', line([-5, 1, 7], [5, 2, 7]), plane(),
         level=True, formula=lambda p: {'level': 7, 'min': 7}),
    case('circle_over_plane', 'A tilted circle over a plane: the lowest and the highest point.',
         circle(5, c=(1, 2, 9), **TILT), plane(), 2, point=True, formula=known(6, 12, min=6)),
    case('circle_beside_sphere', 'A circle and a sphere beside each other. OpenCascade lists only the nearest place.',
         RIM, BALL, 4, listed=[0], point=True, formula=only(revolved(RIM, BALL), 0)),
    case('circle_beside_sphere_all', 'All four places of the same circle and sphere.', RIM, BALL, 4,
         no_occt='OpenCascade lists 1 of the 4 places', formula=revolved(RIM, BALL)),
    case('spline_over_plane', 'A spline with several turns over a plane. OpenCascade lists only the highest of the '
         'three level places.', WAVE, plane(), 3, listed=[2], formula=only(revolved(WAVE, plane()), 2)),
    case('spline_over_plane_all', 'All three places of the same spline over the plane.', WAVE, plane(), 3,
         no_occt='OpenCascade lists 1 of the 3 places', formula=revolved(WAVE, plane())),
    case('spline_around_sphere', 'A spline past a sphere. OpenCascade lists only the nearest place.', WAVE, SHELL, 2,
         listed=[0], formula=only(revolved(WAVE, SHELL), 0)),
    case('spline_around_sphere_all', 'Both places of the same spline and sphere.', WAVE, SHELL, 2,
         no_occt='OpenCascade lists 1 of the 2 places', formula=revolved(WAVE, SHELL)),
    case('ellipse_beside_cylinder', 'An ellipse beside a cylinder whose axis lies in another direction. OpenCascade '
         'lists only the nearest place.', OVAL, CAN, 4, listed=[0], formula=only(revolved(OVAL, CAN), 0)),
    case('ellipse_beside_cylinder_all', 'All four places of the same ellipse and cylinder.', OVAL, CAN, 4,
         no_occt='OpenCascade lists 1 of the 4 places', formula=revolved(OVAL, CAN)),
    case('line_past_cone', 'A line past a cone. OpenCascade lists only the nearest place.', PAST, FUNNEL, 2,
         listed=[0], point=True, formula=only(revolved(PAST, FUNNEL), 0)),
    case('line_past_cone_all', 'Both places of the same line and cone.', PAST, FUNNEL, 2,
         no_occt='OpenCascade lists 1 of the 2 places', formula=revolved(PAST, FUNNEL)),
    case('line_over_patch', 'A line over a spline surface with a hump.', line([-14, -3, 9], [14, 4, 8]), TENT, 1),
    refused('line_without_length', 'Both ends of the line are one point.', line([1, 2, 3], [1, 2, 3]), sphere(2)),
]
