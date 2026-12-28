# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Texts along lines, arcs, ellipses, splines and chains of them, fitted to their length, mirrored, with lines beside them.

A letter stays stiff. The middle of its width lies on the path, as far along the curve as in a straight text, and it has
the direction that the path has there. The words hold no pairs and no ligatures: those are in `text_order.py`. OpenCascade measures the lengths of the curves itself (GCPnts_AbscissaPoint) and
gives the points, the directions and the curves beside them (Geom_OffsetCurve). OpenSCAD adds up 4000 chords of each
curve in its own language and looks up where a length is reached.
"""
import math

from judge import Case
from occt import extrude, join
from ops.text_faces import DEJAVU, SANS, UNITS
from ops.text_lines import ALL, Type, bands, codes, refusing, scad_font

# A row of a path begins with its kind: 0 a line (x y x y), 1 an arc (centre, radius, two angles), 2 an ellipse (centre,
# both radii, how far it is turned, two angles), 3 a cubic curve by its four points. Angles are in degrees.


class Track:
    def __init__(self, rows):
        from OCP.GCPnts import GCPnts_AbscissaPoint
        from OCP.Geom import Geom_BezierCurve, Geom_Circle, Geom_Ellipse, Geom_Line
        from OCP.GeomAdaptor import GeomAdaptor_Curve
        from OCP.TColgp import TColgp_Array1OfPnt
        from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
        self.pieces = []
        up = gp_Dir(0, 0, 1)
        for row in rows:
            kind, v = int(row[0]), [float(a) for a in row[1:]]
            if kind == 0:
                size = math.dist(v[:2], v[2:])
                curve = Geom_Line(gp_Pnt(v[0], v[1], 0), gp_Dir(v[2] - v[0], v[3] - v[1], 0))
                a, b = 0.0, size
            elif kind == 1:
                curve = Geom_Circle(gp_Ax2(gp_Pnt(v[0], v[1], 0), up), v[2])
                a, b = map(math.radians, v[3:])
            elif kind == 2:
                turn = math.radians(v[4])
                curve = Geom_Ellipse(gp_Ax2(gp_Pnt(v[0], v[1], 0), up, gp_Dir(math.cos(turn), math.sin(turn), 0)), v[2], v[3])
                a, b = map(math.radians, v[5:])
            else:
                points = TColgp_Array1OfPnt(1, 4)
                for i in range(4):
                    points.SetValue(i + 1, gp_Pnt(v[2 * i], v[2 * i + 1], 0))
                curve = Geom_BezierCurve(points)
                a, b = 0.0, 1.0
            seen = GeomAdaptor_Curve(curve)
            self.pieces.append((curve, seen, a, b, GCPnts_AbscissaPoint.Length_s(seen, min(a, b), max(a, b), 1e-10)))
        self.length = sum(p[4] for p in self.pieces)
        ends = [self.at(0.0)[0], self.at(self.length)[0]]
        self.closed = math.dist(*ends) < 1e-6

    def place(self, s):
        """The piece on which a length along the path ends, and the parameter there."""
        from OCP.GCPnts import GCPnts_AbscissaPoint
        for n, (curve, seen, a, b, size) in enumerate(self.pieces):
            if s <= size + 1e-9 or n + 1 == len(self.pieces):
                way = 1 if b > a else -1
                if abs(s) < 1e-12:
                    return n, a
                return n, GCPnts_AbscissaPoint(1e-10, seen, way * s, a).Parameter()
            s -= size

    def at(self, s):
        """Point and direction; beyond both ends the path runs straight on."""
        from OCP.gp import gp_Pnt, gp_Vec
        inside = min(max(s, 0.0), self.length) if hasattr(self, 'length') else s
        n, t = self.place(inside)
        curve, _, a, b, _ = self.pieces[n]
        p, v = gp_Pnt(), gp_Vec()
        curve.D1(t, p, v)
        size = v.Magnitude() * (1 if b > a else -1)
        d = (v.X() / size, v.Y() / size)
        return (p.X() + d[0] * (s - inside), p.Y() + d[1] * (s - inside)), d


def strip(track, start, end, low, high):
    """The face between two distances to the left of the path, with sharp corners where lines meet."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.Geom import Geom_Line, Geom_OffsetCurve
    from OCP.gp import gp_Dir, gp_Pnt
    left = lambda p, d, far: gp_Pnt(p[0] - d[1] * far, p[1] + d[0] * far, 0)
    stops, done = [start], 0.0
    for piece in track.pieces[:-1]:
        done += piece[4]
        if start < done < end:
            stops.append(done)
    stops.append(end)
    ends = []
    for s0, s1 in zip(stops, stops[1:]):
        n0, _ = track.place(min(max((s0 + s1) / 2, 0), track.length))
        before = sum(p[4] for p in track.pieces[:n0])
        curve, seen, a, b, size = track.pieces[n0]
        ends.append((n0, s0 - before, s1 - before))

    def direction(n, s):
        from OCP.GCPnts import GCPnts_AbscissaPoint
        from OCP.gp import gp_Vec
        curve, seen, a, b, size = track.pieces[n]
        way = 1 if b > a else -1
        t = a if s <= 1e-12 else b if s >= size - 1e-12 else GCPnts_AbscissaPoint(1e-10, seen, way * s, a).Parameter()
        p, v = gp_Pnt(), gp_Vec()
        curve.D1(t, p, v)
        m = v.Magnitude() * way
        return t, (p.X(), p.Y()), (v.X() / m, v.Y() / m)

    found = [(track.pieces[n][0], direction(n, a), direction(n, b)) for n, a, b in ends]
    sides = []
    for far in (low, high):
        corners = [left(found[0][1][1], found[0][1][2], far)]
        for (_, _, (_, p, d)), (_, (_, _, e), _) in zip(found, found[1:]):
            k = far / (1 + d[0] * e[0] + d[1] * e[1])
            corners.append(gp_Pnt(p[0] - (d[1] + e[1]) * k, p[1] + (d[0] + e[0]) * k, 0))
        corners.append(left(found[-1][2][1], found[-1][2][2], far))
        edges = []
        for (curve, (t0, p, d), (t1, q, _)), a, b in zip(found, corners, corners[1:]):
            if isinstance(curve, Geom_Line) or curve.DynamicType().Name() == 'Geom_Line':
                edges.append(BRepBuilderAPI_MakeEdge(a, b).Edge())
            else:
                # Its reference direction decides on which side the offset is positive: tangent x up points to the right.
                way = 1 if t1 > t0 else -1
                other = Geom_OffsetCurve(curve, -far * way, gp_Dir(0, 0, 1), False)
                edges.append(BRepBuilderAPI_MakeEdge(other, min(t0, t1), max(t0, t1)).Edge())
        sides.append((edges, corners))
    wire = BRepBuilderAPI_MakeWire()
    order = sides[0][0] + [BRepBuilderAPI_MakeEdge(sides[0][1][-1], sides[1][1][-1]).Edge()] + sides[1][0][::-1] \
        + [BRepBuilderAPI_MakeEdge(sides[1][1][0], sides[0][1][0]).Edge()]
    for edge in order:
        wire.Add(edge)
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def along(p):
    t, track = Type(p.font), Track(p.path)
    high = t.ends(65, 1)[1]
    size = p.height / (high if p.size == 'capitals' else UNITS)
    wide = size * p.width
    steps, x = [], 0.0
    for c in p.text:
        steps.append((c, x, t.wide(c)))
        x += t.wide(c)
    room, many = 0.0, len(steps)
    if p.fit == 'spaces':
        room = (track.length - x * wide) / (many if track.closed else many - 1)
    if p.fit == 'letters':
        wide *= track.length / (x * wide)
    if p.fit == 'size':
        k = track.length / (x * wide)
        wide, size = wide * k, size * k
    whole = x * wide + room * (many if track.closed else many - 1) * (p.fit == 'spaces')
    start = {'start': 0.0, 'middle': (track.length - whole) / 2, 'end': track.length - whole}[p.across]
    solids = []
    for i, (c, x, w) in enumerate(steps):
        s = start + (x + w / 2) * wide + room * i
        if p.mirrored:
            s = 2 * start + whole - s
        o, d = track.at(s)
        right = [a * wide * (-1 if p.mirrored else 1) for a in d]
        up = [-d[1] * size, d[0] * size]
        o = [o[k] - right[k] * w / 2 - (0 if p.above else up[k] * high) for k in (0, 1)]
        if p.upside_down:
            o, up = [o[k] + up[k] * high for k in (0, 1)], [-a for a in up]
        solids.append(t.solid(c, o, right, up))
    for on, (under, over) in ((p.under, bands(p.font)[0]), (p.struck, bands(p.font)[1])):
        if on:
            low, top = (high - over, high - under) if p.upside_down else (under, over)
            down = 0 if p.above else high
            solids.append(extrude(strip(track, start, start + whole, (low - down) * size, (top - down) * size), 1.0))
    return join(*[s for s in solids if s is not None])


