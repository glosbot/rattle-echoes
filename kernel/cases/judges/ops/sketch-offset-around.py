# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Outline around curves (slots): all that is not further away than a width to each side, pushed up by 10 mm."""
import importlib.util
import math
import os
from importlib.machinery import SourceFileLoader
from math import pi, sqrt

from judge import Case
from occt import BRepBuilderAPI_MakeEdge, Refused, box, compound, disc, join, spot
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.GC import GC_MakeArcOfCircle
from OCP.GeomAbs import GeomAbs_Arc

# The helpers of the offsets of outlines. The hyphen needs a loader by hand, and its cases stay over there.
_loader = SourceFileLoader('sketch_offset_ops', os.path.join(os.path.dirname(__file__), 'sketch-offset.py'))
so = importlib.util.module_from_spec(importlib.util.spec_from_loader(_loader.name, _loader))
_loader.exec_module(so)

HEIGHT = so.HEIGHT


# A path is a list of rows as in sketch-offset.py. An open one ends with a row of which only the point counts.
# `widths` are those of the side where the point `towards` is, and of the other one.

def sample(rows, closed, count=64):
    """Points along a path with the directions of the walk there, computed without OpenCascade."""
    found = []
    ends = rows[1:] + ([rows[0]] if closed else [])
    for row, following in zip(rows, ends):
        a, b = row[1:3], following[1:3]
        for j in range(count + 1):
            t = j / count
            if row[0] == 0:
                p, v = [a[i] + (b[i] - a[i]) * t for i in (0, 1)], [b[0] - a[0], b[1] - a[1]]
            elif row[0] == 1:
                k, h = row[3], [(b[0] - a[0]) / 2, (b[1] - a[1]) / 2]
                s = (1 - k * k) / (2 * k)
                c = [a[0] + h[0] - s * h[1], a[1] + h[1] + s * h[0]]
                w, r = 4 * math.atan(k) * t, [a[0] - c[0], a[1] - c[1]]
                u = [r[0] * math.cos(w) - r[1] * math.sin(w), r[0] * math.sin(w) + r[1] * math.cos(w)]
                p, v = [c[0] + u[0], c[1] + u[1]], [-u[1] * math.copysign(1, k), u[0] * math.copysign(1, k)]
            else:
                q = [a, row[3:5], row[5:7], b]
                p = [sum(n * t ** i * (1 - t) ** (3 - i) * q[i][d] for i, n in enumerate((1, 3, 3, 1)))
                     for d in (0, 1)]
                v = [sum(3 * n * t ** i * (1 - t) ** (2 - i) * (q[i + 1][d] - q[i][d])
                         for i, n in enumerate((1, 2, 1))) for d in (0, 1)]
            size = math.hypot(*v)
            found.append((p, (v[0] / size, v[1] / size)))
    return found


def sides(rows, towards, widths):
    """The widths to the left and to the right of an open walk."""
    p, v = min(sample(rows, False), key=lambda s: math.dist(s[0], towards))
    to_left = v[0] * (towards[1] - p[1]) - v[1] * (towards[0] - p[0]) > 0
    return (widths[0], widths[1]) if to_left else (widths[1], widths[0])


def is_curved(rows):
    return any(r[0] == 2 for r in rows)


def converted(rows, shape):
    # OpenCascade measures a surface of splines that was pushed up with too few places.
    return BRepBuilderAPI_NurbsConvert(shape, True).Shape() if is_curved(rows) else shape


def arc_through(a, m, b):
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(spot(a), spot(m), spot(b)).Value()).Edge()


