# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Folded sheets built from numbers alone, for the judges. Shared by `ops/sheet-metal-{fold,unfold,join,corner,rip}.py`.

A sheet is a list of arms. An arm lies in the flat plane: its local x runs along its bend lines, its local y across them,
and `frame = (origin_x, origin_y, degrees)` places it. `folds` are bends `(start, width, angle, radius)` in degrees and
millimetres; the angle turns up when positive. `panels` are convex pieces of the flat pattern in local coordinates that
lie in one flat part or one bend strip each, or across them: the builder cuts them at the lines of the bends.

A point of the flat pattern goes to space by the folds, the last one first: what lies `s` behind the start of a strip of
width `w` is moved back by `min(s, w)` and turned about the axis of the bend by `angle * min(s, w) / w`.
"""
import math
import re

import occt
from occt import box, cut, common, join, moved, turned, compound

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
from OCP.BRepFill import BRepFill
from OCP.BRepLib import BRepLib
from OCP.BRepPrimAPI import BRepPrimAPI_MakeCylinder
from OCP.BRepTools import BRepTools, BRepTools_WireExplorer
from OCP.Geom import Geom_CylindricalSurface
from OCP.Geom2d import Geom2d_Ellipse, Geom2d_Line, Geom2d_TrimmedCurve
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Line
from OCP.ShapeFix import ShapeFix_Face, ShapeFix_Shell, ShapeFix_Solid
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED, TopAbs_SHELL, TopAbs_WIRE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax22d, gp_Ax2, gp_Ax3, gp_Dir, gp_Dir2d, gp_Pnt, gp_Pnt2d, gp_Vec2d

FAR = 1000.0


def width(angle, radius, t, k):
    """The flat length of a bend with this K factor; the angle in degrees."""
    return math.radians(abs(angle)) * (radius + k * t)


def din(radius, t):
    """K of DIN 6935: half of 0.65 + 0.5 lg(r/t), between 0 and 0.5."""
    return 0.0 if radius <= 0 else min(0.5, max(0.0, (0.65 + 0.5 * math.log10(radius / t)) / 2))


class Arm:
    def __init__(self, panels, folds=(), frame=(0.0, 0.0, 0.0), holes=(), tools=None):
        self.panels, self.folds, self.frame, self.holes = panels, list(folds), frame, list(holes)
        # the holes that OpenSCAD takes out through this arm: one that lies in two arms only once
        self.tools = self.holes if tools is None else list(tools)
        # (outline, convex opening) where the panels lie round an opening: OpenSCAD cuts it out of the whole outline
        self.opened = None


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def area(points):
    n = len(points)
    return abs(sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n))) / 2


def clip(points, low, high):
    """The part of a convex polygon with low <= y <= high."""
    for limit, sign in ((low, 1), (high, -1)):
        new = []
        for i, a in enumerate(points):
            b = points[(i + 1) % len(points)]
            da, db = sign * (a[1] - limit), sign * (b[1] - limit)
            if da >= -1e-12:
                new.append(a)
            if da * db < -1e-18:
                s = da / (da - db)
                new.append((a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])))
        points = new
        if not points:
            break
    return points


def bands(arm):
    """(low, high, number of the bend or None, folds before it)"""
    found, low = [], -FAR
    for i, (start, w, _a, _r) in enumerate(arm.folds):
        found.append((low, start, None, i))
        found.append((start, start + w, i, i))
        low = start + w
    found.append((low, FAR, None, len(arm.folds)))
    return found


def factor_of(arm, fold, t):
    """How much room a square millimetre of the flat strip takes, against a flat sheet."""
    if fold is None or arm.folds[fold][2] == 0:
        return 1.0
    _s, w, a, r = arm.folds[fold]
    return (r + t / 2) * math.radians(abs(a)) / w


def volume(arms, t):
    """By hand: a bend strip holds area * t * (radius + t/2) * angle / width."""
    total = 0.0
    for arm in arms:
        for low, high, fold, _ in bands(arm):
            for panel in arm.panels:
                part = clip(panel, low, high)
                if len(part) < 3:
                    continue
                total += area(part) * t * factor_of(arm, fold, t)
                for x, y, radius in arm.holes:
                    ys = [q[1] for q in part]
                    if min(q[0] for q in part) < x < max(q[0] for q in part):
                        cut_off = below(y, radius, max(ys)) - below(y, radius, min(ys))
                        total -= cut_off * t * factor_of(arm, fold, t)
    return total


def below(y, r, limit):
    """The area of a disc with its middle at y that lies under the line at `limit`."""
    d = min(max(limit - y, -r), r)
    return r * r * math.acos(-d / r) + d * math.sqrt(r * r - d * d)


# OpenCascade

def axis_of(start, w, angle, radius, t):
    return start, (t + radius if angle > 0 else -radius)


def behind(shape, arm, count, t):
    """The rigid moves of the folds before a part, the last one first."""
    for start, w, angle, radius in reversed(arm.folds[:count]):
        if angle == 0:
            continue
        y, z = axis_of(start, w, angle, radius, t)
        shape = turned(moved(shape, (0, -w, 0)), angle, (1, 0, 0), (0, y, z))
    return shape


def face(points):
    return occt.polygon([(x, y, 0) for x, y in points])


def flat_face(outline):
    """A face in the plane from segments: ('L', p, q) and ('A', centre, radius, from_degrees, to_degrees)."""
    from OCP.gp import gp_Circ
    maker = BRepBuilderAPI_MakeWire()
    for piece in outline:
        if piece[0] == 'L':
            maker.Add(BRepBuilderAPI_MakeEdge(occt.spot(piece[1]), occt.spot(piece[2])).Edge())
        else:
            _, (cx, cy), r, a, b = piece
            circle = gp_Circ(gp_Ax2(gp_Pnt(cx, cy, 0), gp_Dir(0, 0, 1 if b > a else -1), gp_Dir(1, 0, 0)), r)
            lo, hi = math.radians(a), math.radians(b)
            if b < a:
                lo, hi = -lo, -hi
            maker.Add(BRepBuilderAPI_MakeEdge(circle, lo, hi).Edge())
    return BRepBuilderAPI_MakeFace(maker.Wire(), True).Face()


def pieces(shape, kind=TopAbs_FACE):
    return occt.parts(shape, kind)


def wrap(flat, arm, number, t):
    """The bend strip made of a flat face: its borders drawn on two cylinders, and ruled faces between them."""
    start, w, angle, radius = arm.folds[number]
    sign, turn = (1.0 if angle > 0 else -1.0), math.radians(abs(angle))
    y, z = axis_of(start, w, angle, radius, t)
    place = gp_Ax3(gp_Pnt(0, y, z), gp_Dir(sign, 0, 0), gp_Dir(0, 0, -sign))
    radii = [radius + t, radius] if angle > 0 else [radius, radius + t]       # at height 0 and at height t
    surfaces = [Geom_CylindricalSurface(place, r) for r in radii]
    to = lambda u, v: gp_Pnt2d(turn * (v - start) / w, sign * u)

    def described(edge):
        """The border as a line between two points or an arc from an angle by a turn, along its wire."""
        curve = BRepAdaptor_Curve(edge)
        first, last = curve.FirstParameter(), curve.LastParameter()
        ends = [curve.Value(first), curve.Value(last)]
        middle = curve.Value((first + last) / 2)
        if edge.Orientation() == TopAbs_REVERSED:
            ends.reverse()
        if curve.GetType() == GeomAbs_Line:
            return ['L'] + [(q.X(), q.Y()) for q in ends]
        if curve.GetType() != GeomAbs_Circle:
            raise occt.Refused('a border of the flat sheet that is neither line nor circle')
        circle = curve.Circle()
        c, r = circle.Location(), circle.Radius()
        a0, am, a1 = [math.atan2(q.Y() - c.Y(), q.X() - c.X()) for q in (ends[0], middle, ends[1])]
        step = lambda a, b: (b - a) % (2 * math.pi)
        if last - first > 2 * math.pi - 1e-9:
            forward = (circle.Axis().Direction().Z() > 0) != (edge.Orientation() == TopAbs_REVERSED)
            turn = 2 * math.pi if forward else -2 * math.pi
        elif step(a0, am) < step(a0, a1):
            turn = step(a0, a1)
        else:
            turn = -step(a1, a0)
        return ['C', (round(c.X(), 9), round(c.Y(), 9)), r, a0, turn]

    def joined(found):
        """Arcs of one circle that follow each other become one: else their walls would stay two faces."""
        out = []
        for piece in found:
            if out and piece[0] == 'C' and out[-1][0] == 'C' and out[-1][1:3] == piece[1:3]:
                out[-1][4] += piece[4]
            else:
                out.append(piece)
        if len(out) > 1 and out[0][0] == 'C' and out[-1][0] == 'C' and out[0][1:3] == out[-1][1:3]:
            last = out.pop()
            out[0] = last[:4] + [last[4] + out[0][4]]
        return out

    def drawn(piece):
        """The border in (turn, along the axis) as a curve, its range, and whether it runs against it."""
        if piece[0] == 'L':
            p, q = to(*piece[1]), to(*piece[2])
            way = gp_Vec2d(p, q)
            return Geom2d_Line(p, gp_Dir2d(way)), 0.0, way.Magnitude(), False
        _, centre, r, a0, turn_by = piece
        big, small = r, r * turn / w
        if small > big:
            raise occt.Refused('the ellipse on the bend is longer around than along')
        frame = gp_Ax22d(to(*centre), gp_Dir2d(0, sign), gp_Dir2d(1, 0))
        ellipse = Geom2d_Ellipse(frame, big, small)
        a1 = a0 + turn_by
        if a1 < a0:
            return ellipse, a1, a0, True
        return ellipse, a0, a1, False

    sew = BRepBuilderAPI_Sewing(1e-6)
    outer = BRepTools.OuterWire_s(flat)
    wires, walk = [outer], TopExp_Explorer(flat, TopAbs_WIRE)
    while walk.More():
        if not walk.Current().IsSame(outer):
            wires.append(TopoDS.Wire_s(walk.Current()))
        walk.Next()
    loops = [[], []]
    for wire in wires:
        explorer = BRepTools_WireExplorer(wire, flat)
        found = []
        while explorer.More():
            found.append(described(explorer.Current()))
            explorer.Next()
        chain = [[], []]
        for piece in joined(found):
            curve, a, b, against = drawn(piece)
            pair = []
            for i, surface in enumerate(surfaces):
                made = BRepBuilderAPI_MakeEdge(curve, surface, a, b).Edge()
                BRepLib.BuildCurves3d_s(made)
                if against:
                    made = TopoDS.Edge_s(made.Reversed())
                chain[i].append(made)
                pair.append(made)
            sew.Add(BRepFill.Face_s(pair[0], pair[1]))
        for i in range(2):
            maker = BRepBuilderAPI_MakeWire()
            for made in chain[i]:
                maker.Add(made)
            loops[i].append(maker.Wire())
    for i, surface in enumerate(surfaces):
        maker = BRepBuilderAPI_MakeFace(surface, loops[i][0], True)
        for hole in loops[i][1:]:
            maker.Add(TopoDS.Wire_s(hole.Reversed()))
        fix = ShapeFix_Face(maker.Face())
        fix.FixOrientation()
        fix.Perform()
        sew.Add(fix.Face())
    sew.Perform()
    shell = TopExp_Explorer(sew.SewedShape(), TopAbs_SHELL)
    if not shell.More():
        raise occt.Refused('a bend strip does not close')
    return ShapeFix_Solid().SolidFromShell(TopoDS.Shell_s(shell.Current()))


def sector(flat_points, arm, number, t):
    """The strip with a radius of 0, where the inner side is a line: a part of a cylinder."""
    start, w, angle, radius = arm.folds[number]
    xs = [p[0] for p in flat_points]
    u0, u1 = min(xs), max(xs)
    sign = 1.0 if angle > 0 else -1.0
    y, z = axis_of(start, w, angle, radius, t)
    place = gp_Ax2(gp_Pnt(u0 if angle > 0 else u1, y, z), gp_Dir(sign, 0, 0), gp_Dir(0, 0, -sign))
    return BRepPrimAPI_MakeCylinder(place, radius + t, u1 - u0, math.radians(abs(angle))).Shape()


def solid_of(flat, arm, t, points=None):
    """A flat face of the pattern, folded: cut at the lines of the bends, each part moved."""
    found = []
    for low, high, fold, count in bands(arm):
        band = face(rect(-FAR, low, FAR, high))
        for part in pieces(common(flat, band)):
            if occt.surface_of(part).Mass() < 1e-7:
                continue
            if fold is None or arm.folds[fold][2] == 0:
                shape = occt.extrude(part, t)
            elif arm.folds[fold][3] == 0:
                shape = sector(clip(points, low, high), arm, fold, t)
            else:
                shape = wrap(TopoDS.Face_s(part), arm, fold, t)
            found.append(behind(shape, arm, count, t))
    return found


def occt_body(arms, t):
    """The folded solid of all arms."""
    found = []
    for arm in arms:
        holes = [occt.disc(r, (x, y, 0)) for x, y, r in arm.holes if r > 0]
        for panel in arm.panels:
            flat, points = panel, None
            if isinstance(panel, list):
                flat, points = face(panel), panel
            for hole in holes:
                flat = cut(flat, hole)
            x, y, degrees = arm.frame
            for part in pieces(flat):
                for shape in solid_of(TopoDS.Face_s(part), arm, t, points):
                    found.append(moved(turned(shape, degrees), (x, y, 0)))
    return found[0] if len(found) == 1 else join(found[0], *found[1:])


# OpenSCAD

# Two parts that only touch leave a gap or a skin between them where a last digit comes out differently. So one solid runs
# through all bends where it can, and the others reach into each other. OpenSCAD's grid is 1e-6 mm.
HAIR = 1e-4
INTO = 0.1              # so far the narrower of two pieces goes on into the other one
PLATE = '''
// a prism on a polygon that runs counter-clockwise; OpenSCAD's own polygons have steps of 1.5e-5 mm
module plate_(outline, z0, z1) {
    p = [for (i = [0 : len(outline) - 1]) if (norm(outline[i] - outline[(i + 1) % len(outline)]) > 1e-6) outline[i]];
    n = len(p);
    polyhedron(concat([for (q = p) [q[0], q[1], z0]], [for (q = p) [q[0], q[1], z1]]),
        concat([[for (i = [0 : n - 1]) i], [for (i = [n - 1 : -1 : 0]) n + i]],
               [for (i = [0 : n - 1]) let(j = (i + 1) % n) [i, n + i, n + j, j]]), convexity = 6);
}
'''
SLAB = PLATE + '''
// a bend with a radius of 0, whose inner side is one line: a wedge of triangles from x0 to x1 behind the folds before it
module wedge_(x0, x1, f, folds, t) {
    n = max(1, round($fn * abs(f[2]) / 360)); up = f[2] > 0; c = up ? t : 0;
    round = [for (i = [0 : n]) let(a = f[2] * i / n) [f[0] + (up ? t : -t) * sin(a), c - (up ? t : -t) * cos(a)]];
    p = [for (x = up ? [x0, x1] : [x1, x0]) each [for (q = concat([[f[0], c]], round))
            fold_([x, q[0], q[1]], f[0], folds, len(folds) - 1, t, true)]];
    m = n + 2;
    polyhedron(p, concat([for (i = [1 : n]) [0, i, i + 1]], [for (i = [1 : n]) [m, m + i + 1, m + i]],
                         [for (i = [0 : m - 1]) let(j = (i + 1) % m) each [[i, m + i, m + j], [i, m + j, j]]]));
}
function turn_(p, y, z, a) = [p[0], y + (p[1] - y) * cos(a) - (p[2] - z) * sin(a),
                              z + (p[1] - y) * sin(a) + (p[2] - z) * cos(a)];
// folds: [start, width, angle, radius]; p is the point so far, v its place across the bends in the flat pattern.
// `rigid` of a flat part: it lies behind all of its folds as a whole, also where it reaches a hair into their strips
function gone_(v, f, rigid) = rigid ? f[1] : min(max(v - f[0], 0), f[1]);
function fold_(p, v, folds, i, t, rigid) = i < 0 ? p : fold_(
    gone_(v, folds[i], rigid) > 0 && folds[i][2] != 0 ? turn_(p - [0, gone_(v, folds[i], rigid), 0], folds[i][0],
                                          folds[i][2] > 0 ? t + folds[i][3] : -folds[i][3],
                                          folds[i][2] * gone_(v, folds[i], rigid) / folds[i][1]) : p,
    v, folds, i - 1, t, rigid);
function sort_(a) = len(a) < 2 ? a : let(m = a[floor(len(a) / 2)])
    concat(sort_([for (x = a) if (x < m - 1e-5) x]), [m], sort_([for (x = a) if (x > m + 1e-5) x]));
// a disc as rows, a regular polygon of $fn corners; the ends are not quite points
function disc_(x, y, r) = [for (k = [0 : ceil($fn / 2)]) let(a = 180 * k / ceil($fn / 2), h = max(r * sin(a), 1e-4))
                           [y - r * cos(a), x - h, x + h]];
function at_(rows, v, i) = lookup(v, [for (r = rows) [r[0], r[i]]]);
module slab_(rows, folds, t, h0, h1, rigid = false, layers = false) {
    lo = rows[0][0]; hi = rows[len(rows) - 1][0];
    steps = rigid ? [] : [for (f = folds) let(n = max(1, round($fn * abs(f[2]) / 360)))
             for (k = [0 : n]) let(v = f[0] + f[1] * k / n) if (v > lo + 1e-5 && v < hi - 1e-5) v];
    vs = sort_(concat([for (r = rows) r[0]], steps));
    N = len(vs);
    // layers across the thickness: without them the side walls of a hole stay zigzag however many facets there are
    m = layers ? max(1, ceil($fn / 24)) : 1; K = 2 * m + 2;
    function h(j) = h0 + (h1 - h0) * j / m;
    pts = [for (v = vs) let(a = at_(rows, v, 1), b = at_(rows, v, 2))
           each [for (q = concat([[a, h(0)]], [for (j = [0 : m]) [b, h(j)]], [for (j = [m : -1 : 0]) if (j > 0) [a, h(j)]]))
                 fold_([q[0], v, q[1]], v, folds, len(folds) - 1, t, rigid)]];
    // the sides of the ring: its side walls are twisted in a bend, and each of their quads gets its true middle
    sides = concat([for (e = [1 : m]) [e, 2, e - 1, e]], [for (e = [m + 2 : 2 * m + 1]) [e, 1, 2 * m + 2 - e, 2 * m + 1 - e]]);
    S = len(sides);
    mids = [for (i = [0 : N - 2]) each let(v = (vs[i] + vs[i + 1]) / 2) [for (q = sides)
        fold_([at_(rows, v, q[1]), v, (h(q[2]) + h(q[3])) / 2], v, folds, len(folds) - 1, t, rigid)]];
    function flat_side(e) = e == 0 || e == m + 1;
    // the ends are fans around their middles: a polygon of rounded points is not quite flat
    ends = [for (i = [0, N - 1]) let(v = vs[i])
        fold_([(at_(rows, v, 1) + at_(rows, v, 2)) / 2, v, (h0 + h1) / 2], v, folds, len(folds) - 1, t, rigid)];
    E = K * N + S * (N - 1);
    caps = layers ? concat([for (e = [0 : K - 1]) [E, (e + 1) % K, e]],
                           [for (e = [0 : K - 1]) [E + 1, K * (N - 1) + e, K * (N - 1) + (e + 1) % K]])
                  : concat([for (e = [1 : K - 2]) [0, e + 1, e]],
                           [for (e = [1 : K - 2]) [K * (N - 1), K * (N - 1) + e, K * (N - 1) + e + 1]]);
    faces = concat(caps,
        [for (i = [0 : N - 2]) let(j = K * i) each [
            each [for (e = [0, m + 1]) let(f = (e + 1) % K) each [[j + e, j + f, j + K + f], [j + e, j + K + f, j + K + e]]],
            each [for (s = [0 : S - 1]) let(e = sides[s][0], f = (e + 1) % K, c = K * N + S * i + s) each [
                [j + e, j + f, c], [j + f, j + K + f, c], [j + K + f, j + K + e, c], [j + K + e, j + e, c]]]]]);
    polyhedron(concat(pts, mids, ends), faces, convexity = 6);
}
'''


def rows_of(points):
    """A convex polygon as rows [y, leftmost x, rightmost x]."""
    ys = sorted({round(p[1], 9) for p in points})
    rows = []
    for y in ys:
        xs = []
        for i, a in enumerate(points):
            b = points[(i + 1) % len(points)]
            if abs(a[1] - y) < 2e-9:
                xs.append(a[0])
            if (a[1] - y) * (b[1] - y) < -1e-18:
                xs.append(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
        low, high = min(xs), max(xs)
        if high - low < 2e-4:                   # a corner: not quite a point, which OpenSCAD cannot close
            low, high = (low + high) / 2 - 1e-4, (low + high) / 2 + 1e-4
        rows.append([y, round(low, 9), round(high, 9)])
    return rows


def rows_text(rows):
    return '[%s]' % ', '.join('[%r, %r, %r]' % tuple(map(float, r)) for r in rows)


def width_at(rows, y):
    """Between which x a convex part lies at the height y; its nearest end when it does not reach so far."""
    y = min(max(y, rows[0][0]), rows[-1][0])
    for a, b in zip(rows, rows[1:]):
        if y <= b[0]:
            s = (y - a[0]) / (b[0] - a[0])
            return [a[k] + s * (b[k] - a[k]) for k in (1, 2)]


def stacked(pieces):
    """Pieces that follow each other, one on one, as one row of widths. A step from one width to another takes HAIR."""
    found = []
    for rows in pieces:
        y = rows[0][0]
        meets = lambda q, r: abs(q[-1][0] - r[0][0]) < 1e-7 and min(q[-1][2], r[0][2]) - max(q[-1][1], r[0][1]) > 1e-6
        below = [q for q in found if meets(q, rows)]
        if len(below) != 1 or sum(meets(below[0], r) for r in pieces) != 1:
            found.append(list(rows))
            continue
        q = below[0]
        (_, a, b), (_, c, d) = q[-1], rows[0]
        if abs(a - c) < 1e-7 and abs(b - d) < 1e-7:
            q += rows[1:]
        elif a > c - 1e-7 and b < d + 1e-7:                 # wider from here on
            q += [[y + HAIR, *width_at(rows, y + HAIR)]] + rows[1:]
        else:
            assert c > a - 1e-7 and d < b + 1e-7, 'neither end lies within the other one'
            q[-1:] = [[y - HAIR, *width_at(q, y - HAIR)]] + rows
    return found


def grown(pieces, folds):
    """Whole pieces, each made longer where it ends on a wider one; one that begins with its bend reaches into another arm."""
    ends, found = [], [list(rows) for rows in pieces]

    def on(narrow, wide, y, way):
        (a, b), (c, d), (e, f) = width_at(narrow, y), width_at(wide, y), width_at(wide, y + way * INTO)
        return [y + way * INTO, max(a, e), min(b, f)] if c - 1e-7 < a and b < d + 1e-7 else None
    for i, rows in enumerate(pieces):
        y, below = rows[0][0], [k for k, q in enumerate(pieces) if abs(q[-1][0] - rows[0][0]) < 1e-7]
        for k in below:
            if min(rows[0][2], pieces[k][-1][2]) - max(rows[0][1], pieces[k][-1][1]) < 1e-6:
                continue                                                    # side by side
            down, up = on(rows, pieces[k], y, -1), on(pieces[k], rows, y, 1)
            assert down or up, 'neither end lies within the other one'
            ends.append((i, 0, down) if down else (k, 1, up))
        if not below and folds and abs(y - folds[0][0]) < 1e-7:
            ends.append((i, 0, [y - INTO, *rows[0][1:]]))
    for i, last, row in ends:
        assert (found[i][-1] if last else found[i][0]) is (pieces[i][-1] if last else pieces[i][0]), 'two at one end'
        found[i].insert(len(found[i]) if last else 0, row)
    return found


def scad_body(arms, t):
    """OpenSCAD text for the same: each piece a polyhedron through all bends that it meets."""
    if all(f[2] == 0 for arm in arms for f in arm.folds):
        return scad_flat(arms, t)
    texts, tools = [], []
    for arm in arms:
        folds = [[round(float(f[0]), 9), float(f[1]), float(f[2]), float(f[3])] for f in arm.folds]
        sharp = lambda i: folds[i][2] != 0 and folds[i][3] == 0
        x, y, degrees = arm.frame
        head = 'translate([%r, %r, 0]) rotate([0, 0, %r]) ' % (float(x), float(y), float(degrees))
        slab = lambda rows, used, rigid: texts.append(head + 'slab_(%s, %s, %r, 0, %r, %s);' % (
            rows_text(rows), used, float(t), float(t), rigid))
        parts = []
        for panel in arm.panels:
            for low, high, fold, count in bands(arm):
                part = clip(panel, low, high)
                if len(part) >= 3 and area(part) > 1e-7:
                    parts.append((rows_of(part), fold, count))
        if not any(map(sharp, range(len(folds)))):      # whole pieces run through all bends in one solid
            parts, whole = [], [arm.opened[0]] if arm.opened else arm.panels
            for rows in stacked(sorted((rows_of(q) for q in whole if area(q) > 1e-7), key=lambda rows: rows[0][0])):
                parts.append((rows, None, len(folds)))
            for rows in grown([rows for rows, _, _ in parts], folds):
                slab(rows, folds, 'false')
            parts = []
        for rows, fold, count in parts:
            if fold is None:        # it reaches into a bend without a radius by itself
                if count and sharp(count - 1) and abs(rows[0][0] - sum(folds[count - 1][:2])) < 1e-7:
                    rows = [[rows[0][0] - HAIR, *rows[0][1:]]] + rows
                if count < len(folds) and sharp(count) and abs(rows[-1][0] - folds[count][0]) < 1e-7:
                    rows = rows + [[rows[-1][0] + HAIR, *rows[-1][1:]]]
                slab(rows, folds[:count], 'true')
            else:
                assert sharp(fold), 'bends with and without a radius in one arm'
                texts.append(head + 'wedge_(%r, %r, %s, %s, %r);' % (*map(float, rows[0][1:]), folds[fold], folds[:fold], float(t)))
        if arm.opened:
            assert not any(map(sharp, range(len(folds)))), 'an opening in a bend without a radius'
            tools.append(head + 'slab_(%s, %s, %r, -1, %r);' % (rows_text(rows_of(arm.opened[1])), folds, float(t), float(t) + 1))
        for x0, y0, r in arm.tools:
            if r > 0:
                tools.append(head + 'slab_(disc_(%r, %r, %r), %s, %r, -1, %r, false, true);' % (
                    float(x0), float(y0), float(r), folds, float(t), float(t) + 1))
    body = 'union() {\n  %s\n}' % '\n  '.join(texts)
    if tools:
        body = 'difference() {\n %s\n  %s\n}' % (body, '\n  '.join(tools))
    return SLAB + body


def united(polygons):
    """The outline of polygons that only touch: borders that two of them share in opposite directions go away."""
    key = lambda q: (round(q[0], 8) + 0.0, round(q[1], 8) + 0.0)
    polygons = [[key(q) for q in (p if turns_left(p) else p[::-1])] for p in polygons]
    every, edges = {q for p in polygons for q in p}, set()
    for p in polygons:
        for a, b in zip(p, p[1:] + p[:1]):
            long = math.dist(a, b)
            if long == 0:
                continue
            on = [q for q in every if abs((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) < 1e-7 * long
                  and 0 <= (b[0] - a[0]) * (q[0] - a[0]) + (b[1] - a[1]) * (q[1] - a[1]) <= long * long * (1 + 1e-12)]
            on.sort(key=lambda q: math.dist(a, q))
            for c, d in zip(on, on[1:]):
                if (d, c) in edges:
                    edges.remove((d, c))
                else:
                    edges.add((c, d))
    after = dict(edges)
    assert len(after) == len(edges), 'the outline touches itself'
    row = [min(after)]
    while after[row[-1]] != row[0]:
        row.append(after[row[-1]])
    assert len(row) == len(edges), 'the outline has more than one loop'
    n = len(row)
    return [q for i, q in enumerate(row) if abs((q[0] - row[i - 1][0]) * (row[(i + 1) % n][1] - q[1])
                                                - (q[1] - row[i - 1][1]) * (row[(i + 1) % n][0] - q[0])) > 1e-7]


def turns_left(p):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(p, p[1:] + p[:1])) > 0


def points_text(points):
    return '[%s]' % ', '.join('[%r, %r]' % (float(a), float(b)) for a, b in points)


def named(text):
    """The same text with a name for each number that has a point, one for all that differ by less than 1e-7. Planes that
    two solids share then lie in one place on every computer, also where their numbers were found in two ways."""
    pattern = re.compile(r'(?<![\w.])\d+\.\d+(?:e[-+]?\d+)?(?![\w.])')
    names, last = {}, None
    for value in sorted({float(x) for x in pattern.findall(text)}):
        if last is None or value - last[1] > 1e-7:
            last = ('v%d_' % len(names), value)
        names[value] = last
    heads = dict(sorted(names.values(), key=lambda q: q[1]))
    return ''.join('%s = %r;\n' % q for q in heads.items()) + pattern.sub(lambda m: names[float(m[0])][0], text)


def scad_flat(arms, t):
    """A flat sheet: one prism on the outline of all pieces, less the holes."""
    polygons, holes = [], []
    for arm in arms:
        x, y, degrees = arm.frame
        c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
        to = lambda q: (x + c * q[0] - s * q[1], y + s * q[0] + c * q[1])
        polygons += [[to(q) for q in panel] for panel in arm.panels]
        holes += ['translate([%r, %r, -1]) cylinder(r = %r, h = %r);' % (*to((a, b)), float(r), float(t) + 2)
                  for a, b, r in arm.tools]
    body = 'plate_(%s, 0, %r);' % (points_text(united(polygons)), float(t))
    return PLATE + ('difference() {\n %s\n  %s\n}' % (body, '\n  '.join(holes)) if holes else body)


def case_of(name, why, given, arms_of, extra_formula=None, **more):
    """A case from a function of the parameters that lays out the arms. Judged by both and by the volume by hand."""
    from judge import Case
    t = given['t']

    def formula(p):
        arms = arms_of(given)
        found = {}
        found['volume'] = volume(arms, t)
        if extra_formula:
            found.update(extra_formula(given))
        return found
    if 'no_scad' not in more:
        more.setdefault('scad', lambda: scad_body(arms_of(given), t))
    return Case(name, why, given, occt=lambda p: occt_body(arms_of(given), t), formula=formula, **more)