SCAD = '''
N = 4000;
function turn2(v, a) = [v[0] * cos(a) - v[1] * sin(a), v[0] * sin(a) + v[1] * cos(a)];
// The point and the slope of a piece where its own parameter u is, from 0 to 1.
function spot(r, u) = r[0] == 0 ? [r[1] + (r[3] - r[1]) * u, r[2] + (r[4] - r[2]) * u]
    : r[0] == 1 ? let (a = r[4] + (r[5] - r[4]) * u) [r[1] + r[3] * cos(a), r[2] + r[3] * sin(a)]
    : r[0] == 2 ? let (a = r[6] + (r[7] - r[6]) * u) [r[1], r[2]] + turn2([r[3] * cos(a), r[4] * sin(a)], r[5])
    : let (v = 1 - u) [for (k = [1, 2]) v * v * v * r[k] + 3 * v * v * u * r[k + 2] + 3 * v * u * u * r[k + 4] + u * u * u * r[k + 6]];
function slope(r, u) = r[0] == 0 ? [r[3] - r[1], r[4] - r[2]]
    : r[0] == 1 ? let (a = r[4] + (r[5] - r[4]) * u) sign(r[5] - r[4]) * [-sin(a), cos(a)]
    : r[0] == 2 ? let (a = r[6] + (r[7] - r[6]) * u) sign(r[7] - r[6]) * turn2([-r[3] * sin(a), r[4] * cos(a)], r[5])
    : let (v = 1 - u) [for (k = [1, 2]) 3 * v * v * (r[k + 2] - r[k]) + 6 * v * u * (r[k + 4] - r[k + 2]) + 3 * u * u * (r[k + 6] - r[k + 4])];
function table(r) = [for (i = 0, s = 0, q = spot(r, 0); i <= N;
    i = i + 1, s = s + (i <= N ? norm(spot(r, i / N) - q) : 0), q = spot(r, min(i, N) / N)) [s, i / N]];
tables = [for (r = path) table(r)];
sizes = [for (t = tables) t[N][0]];
whole_ = add(sizes, len(sizes));
befores = [for (i = [0 : len(sizes)]) add(sizes, i)];
closed_ = norm(spot(path[0], 0) - spot(path[len(path) - 1], 1)) < 1e-6;
function which(s, i = 0) = i + 1 == len(sizes) || s <= befores[i + 1] ? i : which(s, i + 1);
function on(s) = let (k = min(max(s, 0), whole_), i = which(k), u = lookup(k - befores[i], tables[i]), d = slope(path[i], u),
    e = d / norm(d)) [spot(path[i], u) + e * (s - k), e];
high = ends(65, 1)[1];
size0 = height / (size == "capitals" ? high : units);
steps = [for (c = text) wide(c)];
many = len(text);
long0 = add(steps, many) * size0 * width;
sx = size0 * width * (fit == "letters" || fit == "size" ? whole_ / long0 : 1);
sy = size0 * (fit == "size" ? whole_ / long0 : 1);
room = fit == "spaces" ? (whole_ - long0) / (closed_ ? many : many - 1) : 0;
long = fit == "spaces" ? whole_ : add(steps, many) * sx;
start = across == "start" ? 0 : across == "middle" ? (whole_ - long) / 2 : whole_ - long;
function left(d) = [-d[1], d[0]];
module letter_(i) {
    s0 = start + (add(steps, i) + steps[i] / 2) * sx + room * i;
    p = on(mirrored ? 2 * start + long - s0 : s0);
    r = p[1] * sx * (mirrored ? -1 : 1); u = left(p[1]) * sy;
    o = p[0] - r * steps[i] / 2 - (above ? [0, 0] : u * high);
    at2(upside_down ? o + u * high : o, r, upside_down ? -u : u) flat(text[i]);
}
// The stops of the line beside the text: the ends of the pieces, and between them as many as $fn says.
stops = concat([start], [for (b = befores) if (b > start + 1e-9 && b < start + long - 1e-9) b], [start + long]);
function beside(d) = [for (k = [0 : len(stops) - 2]) let (n = 2 * $fn) each [for (j = [0 : n - 1])
    let (s = stops[k] + (stops[k + 1] - stops[k]) * j / n)
    j > 0 || k == 0 ? let (p = on(s + (j > 0 ? 0 : 1e-9))) p[0] + left(p[1]) * d
        : let (p = on(s - 1e-9), q = on(s + 1e-9), a = left(p[1]), b = left(q[1])) p[0] + (a + b) * d / (1 + a * b)]];
function tip(d) = let (p = on(start + long - 1e-9)) [p[0] + left(p[1]) * d];
module strip(low, top) {
    a = (upside_down ? high - top : low) - (above ? 0 : high); b = (upside_down ? high - low : top) - (above ? 0 : high);
    one = concat(beside(a * sy), tip(a * sy)); two = concat(beside(b * sy), tip(b * sy));
    polygon(concat(one, [for (i = [len(two) - 1 : -1 : 0]) two[i]]));
}
raised_() { for (i = [0 : many - 1]) letter_(i); if (under) strip(under_[0], under_[1]); if (struck) strip(through_[0], through_[1]); }
'''




