# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A flat spiral with an even or a changing distance between its turns, outwards, inwards, from the centre."""
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.curves import built, told, vec
from ops.curves_helix import helix, integrals, points, quarter

try:
    from OCP.Geom import Geom_ConicalSurface
    from OCP.GeomAPI import GeomAPI_Interpolate
    from OCP.TColgp import TColgp_HArray1OfPnt
    from OCP.TColStd import TColStd_HArray1OfReal
    from OCP.gp import gp_Ax3, gp_Pnt
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def through_points(p):
    """A plane has no polar parameters, so OpenCascade runs a cubic spline through 500 exact points per turn, with the
    exact directions at the ends. It strays by less than the radius times 1e-10."""
    if p.radius < 0:
        built(lambda: Geom_ConicalSurface(gp_Ax3(), 0.5, float(p.radius)))   # OpenCascade's own refusal of the radius
    count = max(2, math.ceil(500 * p.turns)) + 1
    n = np.linspace(0.0, p.turns, count)
    point, way = points(p, n)
    places, angles = TColgp_HArray1OfPnt(1, count), TColStd_HArray1OfReal(1, count)
    for i in range(count):
        places.SetValue(i + 1, gp_Pnt(*map(float, point[i])))
        angles.SetValue(i + 1, float(2 * math.pi * n[i]))
    maker = built(lambda: GeomAPI_Interpolate(places, angles, False, 1e-12))     # refuses points that are one
    maker.Load(vec(way[0]), vec(way[-1]), False)
    maker.Perform()
    if not maker.IsDone():
        raise Refused('OpenCascade interpolates no curve')
    curve = maker.Curve()
    found = told(curve, count=p.count)
    found['said'] = found['length']
    q = curve.Value(2 * math.pi * quarter(p))
    found['quarter'] = [q.X(), q.Y(), q.Z()]
    return found


def archimedes(p):
    """Length of an Archimedean spiral in closed form; centre and point by sums over the formula."""
    b = abs(p.pitch[0]) / (2 * math.pi)

    def whole(r):
        t = r / b
        return b / 2 * (t * math.hypot(1, t) + math.asinh(t))
    length = abs(whole(p.radius + p.pitch[0] * p.turns) - whole(p.radius))
    return dict(integrals(p), length=length, said=length)


def spiral(name, why, radius, pitch, turns, **more):
    pitch = pitch if isinstance(pitch, list) else [pitch, pitch]
    closed = pitch[0] == pitch[1] and pitch[0] != 0
    return helix(name, why, 'spiral', radius, turns, pitch=pitch, occt=through_points,
                 formula=archimedes if closed else integrals, **more)


def no(name, why, radius, pitch, turns):
    given = dict(what='spiral', radius=radius, pitch=[pitch, pitch], turns=turns, left=False, count=5,
                 origin=[0, 0, 0], axis=[0, 0, 1], along=[1, 0, 0])
    return Case(name, why, given, occt=through_points, no_scad='only OpenCascade can refuse', refused=True)


CASES = [
    spiral('outwards', 'Turns 3 mm apart, outwards from a circle of 5 mm.', 5, 3, 3),
    spiral('inwards', 'A pitch below zero winds inwards.', 20, -4, 3),
    spiral('from_the_centre', 'It starts at a radius of zero.', 0, 5, 3),
    spiral('into_the_centre', 'It ends at a radius of zero.', 10, -5, 2),
    spiral('widening', 'The distance between the turns grows from 1 to 5.', 3, [1, 5], 4),
    spiral('closing', 'The distance falls from 6 to 1.', 2, [6, 1], 3),
    spiral('inwards_changing', 'Inwards, faster towards the end.', 30, [-2, -8], 3),
    spiral('distance_from_zero', 'The distance starts at zero: a circle that opens.', 8, [0, 6], 2),
    spiral('distance_to_zero', 'The distance ends at zero: it closes into a circle.', 8, [6, 0], 2.5),
    spiral('left_handed', 'It turns from x away from y.', 4, 2, 2.5, left=True),
    spiral('part_turn', 'Less than a turn.', 9, 7, 0.4),
    spiral('tilted', 'In an oblique plane.', 6, [2, 3], 2, origin=[4, 5, -6], axis=[2, -1, 2], along=[1, 2, 0]),
    spiral('far_away', 'A kilometre away.', 3, 2, 3, origin=[1e6, 1e6, 0]),
    spiral('close_turns', 'Turns a hundredth of a millimetre apart on a radius of 100.', 100, 0.01, 3, size=4),
    spiral('twenty_turns', 'Twenty turns, as of a clock spring.', 2, 1.5, 20, size=2),
    no('negative_radius', 'A radius below zero.', -2, 3, 2),
    no('no_turns', 'No turns make no curve.', 5, 3, 0),
    no('no_size', 'Radius zero that never grows is a point.', 0, 0, 2),
]
