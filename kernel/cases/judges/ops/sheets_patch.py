# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Patch: a surface that closes a border, flat, over three or four sides, or going on from its neighbours."""
from math import cos, pi, sin, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepFill import BRepFill
from OCP.GeomAPI import GeomAPI_PointsToBSplineSurface
from OCP.TColgp import TColgp_HArray2OfPnt
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Pnt

import occt
from judge import Case
from occt import common, cut, cylinder, disc, polygon, sphere
from ops.sheets_help import FAR, round_side, scad_like
from ops.sheets_ruled import curve, grid

NO_SCAD = 'the patch is no part of the skin of a solid that it makes'


def wire(curves):
    edges = TopTools_ListOfShape()
    for c in curves:
        edges.Append(curve(c))
    maker = BRepBuilderAPI_MakeWire()
    maker.Add(edges)
    return maker.Wire()


def flat(p):
    """A flat face in the first wire, less those in the others."""
    chains, rest = [], list(p.curves)
    for count in p.chains:
        chains.append(rest[:count])
        rest = rest[count:]
    first, *holes = [BRepBuilderAPI_MakeFace(wire(chain), True).Face() for chain in chains]
    return cut(first, *holes) if holes else first


def case(name, why, curves, area, like=None, *, chains=None, how=flat, no_scad=NO_SCAD):
    scad, means = scad_like(*like) if like else (None, None)
    given = dict(sheet='none', curves=[[float(x) for x in c] for c in curves], chains=chains or [len(curves)])
    more = {} if scad else dict(no_scad=no_scad)
    return Case(name, why, given, occt=how, scad=scad, scad_is=means, formula=area and (lambda p: {'area': area}), **more)


def cover(name, why, sheet, s, at, area, how, like, meets='edge', plane=()):
    scad, means = scad_like(*like) if like else (None, None)
    more = {} if scad else dict(no_scad=NO_SCAD)
    given = dict(sheet=sheet, s=s, plane=list(plane), at=at, meets=meets)
    return Case(name, why, given, occt=lambda p: how(), scad=scad, scad_is=means, formula=lambda p: {'area': area}, **more)


def ring(corners):
    """The lines around corners."""
    return [[*a, *b] for a, b in zip(corners, corners[1:] + corners[:1])]


def level(z, *corners):
    return ring([(x, y, z) for x, y in corners])


def ruled(one, two):
    return lambda p: BRepFill.Face_s(curve(one), curve(two))


def cap(r, z, above):
    """The part of a ball around the origin above or below a height."""
    half = occt.box((2 * FAR, 2 * FAR, FAR), (-FAR, -FAR, z if above else z - FAR))
    return round_side(common(sphere(r), half))


def through(f, count=61):
    """A face through a grid of points over the square from 0 to 1."""
    net = TColgp_HArray2OfPnt(1, count, 1, count)
    for i in range(count):
        for k in range(count):
            net.SetValue(i + 1, k + 1, gp_Pnt(*map(float, f(i / (count - 1), k / (count - 1)))))
    maker = GeomAPI_PointsToBSplineSurface()
    maker.Interpolate(net)
    return BRepBuilderAPI_MakeFace(maker.Surface(), 1e-6).Face()


def tent(u, v):
    """Coons over a square of 6 with an arc of the radius 5 and the height 1 along each side: both heights are added."""
    def arc(s):
        # From (-3, 4) to (3, 4) on a circle of the radius 5, by equal shares of the angle
        a = pi / 2 + HALF - 2 * HALF * s
        return 5 * cos(a), 5 * sin(a) - 4
    (x, p), (y, q) = arc(u), arc(v)
    return x, y, p + q


HALF = 0.6435011087932844  # The angle whose sine is 0.6
UP = (0, 0, 1)
SQUARE = [(0, 0), (8, 0), (8, 5), (0, 5)]
STAR = [(10 * cos(pi / 2 + i * pi / 5) * (1 if i % 2 == 0 else 0.4), 10 * sin(pi / 2 + i * pi / 5) *
         (1 if i % 2 == 0 else 0.4)) for i in range(10)]
TILTED = [(0, 0, 0), (4, 0, 3), (4, 5, 3), (0, 5, 0)]
SADDLE = [(0, 0, 0), (4, 0, 0), (4, 4, 4), (0, 4, 0)]


def tent_area():
    n = 400
    total = 0.0
    # (5 sin a, 5 sin b, 5 cos a + 5 cos b - 8): the length of the cross product of both derivatives
    for i in range(n):
        a = -HALF + 2 * HALF * (i + 0.5) / n
        for k in range(n):
            b = -HALF + 2 * HALF * (k + 0.5) / n
            total += 25 * sqrt((cos(a) * cos(b)) ** 2 + (sin(a) * cos(b)) ** 2 + (cos(a) * sin(b)) ** 2)
    return total * (2 * HALF / n) ** 2


