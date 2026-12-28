# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Loft: ends that begin in a direction, lean, go on from the faces beside them, or are round.

The rule that is judged: a line of the skin from P to Q has a direction A at its start and B at its end and is the curve of
degree 3 with them. A is a direction of length 1 times the length of the loft from section to section times the weight. A free
end beside such a one gives a parabola: B = 2 (Q - P) - A. `curve` holds the points of Bezier curves with that shape, four
for each piece: [radius, height] for round lofts. OpenCascade gets the exact rational surface around the axis, or spans straight sides between
them, OpenSCAD makes facets of the same curves, and the volume follows from an integral of polynomials.
"""
from math import cos, pi, radians, sin, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.Geom import Geom_BezierSurface, Geom_BSplineSurface
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal

from judge import Case
from occt import Refused, cut, disc, polygon, spot
from ops.loft import TWIST, sewn, square


# Curves

def add(*terms):
    """The sum of numbers times points."""
    return [sum(n * p[i] for n, p in terms) for i in range(len(terms[0][1]))]


def bezier(p, q, a, b=None):
    """From p to q with the direction a there; without b the end is free."""
    b = add((2, q), (-2, p), (-1, a)) if b is None else b
    return [list(map(float, p)), add((1, p), (1 / 3, a)), add((1, q), (-1 / 3, b)), list(map(float, q))]


def value(c, t):
    return add(((1 - t) ** 3, c[0]), (3 * t * (1 - t) ** 2, c[1]), (3 * t * t * (1 - t), c[2]), (t ** 3, c[3]))


def way(c, t):
    return add(*((3 * n, add((1, c[i + 1]), (-1, c[i]))) for i, n in enumerate(((1 - t) ** 2, 2 * t * (1 - t), t * t))))


def pieces(curve):
    return [curve[i:i + 4] for i in range(0, len(curve), 4)]


def integral(f, n=200):
    """Simpson's rule: exact but for rounding for the polynomials here."""
    return sum((1 if i in (0, n) else 2 + 2 * (i % 2)) * f(i / n) for i in range(n + 1)) / (3 * n)


# Round outlines as exact rational surfaces: a circle is a curve of degree 2 with 9 points

