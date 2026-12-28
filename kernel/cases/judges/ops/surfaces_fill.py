# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Fill: a patch in a border of any number of curves, beside its neighbours and through points and curves inside."""
import os
import sys
from math import cos, log, pi, radians, sin, sqrt

import numpy as np
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepFill import BRepFill_Filling
from OCP.BRepLib import BRepLib
from OCP.BRepPrimAPI import BRepPrimAPI_MakeRevol
from OCP.GCE2d import GCE2d_MakeSegment
from OCP.Geom2d import Geom2d_Circle
from OCP.GeomAPI import GeomAPI_Interpolate
from OCP.GeomAbs import GeomAbs_C0
from OCP.TColgp import TColgp_HArray1OfPnt
from OCP.gp import gp_Ax1, gp_Ax22d, gp_Circ2d, gp_Dir, gp_Dir2d, gp_Pnt, gp_Pnt2d, gp_Vec

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import LIBRARY, curve, exactly, face, line, plate, spline_surface  # noqa: E402,F401

from judge import Case  # noqa: E402

# What a patch has to be is known where the thin plate has a formula. A plate that is held at its border with height and
# slope takes every height z(x, y) without load, that is with (d2/dx2 + d2/dy2)^2 z = 0: all polynomials up to degree 3 and
# some of degree 4 and more. Where the curvature is given too, the same holds with the third power: all polynomials up to
# degree 5. So the border is taken from such a polynomial, the neighbour is its surface, and the patch has to be the same
# surface again. `z` lists its parts [i, j, factor], each factor * (x / L)^i * (y / L)^j with L = 10 mm.
# The plate is laid out on the plane z = 0, from which the heights count; a plate over another plane moves another way.
# OpenCascade's own filling minimizes something else, so it shows the known surface, cut along the same border; where the
# patch is flat it fills the border itself.
L = 10.0


def height(z, x, y):
    return sum(f * (x / L) ** i * (y / L) ** j for i, j, f in z)


def ground(z, reach):
    """The surface of the polynomial over a square, as a net of 6 by 6 Bezier points."""
    def at(u, v):
        x, y = reach * (2 * u - 1), reach * (2 * v - 1)
        return np.array([x, y, height(z, x, y)])
    return exactly(at, (5, 5))


def poles(surface):
    return [[surface.Pole(i, j).X(), surface.Pole(i, j).Y(), surface.Pole(i, j).Z()] for i in range(1, 7) for j in range(1, 7)]


def cut(surface, reach, outline):
    """The part of the surface inside of a border that is drawn in its parameters: corners, or the radius of a circle."""
    spot = lambda x, y: gp_Pnt2d((x / reach + 1) / 2, (y / reach + 1) / 2)  # noqa: E731
    wire = BRepBuilderAPI_MakeWire()
    if np.isscalar(outline):
        circle = gp_Circ2d(gp_Ax22d(spot(0, 0), gp_Dir2d(1, 0), gp_Dir2d(0, 1)), outline / reach / 2)
        wire.Add(BRepBuilderAPI_MakeEdge(Geom2d_Circle(circle), surface, 0, 2 * pi).Edge())
    else:
        for a, b in zip(outline, outline[1:] + outline[:1]):
            wire.Add(BRepBuilderAPI_MakeEdge(GCE2d_MakeSegment(spot(*a), spot(*b)).Value(), surface).Edge())
    made = BRepBuilderAPI_MakeFace(surface, wire.Wire()).Face()
    BRepLib.BuildCurves3d_s(made)
    return made


def bernstein(function, degree, width=0):
    """The Bezier points of a curve that a function of 0 to 1 gives; it is a polynomial of this degree."""
    t = np.linspace(0, 1, degree + 1)
    from math import comb
    matrix = [[comb(degree, k) * s ** k * (1 - s) ** (degree - k) for k in range(degree + 1)] for s in t]
    return np.linalg.solve(matrix, np.array([function(s) for s in t]))


def over_lines(z, corners):
    """The border: a curve of degree 5 above each side of a figure."""
    rows = []
    for a, b in zip(corners, corners[1:] + corners[:1]):
        def at(t, a=np.array(a, float), b=np.array(b, float)):
            x, y = a * (1 - t) + b * t
            return [x, y, height(z, x, y)]
        rows.append([0, *map(float, bernstein(at, 5).ravel())])
    return rows