CASES = [
    case('rectangle', 'Four lines.', level(2, *SQUARE), 40, [('plate', [0, 0, 8, 5])]),
    case('mixed_up', 'The same lines in another order, two of them backwards.',
         [[0, 0, 0, 8, 0, 0], [0, 5, 0, 8, 5, 0], [8, 0, 0, 8, 5, 0], [0, 5, 0, 0, 0, 0]], 40,
         [('plate', [0, 0, 8, 5])]),
    case('star', 'Ten corners, five of them inwards.', level(0, *STAR), 5 * 100 * 0.4 * sin(pi / 5),
         [('outline', [x for p in STAR for x in p])]),
    case('circle', 'One curve without a corner.', [[1, 2, 3, *UP, 6, 0, 2 * pi]], 36 * pi, [('disc', [6])]),
    case('slot', 'Two lines and two half circles that go on into each other.',
         [[0, -2, 0, 8, -2, 0], [8, 0, 0, *UP, 2, -pi / 2, pi / 2], [8, 2, 0, 0, 2, 0], [0, 0, 0, *UP, 2, pi / 2, 1.5 * pi]],
         32 + 4 * pi, [('plate', [0, 0, 8, 4]), ('disc', [2])]),
    case('holes', 'A plate with a round and a square hole.',
         level(0, *SQUARE) + [[2, 2.5, 0, *UP, 1, 0, 2 * pi]] + level(0, (5, 2), (6, 2), (6, 3), (5, 3)), 39 - pi, None,
         chains=[4, 1, 4], no_scad='a plate with these holes is not among its shapes here'),
    case('tilted', 'A border in a slanted plane.', ring(TILTED), 25, [('plate', [0, 0, 5, 5])]),
    case('far_away', 'A thin slip far away.', level(3e4, (1e5, -2e5), (1e5 + 1000, -2e5), (1e5 + 1000, -2e5 + 0.1),
                                                    (1e5, -2e5 + 0.1)), 100, None,
         no_scad='it is too long for the place where the others lie beside each other'),
    case('tiny', 'A triangle of a hundredth of a millimetre.', level(0, (0, 0), (0.01, 0), (0, 0.01)), 5e-5, None,
         no_scad='its numbers in the file have too few digits for so small a shape'),
    case('saddle', 'Four lines in no plane.', ring(SADDLE), grid(lambda x, y: sqrt(1 + (x * x + y * y) / 16), 4, 4),
         how=ruled([0, 0, 0, 4, 0, 0], [0, 4, 0, 4, 4, 4])),
    case('roof', 'Two arcs and two lines: a quarter of a tube.',
         [[0, 0, 0, 0, -1, 0, 5, 0, pi / 2], [0, 0, 5, 0, 7, 5], [0, 7, 0, 0, -1, 0, 5, 0, pi / 2], [5, 0, 0, 5, 7, 0]],
         35 * pi / 2,
         how=ruled([0, 0, 0, 0, -1, 0, 5, 0, pi / 2], [0, 7, 0, 0, -1, 0, 5, 0, pi / 2])),
    case('tent', 'Arcs along all four sides, as high as they are at the corners.',
         [[0, -3, -4, 0, -1, 0, 1, 0, 0, 5, pi / 2 - HALF, pi / 2 + HALF],
          [3, 0, -4, 1, 0, 0, 0, 1, 0, 5, pi / 2 - HALF, pi / 2 + HALF],
          [0, 3, -4, 0, -1, 0, 1, 0, 0, 5, pi / 2 - HALF, pi / 2 + HALF],
          [-3, 0, -4, 1, 0, 0, 0, 1, 0, 5, pi / 2 - HALF, pi / 2 + HALF]], tent_area(), how=lambda p: through(tent)),
    cover('tube_lid', 'A flat lid on a tube.', 'tube', [5, 8], [5, 0, 8], 25 * pi, lambda: disc(5, (0, 0, 8)),
          [('disc', [5])]),
    cover('tube_dome', 'Half a ball goes on from a tube.', 'tube', [5, 8], [5, 0, 8], 50 * pi,
          lambda: occt.moved(cap(5, 0, True), (0, 0, 8)), None, 'tangent'),
    cover('tube_below', 'The same at the other end.', 'tube', [5, 8], [5, 0, 0], 50 * pi, lambda: cap(5, 0, False), None,
          'tangent'),
    cover('ball_small', 'The cap that was cut off from a ball.', 'ball', [5], [4, 0, 3], 20 * pi,
          lambda: cap(5, 3, True), None, 'tangent', plane=[0, 0, 3, 0, 0, -1]),
    cover('ball_large', 'The larger part of a ball, across the smaller one.', 'ball', [5], [4, 0, 3], 80 * pi,
          lambda: cap(5, 3, False), None, 'tangent', plane=[0, 0, 3, 0, 0, 1]),
    cover('cone_cap', 'A cap goes on from the upper end of a cone with the slope 4 : 3.', 'cone', [9, 6, 4], [6, 0, 4],
          # The ball touches the cone at the radius 6: its radius is 6 * 5 / 4, its centre 6 * 3 / 4 below
          2 * pi * 7.5 * (7.5 - 4.5), lambda: occt.moved(cap(7.5, 4.5, True), (0, 0, -0.5)), None, 'tangent'),
    cover('ellipse', 'A flat lid on the slanted end of a tube.', 'tube', [5, 20], [5, 0, 5], 25 * pi * sqrt(2),
          lambda: common(cylinder(5, 20), polygon([(-50, -50, 60), (50, -50, -40), (50, 50, -40), (-50, 50, 60)])), None,
          plane=[0, 0, 10, -1, 0, -1]),
]