def tube(rings):
    """One surface through the control points of curves of degree 3, each with the centre and the radius of a ring."""
    points, weights = TColgp_Array2OfPnt(1, 9, 1, len(rings)), TColStd_Array2OfReal(1, 9, 1, len(rings))
    for i in range(9):
        w = 1.0 if i % 2 == 0 else sqrt(0.5)
        x, y = cos(i * pi / 4) / w, sin(i * pi / 4) / w
        for n, (c, r) in enumerate(rings):
            points.SetValue(i + 1, n + 1, spot((c[0] + r * x, c[1] + r * y, c[2])))
            weights.SetValue(i + 1, n + 1, w)

    def knots(count, degree):
        places, often = TColStd_Array1OfReal(1, count + 1), TColStd_Array1OfInteger(1, count + 1)
        for i in range(count + 1):
            places.SetValue(i + 1, i / count)
            often.SetValue(i + 1, degree + 1 if i in (0, count) else degree)
        return places, often
    (around, one), (along, two) = knots(4, 2), knots((len(rings) - 1) // 3, 3)
    return BRepBuilderAPI_MakeFace(Geom_BSplineSurface(points, weights, around, along, one, two, 2, 3), 1e-7).Face()


def shifted(r, curve):
    return sewn([disc(r, curve[0]), disc(r, curve[-1]), tube([(c, r) for c in curve])])


def lathe(curve, at=(0, 0, 0)):
    """The body that a curve of radius and height makes around the axis."""
    if any(value(c, i / 400)[0] < -1e-9 for c in pieces(curve) for i in range(401)):
        raise Refused('the curve goes through the axis, so the skin crosses itself')

    def rung(p):
        return (at[0], at[1], p[1] + at[2]), p[0]
    points = [p for i, p in enumerate(curve) if i == 0 or i % 4]
    ends = [disc(p[0], rung(p)[0]) for p in (curve[0], curve[-1]) if p[0] > 0]
    return sewn(ends + [tube([rung(p) for p in points])])


# Round lofts

def lathe_volume(curve):
    return sum(integral(lambda t: pi * value(c, t)[0] ** 2 * way(c, t)[1]) for c in pieces(curve))


BEZIER = '''
function bez(c, k, t) = pow(1-t, 3) * c[k] + 3*t*pow(1-t, 2) * c[k+1] + 3*t*t*(1-t) * c[k+2] + t*t*t * c[k+3];
module lathe(c) rotate_extrude() polygon(concat([[0, c[0][1]]],
  [for (k = [0:4:len(c)-1]) for (i = [(k == 0 ? 0 : 1):$fn]) let (p = bez(c, k, i / $fn)) if (p[0] > 1e-9) p], [[0, c[len(c)-1][1]]]));
'''


# The same as a polyhedron: `rotate_extrude` drops points of the outline that hardly bend it. A tip is a single point
FINE = BEZIER + '''
module fine(c) { tip = c[0][0] == 0 ? 1 : 0; n = $fn; m = $fn;
  pts = concat(tip ? [[0, 0, c[0][1]]] : [], [for (k = [tip:m]) let (p = bez(c, 0, k / m)) for (i = [0:n-1])
    [p[0] * cos(360 * i / n), p[0] * sin(360 * i / n), p[1]]]);
  function id(i, k) = tip + (k - tip) * n + i % n;
  polyhedron(pts, concat(tip ? [for (i = [0:n-1]) [0, id(i, 1), id(i + 1, 1)]] : [[for (i = [0:n-1]) i]],
    [for (k = [tip:m-1]) for (i = [0:n-1]) [id(i, k), id(i, k+1), id(i+1, k+1)]],
    [for (k = [tip:m-1]) for (i = [0:n-1]) [id(i, k), id(i+1, k+1), id(i+1, k)]],
    [[for (i = [n-1:-1:0]) id(i, m)]])); }
'''


def round_loft(name, why, curve, volume=None, faces=None, **params):
    params['curve'] = curve
    known = {'volume': volume or lathe_volume(curve), **({'faces': faces} if faces else {})}
    scad = {'no_scad': 'twenty metres away its single precision moves the points of round facets by hundredths of a millimetre'} \
        if 'at' in params else {'scad': FINE + 'fine(curve);' if len(curve) == 4 else BEZIER + 'lathe(curve);'}
    return Case(name, why, params, occt=lambda p: lathe(p.curve, params.get('at', (0, 0, 0))), formula=lambda p: known, **scad)


def leaned(r, s, h, one, two=None, weight=1.0, inwards=1):
    """The curve of a round loft that leans at its ends. Around a hole outwards means a smaller radius."""
    size = weight * sqrt(h * h + (s - r) ** 2)
    a, b = radians(one), None if two is None else radians(two)
    return bezier([r, 0], [s, h], [inwards * size * sin(a), size * cos(a)],
                  None if b is None else [-inwards * size * sin(b), size * cos(b)])


def tip(r, h, weight):
    """From a point: flat there with the weight times the radius, the other end free."""
    return bezier([0, 0], [r, h], [weight * r, 0])


# Lofts with straight sides between corners: `rows` are the four polygons of the points of the corners' curves

def corners(one, two, a, b=None):
    curves = [bezier(p, q, a[i], b and b[i]) for i, (p, q) in enumerate(zip(one, two))]
    return [[c[k] for c in curves] for k in range(4)]


def sided(rows):
    faces = [polygon(rows[k]) for k in (0, 3) if len({tuple(p) for p in rows[k]}) > 2]
    for i in range(len(rows[0])):
        k = (i + 1) % len(rows[0])
        points = TColgp_Array2OfPnt(1, 2, 1, 4)
        for n in range(4):
            points.SetValue(1, n + 1, spot(rows[n][i]))
            points.SetValue(2, n + 1, spot(rows[n][k]))
        faces.append(BRepBuilderAPI_MakeFace(Geom_BezierSurface(points), 1e-7).Face())
    return sewn(faces)


def sided_volume(rows):
    """The area at each place times the way up; all corners have to rise alike."""
    curves = [[row[i] for row in rows] for i in range(len(rows[0]))]

    def part(t):
        points = [value(c, t) for c in curves]
        area = sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1])) / 2
        return area * way(curves[0], t)[2]
    return integral(part)


SIDED = TWIST + BEZIER + '''
module sided(rows) { n = len(rows[0]); m = s * 2;
  function corner(i, t) = bez([for (r = rows) r[i % n]], 0, t);
  skin([for (k = [(rows[0][0] == rows[0][1] ? 1 : 0):m-(rows[3][0] == rows[3][1] ? 1 : 0)])
    [for (i = [0:n*s-1]) mix(corner(floor(i / s), k / m), corner(floor(i / s) + 1, k / m), (i % s) / s)]]); }
'''


def sided_loft(name, why, rows, faces=6, volume=None, **params):
    params['rows'] = rows
    return Case(name, why, params, occt=lambda p: sided(p.rows), scad=SIDED + 'sided(rows);',
                formula=lambda p: {'volume': volume or sided_volume(rows), 'faces': faces})