def over_circle(z, r):
    """The same above a circle: four curves with weights, of degree 10."""
    rows = []
    for quarter in range(4):
        turn, half = pi / 2 * quarter, pi / 4

        def at(t, turn=turn):
            w = (1 - t) ** 2 + 2 * t * (1 - t) * cos(half) + t ** 2
            a, b = (1 - t) ** 2 + 2 * t * (1 - t) * cos(half), t ** 2 + 2 * t * (1 - t) * cos(half)
            x, y = r * (cos(turn) * a - sin(turn) * b), r * (sin(turn) * a + cos(turn) * b)
            h = sum(f * (x / L) ** i * (y / L) ** j * w ** (5 - i - j) for i, j, f in z)
            return [x * w ** 4, y * w ** 4, h, w ** 5]
        net = bernstein(at, 10)
        rows.append([2, *map(float, np.column_stack([net[:, :3] / net[:, 3:], net[:, 3]]).ravel())])
    return rows


SHEET = '''
function sum1(l, i = 0) = i == len(l) ? 0 : l[i] + sum1(l, i + 1);
function h(x, y) = sum1([for (p = z) p[2] * pow(x / 10, p[0]) * pow(y / 10, p[1])]);
module fan(low) {   // the figure in triangles from the middle, each divided evenly
  n = max(1, floor($fn / 6)); k = len(outline); m = n * k; way = [0, 0, -0.01];
  function flat(i, j) = let (a = outline[floor(j / n) % k], b = outline[(floor(j / n) + 1) % k], t = (j % n) / n) (a * (1 - t) + b * t) * i / n;
  function at(p) = [p[0], p[1], h(p[0], p[1])];
  top = [at([0, 0]), for (i = [1 : n]) for (j = [0 : m - 1]) at(flat(i, j))];
  c = len(top);
  function q(i, j) = i == 0 ? 0 : 1 + (i - 1) * m + j % m;
  faces = [for (j = [0 : m - 1]) [q(0, 0), q(1, j + 1), q(1, j)],
           for (i = [1 : 1 : n - 1]) for (j = [0 : m - 1]) for (f = [[q(i, j), q(i, j + 1), q(i + 1, j + 1)], [q(i, j), q(i + 1, j + 1), q(i + 1, j)]]) f];
  polyhedron(concat(top, [for (p = top) p + way]), concat(faces, [for (f = faces) [f[2] + c, f[1] + c, f[0] + c]],
    [for (j = [0 : m - 1]) for (f = [[q(n, j), q(n, j + 1), q(n, j + 1) + c], [q(n, j), q(n, j + 1) + c, q(n, j) + c]]) f]));
}
fan();
'''


def area_in(z, corners):
    """The area above a figure whose middle sees all of its border: Gauss' rule in the triangles from there."""
    x, w = np.polynomial.legendre.leggauss(24)
    x, w = (x + 1) / 2, w / 2
    total = 0.0
    for a, b in zip(corners, corners[1:] + corners[:1]):
        a, b = np.array(a, float), np.array(b, float)
        double = a[0] * b[1] - a[1] * b[0]
        for s, one in zip(x, w):
            for t, two in zip(x, w):
                total += one * two * s * double * slope(z, *((a * (1 - t) + b * t) * s))
    return float(total)


def area_round(z, r):
    x, w = np.polynomial.legendre.leggauss(40)
    around = [2 * pi * k / 64 for k in range(64)]
    return float(sum(two / 2 * r * s * r * 2 * pi / 64 * slope(z, r * s * cos(a), r * s * sin(a))
                     for s, two in zip((x + 1) / 2, w) for a in around))


def slope(z, x, y):
    dx = sum(f * i * (x / L) ** (i - 1) * (y / L) ** j / L for i, j, f in z if i)
    dy = sum(f * j * (x / L) ** i * (y / L) ** (j - 1) / L for i, j, f in z if j)
    return sqrt(1 + dx * dx + dy * dy)


def box_of(z, corners):
    """The lowest and the highest place of a figure whose middle sees all of its border, from 600 places a side in 300 rows."""
    s, t = np.meshgrid(np.linspace(0, 1, 301), np.linspace(0, 1, 601))
    places = [(np.array(a)[:, None, None] * (1 - t) + np.array(b)[:, None, None] * t) * s
              for a, b in zip(corners, corners[1:] + corners[:1])]
    x, y = (np.concatenate([p[k].ravel() for p in places]) for k in (0, 1))
    h = height(z, x, y)
    return [float(f(k)) for f in (np.min, np.max) for k in (x, y, h)]


def rim(outline, way=0.01):
    """The plate is moved straight up, so its rim is as large as the border is long from above."""
    return way * sum(float(np.hypot(b[0] - a[0], b[1] - a[1])) for a, b in zip(outline, outline[1:] + outline[:1]))


