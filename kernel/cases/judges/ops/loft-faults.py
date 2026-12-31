# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lofts and turned bodies that were refused although they are sound, or that took far too long.

Every free face is built from its formula: straight lines lead from places on one outline to those on the other one that
divide it in the same shares of its length.
"""
from math import asin, cos, hypot, pi, radians, sin, sqrt

from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                BRepBuilderAPI_NurbsConvert)
from OCP.BRepPrimAPI import BRepPrimAPI_MakeRevol
from OCP.Geom import Geom_BezierCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.gp import gp_Ax1, gp_Circ, gp_Dir, gp_Pnt

from judge import Case
from occt import disc, frame, line, polygon, revolve, spot
from ops.loft import SKIN, TWIST, content, prism, sewn, sheet
from ops.loft_guides import steps, turned_rows


# A square with round corners to a circle

def low_point(p, along):
    """The place on the lower outline after a length from the middle of its lower side, for 0 to a quarter of it."""
    flat, bow = p.side / 2 - p.round, pi / 2 * p.round
    if along <= flat:
        return along, -p.side / 2
    if along <= flat + bow:
        angle = (along - flat) / p.round
        return flat + p.round * sin(angle), -flat - p.round * cos(angle)
    return p.side / 2, along - 2 * flat - bow


def quarter_ends(p):
    flat, bow = p.side / 2 - p.round, pi / 2 * p.round
    return [0, flat, flat + bow, 2 * flat + bow]


def rounded_to_disc(p):
    ends = quarter_ends(p)
    whole = ends[-1]

    def side(k, a, b):
        c, s = [(1, 0), (0, 1), (-1, 0), (0, -1)][k]

        def point(u, v):
            along = min(max(a + (b - a) * u, a), b)
            (x, y), angle = low_point(p, along), pi / 2 * along / whole
            x, y = (1 - v) * x + v * p.r * sin(angle), (1 - v) * y - v * p.r * cos(angle)
            return c * x - s * y, s * x + c * y, p.h * v
        return sheet(point, 24, 3)

    def foot():
        wire = BRepBuilderAPI_MakeWire()
        for c, s in [(1, 0), (0, 1), (-1, 0), (0, -1)]:
            def at(x, y):
                return c * x - s * y, s * x + c * y, 0.0
            flat, half = p.side / 2 - p.round, p.side / 2
            wire.Add(line(at(-flat, -half), at(flat, -half)))
            circle = gp_Circ(frame(at(flat, -flat)), float(p.round))
            wire.Add(BRepBuilderAPI_MakeEdge(circle, spot(at(flat, -half)), spot(at(half, -flat))).Edge())
        return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    sides = [side(k, a, b) for k in range(4) for a, b in zip(ends, ends[1:])]
    return sewn(sides + [foot(), disc(p.r, (0, 0, p.h))], 1e-4)


def rounded_volume(p):
    """h/6 (A + 4 M + B), M from a fine polygon and one twice as coarse."""
    def middle(n):
        ends = quarter_ends(p)
        points = []
        for k in range(4):
            c, s = [(1, 0), (0, 1), (-1, 0), (0, -1)][k]
            for a, b in zip(ends, ends[1:]):
                for i in range(n):
                    along = a + (b - a) * i / n
                    (x, y), angle = low_point(p, along), pi / 2 * along / ends[-1]
                    x, y = (x + p.r * sin(angle)) / 2, (y - p.r * cos(angle)) / 2
                    points.append((c * x - s * y, s * x + c * y))
        return sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1])) / 2
    rough, fine = middle(1000), middle(2000)
    area = p.side ** 2 - (4 - pi) * p.round ** 2
    return p.h / 6 * (area + 4 * (4 * fine - rough) / 3 + pi * p.r ** 2)


ROUNDED = SKIN + '''
flat = side / 2 - round; bow = PI / 2 * round; whole = 2 * flat + bow; m = $fn / 12;
ends = [0, flat, flat + bow, whole];
function low(a) = a <= flat ? [a, -side / 2] : a <= flat + bow ? let (t = (a - flat) / round * 180 / PI)
  [flat + round * sin(t), -flat - round * cos(t)] : [side / 2, a - 2 * flat - bow];
function spin(q, k) = [cos(90*k) * q[0] - sin(90*k) * q[1], sin(90*k) * q[0] + cos(90*k) * q[1]];
steps = [for (k = [0:3]) for (e = [0:2]) for (i = [0:m-1]) [k, mix(ends[e], ends[e+1], i / m)]];
lows = [for (q = steps) spin(low(q[1]), q[0])];
highs = [for (q = steps) let (t = 90 * q[1] / whole) spin(r * [sin(t), -cos(t)], q[0])];
skin([for (j = [0:m]) [for (i = [0:len(steps)-1]) let (q = mix(lows[i], highs[i], j / m)) [q[0], q[1], h * j / m]]]);
'''


def rounded(name, why, side, round_, r, h):
    return Case(name, why, dict(side=side, round=round_, r=r, h=h), occt=rounded_to_disc, scad=ROUNDED, fn=(96, 192, 384),
                pieces='a surface through points cannot follow the places where a line goes over into an arc',
                formula=lambda p: {'volume': rounded_volume(p), 'bodies': 1, 'faces': 3, 'edges': 2})


# Two circles that a line turns against each other

def turned_circles(p):
    turn = radians(p.turn)

    def half(k):
        def point(u, v):
            a = pi * (u + k)
            return ((1 - v) * p.r * cos(a) + v * p.r * cos(a + turn), (1 - v) * p.r * sin(a) + v * p.r * sin(a + turn), p.h * v)
        return sheet(point, 48, 4)
    return sewn([half(0), half(1), disc(p.r), disc(p.r, (0, 0, p.h))], 1e-4)


# Arcs in a ring, turned and straight between both ends

def bows(p):
    """For each arc its centre, its radius, the angle of its middle and half of its angle."""
    result = []
    for k in range(p.count):
        a, b = (2 * pi * i / p.count for i in (k, k + 1))
        half = p.out * sin(pi / p.count)
        deep = p.out * cos(pi / p.count) - p.inside
        r, middle = (half * half + deep * deep) / (2 * deep), (a + b) / 2
        result.append(((p.inside + r) * cos(middle), (p.inside + r) * sin(middle), r, middle + pi, asin(half / r)))
    return result


def star(p):
    turn = radians(p.turn)

    def spun(x, y, z, by):
        return x * cos(by) - y * sin(by), x * sin(by) + y * cos(by), z

    def side(x, y, r, middle, open_):
        def point(u, v):
            a = middle + open_ * (1 - 2 * u)
            q = x + r * cos(a), y + r * sin(a)
            one, two = spun(*q, 0.0, 0.0), spun(*q, float(p.h), turn)
            return tuple(s + (e - s) * v for s, e in zip(one, two))
        return sheet(point, 32, 4)

    def end(z, by):
        wire = BRepBuilderAPI_MakeWire()
        for x, y, r, middle, open_ in bows(p):
            circle = gp_Circ(frame(spun(x, y, z, by)), r)
            ends = [spun(x + r * cos(a), y + r * sin(a), z, by) for a in (middle - open_, middle + open_)]
            wire.Add(BRepBuilderAPI_MakeEdge(circle, spot(ends[0]), spot(ends[1])).Edge())
        return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return sewn([side(*bow) for bow in bows(p)] + [end(0.0, 0.0), end(float(p.h), turn)], 1e-4)


def star_area(p):
    r, open_ = bows(p)[0][2], bows(p)[0][4]
    return p.count * (p.out ** 2 * sin(2 * pi / p.count) / 2 - r * r * (open_ - sin(open_) * cos(open_)))


# Turned bodies

def beside(p):
    face = polygon([(x, p.aside, z) for x, z in p.outline]) if p.solid else line(*[(x, p.aside, z) for x, z in p.outline])
    return revolve(face, p.angle)


def curved(p):
    """An outline of curves with four control points each, turned around the z axis."""
    wire = BRepBuilderAPI_MakeWire()
    for piece in map(pairs, p.pieces):
        if len(piece) == 2:
            wire.Add(line(*[(x, 0.0, z) for x, z in piece]))
            continue
        points = TColgp_Array1OfPnt(1, 4)
        for i, (x, z) in enumerate(piece):
            points.SetValue(i + 1, gp_Pnt(x, 0.0, z))
        wire.Add(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(points)).Edge())
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    axis = gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))
    # As splines: over the plain surface of revolution its moments of inertia are off by 0.03 %
    return BRepBuilderAPI_NurbsConvert(BRepPrimAPI_MakeRevol(face, axis, radians(p.angle)).Shape(), True).Shape()


def moment(pieces):
    """The integral of x over the area of an outline: that of x²/2 dz around it, exact with ten thousand steps."""
    def at(piece, t):
        if len(piece) == 2:
            return [a + (b - a) * t for a, b in zip(*piece)]
        a, b, c, d = piece
        s = 1 - t
        return [s ** 3 * a[i] + 3 * s * s * t * b[i] + 3 * s * t * t * c[i] + t ** 3 * d[i] for i in (0, 1)]

    def total(n):
        return sum((q[1] - o[1]) * (o[0] ** 2 + o[0] * q[0] + q[0] ** 2) / 6
                   for piece in pieces for o, q in [(at(piece, i / n), at(piece, (i + 1) / n)) for i in range(n)])
    return abs(4 * total(2000) - total(1000)) / 3


VESSEL = [[44, 0, 74, 30, 70, 90, 34, 160], [34, 160, 30, 160], [30, 160, 66, 90, 70, 30, 40, 0], [40, 0, 44, 0]]


def pairs(row):
    return [(float(x), float(y)) for x, y in zip(row[::2], row[1::2])]


CUBIC = '''
function curve(q, t) = len(q) == 2 ? q[0] + (q[1] - q[0]) * t
  : pow(1-t, 3) * q[0] + 3 * pow(1-t, 2) * t * q[1] + 3 * (1-t) * t * t * q[2] + pow(t, 3) * q[3];
rotate_extrude(angle = angle) polygon([for (row = pieces) let (q = [for (i = [0:2:len(row)-1]) [row[i], row[i+1]]], n = len(q) == 2 ? 1 : 2 * $fn) for (i = [0:n-1]) curve(q, i / n)]);
'''


# A ring of squares along a circle

def centred_steps(p):
    """The corners as seen from the plane that rides along the circle, and there the inner points of their curves."""
    rows = turned_rows(4, p.half, p.radius, p.count, p.turn)
    far = steps(rows, p.turn)

    def at(k, i):
        spin = pi / 4 + p.turn * pi / 2 * i / p.count + k * pi / 2
        return p.half * cos(spin), p.half * sin(spin)

    def way(k, i, get):
        one, two = far[(i - 1) % p.count], far[i % p.count]
        a, b, c = get(k, i - 1), get(k, i), get(k, i + 1)
        return [((q - o) / one * two + (r - q) / two * one) / (one + two) for o, q, r in zip(a, b, c)]

    def cubic(k, i, t, get):
        a, b, long = get(k, i), get(k, i + 1), far[i]
        leave, enter = way(k, i, get), way(k, i + 1, get)
        s = 1 - t
        return [x * s * s * (1 + 2 * t) + y * t * t * (3 - 2 * t) + long * (u * t * s * s - v * t * t * s)
                for x, y, u, v in zip(a, b, leave, enter)]
    return at, cubic


def ring_points(p, k, i, t):
    at, cubic = centred_steps(p)
    x, z = cubic(k, i, t, at)
    angle = cubic(k, i, t, lambda _k, i: [2 * pi * i / p.count])[0]
    return (p.radius + x) * cos(angle), (p.radius + x) * sin(angle), z


def ridden_ring(p):
    """The corners follow curves of degree 3 inside of a plane that rides on the circle."""
    known = {}

    def point(k, i, t):
        if (k, i, t) not in known:
            known[k, i, t] = ring_points(p, k, i, t)
        return known[k, i, t]

    def side(k, i):
        def at(u, v):
            v = round(v, 12)
            return tuple(a + (b - a) * u for a, b in zip(point(k, i, v), point(k + 1, i, v)))
        return sheet(at, 4, 24)
    return sewn([side(k, i) for i in range(p.count) for k in range(4)], 1e-4)


def ring_volume(p):
    """Pappus: the middle of the square stays on the circle."""
    at, cubic = centred_steps(p)
    n, total = 200, 0.0
    for i in range(p.count):
        for j in range(n):
            t = (j + 0.5) / n
            x, y = cubic(0, i, t, at)
            angles = [cubic(0, i, j_ / n, lambda _k, i: [2 * pi * i / p.count])[0] for j_ in (j, j + 1)]
            total += 2 * (x * x + y * y) * (angles[1] - angles[0])
    return p.radius * total


RIDDEN = '''
s = $fn / 8; m = count;
function at(k, i) = let (a = 45 + turn * 90 * i / count + 90 * k) half * [cos(a), sin(a)];
function mod(i) = (i % count + count) % count;
function round_(k, i) = [360 * i / count, 0];
function way(a, b, c, i) = let (one = far[mod(i - 1)], two = far[mod(i)]) ((b - a) / one * two + (c - b) / two * one) / (one + two);
function cubic(a, b, c, d, i, t) = let (leave = way(a, b, c, i), enter = way(b, c, d, i + 1))
  b * pow(1-t, 2) * (1 + 2*t) + c * t*t * (3 - 2*t) + far[i] * (leave * t * pow(1-t, 2) - enter * t*t * (1-t));
function corner(k, i, t) = let (q = cubic(at(k, i-1), at(k, i), at(k, i+1), at(k, i+2), i, t),
  a = cubic(round_(k, i-1), round_(k, i), round_(k, i+1), round_(k, i+2), i, t)[0])
  [(radius + q[0]) * cos(a), (radius + q[0]) * sin(a), q[1]];
function mix(a, b, t) = a + (b - a) * t;
pts = [for (i = [0:m-1]) for (j = [0:s-1]) for (k = [0:3]) let (a = corner(k, i, j / s), b = corner(k + 1, i, j / s))
  for (l = [0:s-1]) mix(a, b, l / s)];
function id(l, r) = r < m * s ? r * 4 * s + l % (4 * s) : (l + turn * s) % (4 * s);
polyhedron(pts, [for (r = [0:m*s-1]) for (l = [0:4*s-1]) for (t = [[id(l, r), id(l+1, r+1), id(l, r+1)], [id(l, r), id(l+1, r), id(l+1, r+1)]]) t]);
'''


def ridden(name, why, half, radius, count, turn):
    far = steps(turned_rows(4, half, radius, count, turn), turn)
    return Case(name, why, dict(half=half, radius=radius, count=count, turn=turn, far=far), occt=ridden_ring, scad=RIDDEN,
                fn=(96, 192, 384), pieces='each side is made in as many pieces as there are sections',
                formula=lambda p: {'volume': ring_volume(p), 'bodies': 1, 'faces': 4})


FIVE = [[6, 0], [2, 7], [-6, 4], [-5, -5], [3, -6]]
FAR = [[8, 2], [1, 9], [-7, 6], [-8, -4], [5, -8]]

CASES = [
    rounded('rounded_tight', 'Small round corners in a large square: the outline was too rough to be followed.', 20, 0.5, 5, 10),
    rounded('rounded_large', 'A square of 130 mm with round corners to a circle: it was refused, too.', 130, 14, 40, 90),
    rounded('rounded_flat', 'A wide square that goes over into a small circle at a small height.', 60, 2, 10, 10),
    Case('named_start', 'A line turns one of two equal circles against the other: that is no cylinder.', dict(r=10, h=30, turn=60),
         occt=turned_circles, scad=SKIN + '''skin([for (k = [0:$fn/4]) let (t = k / ($fn/4)) [for (i = [0:$fn-1]) let (a = 360 * i / $fn,
           q = mix(r * [cos(a), sin(a)], r * [cos(a + turn), sin(a + turn)], t)) [q[0], q[1], h * t]]]);''',
         pieces='the skin is made in two halves',
         formula=lambda p: {'volume': pi * p.r ** 2 * p.h / 6 * (2 + 4 * cos(radians(p.turn) / 2) ** 2), 'faces': 3, 'edges': 2}),
    Case('five_arcs', 'Five arcs that curve inwards, straight to the same ones turned by 75 degrees.',
         dict(count=5, out=18, inside=14, h=48, turn=75), occt=star,
         scad=SKIN + '''m = $fn / 4; wide = out * sin(180 / count); deep = out * cos(180 / count) - inside;
           rr = (wide * wide + deep * deep) / (2 * deep); open = asin(wide / rr);
           q = [for (k = [0:count-1]) for (i = [0:m-1]) let (a = 360 * (k + 0.5) / count, b = a + 180 + open * (1 - 2 * i / m))
             (inside + rr) * [cos(a), sin(a)] + rr * [cos(b), sin(b)]];
           function spin(p, a) = [cos(a) * p[0] - sin(a) * p[1], sin(a) * p[0] + cos(a) * p[1]];
           skin([for (k = [0:m]) [for (p = q) let (x = mix(p, spin(p, turn), k / m)) [x[0], x[1], h * k / m]]]);''',
         formula=lambda p: {'volume': star_area(p) * p.h / 6 * (2 + 4 * cos(radians(p.turn) / 2) ** 2), 'faces': 7, 'edges': 15}),
    Case('five_corners', 'Two outlines of five corners that are not alike, straight from corner to corner.', dict(a=FIVE, b=FAR, h=12),
         occt=lambda p: prism([(float(x), float(y), 0.0) for x, y in p.a], [(float(x), float(y), float(p.h)) for x, y in p.b]),
         scad=TWIST + 'twist(up(a, 0), up(b, h));',
         formula=lambda p: {'volume': content([(x, y, 0) for x, y in p.a], [(x, y, p.h) for x, y in p.b]), 'faces': 7, 'edges': 15}),
    ridden('ring_half', 'Eight squares along a circle that come back turned by a half: the loft was refused as crossing itself.', 5.656854249492381, 17, 8, 2),
    ridden('ring_quarter', 'The same turned by a quarter: all four sides are one long strip.', 5.656854249492381, 17, 8, 1),
    Case('beside_line', 'A slanted line 22 mm beside the axis leaves a hyperboloid.',
         dict(outline=[[48, 112], [16, 168]], aside=22, angle=360, solid=0), occt=beside,
         no_scad='a sheet that is no plane has no thickness of 1 mm there', formula=lambda p: {'area': hyperboloid(p), 'faces': 1}),
    Case('beside_ring', 'Four lines whose plane lies 10 mm beside the axis.',
         dict(outline=[[38, 0], [58, 0], [58, 30], [38, 30]], aside=10, angle=360, solid=1), occt=beside,
         scad='''rotate_extrude() { a = [for (q = outline) norm([q[0], aside])]; translate([a[0], 0]) square([a[1] - a[0], outline[2][1]]); }''',
         formula=lambda p: {'volume': 2 * pi * 48 * 600, 'faces': 4, 'edges': 4}),
    Case('beside_slanted', 'A slanted quadrangle beside the axis, turned by 100 degrees.',
         dict(outline=[[20, 0], [34, 4], [30, 25], [16, 18]], aside=9, angle=100, solid=1), occt=beside,
         no_scad='it turns only outlines in a plane that holds the axis', formula=lambda p: {'volume': radians(p.angle) * moment(
             [[a, b] for a, b in zip(p.outline, p.outline[1:] + p.outline[:1])]), 'faces': 6, 'edges': 12}),
    Case('vessel', 'A wall between two curves, turned by 270 degrees: one like it took half a minute to measure.', dict(pieces=VESSEL, angle=270),
         occt=curved, scad=CUBIC, formula=lambda p: {'volume': radians(p.angle) * moment([pairs(row) for row in p.pieces]), 'faces': 6, 'edges': 12}),
]


def hyperboloid(p):
    """Each piece of the line moves along its circle, and what of it lies along that circle sweeps over nothing."""
    (x0, z0), (x1, z1) = p.outline
    n, total = 20000, 0.0
    for i in range(n):
        x = x0 + (x1 - x0) * (i + 0.5) / n
        r = hypot(x, p.aside)
        along = (x1 - x0) * p.aside / r
        total += r * sqrt((x1 - x0) ** 2 + (z1 - z0) ** 2 - along ** 2) / n
    return 2 * pi * total