def offset_edge(edge, d):
    """The curve at the distance d to the left of one piece."""
    if d == 0:
        return edge
    (a, u), (b, v) = so.ends_of(edge)
    curve = BRepAdaptor_Curve(edge)
    kind = str(curve.GetType())
    if kind.endswith('Line'):
        return so.line(so.beside(a, u, d), so.beside(b, v, d))
    if kind.endswith('Circle'):
        m, w = so.gp_Pnt(), so.gp_Vec()
        curve.D1((curve.FirstParameter() + curve.LastParameter()) / 2, m, w)
        way = (w.X() / w.Magnitude(), w.Y() / w.Magnitude())
        return arc_through(so.beside(a, u, d), so.beside((m.X(), m.Y()), way, d), so.beside(b, v, d))
    plain = so.Geom_TrimmedCurve(so.BRep_Tool.Curve_s(edge, 0.0, 0.0), curve.FirstParameter(),
                                 curve.LastParameter())
    moved = BRepBuilderAPI_MakeEdge(so.Geom_OffsetCurve(plain, -d, so.gp_Dir(0, 0, 1))).Edge()
    return so.through([BRepAdaptor_Curve(moved)])


def cap(at, out, one, two, ends):
    """The edges from `one` to `two` across an end at `at`, where the walk goes out in the direction `out`."""
    half, middle = math.dist(one, two) / 2, [(one[0] + two[0]) / 2, (one[1] + two[1]) / 2]
    if ends == 'round':
        return [arc_through(one, (middle[0] + out[0] * half, middle[1] + out[1] * half), two)]
    if ends == 'square':
        far = [(q[0] + out[0] * half, q[1] + out[1] * half) for q in (one, two)]
        return [so.line(one, far[0]), so.line(*far), so.line(far[1], two)]
    return [so.line(one, two)]


def band(p):
    """For a path that goes on smoothly: one wire from the two curves beside it and the two ends."""
    wl, wr = sides(p.path, p.towards, p.widths)
    old = so.pieces(p.path, closed=False)
    (a, u), _ = so.ends_of(old[0])
    _, (b, v) = so.ends_of(old[-1])
    found = [offset_edge(e, wl) for e in old]
    found += cap(b, v, so.beside(b, v, wl), so.beside(b, v, -wr), p.ends)
    found += [offset_edge(e, -wr) for e in reversed(old)]
    found += cap(a, (-u[0], -u[1]), so.beside(a, u, -wr), so.beside(a, u, wl), p.ends)
    return converted(p.path, so.raised(so.face(so.wire(found))))


def sectors(p, widths):
    """Round fillings as sectors: a whole disc would stick out where the other side is narrower."""
    old = so.pieces(p.path, closed=False)
    found = []
    for one, two in zip(old, old[1:]):
        (_, (at, u)), ((_, v), _) = so.ends_of(one), so.ends_of(two)
        for d in widths:
            if d and so.turn(u, v) * d < -1e-9:
                a, b = so.beside(at, u, d), so.beside(at, v, d)
                x, y = a[0] + b[0] - 2 * at[0], a[1] + b[1] - 2 * at[1]
                middle = (at[0] + abs(d) * x / math.hypot(x, y), at[1] + abs(d) * y / math.hypot(x, y))
                found.append(so.face(so.wire([so.line(at, a), arc_through(a, middle, b), so.line(b, at)])))
    return found


def pieced(p):
    """For lines and arcs: strips beside the pieces, fillings in the corners, and the ends, all joined."""
    wl, wr = sides(p.path, p.towards, p.widths)
    old = so.pieces(p.path, closed=False)
    widths = [d for d in (wl, -wr) if d]
    if p.corners == 'round':
        found = [so.strip(e, d) for e in old for d in widths] + sectors(p, widths)
    else:
        found = so.swept(p.path, widths, p.corners, closed=False)
    if p.ends != 'flat':
        (a, u), _ = so.ends_of(old[0])
        _, (b, v) = so.ends_of(old[-1])
        for at, way, out in ((a, u, (-u[0], -u[1])), (b, v, v)):
            one, two = so.beside(at, way, wl), so.beside(at, way, -wr)
            found.append(so.face(so.wire(cap(at, out, one, two, p.ends) + [so.line(two, one)])))
    return join(*[so.raised(f) for f in found])


def grown_path(p):
    """OpenCascade's own offset of an open wire: round corners and round ends, equal widths only."""
    assert p.widths[0] == p.widths[1] and p.ends == 'round'
    new = so.moved_wires(so.wire(so.pieces(p.path, closed=False)), p.widths[0], GeomAbs_Arc)
    if is_curved(p.path):
        new = [so.whole(w) for w in new]
    return converted(p.path, compound([so.raised(f) for f in so.filled(new)]))


