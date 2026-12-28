# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Cloud: a smooth surface near points without an order, with a stated largest distance."""
import os
import sys
from math import cos, pi, sin, sqrt

import numpy as np
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt
from OCP.Geom import Geom_CylindricalSurface, Geom_SphericalSurface

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_net import FLAT, HILLS, bezier_through, height  # noqa: E402
from surfaces_ruled import area_of, exactly, face, plate  # noqa: E402

from judge import Case  # noqa: E402

# The points lie on a known surface over the rectangle `size`, some of them on its border; the surface near them is cut to
# that rectangle and compared with the known one. OpenCascade takes points only in rows and columns, or lays a plate
# through them that has no stated distance; so it shows the known surface itself.


def scattered(count, seed):
    """Shares of the rectangle: evenly spread without an order, and some on the border and in the corners."""
    rng = np.random.default_rng(seed)
    side = int(sqrt(count))
    inner = [((i + rng.uniform(0.1, 0.9)) / side, (j + rng.uniform(0.1, 0.9)) / side) for i in range(side) for j in range(side)]
    edge = [q for k in range(side + 1) for t in [k / side] for q in ((t, 0.0), (t, 1.0), (0.0, t), (1.0, t))]
    places = np.array(inner + edge)
    rng.shuffle(places)
    return places


def rounded(points):
    return [[round(float(x), 9) for x in p] for p in points]


SHEET = '''
function sum1(l, i = 0) = i == len(l) ? 0 : l[i] + sum1(l, i + 1);
function z(u, v) = sum1([for (i = [0 : 3]) for (j = [0 : 3]) c[4 * i + j] * pow(u, i) * pow(v, j)]);
function s(u, v) = [size[0] * u, size[1] * v, z(u, v)] + at;
'''


def cloud(name, why, count=196, c=None, size=(40, 30), at=(0, 0, 0), within=1e-4, hole=False, twice=False, **more):
    c, size, at = c or HILLS, list(size), list(at)

    def sheet(u, v):
        return np.array([at[0] + size[0] * u, at[1] + size[1] * v, at[2] + height(c, u, v)])
    places = [q for q in scattered(count, 7) if not (hole and 0.4 < q[0] < 0.65 and 0.35 < q[1] < 0.6)]
    points = rounded(sheet(*q) for q in places)
    if twice:
        points = points + points[::5]
    judge = dict(no_scad='its files keep six digits') if max(map(abs, at)) > 1000 else thin(sheet)
    return Case(name, why, dict(points=points, c=c, size=size, at=at, within=within, base='plane'),
                occt=lambda _: face(exactly(sheet, (3, 3))), formula=lambda _: {'area': area_of(sheet)}, **judge, **more)


def thin(sheet):
    rims = [bezier_through(lambda t: sheet(t, 0.0)), bezier_through(lambda t: sheet(t, 1.0)),
            bezier_through(lambda t: sheet(0.0, t)), bezier_through(lambda t: sheet(1.0, t))]
    return plate(SHEET, rims)


def on_round(name, why, base, r, given, sheet, surface, area, **more):
    """Points on a round surface, laid out on another one of radius `given`: a part of the angle, and a height or angle."""
    points = rounded(sheet(*q) for q in scattered(256, 3))
    return Case(name, why, dict(points=points, size=[1, 1], at=[0, 0, 0], within=1e-4, base=base, r=r, given=given),
                occt=lambda _: surface(), no_scad='the formula says it: a part of a round surface', formula=lambda _: {'area': area}, **more)


def axes():
    return gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))


CASES = [
    cloud('hills', 'Points of a surface of degree 3.'),
    cloud('flat', 'Points of a plane: the plane.', c=FLAT),
    cloud('bowl', 'Points of a paraboloid.', c=[0, 0, 8, 0, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0]),
    cloud('saddle', 'Points of z = xy.', c=[0, 0, 0, 0, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    cloud('dense', 'Two thousand points.', 2025),
    cloud('hole', 'A region without points: it bends little there.', 900, c=[x / 4 for x in HILLS], within=2e-5, hole=True),
    cloud('twice', 'Some points are given twice.', twice=True),
    cloud('far_away', 'The same 20 metres away.', at=(20000, -8000, 3000)),
    cloud('tiny', 'A cloud of a tenth of a millimetre.', c=[x / 400 for x in HILLS], size=(0.1, 0.08), within=1e-6),
    cloud('narrow', 'Ten times as long as wide.', 900, c=[x / 8 for x in HILLS], size=(100, 10)),
    on_round('tube', 'Points on 200 degrees of a cylinder, laid out on a thinner one: seen from a plane they would lie above '
             'each other.', 'cylinder', 10, 9,
             lambda u, v: np.array([10 * cos(pi * (u * 200 - 100) / 180), 10 * sin(pi * (u * 200 - 100) / 180), 25 * v]),
             lambda: face(Geom_CylindricalSurface(axes(), 10), (-pi * 5 / 9, pi * 5 / 9, 0, 25)), pi * 10 * 200 / 180 * 25),
    on_round('ball', 'Points on a part of a ball around its equator, laid out on a smaller ball.', 'sphere', 10, 8,
             lambda u, v: 10 * np.array([cos(v - 0.5) * cos(2 * u - 1), cos(v - 0.5) * sin(2 * u - 1), sin(v - 0.5)]),
             lambda: face(Geom_SphericalSurface(axes(), 10), (-1, 1, -0.5, 0.5)), 100 * 2 * 2 * sin(0.5)),
]
