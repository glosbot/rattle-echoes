# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Patterns along a path: copies spread over a curve or a chain of edges, turning with it or keeping their direction.

A path is a list of pieces, each a list of numbers beginning with its kind: 0 a line [x0 y0 z0 x1 y1 z1], 2 an arc
[centre(3), normal(3), x(3), radius, from, to] with angles in degrees, 3 an ellipse in a plane z = const [centre(3),
major, minor, from, to], 4 a cubic spline [n, n + 4 knots, n points of 3].

The judges find the places independently. OpenCascade builds the curves and measures along them with
GCPnts_AbscissaPoint; the turn of a copy is the product of the shortest turns between the tangents of many places,
which is the rule of the rotation minimising frame (the copy never turns around the path itself, and in a corner it has
the direction of the piece that begins there). OpenSCAD does not know curves: it gets its own formulas for lines and
arcs, Simpson's rule and bisection for the length of ellipses and splines, and the same product of turns.
"""
from math import cos, hypot, pi, radians, sin, sqrt
from types import SimpleNamespace

import numpy as np

from judge import Case
from occt import box, compound, join, moved, placed
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.Geom import Geom_BSplineCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt, gp_Trsf, gp_Vec

SAME = 1e-6


def pnt(v):
    return gp_Pnt(*map(float, v))


class Piece:
    """One curve of the path, walked forwards or backwards."""

    def __init__(self, row):
        kind, d = int(row[0]), row[1:]
        self.space_curve = False
        if kind == 0:
            a, b = np.array(d[0:3], float), np.array(d[3:6], float)
            edge = BRepBuilderAPI_MakeEdge(pnt(a), pnt(b)).Edge()
        elif kind == 2:
            c, n, x, r, a0, a1 = d[0:3], d[3:6], d[6:9], d[9], radians(d[10]), radians(d[11])
            circle = gp_Circ(gp_Ax2(pnt(c), gp_Dir(*map(float, n)), gp_Dir(*map(float, x))), float(r))
            edge = BRepBuilderAPI_MakeEdge(circle, min(a0, a1), max(a0, a1)).Edge()
        elif kind == 3:
            c, major, minor, a0, a1 = d[0:3], d[3], d[4], radians(d[5]), radians(d[6])
            oval = gp_Elips(gp_Ax2(pnt(c), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), float(major), float(minor))
            edge = BRepBuilderAPI_MakeEdge(oval, min(a0, a1), max(a0, a1)).Edge()
        else:
            n = int(d[0])
            knots, points = d[1:n + 5], d[n + 5:]
            poles = TColgp_Array1OfPnt(1, n)
            for i in range(n):
                poles.SetValue(i + 1, pnt(points[3 * i:3 * i + 3]))
            values = sorted(set(knots))
            reals, counts = TColStd_Array1OfReal(1, len(values)), TColStd_Array1OfInteger(1, len(values))
            for i, v in enumerate(values):
                reals.SetValue(i + 1, float(v))
                counts.SetValue(i + 1, knots.count(v))
            edge = BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(poles, reals, counts, 3)).Edge()
            zs = points[2::3]
            self.space_curve = max(zs) - min(zs) > 0
        self.curve = BRepAdaptor_Curve(edge)
        lo, hi = self.curve.FirstParameter(), self.curve.LastParameter()
        # The circle and the ellipse are walked from `from` to `to`, also when `to` is smaller.
        backwards = kind in (2, 3) and d[-1] < d[-2]
        self.lo, self.hi, self.forward = lo, hi, not backwards
        self.length = GCPnts_AbscissaPoint.Length_s(self.curve, lo, hi, 1e-12)

    def parameter(self, s):
        if s <= 0:
            return self.lo if self.forward else self.hi
        if s >= self.length:
            return self.hi if self.forward else self.lo
        if self.forward:
            return GCPnts_AbscissaPoint(1e-12, self.curve, s, self.lo).Parameter()
        return GCPnts_AbscissaPoint(1e-12, self.curve, -s, self.hi).Parameter()

    def at(self, t):
        p, v = gp_Pnt(), gp_Vec()
        self.curve.D1(t, p, v)
        way = np.array([v.X(), v.Y(), v.Z()])
        way /= np.linalg.norm(way)
        return np.array([p.X(), p.Y(), p.Z()]), way if self.forward else -way

    def place(self, s):
        return self.at(self.parameter(s))

    def reverse(self):
        self.forward = not self.forward

    def ends(self):
        return self.place(0)[0], self.place(self.length)[0]


def chain(rows):
    """The pieces in the order and direction of the walk: the path begins at the free end of the first one."""
    pieces = [Piece(r) for r in rows]
    flips = [False] * len(pieces)
    if len(pieces) > 1:
        first, second = pieces[0].ends(), pieces[1].ends()

        def away(p):
            return min(np.linalg.norm(second[0] - p), np.linalg.norm(second[1] - p))
        if away(first[0]) + SAME < away(first[1]):
            pieces[0].reverse()
            flips[0] = True
    for i in range(1, len(pieces)):
        end = pieces[i - 1].ends()[1]
        if np.linalg.norm(end - pieces[i].ends()[0]) > 1e-5:
            assert np.linalg.norm(end - pieces[i].ends()[1]) <= 1e-5, 'the pieces of the case do not meet'
            pieces[i].reverse()
            flips[i] = True
    return pieces


def turn_between(a, b):
    """The shortest turn from one direction to another."""
    w, c = np.cross(a, b), float(a @ b)
    k = np.array([[0, -w[2], w[1]], [w[2], 0, -w[0]], [-w[1], w[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


class Path:
    def __init__(self, rows):
        self.pieces = chain(rows)
        self.marks = [0.0]
        for q in self.pieces:
            self.marks.append(self.marks[-1] + q.length)
        self.length = self.marks[-1]
        ends = self.pieces[0].ends()[0], self.pieces[-1].ends()[1]
        self.closed = float(np.linalg.norm(ends[0] - ends[1])) <= 1e-5

    def steps(self, piece):
        return 20000 if piece.space_curve else 200

    def locate(self, s):
        """The piece and the length on it; in a corner the piece that begins there."""
        i = 0
        while i < len(self.pieces) - 1 and s >= self.marks[i + 1] - SAME:
            i += 1
        return i, min(max(s - self.marks[i], 0.0), self.pieces[i].length)

    def point(self, s):
        if self.closed:
            s -= self.length * np.floor((s + SAME) / self.length)
        i, rest = self.locate(s)
        return self.pieces[i].place(rest)

    def walk(self, s):
        """The turn from the start of the path to the length `s` of the first round."""
        last, rest = self.locate(s)
        turn, here = np.eye(3), self.pieces[0].place(0)[1]
        for i in range(last + 1):
            piece = self.pieces[i]
            end = rest if i == last else piece.length
            t0, t1 = piece.parameter(0), piece.parameter(end)
            count = max(2, int(self.steps(piece) * end / piece.length)) if end > 0 else 1
            for k in range(count + 1):
                way = piece.at(t0 + (t1 - t0) * k / count)[1]
                turn, here = turn_between(here, way) @ turn, way
        return turn

    def turned(self, s):
        rounds = 0
        if self.closed:
            rounds = int(np.floor((s + SAME) / self.length))
            s -= self.length * rounds
        first = self.walk(s)
        if not rounds:
            return first
        # A whole round with the corner where the path closes, seen from the start.
        whole = self.walk(self.length - 2 * SAME)
        last = self.pieces[-1]
        whole = turn_between(last.place(last.length)[1], self.pieces[0].place(0)[1]) @ whole
        if rounds < 0:
            whole = whole.T
        for _ in range(abs(rounds)):
            first = first @ whole
        return first


def lengths(p, path):
    """Where the copies are on the path, in the order of their numbers, and which one is the original."""
    n, gaps = p.count, max(p.count, 2) - 1
    before = (n - 1) // 2 if p.symmetric else 0
    if p.mode == 'step':
        step = p.value
    elif p.mode == 'total':
        step = p.value / gaps
    elif path.closed:
        step = path.length / n
    else:
        step = (path.length - p.start) / gaps
    return [p.start + step * k for k in range(-before, n - before)], before


def places(p):
    path = Path(p.pieces)
    spots, own = lengths(p, path)
    assert path.closed or all(-SAME <= s <= path.length + SAME for s in spots), 'the case leaves the path'
    assert not path.closed or max(spots) - min(spots) < path.length - SAME, 'the case goes around more than once'
    origin = path.point(p.start)[0]
    base = path.turned(p.start) if p.turns else None
    found = []
    for k, s in enumerate(spots):
        if k == own:
            found.append((np.eye(3), np.zeros(3)))
            continue
        point = path.point(s)[0]
        turn = path.turned(s) @ base.T if p.turns else np.eye(3)
        found.append((turn, point - turn @ origin))
    return found


def made(p):
    """The original: an L of two boxes with a small box on top, each [x, y, z, sx, sy, sz], moved to `at`."""
    return moved(join(*[moved(box(b[3:]), b[:3]) for b in p.parts]), p.at)


def affine(turn, shift):
    change = gp_Trsf()
    values = [[float(turn[i][j]) for j in range(3)] + [float(shift[i])] for i in range(3)]
    change.SetValues(*values[0], *values[1], *values[2])
    return change


def whole(p):
    one = made(p)
    shapes = [placed(one, affine(r, t)) for r, t in places(p)]
    return compound(shapes) if p.apart or len(shapes) == 1 else join(*shapes)


# OpenSCAD: the same from its own formulas. Lengths s run along the path.

SCAD = '''
module body() translate(at) for (b = parts) translate([b[0], b[1], b[2]]) cube([b[3], b[4], b[5]]);
function v3(q, i) = [q[i], q[i + 1], q[i + 2]];
function unit(v) = v / norm(v);
function lerp(a, b, f) = a + (b - a) * f;
// The knots of a spline and the value of its basis function.
function knots(q) = [for (i = [2 : q[1] + 5]) q[i]];
function ctrl(q, i) = v3(q, q[1] + 6 + 3 * i);
function basis(k, i, d, u) = d == 0 ? (k[i] <= u && u < k[i + 1] ? 1 : 0) :
    (k[i + d] > k[i] ? (u - k[i]) / (k[i + d] - k[i]) * basis(k, i, d - 1, u) : 0)
    + (k[i + d + 1] > k[i + 1] ? (k[i + d + 1] - u) / (k[i + d + 1] - k[i + 1]) * basis(k, i + 1, d - 1, u) : 0);
function top(k) = k[len(k) - 1];
function bound(k, u) = min(u, top(k) - 1e-9);
function total(list, i = 0, sum = [0, 0, 0]) = i >= len(list) ? sum : total(list, i + 1, sum + list[i]);
function spline_point(q, u) = let(k = knots(q), w = bound(k, u))
    total([for (i = [0 : q[1] - 1]) ctrl(q, i) * basis(k, i, 3, w)]);
function spline_slope(q, u) = let(k = knots(q), w = bound(k, u))
    total([for (i = [0 : q[1] - 2]) (ctrl(q, i + 1) - ctrl(q, i)) * 3 / (k[i + 4] - k[i + 1])
        * basis(k, i + 1, 2, w)]);
// A curve has a parameter from `first` to `last` in the direction of the walk.
function first(q) = q[0] == 0 ? 0 : q[0] == 2 ? q[11] : q[0] == 3 ? q[6] : knots(q)[0];
function last(q) = q[0] == 0 ? 1 : q[0] == 2 ? q[12] : q[0] == 3 ? q[7] : top(knots(q));
function point(q, u) =
    q[0] == 0 ? lerp(v3(q, 1), v3(q, 4), u) :
    q[0] == 2 ? let(z = unit(v3(q, 4)), x = unit(v3(q, 7)), y = cross(z, x))
        v3(q, 1) + q[10] * (cos(u) * x + sin(u) * y) :
    q[0] == 3 ? v3(q, 1) + [q[4] * cos(u), q[5] * sin(u), 0] : spline_point(q, u);
// The derivative by the parameter; angles count in degrees.
function slope(q, u) =
    q[0] == 0 ? v3(q, 4) - v3(q, 1) :
    q[0] == 2 ? let(z = unit(v3(q, 4)), x = unit(v3(q, 7)), y = cross(z, x))
        q[10] * PI / 180 * (-sin(u) * x + cos(u) * y) :
    q[0] == 3 ? [-q[4] * sin(u), q[5] * cos(u), 0] * PI / 180 : spline_slope(q, u);
function sum(v, i = 0, acc = 0) = i >= len(v) ? acc : sum(v, i + 1, acc + v[i]);
function simpson(q, a, b, n) = let(h = (b - a) / n)
    abs(h / 3 * sum([for (i = [0 : n]) (i == 0 || i == n ? 1 : i % 2 == 1 ? 4 : 2) * norm(slope(q, a + h * i))]));
// The length of a piece from its beginning to the parameter u. A spline is summed knot by knot.
function run(q, u) = q[0] == 0 ? abs(u) * norm(v3(q, 4) - v3(q, 1)) :
    q[0] == 2 ? abs(u - q[11]) * PI / 180 * q[10] :
    q[0] == 3 ? simpson(q, q[6], u, 200) :
    let(k = knots(q)) sum([for (i = [3 : len(k) - 5]) if (u > k[i]) simpson(q, k[i], min(u, k[i + 1]), 40)]);
function full(q) = run(q, last(q));
function search(q, s, a, b, n) = n == 0 ? (a + b) / 2 :
    let(m = (a + b) / 2) run(q, m) < s ? search(q, s, m, b, n - 1) : search(q, s, a, m, n - 1);
function param(q, s) = q[0] == 0 ? s / full(q) : q[0] == 2 ? q[11] + sign(q[12] - q[11]) * s * 180 / PI / q[10] :
    search(q, s, first(q), last(q), 45);
// Which way the walk goes through a piece: `flip` turns a piece around.
function local(i, s) = flip[i] ? full(pieces[i]) - s : s;
function spot(i, s) = point(pieces[i], param(pieces[i], local(i, s)));
function reversed_arc(q) = (q[0] == 2 && q[12] < q[11]) || (q[0] == 3 && q[7] < q[6]);
function way(i, u) = let(t = unit(slope(pieces[i], u))) (flip[i] == 1) != reversed_arc(pieces[i]) ? -t : t;
sizes = [for (q = pieces) full(q)];
marks = [for (i = [0 : len(pieces)]) i == 0 ? 0 : sum([for (j = [0 : i - 1]) sizes[j]])];
whole_length = marks[len(pieces)];
function wrap(s) = closed ? s - whole_length * floor((s + 1e-6) / whole_length) : s;
function locate(s, i = 0) = i < len(pieces) - 1 && s >= marks[i + 1] - 1e-6 ? locate(s, i + 1) : i;
function on(s) = max(0, min(s - marks[locate(s)], sizes[locate(s)]));
function where(s) = let(w = wrap(s), i = locate(w)) spot(i, on(w));
// The turns.
function skew(w) = [[0, -w[2], w[1]], [w[2], 0, -w[0]], [-w[1], w[0], 0]];
function ident() = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
function between(a, b) = let(k = skew(cross(a, b))) ident() + k + k * k / (1 + a * b);
function steps(q) = q[0] == 4 && space ? 1500 : 16;
function tangents(i, s) = let(a = param(pieces[i], local(i, 0)), b = param(pieces[i], local(i, s)),
    n = steps(pieces[i])) [for (k = [0 : n]) way(i, a + (b - a) * k / n)];
function trail(s) = let(last_ = locate(s), rest = on(s))
    [for (i = [0 : last_]) each tangents(i, i == last_ ? rest : sizes[i])];
function chain_turn(t, i, acc) = i >= len(t) - 1 ? acc : chain_turn(t, i + 1, between(t[i], t[i + 1]) * acc);
function walk(s) = chain_turn(trail(s), 0, ident());
function start_way() = way(0, param(pieces[0], local(0, 0)));
function end_way() = let(n = len(pieces) - 1) way(n, param(pieces[n], local(n, sizes[n])));
function around() = between(end_way(), start_way()) * walk(whole_length - 2e-6);
function transpose(m) = [for (i = [0 : 2]) [for (j = [0 : 2]) m[j][i]]];
function turned(s) = let(w = wrap(s), rounds = closed ? round((s - w) / whole_length) : 0, f = walk(w))
    rounds == 0 ? f : rounds == 1 ? f * around() : f * transpose(around());
gaps = max(count, 2) - 1;
step = mode == "step" ? value : mode == "total" ? value / gaps : closed ? whole_length / count
    : (whole_length - start) / gaps;
before = symmetric ? floor((count - 1) / 2) : 0;
origin_ = where(start);
base = turns ? turned(start) : ident();
for (k = [0 : count - 1])
    if (k == before) body();
    else {
        s = start + step * (k - before);
        r = turns ? turned(s) * transpose(base) : ident();
        t = where(s) - r * origin_;
        multmatrix([[r[0][0], r[0][1], r[0][2], t[0]], [r[1][0], r[1][1], r[1][2], t[1]],
                    [r[2][0], r[2][1], r[2][2], t[2]]]) body();
    }
'''


def line(a, b):
    return [0, *a, *b] if len(a) == 3 else [0, *a, 0, *b, 0]


def arc(centre, radius, a0, a1, normal=(0, 0, 1), x=(1, 0, 0)):
    c = [*centre, 0] if len(centre) == 2 else list(centre)
    return [2, *c, *normal, *x, radius, a0, a1]


def oval(centre, major, minor, a0=0, a1=360):
    return [3, *centre, major, minor, a0, a1]


def spline(points, knots=(0, 0, 0, 0, 1, 1, 1, 1)):
    pts = [list(q) if len(q) == 3 else [*q, 0] for q in points]
    return [4, len(pts), *knots, *[v for q in pts for v in q]]


def parts_of(x=2.5, y=1.75, leg=0.75, height=0.5):
    """An L with legs `leg` wide and a small box on top, which tells left from right and up from down."""
    return [[-0.5, -0.5, 0, x, leg, height], [-0.5, leg - 0.5, 0, leg, y - leg, height],
            [0.75, -0.375, height, 0.5, 0.375, 0.375]]


PARTS = parts_of()


def case(name, why, pieces, count, mode='whole', value=0.0, start=0.0, symmetric=False, turns=True, apart=True,
         parts=None, at=None, **extra):
    given = dict(pieces=pieces, count=count, mode=mode, value=value, start=start, symmetric=int(symmetric),
                 turns=int(turns), apart=int(apart), parts=parts or PARTS, **extra)
    path = Path(pieces)
    ends = chain(pieces)
    # The original stands where the path is at `start`, unless the case says something else.
    given['at'] = [float(x) for x in (at if at is not None else path.point(start)[0])]
    given['flip'] = [int(q.forward != Piece(r).forward) for q, r in zip(ends, pieces)]
    given['closed'] = int(path.closed)
    # A path in space, for which OpenSCAD has to sum the turns of a spline finely.
    zs = [q.place(q.length * k / 8)[0][2] for q in ends for k in range(9)]
    given['space'] = int(max(zs) - min(zs) > 1e-9)

    def formula(p):
        n = p.count
        volume = sum(b[3] * b[4] * b[5] for b in p.parts)
        out = {'volume': volume * n}
        if p.apart:
            out['bodies'] = n
        return out
    return Case(name, why, given, occt=whole, scad=SCAD, formula=formula if apart else None)


# Paths

def straight(corners):
    return [line(corners[i], corners[(i + 1) % len(corners)]) for i in range(len(corners))]


def square_path(side=20):
    c = [(0, 0), (side, 0), (side, side), (0, side)]
    return [line(c[i], c[(i + 1) % 4]) for i in range(4)]


TANGENT = [line((0, 0), (10, 0)), arc((10, 6), 6, -90, 0), line((16, 6), (16, 16))]
ROUNDED = [line((4, 0), (26, 0)), arc((26, 4), 4, -90, 0), line((30, 4), (30, 14)), arc((26, 14), 4, 0, 90),
           line((26, 18), (4, 18)), arc((4, 14), 4, 90, 180), line((0, 14), (0, 4)), arc((4, 4), 4, 180, 270)]
BEND = spline([(0, 0), (8, 14), (18, -9), (27, 4.5)])
WAVE = spline([(0, 0), (8, 10), (16, -8), (24, 9), (32, -9), (40, 8), (48, 0)],
              knots=(0, 0, 0, 0, 1, 2, 3, 4, 4, 4, 4))
# A lines, an arc in the x-z plane, and a line along y: not in one plane.
CRANK = [line((0, 0, 0), (12, 0, 0)), arc((12, 0, 6), 6, -90, 0, normal=(0, -1, 0)), line((18, 0, 6), (18, 0, 16)),
         line((18, 0, 16), (18, 14, 16))]
CASES = [
    # a line
    case('line_whole', 'Copies spread over a whole line, the last one at its end.', [line((0, 0), (40, 0))], 6),
    case('line_slanted_total', 'A line in space: copies turn with a straight line by nothing.',
         [line((0, 0, 0), (20, 15, 30))], 5, 'total', 30.0),
    case('line_from_the_end', 'A negative step from the end of a line.', [line((0, 0), (40, 0))], 4, 'step', -9.0,
         start=40.0),
    case('line_symmetric', 'Copies both ways from the middle of a line, four of them: one more lies ahead.',
         [line((0, 0), (60, 20))], 4, 'step', 11.0, start=30.0, symmetric=True),
    case('line_original_elsewhere', 'The original stands away from the path; the copies keep that way.',
         [line((0, 0), (40, 10))], 5, 'total', 35.0, at=(0, 12, 3)),
    case('only_one', 'A pattern of one: just the original.', [line((0, 0), (10, 0))], 1, 'step', 5.0),

    # arcs and circles
    case('arc_quarter', 'A quarter of a circle, copies turned with it.', [arc((0, 0), 20, 0, 90)], 5),
    case('arc_clockwise', 'An arc that runs clockwise: the copies turn the other way.', [arc((0, 0), 20, 150, 10)],
         5),
    case('arc_level', 'Copies on an arc that keep their direction.', [arc((0, 0), 20, 0, 180)], 6, turns=False),
    case('arc_far', 'A small arc far from the origin.', [arc((5000, -3000), 30, 200, 320)], 4, 'total', 40.0),
    case('circle_whole', 'A full circle is shared evenly: no copy comes twice.', [arc((0, 0), 18, 0, 360)], 7),
    case('circle_symmetric', 'Both ways around the point where a circle is closed.', [arc((0, 0), 20, 0, 360)], 5,
         'step', 12.0, symmetric=True),
    case('circle_from_a_start', 'The original stands a third of the way around a circle and copies go on.',
         [arc((0, 0), 20, 0, 360)], 6, 'step', 17.0, start=40.0),

    # chains
    case('tangent_chain', 'Line, arc, line with no corner.', TANGENT, 6),
    case('tangent_chain_step', 'Steps on the chain, one of them on the arc.', TANGENT, 4, 'step', 9.0, start=2.0),
    case('corner_chain', 'Two lines that meet in a sharp corner of 70 degrees.',
         [line((0, 0), (20, 0)), line((20, 0), (26.84, 18.79))], 6),
    case('pieces_reversed', 'The same chain with pieces that run against the walk, the first one too.',
         [line((10, 0), (0, 0)), arc((10, 6), 6, 0, -90), line((16, 16), (16, 6))], 5),
    case('polyline', 'A zigzag of four lines, from a start in the middle and both ways.',
         [line((0, 0), (14, 8)), line((14, 8), (20, -6)), line((20, -6), (34, -2)), line((34, -2), (36, 14))], 5,
         'step', 8.0, start=28.0, symmetric=True),
    case('square_corners', 'Four copies on the corners of a square: each one has the way of the side that begins '
         'there.', square_path(), 4),
    case('square_symmetric', 'Both ways around the corner where a closed square begins.', square_path(), 3, 'step',
         7.0, symmetric=True),
    case('rounded_rectangle', 'A closed rounded rectangle shared evenly.', ROUNDED, 9),
    case('rounded_rectangle_level', 'The same with copies that keep their direction.', ROUNDED, 7, turns=False),
    case('rounded_rectangle_backwards', 'Backwards from a start on a closed path.', ROUNDED, 5, 'step', -13.0,
         start=50.0),

    # ellipse and splines
    case('ellipse_whole', 'An ellipse is shared by its length, not by its angle.', [oval((0, 0, 0), 24, 10)], 7),
    case('ellipse_part', 'A part of an ellipse with a step.', [oval((3, 4, 0), 20, 8, 20, 160)], 4, 'step', 10.0),
    case('spline_plane', 'A cubic with an inflexion: the turn goes back and forth.', [BEND], 6),
    case('spline_waves', 'A spline of four pieces.', [WAVE], 8),
    case('spline_backwards', 'A negative step from near the end of a spline, keeping the direction.', [WAVE], 4,
         'step', -12.0, start=48.0, turns=False),
    case('spline_in_chain', 'A line into a spline with a corner.', [line((-12, -3), (0, 0)), BEND], 6),

    # in space
    case('crank_in_space', 'Lines and an arc that do not lie in one plane, with corners that turn.', CRANK, 7),
    case('crank_level', 'The same with copies that keep their direction.', CRANK, 7, turns=False),
    case('arcs_in_two_planes', 'Two arcs in different planes, one behind the other.',
         [arc((0, 0, 0), 12, 0, 90), arc((0, 0, 0), 12, 0, 90, normal=(1, 0, 0), x=(0, 1, 0))], 6),
    case('spline_space', 'A twisted cubic: the copies follow it without turning around it.',
         [spline([(0, 0, 0), (15, 0, 0), (15, 15, 0), (15, 15, 20)])], 5),
    case('skew_loop', 'A closed loop of lines that do not lie in one plane, both ways around its closing corner.',
         [line((0, 0, 0), (20, 0, 0)), line((20, 0, 0), (20, 20, 8)), line((20, 20, 8), (0, 14, 16)),
          line((0, 14, 16), (0, 0, 0))], 5, 'step', 13.0, symmetric=True),

    # edges of a real body: the lines and arcs of the top face of a prism, and an edge that goes down
    case('edges_of_an_l', 'Three edges of the top of an L-shaped prism, taken from its topology.',
         [line((0, 0, 6), (30, 0, 6)), line((30, 0, 6), (30, 10, 6)), line((30, 10, 6), (12, 10, 6))], 6,
         border=straight([(0, 0), (30, 0), (30, 10), (12, 10), (12, 24), (0, 24)]), thick=6),
    case('edges_down_a_side', 'A bottom edge, an upright edge and a top edge of a prism: a path in space.',
         [line((0, 0, 0), (24, 0, 0)), line((24, 0, 0), (24, 0, 14)), line((24, 0, 14), (24, 16, 14))], 5,
         border=straight([(0, 0), (24, 0), (24, 16), (0, 16)]), thick=14),
    case('edges_with_a_round', 'A line, a quarter circle and a line from the top of a prism with a round corner.',
         [line((0, 0, 5), (16, 0, 5)), arc((16, 8, 5), 8, -90, 0), line((24, 8, 5), (24, 20, 5))], 6,
         border=[line((0, 0), (16, 0)), arc((16, 8), 8, -90, 0), line((24, 8), (24, 20)), line((24, 20), (0, 20)),
                 line((0, 20), (0, 0))], thick=5),

    # larger and limits
    case('many_on_a_wave', 'Thirty-two copies on a long spline.', [WAVE], 32,
         parts=[[-0.25, -0.25, 0, 1.0, 0.375, 0.25], [-0.25, 0.125, 0, 0.375, 0.375, 0.25],
                [0.25, -0.125, 0.25, 0.25, 0.25, 0.25]]),
    case('overlapping', 'Steps shorter than the body: the copies become one solid.', [line((0, 0), (30, 0))], 4,
         'step', 1.5, apart=False),
    case('touching', 'Copies on a line that touch in faces.', [line((0, 0), (30, 0))], 3, 'step', 2.5, apart=False),
]