def ring(p):
    """An arc whose round ends run into each other: the ring between the two arcs beside it, and two whole discs."""
    old, = so.pieces(p.path, closed=False)
    d = p.widths[0]
    (a, u), (b, v) = so.ends_of(old)
    sector = so.wire([offset_edge(old, d), so.line(so.beside(b, v, d), so.beside(b, v, -d)), offset_edge(old, -d),
                      so.line(so.beside(a, u, -d), so.beside(a, u, d))])
    return join(so.raised(so.face(sector)), *[so.raised(disc(d, (*at, 0))) for at in (a, b)])


def arch(p):
    """A short arch with a band wider than its bends: below, the circles around the two ends meet and hide the curve
    beside it, so that one wire of the upper curve and two arcs is the whole border."""
    old, = so.pieces(p.path, closed=False)
    d = p.widths[0]
    (a, u), (b, v) = so.ends_of(old)
    low = ((a[0] + b[0]) / 2, -sqrt(d ** 2 - math.dist(a, b) ** 2 / 4))

    def around(centre, one, two):
        x, y = (one[0] + two[0]) / 2 - centre[0], (one[1] + two[1]) / 2 - centre[1]
        size = math.hypot(x, y)
        return arc_through(one, (centre[0] + d * x / size, centre[1] + d * y / size), two)
    found = [offset_edge(old, d), around(b, so.beside(b, v, d), low), around(a, low, so.beside(a, u, d))]
    return converted(p.path, so.raised(so.face(so.wire(found))))


def arch_formula(p):
    """The strip above the arch, a sector at each end, and what lies between the arch, its ends and the low corner."""
    d, length = p.widths[0], length_and_turn(p.path)[0]
    low = sqrt(d ** 2 - 9)
    sector = d ** 2 / 2 * (2 * pi - math.atan2(low, 3) - 3 * pi / 4)
    return {'volume': HEIGHT * (length * d + d ** 2 * pi / 4 + 2 * sector + 3 * low + 6), 'bodies': 1}


def is_inside(rows, point):
    at = [s[0] for s in sample(rows, True)]
    found = False
    for a, b in zip(at, at[1:] + at[:1]):
        if (a[1] > point[1]) != (b[1] > point[1]):
            found ^= point[0] < a[0] + (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1])
    return found


def outer_inner(p):
    """The widths outside and inside of a closed outline."""
    one, two = p.widths
    return (two, one) if is_inside(p.path, p.towards) else (one, two)


def framed(p):
    """The area between the offsets of a closed outline to both sides."""
    out, inward = outer_inner(p)
    old = so.wire(so.pieces(p.path))
    join_type = {'sharp': so.GeomAbs_Intersection, 'round': GeomAbs_Arc}[p.corners]
    outer = so.moved_wires(old, out, join_type) if out else [old]
    inner = so.moved_wires(old, -inward, join_type) if inward else [old]
    if is_curved(p.path):
        outer, inner = [so.whole(w) for w in outer], [so.whole(w) for w in inner]
    return converted(p.path, compound([so.raised(f) for f in so.filled(outer + inner)]))


# The second way, with OpenSCAD. A path of smooth pieces gives one polygon, lines alone give strips and fillings, and
# round ends of equal width are circles along the path.

