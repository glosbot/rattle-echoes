# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Loft: rails with holes, corners and in closed lofts, centre lines, and closed lofts that come back turned.

A rail that bulges is an arc of a circle: OpenCascade gets the exact rational surface that a round or square outline makes
when it is stretched with the rails, OpenSCAD its facets, and the volume follows from the area under an arc.
"""
from math import asin, cos, dist, pi, sin, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.Geom import Geom_BSplineSurface
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal, TColStd_Array2OfReal

from judge import Case
from occt import Refused, cut, cylinder, disc, join, moved, polygon, revolve, spot, torus
from ops.loft import SKIN, between, prism, sewn, square


def patch(points, weights, degrees):
    """One surface of several rational pieces: rows of control points, where neighbouring pieces share one."""
    m, n = len(points), len(points[0])
    grid, sizes = TColgp_Array2OfPnt(1, m, 1, n), TColStd_Array2OfReal(1, m, 1, n)
    for i in range(m):
        for k in range(n):
            grid.SetValue(i + 1, k + 1, spot(points[i][k]))
            sizes.SetValue(i + 1, k + 1, weights[i][k])

    def knots(count, degree):
        places, often = TColStd_Array1OfReal(1, count + 1), TColStd_Array1OfInteger(1, count + 1)
        for i in range(count + 1):
            places.SetValue(i + 1, i / count)
            often.SetValue(i + 1, degree + 1 if i in (0, count) else degree)
        return places, often
    (u, one), (v, two) = knots((m - 1) // degrees[0], degrees[0]), knots((n - 1) // degrees[1], degrees[1])
    return BRepBuilderAPI_MakeFace(Geom_BSplineSurface(grid, sizes, u, v, one, two, *degrees), 1e-7).Face()


def arc(p):
    """The bulge of a rail as a rational curve of degree 2: how far it is outside at three heights, and the weights."""
    angle = asin(p.h / 2 / p.bend)
    return [(0.0, 0.0, 1.0), (p.h / 2 / cos(angle) * sin(angle), p.h / 2, cos(angle)), (0.0, float(p.h), 1.0)]


def stretched(a, b, rows):
    """The solid over ellipses. a and b are functions of the bulge: half the axes."""
    points, weights = [], []
    for i in range(9):
        w = 1.0 if i % 2 == 0 else sqrt(0.5)
        x, y = cos(i * pi / 4) / w, sin(i * pi / 4) / w
        points.append([(a(out) * x, b(out) * y, z) for out, z, _w in rows])
        weights.append([w * own for _out, _z, own in rows])
    return sewn([patch(points, weights, (2, 2)), disc(a(0), (0, 0, 0)), disc(a(0), (0, 0, rows[-1][1]))])


def bulge(p):
    """The integrals over the height of the bulge and of its square: from the area under an arc."""
    half, low = p.h / 2, sqrt(p.bend ** 2 - (p.h / 2) ** 2)
    area = half * low + p.bend ** 2 * asin(half / p.bend)
    square_ = 2 * (p.bend ** 2 * half - half ** 3 / 3)
    return area - low * p.h, square_ - 2 * low * area + low * low * p.h


def squares(p):
    corners = square(p.half, 0)
    out = [(x / (p.half * sqrt(2)), y / (p.half * sqrt(2))) for x, y, _z in corners]
    lines = [[(x + o * dx, y + o * dy, z) for o, z, _w in arc(p)] for (x, y, _z), (dx, dy) in zip(corners, out)]
    own = [w for _o, _z, w in arc(p)]
    sides = [patch([lines[i], lines[(i + 1) % 4]], [own, own], (1, 2)) for i in range(4)]
    return sewn(sides + [polygon(corners), polygon(square(p.half, p.h))])


BULGE = SKIN + '''
low = sqrt(bend * bend - h * h / 4);
function out(z) = sqrt(bend * bend - pow(z - h / 2, 2)) - low;
module lathe(f) rotate_extrude() polygon(f);
'''


def turned_rows(n, half, radius, count, turn):
    """Squares on a ring around the axis, each turned a little more than the one before; `turn` corners in one round."""
    rows = []
    for i in range(count):
        a, spin = 2 * pi * i / count, pi / 4 + turn * 2 * pi / n * i / count
        corner = []
        for k in range(n):
            x, y = half * cos(spin + 2 * pi * k / n), half * sin(spin + 2 * pi * k / n)
            corner.append((((radius + x) * cos(a)), (radius + x) * sin(a), y))
        rows.append(corner)
    return rows


def around(rows, turn):
    """The rows once more behind the last one, with the corners that they meet there."""
    return rows + [rows[0][turn:] + rows[0][:turn]]


def ring_ruled(p):
    rows = around([[tuple(c) for c in row] for row in p.rows], p.turn)
    return sewn([face for one, two in zip(rows, rows[1:]) for face in between(one, two)])


def steps(rows, turn):
    """How far each section is from the next one: the mean of 14 chords at even steps along the outline, where its start
    and its end count both. That rule of the kernel was measured on files of Fusion 360, `skin/surface.rs`."""
    n = len(rows[0])

    def at(row, u):
        k = min(int(u * n + 1e-12), n - 1)
        a, b, t = row[k], row[(k + 1) % n], u * n - k
        return [x + (y - x) * t for x, y in zip(a, b)]
    all_ = around(rows, turn)
    return [sum(dist(at(one, k / 13), at(two, k / 13)) for k in range(14)) / 14 for one, two in zip(all_, all_[1:])]


def inner(rows, turn):
    """For each section and corner the two inner points of the curve of degree 3 to the next section. In a section it has
    the direction of the parabola through it and its neighbours."""
    n, m, far = len(rows[0]), len(rows), steps(rows, turn)

    def at(k, i):
        round_, i = divmod(i, m)
        return rows[i][(k + round_ * turn) % n]

    def way(k, i, x):
        before, behind = far[(i - 1) % m], far[i % m]
        one, two = (at(k, i)[x] - at(k, i - 1)[x]) / before, (at(k, i + 1)[x] - at(k, i)[x]) / behind
        return (one * behind + two * before) / (before + behind)
    return [[[[at(k, i)[x] + way(k, i, x) * far[i] / 3 for x in range(3)],
              [at(k, i + 1)[x] - way(k, i + 1, x) * far[i] / 3 for x in range(3)]] for k in range(n)] for i in range(m)]


def ring_smooth(p):
    n, rows = len(p.rows[0]), around([[tuple(c) for c in row] for row in p.rows], p.turn)

    def line(k):
        points = [rows[0][k]]
        for i in range(len(rows) - 1):
            points += [*map(tuple, p.inner[i][k]), rows[i + 1][k]]
        return points
    lines = [line(k) for k in range(n)]
    ones = [1.0] * len(lines[0])
    return sewn([patch([lines[k], lines[(k + 1) % n]], [ones, ones], (1, 3)) for k in range(n)])


RING = '''
function mix(a, b, t) = a + (b - a) * t;
n = len(rows[0]); m = len(rows); s = $fn / 4;
function at(k, i) = rows[i % m][(k + (i >= m ? turn : 0)) % n];
function cubic(k, i, t) = pow(1-t, 3) * at(k, i) + 3*t*pow(1-t, 2) * inner[i][k][0] + 3*t*t*(1-t) * inner[i][k][1] + t*t*t * at(k, i + 1);
function line(k, i, t) = smooth == 1 ? cubic(k, i, t) : mix(at(k, i), at(k, i + 1), t);
pts = [for (i = [0:m-1]) for (j = [0:s-1]) for (k = [0:n-1]) for (l = [0:s-1]) mix(line(k, i, j / s), line((k + 1) % n, i, j / s), l / s)];
function id(l, r) = r < m * s ? r * n * s + l % (n * s) : (l + turn * s) % (n * s);
polyhedron(pts, [for (r = [0:m*s-1]) for (l = [0:n*s-1]) for (t = [[id(l, r), id(l+1, r+1), id(l, r+1)], [id(l, r), id(l+1, r), id(l+1, r+1)]]) t]);
'''


def ring_case(name, why, n, half, radius, count, turn, smooth):
    rows = turned_rows(n, half, radius, count, turn)
    return Case(name, why, dict(rows=rows, inner=inner(rows, turn), turn=turn, smooth=smooth, radius=radius, half=half, corners=n,
                                turned_by=[45 + turn * 360 / n * i / count for i in range(count)]),
                occt=ring_smooth if smooth else ring_ruled, scad=RING, fn=(96, 192, 384) if smooth else (48, 96, 192), formula=lambda p: {'bodies': 1, 'faces': n if smooth else n * count})


def seam(p):
    """Four halves of rings on the sides of a cube."""
    half, r = float(p.radius), p.r

    def piece(centre, radial, axis):
        start = [c + half * x for c, x in zip(centre, radial)]
        way = (axis[1] * radial[2] - axis[2] * radial[1], axis[2] * radial[0] - axis[0] * radial[2],
               axis[0] * radial[1] - axis[1] * radial[0])
        return revolve(disc(r, start, way), 180, centre, axis)
    parts = [piece((0, 0, half), (1, 0, 0), (0, 0, 1)), piece((-half, 0, 0), (0, 0, 1), (1, 0, 0)),
             piece((0, 0, -half), (-1, 0, 0), (0, 0, -1)), piece((half, 0, 0), (0, 0, -1), (-1, 0, 0))]
    return join(*parts)


def elbow(p):
    corner = [(x, y) for x, y, _z in square(p.half, 0)]
    return prism([(x, y, 0.) for x, y in corner], [(x, y, p.up - x) for x, y in corner], [(float(p.aside), y, p.up - x) for x, y in corner])


def refused(name, why, text, **params):
    def no(p):
        raise Refused(text)
    return Case(name, why, params, occt=no, refused=True)


BARREL = dict(r=5, h=8, bend=8)

CASES = [
    Case('rails_round', 'Three even rails that bulge make a barrel of a round loft.', dict(**BARREL, rails=3),
         occt=lambda p: stretched(lambda o: p.r + o, lambda o: p.r + o, arc(p)),
         scad=BULGE + 'lathe(concat([[0, 0]], [for (k = [0:$fn]) let (z = h * (1 - cos(180 * k / $fn)) / 2) [r + out(z), z]], [[0, h]]));',
         formula=lambda p: {'volume': pi * (p.r ** 2 * p.h + 2 * p.r * bulge(p)[0] + bulge(p)[1]), 'faces': 3}),
    Case('rails_two', 'Two rails stretch only from one to the other: ellipses.', dict(**BARREL, rails=2),
         occt=lambda p: stretched(lambda o: p.r + o, lambda o: float(p.r), arc(p)),
         scad=BULGE + '''skin([for (k = [0:$fn]) let (z = h * (1 - cos(180 * k / $fn)) / 2)
           [for (i = [0:$fn-1]) [(r + out(z)) * cos(360 * i / $fn), r * sin(360 * i / $fn), z]]]);''',
         formula=lambda p: {'volume': pi * p.r * (p.r * p.h + bulge(p)[0]), 'faces': 3}),
    Case('rails_hole', 'The outside has the rails, and the hole is stretched with it.', dict(**BARREL, hole=2, rails=4),
         occt=lambda p: cut(stretched(lambda o: p.r + o, lambda o: p.r + o, arc(p)),
                            stretched(lambda o: p.hole * (1 + o / p.r), lambda o: p.hole * (1 + o / p.r), arc(p))),
         scad=BULGE + '''zs = [for (k = [0:$fn]) h * (1 - cos(180 * k / $fn)) / 2];
           lathe(concat([for (z = zs) [r + out(z), z]], [for (i = [$fn:-1:0]) [hole * (1 + out(zs[i]) / r), zs[i]]]));''',
         formula=lambda p: {'volume': pi * (p.r ** 2 * p.h + 2 * p.r * bulge(p)[0] + bulge(p)[1]) * (1 - (p.hole / p.r) ** 2),
                            'faces': 4}),
    Case('rails_in_hole', 'The hole alone has rails, and the outside stays.', dict(r=2, h=8, bend=8, outside=5, rails=4),
         occt=lambda p: cut(cylinder(p.outside, p.h), stretched(lambda o: p.r + o, lambda o: p.r + o, arc(p))),
         scad=BULGE + '''lathe(concat([[outside, 0], [outside, h]],
           [for (k = [$fn:-1:0]) let (z = h * (1 - cos(180 * k / $fn)) / 2) [r + out(z), z]]));''',
         formula=lambda p: {'volume': pi * (p.outside ** 2 * p.h - p.r ** 2 * p.h - 2 * p.r * bulge(p)[0] - bulge(p)[1]),
                            'faces': 4}),
    Case('rails_square', 'Rails on the four corners of a square: the sides stay straight across.', dict(half=5, h=8, bend=8),
         occt=squares,
         scad=BULGE + '''skin([for (k = [0:$fn]) let (z = h * (1 - cos(180 * k / $fn)) / 2, a = half + out(z) / sqrt(2))
           [[a, a, z], [-a, a, z], [-a, -a, z], [a, -a, z]]]);''',
         formula=lambda p: {'volume': 2 * (2 * p.half ** 2 * p.h + 2 * sqrt(2) * p.half * bulge(p)[0] + bulge(p)[1]), 'faces': 6}),
    Case('rails_corner', 'Rails with a corner half way: an edge goes around the whole skin.', dict(half=5, out=7, h=8),
         occt=lambda p: prism(square(p.half, 0), square(p.out, p.h / 2), square(p.half, p.h)),
         scad=SKIN + 'q = [[1,1], [-1,1], [-1,-1], [1,-1]]; skin([up(half * q, 0), up(out * q, h / 2), up(half * q, h)]);',
         formula=lambda p: {'volume': p.h / 3 * 4 * (p.half ** 2 + p.half * p.out + p.out ** 2), 'faces': 10, 'edges': 20}),
    Case('rails_corner_hole', 'The same with a round hole that goes with them.', dict(half=5, out=7, h=8, r=2),
         occt=lambda p: cut(prism(square(p.half, 0), square(p.out, p.h / 2), square(p.half, p.h)), moved(
             revolve(polygon([(0, 0, 0), (p.r, 0, 0), (p.r * p.out / p.half, 0, p.h / 2), (p.r, 0, p.h), (0, 0, p.h)]), 360), (0, 0, 0))),
         scad=SKIN + '''q = [[1,1], [-1,1], [-1,-1], [1,-1]]; e = r * (out / half - 1) / (h / 2);
           difference() { skin([up(half * q, 0), up(out * q, h / 2), up(half * q, h)]);
             rotate_extrude() polygon([[0, -1], [r - e, -1], [r * out / half, h / 2], [r - e, h + 1], [0, h + 1]]); }''',
         formula=lambda p: {'volume': p.h / 3 * (4 - pi * (p.r / p.half) ** 2) * (p.half ** 2 + p.half * p.out + p.out ** 2),
                            'faces': 12}),
    Case('rails_ring', 'A closed loft through four circles along four closed rails: a ring.', dict(radius=10, r=3, sections=4),
         occt=lambda p: torus(p.radius, p.r), scad='rotate_extrude() translate([radius, 0]) circle(r);',
         formula=lambda p: {'volume': 2 * pi ** 2 * p.radius * p.r ** 2, 'faces': 1, 'edges': 0}),
    Case('rails_ring_hole', 'The same as a tube: the hole has no rails.', dict(radius=10, r=3, hole=1, sections=4),
         occt=lambda p: cut(torus(p.radius, p.r), torus(p.radius, p.hole)),
         scad='rotate_extrude() translate([radius, 0]) difference() { circle(r); circle(hole); }',
         formula=lambda p: {'volume': 2 * pi ** 2 * p.radius * (p.r ** 2 - p.hole ** 2), 'cavities': 1}),
    Case('centre_ring', 'A closed centre line through three circles: a ring.', dict(radius=10, r=3, sections=3),
         occt=lambda p: torus(p.radius, p.r), scad='rotate_extrude() translate([radius, 0]) circle(r);',
         formula=lambda p: {'volume': 2 * pi ** 2 * p.radius * p.r ** 2, 'faces': 1, 'edges': 0}),
    Case('centre_ring_square', 'The same through four squares with a round hole.', dict(radius=10, half=2, hole=1, sections=4),
         occt=lambda p: cut(cut(cylinder(p.radius + p.half, 2 * p.half, (0, 0, -p.half)),
                                cylinder(p.radius - p.half, 2 * p.half + 2, (0, 0, -p.half - 1))), torus(p.radius, p.hole)),
         scad='rotate_extrude() translate([radius, 0]) difference() { square(2 * half, center = true); circle(hole); }',
         formula=lambda p: {'volume': 2 * pi * p.radius * (4 * p.half ** 2 - pi * p.hole ** 2), 'cavities': 1, 'faces': 5}),
    Case('centre_ring_large', 'A thin wire around two metres.', dict(radius=1000, r=1, sections=3),
         occt=lambda p: torus(p.radius, p.r),
         no_scad='it would need thousands of facets around the ring to come within the limits',
         formula=lambda p: {'volume': 2 * pi ** 2 * p.radius * p.r ** 2, 'faces': 1}),
    Case('centre_ring_far', 'The ring far beside the origin.', dict(radius=10, r=3, sections=3, at=[5000, -8000, 3000]),
         occt=lambda p: moved(torus(p.radius, p.r), p.at),
         no_scad='so far away its single precision moves the points of round facets by hundredths of a millimetre',
         formula=lambda p: {'volume': 2 * pi ** 2 * p.radius * p.r ** 2, 'faces': 1}),
    Case('centre_ring_space', 'A closed centre line that leaves every plane, like the seam of a tennis ball.',
         dict(radius=10, r=2), occt=seam,
         scad='''module half() rotate_extrude(angle = 180) translate([radius, 0]) circle(r);
           translate([0, 0, radius]) half();
           multmatrix([[0, 0, 1, -radius], [0, -1, 0, 0], [1, 0, 0, 0]]) half();
           multmatrix([[-1, 0, 0, 0], [0, 1, 0, 0], [0, 0, -1, -radius]]) half();
           multmatrix([[0, 0, -1, radius], [0, -1, 0, 0], [-1, 0, 0, 0]]) half();''',
         formula=lambda p: {'volume': 4 * pi ** 2 * p.radius * p.r ** 2}),
    Case('centre_corner', 'A centre line around a corner: the skin gets an edge half way between both directions.',
         dict(half=2, up=10, aside=12), occt=elbow,
         scad=SKIN + '''q = half * [[1,1], [-1,1], [-1,-1], [1,-1]];
           skin([up(q, 0), [for (c = q) [c[0], c[1], up - c[0]]], [for (c = q) [aside, c[1], up - c[0]]]]);'''.replace('up(q', 'level(q')
         + 'function level(points, z) = [for (p = points) [p[0], p[1], z]];',
         formula=lambda p: {'volume': 4 * p.half ** 2 * (p.up + p.aside), 'faces': 8}),
    ring_case('turned_quarter', 'A square bar around a ring that comes back turned by one corner.', 4, 4, 15, 8, 1, 1),
    ring_case('turned_half', 'Turned by two corners.', 4, 4, 15, 8, 2, 1),
    ring_case('turned_triangle', 'Three sides, turned by one corner: they are one long strip.', 3, 4, 15, 9, 1, 1),
    ring_case('turned_straight', 'Turned by one corner and straight from section to section.', 4, 4, 15, 6, 1, 0),
    refused('wrong_open_rail', 'A closed loft asks for closed rails.', 'the rail is open', radius=10, r=3, sections=4),
    refused('wrong_rail_beside', 'A rail that misses a section by a tenth of a millimetre.', 'it touches no outline', r=5, h=8),
    refused('wrong_both', 'Rails and a centre line at once: as in Fusion a loft has the one or the other.', 'both', r=5, h=8),
    refused('wrong_order', 'A centre line that comes to the second section after the third.', 'no such order', r=2, h=8),
    refused('crossed_rails', 'Rails that change sides on their way: the skin is inside out between them.', 'rails cross', r=4, h=8),
]