def refused(name, why, text, **params):
    def no(p):
        raise Refused(text)
    return Case(name, why, params, occt=no, refused=True)


LONG = sqrt(125)
UP = [0, 0, LONG]
SLANT = [LONG / sqrt(2), 0, LONG / sqrt(2)]
BALL = 5.0

# Beside a cone that becomes narrower by 1 on 2 upwards
BESIDE_CONE = bezier([3, 0], [5, 8], [-sqrt(68) / sqrt(5), 2 * sqrt(68) / sqrt(5)])
# On the ball of radius 5 at the height 3 the direction is (-3, 4) / 5. With equal curvature the second derivative there
# is the square of the length of the way over the radius, to the middle. The rest of the curve is the term in t^3
SIZE = sqrt(37)
START = [-0.6 * SIZE, 0.8 * SIZE]
BEND = [-0.8 * SIZE ** 2 / BALL, -0.6 * SIZE ** 2 / BALL]
G2 = [[4., 3.], add((1, [4, 3]), (1 / 3, START)), add((1, [4, 3]), (2 / 3, START), (1 / 6, BEND)), [3., 9.]]
# Through three sections, 3 5 3 wide: both ways are as long as each other, and in the middle the skin runs straight up
STEP = sqrt(20)
THREE = bezier([3, 0], [5, 4], [0, STEP], [0, 4]) + bezier([5, 4], [3, 8], [0, 4], [0, STEP])


# Beside the sides of a pyramid that lose 1 on 2 upwards: each side goes on with its own slope. The corners run along the
# edges, and their part across the sides is as long as the ways of the sides
E = 8 / sqrt(5)