SCAD = so.SCAD.split('function points')[0] + '''
function unit(v) = v / norm(v);
function side(v) = [-v[1], v[0]];
function pos(r, b, t) = let (a = [r[1], r[2]])
    r[0] == 0 ? at(a, b, t) : r[0] == 1 ? arc(a, b, r[3], t) : bezier(a, [r[3], r[4]], [r[5], r[6]], b, t);
function way(r, b, t) = let (a = [r[1], r[2]], h = (b - a) / 2)
    r[0] == 0 ? unit(b - a) :
    r[0] == 1 ? let (s = (1 - r[3] * r[3]) / (2 * r[3]), c = (a + b) / 2 + s * [-h[1], h[0]])
        unit(side(pos(r, b, t) - c)) * sign(r[3]) :
    let (c = [r[3], r[4]], d = [r[5], r[6]])
        unit(3 * (1 - t) * (1 - t) * (c - a) + 6 * (1 - t) * t * (d - c) + 3 * t * t * (b - d));
n = len(path) - 1;
function steps(r) = r[0] == 0 ? 1 : $fn / 2;
S = [for (i = [0 : n - 1]) let (r = path[i], b = [path[i + 1][1], path[i + 1][2]], m = steps(r))
    for (j = [0 : m]) if (j < m || i == n - 1) [pos(r, b, j / m), way(r, b, j / m)]];
h = (wl + wr) / 2;
M = $fn / 2;
// From p to q across an end where the walk goes out in the direction out; both ends turn clockwise.
function cap(p, q, out) = let (c = (p + q) / 2, v = p - c, w = atan2(v[1], v[0]))
    ends == "round" ? [for (k = [0 : M]) c + h * [cos(w - 180 * k / M), sin(w - 180 * k / M)]] :
    ends == "square" ? [p, p + h * out, q + h * out, q] : [p, q];
function turn(u, v) = atan2(u[0] * v[1] - u[1] * v[0], u * v);
q = [for (r = path) [r[1], r[2]]];
'''

SMOOTH = '''
L = [for (s = S) s[0] + wl * side(s[1])];
R = [for (s = S) s[0] - wr * side(s[1])];
e = len(S) - 1;
linear_extrude(10) polygon(concat(L, cap(L[e], R[e], S[e][1]), [for (i = [e : -1 : 0]) R[i]],
                                 cap(R[0], L[0], -S[0][1])));
'''

LINES = '''
linear_extrude(10) {
for (i = [0 : n - 1]) let (a = q[i], b = q[i + 1], l = side(unit(b - a)))
    polygon([a + wl * l, b + wl * l, b - wr * l, a - wr * l]);
if (n > 1) for (i = [1 : n - 1]) for (s = [1, -1]) let (p = q[i], u = unit(p - q[i - 1]), v = unit(q[i + 1] - p),
        d = s > 0 ? wl : wr, t = turn(u, v))
    if (d > 0 && t * s < 0) let (a = p + s * d * side(u), b = p + s * d * side(v), w = atan2(a[1] - p[1], a[0] - p[0]),
            far = d * tan(abs(t) / (corners == "cut" ? 4 : 2)))
        polygon(corners == "round" ? concat([p], [for (k = [0 : M]) p + d * [cos(w + t * k / M), sin(w + t * k / M)]]) :
                corners == "cut" ? [p, a, a + far * u, b - far * v, b] : [p, a, a + far * u, b]);
if (ends != "flat") {
    l0 = side(unit(q[1] - q[0]));
    l1 = side(unit(q[n] - q[n - 1]));
    polygon(cap(q[n] + wl * l1, q[n] - wr * l1, unit(q[n] - q[n - 1])));
    polygon(cap(q[0] - wr * l0, q[0] + wl * l0, unit(q[0] - q[1])));
}
}
'''

ROUND = '''
linear_extrude(10) for (i = [0 : len(S) - 2]) hull() {
    translate(S[i][0]) circle(d);
    translate(S[i + 1][0]) circle(d);
}
'''


def with_widths(path, towards, widths, text):
    wl, wr = sides(path, towards, widths)
    return 'wl = %r; wr = %r;' % (float(wl), float(wr)) + SCAD + text


def round_scad(widths):
    return 'wl = 0; wr = 0; ends = "round"; d = %r;' % float(widths[0]) + SCAD + ROUND


def rounded_frame(p_out, p_in, kind):
    grow = {'sharp': 'delta', 'round': 'r'}[kind]
    outer = 'offset(%s = %r) polygon(points(path));' % (grow, float(p_out)) if p_out else 'polygon(points(path));'
    inner = 'offset(%s = %r) polygon(points(path));' % (grow, -float(p_in)) if p_in else 'polygon(points(path));'
    return so.scad('difference() { %s %s }' % (outer, inner))