def case(name, why, text, path, *, refused=None, no_occt=None, fn=(48, 96, 192), **given):
    p = dict(ALL, text=codes(text), place='path', path=[[float(v) for v in row] for row in path], above=1, fit='refuse',
             across='start')
    p.update(setting='right')
    p.update(given)
    if refused:
        return Case(name, why, p, occt=refusing(refused), refused=True)
    return Case(name, why, p, occt=along, scad=scad_font(p['font'], p['text']) + SCAD, fn=fn)


LINE, HILL = [0, 0, 0, 60, 0], [1, 0, 0, 30, 170, 10]
EGG, WAVE = [2, 5, 3, 40, 22, 15, 200, -10], [3, 0, 0, 20, 30, 45, -30, 70, 5]
CASES = [
    case('ellipse', 'Along a turned ellipse: the length of an ellipse has no simple formula.', 'bench oval', [EGG], across='middle'),
    case('ellipse_below', 'Below the ellipse, where the top of the A touches it, on the inner side.', 'bench', [EGG],
         across='end', above=0),
    case('spline', 'Along a cubic curve with a turn to both sides.', 'spline mood', [WAVE], height=7.0),
    case('spline_back', 'The same curve walked from its other end, below it.', 'homes', [[3, 70, 5, 45, -30, 20, 30, 0, 0]],
         above=0, across='middle'),
    case('chain', 'A line, an arc that goes on without a corner, and a cubic curve behind it: a letter near each joint.',
         'chain of shapes', [[0, 0, 0, 20, 0], [1, 20, 15, 15, -90, 0], [3, 35, 15, 35, 25, 45, 40, 60, 40]], height=8.0),
    case('corner', 'Around a sharp corner, where the letters run into each other.', 'corners', [[0, 0, 0, 20, 0], [0, 20, 0, 20, 40]]),
    case('spaces', 'Room between the letters until the text is as long as its path.', 'spread', [HILL], fit='spaces', height=8.0),
    case('spaces_closed', 'Around a whole ellipse: the same room between the last letter and the first.', 'roundabout ',
         [[2, 0, 0, 30, 18, 0, 180, -180]], fit='spaces', height=8.0),
    case('pressed', 'A text that is too long for its path: the letters move together.', 'pressing', [[0, 0, 0, 34, 0]],
         fit='spaces'),
    case('letters', 'The letters get wider.', 'wide', [HILL], fit='letters', height=8.0),
    case('narrow', 'The letters get narrower, along a cubic curve.', 'narrow letters inside', [WAVE], fit='letters', height=9.0),
    case('size', 'The whole text gets larger.', 'big', [HILL], fit='size', height=8.0,
         fn=(384, 768, 1536)),
    case('running_on', 'A text that is longer than its path runs straight on at both ends.', 'longer than it',
         [[1, 0, 0, 30, 110, 70]], fit='run_on', across='middle'),
    case('mirrored', 'The mirror image from left to right.', 'mirror', [HILL], mirrored=1, across='middle', height=8.0),
    case('upside_down', 'The mirror image from top to bottom, below the path.', 'bounded', [EGG], upside_down=1, above=0,
         font=DEJAVU, height=8.0, fn=(96, 192, 384)),
    case('underlined', 'A line under the text along an arc.', 'hung', [HILL], under=1, across='middle', size='capitals',
         height=6.0),
    case('underlined_ellipse', 'The line beside an ellipse is no ellipse.', 'human', [EGG], under=1, across='middle', fn=(96, 192, 384)),
    case('struck_spline', 'A line through the letters along a cubic curve.', 'struck out', [WAVE], struck=1, height=8.0,
         fn=(96, 192, 384)),
    case('underlined_corner', 'The line under the text has a sharp corner.', 'inside', [[0, 0, 0, 20, 0], [0, 20, 0, 35, 25]],
         under=1),
    case('underlined_mirrored', 'Lines under and through mirrored letters.', 'both', [HILL], under=1, struck=1, mirrored=1,
         upside_down=1),
    case('far', 'Straight letters along a line, far away.', 'HITHE', [[0, 20000, 10000, 20030, 10040]], across='middle'),
    case('too_long', 'A text that is longer than its closed path is refused.', 'longer than it',
         [[1, 0, 0, 5, 0, 360]], fit='run_on', refused='no place for the text'),
    case('overtaking', 'A path so short that letters would overtake each other is refused.', 'pressing', [[0, 0, 0, 2, 0]],
         fit='spaces', refused='no place for the text'),
    case('gap', 'A path with a gap is refused.', 'gap', [[0, 0, 0, 20, 0], [0, 21, 0, 60, 0]], refused='a path with a gap'),
]