def known(name, why, z, outline, smooth, points=(), lines=(), four=False, base='flat', reach=None, occt=None, fn=(24, 48, 96), **more):
    """`smooth` is `free`, `tangent` or `curved`; `points` and `lines` are places inside, from above."""
    corners = None if np.isscalar(outline) else outline
    size = outline if corners is None else max(max(map(abs, c)) for c in corners)
    reach = reach or 1.2 * size
    surface = ground(z, reach)
    lift = lambda p: [*map(float, p), float(height(z, *p))]  # noqa: E731
    given = dict(curves=over_circle(z, outline) if corners is None else over_lines(z, corners), smooth=smooth, beside=poles(surface),
                 z=z, base=base, inside=[lift(p) for p in points] or [[]], four='yes' if four else 'no',
                 lines=over_lines(z, [*lines])[:len(lines) - 1] if lines else [[]])
    if corners is None:
        judge = dict(no_scad='with facets at a round border its limit would be larger than the difference')
    else:
        given['outline'] = corners
        judge = dict(scad=SHEET, scad_is=lambda m: {'area': (m.area - rim(corners)) / 2}, fn=fn)
    area = area_round(z, outline) if corners is None else area_in(z, corners)
    return Case(name, why, given, occt=occt or (lambda p: cut(ground(z, reach), reach, outline)), formula=lambda p: {'area': area, **({} if corners is None else {'box': box_of(z, corners)})},
                **judge, **more)


def rough(by):
    """OpenCascade's box around a cut spline surface is too large; the formula has the true one."""
    return dict(wider={'box': by}, wider_why='it puts the box around more than the cut face; the lowest and the highest place '
                'of the formula, looked for in 900000 places, are those of our body')


def own_filling(p):
    """OpenCascade fills the border itself."""
    filling = BRepFill_Filling()
    for row in p.curves:
        filling.Add(BRepBuilderAPI_MakeEdge(curve(row)).Edge(), GeomAbs_C0)
    filling.Build()
    return filling.Face()


def turned(name, why, profile, given, area=None, **more):
    """A patch in a round border whose profile z(r) or [x, z](t) has a formula: OpenCascade turns it around the axis. The
    curve goes through 400 places of it."""
    def shape(_):
        places = TColgp_HArray1OfPnt(1, 401)
        for k in range(401):
            x, z = profile(1 - k / 400) if k else profile(1.0)
            places.SetValue(k + 1, gp_Pnt(float(x), 0, float(z)))
        line_ = GeomAPI_Interpolate(places, False, 1e-9)
        line_.Perform()
        edge = BRepBuilderAPI_MakeEdge(line_.Curve()).Edge()
        return BRepPrimAPI_MakeRevol(edge, gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))).Shape()

    def surface():
        x, w = np.polynomial.legendre.leggauss(100)
        total, h = 0.0, 1e-6
        for t, share in zip((x + 1) / 2, w / 2):
            a, b = (np.array(profile(t + s)) for s in (h, -h))
            total += share * 2 * pi * profile(t)[0] * np.hypot(*(a - b)) / (2 * h)
        return float(total)
    return Case(name, why, given, occt=shape, no_scad='with facets at a round border its limit would be larger than the difference',
                formula=lambda _: {'area': surface()}, **more)


def ngon(n, r=10, turn=0.2):
    return [[round(r * cos(2 * pi * k / n + turn), 9), round(r * sin(2 * pi * k / n + turn), 9)] for k in range(n)]


TILTED = [[0, 0, 2.0], [1, 0, 3.0], [0, 1, -4.0]]
CUBIC = [[0, 0, 1.0], [2, 0, 3.0], [1, 1, -2.0], [0, 2, 1.0], [3, 0, 1.5], [1, 2, -2.0], [0, 3, 1.0]]
FOURTH = [[4, 0, 2.0], [2, 2, -12.0], [0, 4, 2.0], [2, 0, 1.0], [1, 0, 2.0]]
FIFTH = [[2, 0, 3.0], [0, 2, -2.0], [4, 0, 1.0], [1, 3, -1.5], [5, 0, 0.5], [2, 3, 1.0], [0, 4, -1.0]]
EVEN = [[2, 0, 3.0], [0, 2, -2.0], [4, 0, 1.0], [2, 2, 1.5], [0, 4, -1.0]]
RING = [[4, 2], [-4, 2], [-4, -3], [3, -4]]
SQUARE = [[-10, -8], [10, -8], [10, 8], [-10, 8]]


def loaded(t, r=10, high=2.0):
    """A round plate held at its rim and lifted in the middle: z = h (1 - t^2 + 2 t^2 ln t)."""
    return r * t, high * (1 - t * t + (2 * t * t * log(t) if t > 0 else 0))