# Lengths and turns of one curve, for the formulas: the area of a band beside a smooth run is its length times the whole
# width, less half the turn of the walk times the difference of the squares, and the two ends.

def length_and_turn(rows):
    import numpy as np
    knots, weights = np.polynomial.legendre.leggauss(100)
    length = turn = 0.0
    for row, following in zip(rows, rows[1:]):
        q = [row[1:3], row[3:5], row[5:7], following[1:3]] if row[0] == 2 else None
        for t, w in zip((knots + 1) / 2, weights / 2):
            if row[0] == 2:
                v = [sum(3 * n * t ** i * (1 - t) ** (2 - i) * (q[i + 1][d] - q[i][d])
                         for i, n in enumerate((1, 2, 1))) for d in (0, 1)]
                a = [sum(6 * (1, 1)[i] * t ** i * (1 - t) ** (1 - i) * (q[i + 2][d] - 2 * q[i + 1][d] + q[i][d])
                         for i in (0, 1)) for d in (0, 1)]
                length += w * math.hypot(*v)
                turn += w * (v[0] * a[1] - v[1] * a[0]) / (v[0] ** 2 + v[1] ** 2)
            elif row[0] == 0:
                length += w * math.dist(row[1:3], following[1:3])
            else:
                angle = 4 * math.atan(row[3])
                radius = math.dist(row[1:3], following[1:3]) / 2 / abs(math.sin(angle / 2))
                length += w * radius * abs(angle)
                turn += w * angle
    return length, turn


def band_formula(p):
    wl, wr = sides(p.path, p.towards, p.widths)
    length, turn = length_and_turn(p.path)
    half = (wl + wr) / 2
    ends = {'flat': 0, 'round': pi * half ** 2, 'square': 4 * half ** 2}[p.ends]
    return {'volume': HEIGHT * (length * (wl + wr) - turn * (wl ** 2 - wr ** 2) / 2 + ends), 'bodies': 1}


def area(value, **more):
    return lambda p: {'volume': HEIGHT * value, **more}


def open_case(name, why, path, widths, towards, ends='flat', corners='sharp', *, occt, scad, **more):
    given = dict(path=path, closed=0, widths=widths, towards=towards, corners=corners, ends=ends)
    if scad == 'smooth':
        scad = with_widths(path, towards, widths, 'ends = "%s";' % ends + SMOOTH)
    elif scad == 'lines':
        scad = with_widths(path, towards, widths, 'ends = "%s"; corners = "%s";' % (ends, corners) + LINES)
    elif scad == 'round':
        scad = round_scad(widths)
    return Case(name, why, given, occt=occt, scad=scad, **more)


def closed_case(name, why, path, widths, towards, corners, **more):
    given = dict(path=path, closed=1, widths=widths, towards=towards, corners=corners, ends='flat')
    one, two = widths
    out, inward = (two, one) if is_inside(path, towards) else (one, two)
    return Case(name, why, given, occt=framed, scad=rounded_frame(out, inward, corners), **more)


def refusing(make):
    try:
        return make()
    except Exception as error:      # every failure of OpenCascade is a refusal here
        raise Refused(str(error)) from None


def nothing_wide(p):
    return refusing(lambda: box([40, p.widths[0] + p.widths[1], HEIGHT]))


def negative(p):
    return refusing(lambda: disc(p.widths[1]))


L = so.lines
LINE = L((0, 0), (40, 0))
ELL = L((0, 0), (30, 0), (30, 20))
ZIGZAG = L((0, 0), (20, 0), (30, 17), (55, 17))
# A quarter of a circle of radius 20 to the left, and a half one.
QUARTER = [[1, 20, 0, math.tan(pi / 8)], [0, 0, 20]]
TOPHALF = [[1, 30, 0, 1.0], [0, -30, 0]]
# A line that goes smoothly into an arc.
SWAN = [[0, 0, 0], [1, 25, 0, math.tan(pi / 8)], [0, 40, 15]]
BEND = [[2, 0, 0, 20, 30, 45, 25], [0, 60, 0]]
ESS = [[2, 0, 0, 30, 0, 20, 35], [0, 50, 35]]
# A circle of radius 20 without a gap of 40 degrees.
C_RUN = [[1, 20 * math.cos(pi / 9), 20 * math.sin(pi / 9), math.tan(pi * 320 / 720)],
         [0, 20 * math.cos(pi / 9), -20 * math.sin(pi / 9)]]