CASES = [
    sided_loft('along_up', 'Two squares, one beside the other: the loft leaves and reaches both straight up.',
               corners(square(2, 0), square(2, 10, 5), [UP] * 4, [UP] * 4), volume=160.0, half=2, h=10, x=5,
               direction=[0, 0, 1], weights=[1, 1]),
    sided_loft('along_weights', 'The same with half the strength at the start and twice at the end.',
               corners(square(2, 0), square(2, 10, 5), [[0, 0, LONG / 2]] * 4, [[0, 0, LONG * 2]] * 4), volume=160.0, half=2,
               h=10, x=5, direction=[0, 0, 1], weights=[0.5, 2]),
    sided_loft('along_aslant', 'It begins aslant and is free at the other end.',
               corners(square(2, 0), square(2, 10, 5), [SLANT] * 4), volume=160.0, half=2, h=10, x=5, direction=[1, 0, 1],
               weights=[1, 0]),
    Case('along_round', 'A circle that moves aside, straight up at both ends.',
         dict(r=3, h=10, x=5, direction=[0, 0, 1], weights=[1, 1], curve=bezier([0, 0, 0], [5, 0, 10], UP, UP)),
         occt=lambda p: shifted(p.r, p.curve),
         scad=SIDED + '''skin([for (k = [0:$fn]) let (c = bez(curve, 0, k / $fn))
           [for (i = [0:$fn-1]) c + r * [cos(360 * i / $fn), sin(360 * i / $fn), 0]]]);''',
         formula=lambda p: {'volume': 90 * pi, 'faces': 3}),
    round_loft('along_three', 'Straight up at both ends of a loft through three circles.', THREE, r=[3, 5, 3], z=[0, 4, 8],
               direction=[0, 0, 1], weights=[1, 1]),
    round_loft('leaning', 'A round loft that opens by 25 degrees at its start and ends across.', leaned(3, 5, 8, 25, 0),
               faces=3, r=[3, 5], h=8, angles=[25, 0], weight=1),
    round_loft('leaning_in', 'It closes at the start and comes from outside at the end, a little weaker.',
               leaned(3, 5, 8, -20, 30, 0.8), faces=3, r=[3, 5], h=8, angles=[-20, 30], weight=0.8),
    round_loft('leaning_flat', 'A disc a hundred wide and half a millimetre high whose side leans by 60 degrees.',
               leaned(50, 50, 0.5, 60, 60), faces=3, r=[50, 50], h=0.5, angles=[60, 60], weight=1),
    round_loft('leaning_far_away', 'The first one far beside the origin.', leaned(3, 5, 8, 25, 0), faces=3, r=[3, 5], h=8,
               angles=[25, 0], weight=1, at=[10000, -20000, 5000]),
    Case('leaning_hole', 'Around a hole outwards means into the hole: the wall becomes thicker on both sides.',
         dict(r=[6, 3], h=8, angles=[17, 0], weight=1, curve=leaned(6, 6, 8, 17, 0), inner=leaned(3, 3, 8, 17, 0, inwards=-1)),
         occt=lambda p: cut(lathe(p.curve), lathe(p.inner)),
         scad=BEZIER + '''difference() { lathe(curve); rotate_extrude() polygon(concat([[0, -1], [r[1], -1]],
           [for (i = [0:$fn]) bez(inner, 0, i / $fn)], [[r[1], h + 1], [0, h + 1]])); }''',
         formula=lambda p: {'volume': lathe_volume(p.curve) - lathe_volume(p.inner), 'faces': 4}),
    sided_loft('leaning_square', 'The four sides of a prism lean outwards by 45 degrees and meet in their corners.',
               corners(square(3, 0), square(3, 8), [[x * 8 / 3 * sqrt(0.5), y * 8 / 3 * sqrt(0.5), 8 * sqrt(0.5)]
                                                    for x, y, _z in square(3, 0)]), half=3, h=8, angle=45),
    round_loft('beside_cone', 'A loft that goes on smoothly from a cone.', BESIDE_CONE, faces=3, r=[3, 5], h=8, below=[5, -4]),
    round_loft('beside_ball', 'On a ball that is cut off: the same direction (G1).', bezier([4, 3], [3, 9], START), faces=3,
               ball=5, r=[4, 3], z=[3, 9], bends=0),
    round_loft('beside_ball_bent', 'On a ball that is cut off: the same curvature, too (G2).', G2, faces=3, ball=5, r=[4, 3],
               z=[3, 9], bends=1),
    sided_loft('beside_pyramid', 'On the four flat sides of a pyramid that is cut off: the edges go on, too.',
               corners(square(3, 0), square(3, 8), [[-x / 3 * E, -y / 3 * E, 2 * E] for x, y, _z in square(3, 0)]),
               half=[3, 3], h=8, below=[5, -4]),
    round_loft('round_tip', 'A point that becomes round: with the weight 1 a paraboloid.', tip(3, 7, 1), faces=2,
               volume=pi * 9 * 7 / 2, r=3, h=7, weight=1),
    round_loft('round_blunt', 'A blunter tip.', tip(3, 7, 1.5), faces=2, r=3, h=7, weight=1.5),
    round_loft('round_flat', 'A cap a hundred wide and half a millimetre high.', tip(50, 0.5, 1), faces=2,
               volume=pi * 2500 * 0.5 / 2, r=50, h=0.5, weight=1),
    round_loft('round_far_away', 'A tip far beside the origin.', tip(3, 7, 1), faces=2, volume=pi * 9 * 7 / 2, r=3, h=7,
               weight=1, at=[-20000, 10000, 5000]),
    Case('round_square', 'A round tip on a square.',
         dict(half=3, h=7, rows=corners([[0, 0, 0]] * 4, square(3, 7), [[x, y, 0] for x, y, _z in square(3, 0)])),
         occt=lambda p: sided(p.rows),
         scad='''m = $fn; pts = concat([[0, 0, 0]], [for (k = [1:m]) for (c = [[1,1], [-1,1], [-1,-1], [1,-1]])
             [half * c[0] * k / m, half * c[1] * k / m, h * k * k / m / m]]);
           polyhedron(pts, concat([for (i = [0:3]) [0, 1 + i, 1 + (i + 1) % 4]],
             [for (k = [0:m-2]) for (i = [0:3]) [1 + 4*k + i, 5 + 4*k + i, 5 + 4*k + (i+1) % 4, 1 + 4*k + (i+1) % 4]],
             [[for (i = [3:-1:0]) 4*m - 3 + i]]));''',
         formula=lambda p: {'volume': 36 * 7 / 2, 'faces': 5}),
    Case('crossed_by_leaning', 'Sides that lean inwards so strongly that they meet and cross.',
         dict(r=[3, 3], h=8, angles=[-70, -70], weight=2, curve=leaned(3, 3, 8, -70, -70, 2)),
         occt=lambda p: lathe(p.curve), refused=True),
    refused('wrong_angle', 'The skin cannot begin in the plane of its section.', 'an angle of 90 degrees', r=[3, 5], h=8,
            angles=[90, 0], weight=1),
    refused('wrong_weight', 'A strength of nothing.', 'a weight of 0', r=[3, 5], h=8, angles=[10, 0], weight=0),
    refused('wrong_direction', 'A direction without length.', 'no direction', half=2, h=10, x=5, direction=[0, 0, 0],
            weights=[1, 1]),
    refused('wrong_round', 'Only a point can become round.', 'a circle is no point', r=[3, 5], h=8, weight=1),
]