def ringed(t, r=10, high=3.0, part=0.5):
    """A round plate held at its rim that lies on a ring of a part of its radius: inside a + b t^2, outside
    c + d t^2 + e ln t + f t^2 ln t; height, slope and bending are the same on both sides of the ring."""
    q = part
    rows = [([1, q * q, 0, 0, 0, 0], high), ([0, 0, 1, q * q, log(q), q * q * log(q)], high),
            ([0, 2 * q, 0, -2 * q, -1 / q, -2 * q * log(q) - q], 0), ([0, 2, 0, -2, 1 / q ** 2, -2 * log(q) - 3], 0),
            ([0, 0, 1, 1, 0, 0], 0), ([0, 0, 0, 2, 1, 1], 0)]
    a, b, c, d, e, f = np.linalg.solve([row for row, _ in rows], [value for _, value in rows])
    return r * t, a + b * t * t if t <= q else c + d * t * t + e * log(t) + f * t * t * log(t)


def lid(t, r=10):
    """The lid that leaves a tube upright and as fast as a quarter of a circle: x = r (3 t - t^3) / 2, z = pi r (1 - t^2) / 4."""
    return r * (3 * t - t ** 3) / 2, pi * r / 4 * (1 - t * t)


def circle(z, r):
    return [[1, 0, 0, z, 0, 0, 1, 1, 0, 0, r, 0, 360]]


NONE = [[]]


CASES = [
    known('flat_five', 'Five lines in a slanted plane: a plane.', TILTED, ngon(5), 'free', base='own', occt=own_filling),
    known('flat_dent', 'A border with a corner that points inwards: seen from above still no crossing.', TILTED,
          [[10, 0], [2, 3], [0, 10], [-8, -2], [1, -7]], 'free', base='own', occt=own_filling),
    known('three', 'Three sides, tangent to a neighbour of degree 3.', CUBIC, ngon(3, 12), 'tangent', fn=(48, 96, 192), **rough(0.19)),
    known('five', 'Five sides, tangent to their neighbour.', CUBIC, ngon(5), 'tangent', **rough(3.1)),
    known('eight', 'Eight sides, tangent to a neighbour of degree 4.', FOURTH, ngon(8), 'tangent', **rough(0.33)),
    known('dented', 'Six sides with a corner that points inwards, tangent.', CUBIC,
          [[10, 0], [3, 3], [0, 10], [-9, 3], [-5, -8], [6, -7]], 'tangent', **rough(2.5)),
    known('five_curved', 'Five sides with the curvature of a neighbour of degree 5.', FIFTH, ngon(5), 'curved', **rough(0.085)),
    known('six_curved', 'Six sides with the curvature of their neighbour.', FIFTH, ngon(6), 'curved', **rough(0.085)),
    known('round', 'Four curves that together are a circle from above, tangent: no corner where they meet.', FOURTH, 10, 'tangent'),
    known('round_curved', 'The same with the curvature.', FIFTH, 10, 'curved'),
    known('points', 'Tangent, and three points inside that lie on the same surface.', CUBIC, ngon(5), 'tangent',
          points=[(0, 0), (4, 1), (-3, 5)], **rough(3.1)),
    known('curve_inside', 'Tangent, and three curves inside that lie on the same surface.', CUBIC, ngon(5), 'tangent',
          lines=RING, **rough(3.1)),
    known('four_tangent', 'Four sides over a rectangle, their borders exact, tangent.', CUBIC, SQUARE, 'tangent', four=True),
    known('four_curved', 'The same with the curvature, and all corners at one height.', EVEN, SQUARE, 'curved', four=True, fn=(48, 96, 192)),
    known('small', 'A patch of a tenth of a millimetre.', [[1, 0, 2.0], [2, 0, 800.0], [1, 1, 500.0]],
          [[x / 200, y / 200] for x, y in ngon(5)], 'tangent', **rough(0.01)),
    turned('lid', 'The lid of a tube: the neighbour stands upright on the border.', lid,
           dict(curves=circle(0, 10), smooth='tube', beside=NONE, inside=NONE, lines=NONE, four='no', base='own')),
    turned('lifted', 'A round plate, tangent to a plane around it, lifted by a point in the middle.', loaded,
           dict(curves=circle(0, 10), smooth='plane', beside=NONE, inside=[[0, 0, 2.0]], lines=NONE, four='no', base='own')),
    turned('ringed', 'A round plate, tangent to a plane around it, that lies on a ring inside.', ringed,
           dict(curves=circle(0, 10), smooth='plane', beside=NONE, inside=NONE, lines=circle(3, 5), four='no', base='own')),
]