HAIRPIN = L((0, 0), (30, 0), (30, 4), (0, 4))
SHORT = [[2, 0, 0, 2, 2, 4, 2], [0, 6, 0]]
FAR = L((9000, -7000), (9040, -7000), (9040, -6980))
RECTANGLE = so.RECTANGLE

CASES = [
    # Lines
    open_case('line_flat', 'The simplest one: a rectangle.', LINE, [5, 5], [10, 30], occt=pieced, scad='lines',
              formula=area(400, faces=6, bodies=1)),
    open_case('line_round', 'A slot.', LINE, [4, 4], [10, 30], 'round', 'round', occt=band, scad='round',
              formula=area(320 + 16 * pi, bodies=1, faces=6)),
    open_case('line_square', 'Square ends go on for half the width.', LINE, [4, 4], [10, 30], 'square', occt=pieced,
              scad='lines', formula=area(48 * 8, faces=6)),
    open_case('slope_one_side_square', 'One width is 0, and the point for the side lies to the right of the walk.',
              L((0, 0), (32, 24)), [10, 0], [40, 0], 'square', occt=pieced, scad='lines',
              formula=area(50 * 10, faces=6)),
    open_case('line_sides_differ_round', 'With other widths the middle of the round end lies beside the line.', LINE,
              [6, 2], [10, 30], 'round', 'round', occt=pieced, scad='lines', formula=area(320 + 16 * pi, faces=6)),
    open_case('ell_flat', 'Two lines with a sharp corner.', ELL, [3, 3], [10, 10], occt=pieced, scad='lines',
              formula=area(300, faces=8, bodies=1)),
    open_case('ell_round', 'Round corner outside and round ends.', ELL, [3, 3], [10, 10], 'round', 'round',
              occt=grown_path, scad='round', formula=area(300 - 9 + 9 * pi / 4 + 9 * pi, bodies=1)),
    open_case('ell_cut_square', 'Cut corner and square ends, with a wider inner side.', ELL, [4, 2], [10, 10], 'square',
              'cut', occt=pieced, scad='lines',
              # Strips of 50 x 6 less the 4 x 4 on which they lie on each other, the outer filling, two ends of 6 x 3.
              formula=area(50 * 6 - 16 + 4 - (2 - 2 * (sqrt(2) - 1)) ** 2 / 2 + 36, bodies=1)),
    open_case('zigzag_round_corners', 'Corners to both sides, round, with flat ends.', ZIGZAG, [3, 1], [5, 10], 'flat',
              'round', occt=pieced, scad='lines', fn=(96, 192, 384)),
    open_case('ell_one_side', 'One width is 0: the outline runs along the curves themselves.', ELL, [5, 0], [10, 10],
              occt=pieced, scad='lines', formula=area(25 * 5 + 15 * 5 + 25, faces=8)),
    # Arcs
    open_case('arc_flat_differ', 'An arc with widths that differ.', QUARTER, [5, 2], [0, 0], occt=band, scad='smooth',
              formula=band_formula),
    open_case('arc_round', 'A bent slot.', TOPHALF, [4, 4], [0, 0], 'round', 'round', occt=grown_path, scad='round',
              formula=band_formula),
    open_case('arc_differ_round_ends', 'Round ends on an arc with widths that differ.', QUARTER, [2, 6], [0, 0],
              'round', 'round', occt=band, scad='smooth', formula=band_formula),
    open_case('smooth_line_arc_square', 'A line goes smoothly into an arc; the square end of the arc goes on straight.',
              SWAN, [4, 3], [10, 15], 'square', occt=band, scad='smooth', formula=band_formula),
    # Curves
    open_case('bezier_flat', 'A curve of Bezier with flat ends.', BEND, [3, 3], [30, 0], occt=band, scad='smooth',
              formula=band_formula, fn=(96, 192, 384)),
    open_case('bezier_round', 'A curve of Bezier as a slot.', BEND, [3, 3], [30, 0], 'round', 'round', occt=grown_path,
              scad='round', formula=band_formula, fn=(96, 192, 384)),
    open_case('ess_differ', 'An S bends to both sides, and the widths differ.', ESS, [4, 2], [0, 20], occt=band,
              scad='smooth', formula=band_formula, fn=(96, 192, 384)),
    open_case('ess_square', 'Square ends on an S.', ESS, [2, 2], [0, 20], 'square', occt=band, scad='smooth',
              formula=band_formula, fn=(96, 192, 384)),
    # Runs whose outline meets itself
    open_case('ring_c', 'The round ends of a C run into each other and leave a hole.', C_RUN, [8, 8], [0, 0], 'round',
              'round', occt=ring, scad='round', fn=(96, 192, 384)),
    open_case('hairpin', 'The arms of a hairpin are nearer than the width: they merge.', HAIRPIN, [3, 3], [10, 2],
              occt=pieced, scad='lines', formula=area(33 * 10, faces=6, bodies=1)),
    open_case('short_wide', 'A short curve with a band much wider than it bends.', SHORT, [5, 5], [3, -5], 'round',
              'round', occt=arch, scad='round', fn=(96, 192, 384), formula=arch_formula),
    # Sizes and places
    Case('tiny_width', 'A width of 0.01 mm on 1000 mm.',
         dict(path=L((0, 0), (1000, 0)), closed=0, widths=[0.005, 0.005], towards=[10, 30], corners='sharp',
              ends='flat'), occt=pieced, formula=area(10 * 1000 / 1000, faces=6, bodies=1),
         no_scad='it moves corners to a grid, which is too coarse for the moments of so thin a strip'),
    open_case('far_away', 'A place far from the origin, with whole numbers that OpenSCAD writes out exactly.', FAR,
              [3, 1], [9005, -6990], occt=pieced, scad='lines', formula=area(60 * 4 - 9 + 1, faces=8, bodies=1)),
    # Closed outlines: a frame
    closed_case('frame', 'A closed outline gets both of its sides.', RECTANGLE, [2, 3], [-10, 15], 'sharp',
                formula=area(44 * 34 - 34 * 24, faces=10, bodies=1)),
    closed_case('frame_round_inside', 'The point for the side lies inside, and the corners are round.', so.ANGLE,
                [3, 2], [10, 10], 'round', formula=lambda p: {'bodies': 1}),
    closed_case('frame_one_side', 'One width is 0: the frame ends at the outline itself.', RECTANGLE, [4, 0], [-10, 15],
                'sharp', formula=area(48 * 38 - 1200, faces=10)),
    closed_case('frame_filled', 'The inside is used up: only the outer border is left.', RECTANGLE, [2, 16], [-10, 15],
                'sharp', formula=area(44 * 34, faces=6, bodies=1)),
    closed_case('frame_two_holes', 'The inside falls apart into two holes.', so.ROOMS, [1, 3], [-10, 10], 'sharp',
                formula=lambda p: {'bodies': 1}),
    # Wrong input
    Case('no_width', 'Both widths 0 give no outline.',
         dict(path=LINE, closed=0, widths=[0, 0], towards=[10, 30], corners='sharp', ends='flat'),
         occt=nothing_wide, refused=True),
    Case('negative_width', 'A width below 0 is no width.',
         dict(path=LINE, closed=0, widths=[5, -2], towards=[10, 30], corners='sharp', ends='round'),
         occt=negative, refused=True),
    Case('apart', 'Curves that do not hang together have no outline.',
         dict(path=[[3, 0, 0, 20, 0], [3, 20, 5, 20, 20]], closed=0, widths=[2, 2], towards=[10, 10],
              corners='sharp', ends='flat'), 
         occt=lambda p: so.wire([so.line(r[1:3], r[3:5]) for r in p.path]), refused=True),
]
