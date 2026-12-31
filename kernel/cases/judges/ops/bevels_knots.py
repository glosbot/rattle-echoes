# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Bevels along ellipses and splines that meet other bevels: corners at any angle, three bevels, steps and ends.

Each bevel alone takes a ruled strip away (or adds one), and a tool that is exactly that strip is built here by hand:
between the curve moved in by one inset at one height and by another inset at another height, the points of one parameter
joined by straight lines. Where the edge ends in a corner the tool goes on straight along the tangent. OpenCascade cuts
all tools away, so bevels that meet cut each other; OpenSCAD gets the same tools as polyhedra."""
import math

from judge import Case
from occt import common, cut, cylinder, join
from ops.bevels_help import (ARC, BEZIER, ELLIPSE, LINE, TOOL, fine, function, judged, number, prism, rect, span)
from ops.bevels_help.knots import (AWAY, around, corner_tools, curve, far_points, foot, half_end, moved_in, overs,
                                   pocket, rim, slot_sizes, top_rim)

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                    BRepBuilderAPI_MakeWire)
    from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
    from OCP.BRepPrimAPI import BRepPrimAPI_MakePrism
    from OCP.Geom import Geom_BSplineCurve
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
    from OCP.gp import gp_Pnt, gp_Vec
except ImportError:
    pass    # judge.py says so; OpenSCAD can judge alone

# ---- OpenCascade ----

def spline(row, s, z, over):
    """The piece moved in by `s`, at the height z, with its straight ends, as one cubic spline."""
    n = 1 if row[1] == LINE else 160
    spans = []
    for i in range(n):
        a, b = i / n, (i + 1) / n
        (p, d), (q, e) = moved_in(row, a, s), moved_in(row, b, s)
        h = (b - a) / 3
        spans.append([p, (p[0] + d[0] * h, p[1] + d[1] * h), (q[0] - e[0] * h, q[1] - e[1] * h), q])
    for end, length in enumerate(over):
        if length:
            p, d = moved_in(row, float(end), s)
            way = 1 if end else -1
            q = tuple(p[k] + way * length * d[k] / math.hypot(*d) for k in (0, 1))
            a, b = (p, q) if end else (q, p)
            third = [(a[0] + (b[0] - a[0]) * k / 3, a[1] + (b[1] - a[1]) * k / 3) for k in range(4)]
            spans.insert(len(spans) if end else 0, third)
    poles = spans[0][:1] + [p for four in spans for p in four[1:]]
    points = TColgp_Array1OfPnt(1, len(poles))
    for i, p in enumerate(poles):
        points.SetValue(i + 1, gp_Pnt(p[0], p[1], z))
    knots, many = TColStd_Array1OfReal(1, len(spans) + 1), TColStd_Array1OfInteger(1, len(spans) + 1)
    for i in range(len(spans) + 1):
        knots.SetValue(i + 1, float(i))
        many.SetValue(i + 1, 4 if i in (0, len(spans)) else 3)
    return Geom_BSplineCurve(points, knots, many, 3), poles[0], poles[-1]


def band(row, rows, levels, side):
    """The tool of one bevel: ruled between the curve at two heights with two insets, closed behind `side`."""
    over, far = overs(row, rows), far_points(row, rows, side)
    if row[1] == LINE:
        return flat_band(row, over, levels, side)
    maker = BRepOffsetAPI_ThruSections(True, True)
    for z, s in levels:
        found, first, last = spline(row, s, z, over)
        wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(found).Edge())
        corners = [last] + far + [first]
        for a, b in zip(corners, corners[1:]):
            if math.hypot(a[0] - b[0], a[1] - b[1]) > 1e-9:
                wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(*a, z), gp_Pnt(*b, z)).Edge())
        maker.AddWire(wire.Wire())
    maker.CheckCompatibility(False)
    maker.Build()
    return maker.Shape()


def flat_band(row, over, levels, side):
    """The same beside a line: a prism with flat faces."""
    p, d = curve(row, 0)[:2]
    length = math.hypot(*d)
    go = (d[0] / length, d[1] / length)
    back = -40.0 if side == 'out' else 40.0
    (z0, s0), (z1, s1) = levels
    start = (p[0] - over[0] * go[0], p[1] - over[0] * go[1])
    section = [(start[0] - s * go[1], start[1] + s * go[0], z) for s, z in ((s0, z0), (s1, z1), (back, z1), (back, z0))]
    long_ = length + over[0] + over[1]
    return block(section, (long_ * go[0], long_ * go[1], 0))


def block(points, along):
    """The prism over a flat polygon."""
    maker = BRepBuilderAPI_MakePolygon()
    for p in points:
        maker.Add(gp_Pnt(*p))
    maker.Close()
    return BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(maker.Wire(), True).Face(), gp_Vec(*along)).Shape()


def unified(shape):
    tool = ShapeUpgrade_UnifySameDomain(shape, True, True, True)
    tool.Build()
    return tool.Shape()


# ---- the shape of OpenCascade ----

def bevelled(p):
    """(row, size) of each piece with a size."""
    found = [(row, size) for row, size in zip(p.pieces, p.sizes) if size[0]]
    # The lines first: cut after the curve, OpenCascade leaves a wrong top face where the corner is obtuse
    return sorted(found, key=lambda pair: pair[0][1] != LINE)


def backwards(row):
    """A line or an ellipse walked the other way round, as a border of a hole."""
    n = row[2:]
    return [1, row[1]] + (n[2:] + n[:2] if row[1] == LINE else n[:-2] + [n[-1], n[-2]])


def occt_shape(p):
    if p.body == 'refused':
        return judged(p)
    # Without more knots OpenCascade measures a face over a whole ellipse wrong (see `fine`). Where three bevels cut
    # each other in sharp edges it is the other way round: with them its box reaches 0.09 mm beyond the body.
    return exact(p) if p.body == 'all' and p.corner == 'mitre' else fine(exact(p))


def exact(p):
    if p.body == 'pin':
        return pin(p)
    if p.body in ('rim', 'all'):
        body = prism(p.pieces, p.height)
        for row, (a, b) in bevelled(p):
            body = cut(body, band(row, p.pieces, rim(a, b, p.height), 'out'))
            if p.body == 'all':
                body = cut(body, band(row, p.pieces, rim(a, b, p.height, True), 'out'))
        if p.body == 'all':
            for points, along in corner_tools(p):
                body = cut(body, block(points, along))
        return unified(body)
    levels = pocket if p.body == 'pocket' else lambda a, b, _height: foot(a, b)
    strips = [band(row, p.pieces, levels(a, b, p.height), 'in') for row, (a, b) in bevelled(p)]
    strip = common(*strips)
    if p.body == 'pocket':
        hole = [backwards(row) for row in p.pieces[::-1]]
        return unified(cut(prism(p.plate + hole, p.height), strip))
    plate = prism(p.plate, p.low, -p.low)
    return unified(join(plate, prism(p.pieces, p.height), strip))


def arcs_tool(row, size, height):
    """The bevel of a corner arc of a plate, a ring around it, square at both ends."""
    return band(row, [row, row], rim(size, size, height), 'out')


def pin(p):
    """The bevelled plate with the pin joined to it: the pin goes through it, so no bevel changes."""
    body = prism(p.pieces, p.height)
    for row, (a, b) in bevelled(p):
        body = cut(body, band(row, p.pieces, rim(a, b, p.height), 'out'))
    x, y, r = p.pin
    return unified(join(body, cylinder(r, p.top - p.bottom, (x, y, p.bottom))))


# ---- OpenSCAD ----

SCAD_BAND = '''
function ring(pts, o, far, s) = let(n = len(pts), P = [for (q = pts) q[0] + s * left(q[1])],
    go = [pts[0][1] / norm(pts[0][1]), pts[n-1][1] / norm(pts[n-1][1])])
    concat(o[0] > 0 ? [P[0] - o[0] * go[0]] : [], P, o[1] > 0 ? [P[n-1] + o[1] * go[1]] : [], far);
module band(pts, o, far, z0, s0, z1, s1, ccw) {
    a = ring(pts, o, far, s0);
    b = ring(pts, o, far, s1);
    n = len(a);
    points = concat([for (p = a) [p[0], p[1], z0]], [for (p = b) [p[0], p[1], z1]]);
    faces = concat([[for (i = [0 : n-1]) i], [for (i = [n-1 : -1 : 0]) i + n]],
        [for (i = [0 : n-1]) let(j = (i + 1) % n) each [[i, i + n, j + n], [i, j + n, j]]]);
    polyhedron(points, ccw ? faces : [for (f = faces) [for (i = [len(f)-1 : -1 : 0]) f[i]]], convexity = 8);
}
'''


def samples(row):
    """Where a piece has the corners of its facets, as an OpenSCAD list of parameters from 0 to 1. An ellipse gets one at
    each end of its axes, so that the box of the polyhedron is the one of the curve."""
    if row[1] == LINE:
        return '[0, 1]'
    marks = [0.0, 0.5, 1.0]
    if row[1] in (ARC, ELLIPSE):
        first, last = row[-2], row[-1]
        inside = [(k * 90 - first) / (last - first) for k in range(-4, 9)]
        marks = sorted([0.0, 1.0] + [u for u in inside if 1e-9 < u < 1 - 1e-9])
    share = abs(span(row)[1] - span(row)[0]) / (2 * math.pi) if row[1] in (ARC, ELLIPSE) else 0.5
    parts = ['each let(n = max(2, ceil($fn * %.17g))) [for (i = [0 : n - 1]) %.17g + %.17g * i / n]'
             % ((b - a) * share, a, b - a) for a, b in zip(marks, marks[1:])]
    return '[%s, 1]' % ', '.join(parts)


def points_of(number_, row, last=True):
    """The pairs [point, way] of a piece, with or without its last one."""
    a, b = span(row)
    return ('[let(u = %s) for (i = [0 : len(u) - %d]) c%d(%.17g + %.17g * u[i])]'
            % (samples(row), 1 if last else 2, number_, a, b - a))


def outline_of(rows, offset=0):
    """The text of the 2D shape of the borders, its corners where the tools have theirs."""
    lists = []
    for border in sorted({row[0] for row in rows}):
        own = ['[for (q = %s) q[0]]' % points_of(k + offset, row, False) for k, row in enumerate(rows) if row[0] == border]
        lists.append('polygon(concat(%s));' % ', '.join(own + ['[]']))
    return lists[0] if len(lists) == 1 else 'difference() { %s }' % ' '.join(lists)


def scad_band(number_, row, rows, levels, side):
    a, b = span(row)
    points = points_of(number_, row)
    far = far_points(row, rows, side)
    over = overs(row, rows)
    # A polygon around its cross-section: the sense of turning, for the faces
    loop = [moved_in(row, i / 8, 0)[0] for i in range(9)] + far
    area = sum(x * w - z * y for (x, y), (z, w) in zip(loop, loop[1:] + loop[:1]))
    if over == (0.0, 0.0):
        far = far[1:-1]
        ends = '[c%d(%.17g)[0] - %r * left(c%d(%.17g)[1])]'
        way = AWAY if side == 'out' else -AWAY
        inner = ', '.join('[%.17g, %.17g]' % tuple(q) for q in far)
        far = 'concat(%s, [%s], %s)' % (ends % (number_, b, way, number_, b), inner,
                                        ends % (number_, a, way, number_, a))
    else:
        far = '[%s]' % ', '.join('[%.17g, %.17g]' % tuple(q) for q in far)
    (z0, s0), (z1, s1) = levels
    return 'band(%s, [%r, %r], %s, %.17g, %.17g, %.17g, %.17g, %s);' % (
        points, over[0], over[1], far, z0, s0, z1, s1, 'true' if area > 0 else 'false')


def scad_block(points, along):
    all_ = [list(q) for q in points] + [[q[k] + along[k] for k in range(3)] for q in points]
    return 'hull() polyhedron(%r, %r);' % (all_, faces_of(len(points)))


def faces_of(n):
    return ([list(range(n)), [n + i for i in reversed(range(n))]] +
            [[i, i + n, (i + 1) % n + n, (i + 1) % n] for i in range(n)])


def scad(p):
    cap = p.body in ('pocket', 'foot')
    rows = list(p.pieces) + list(p.plate if cap else [])
    text = [function(k, row) for k, row in enumerate(rows)] + [TOOL, SCAD_BAND]
    chosen = [(k, row, size) for k, (row, size) in enumerate(zip(p.pieces, p.sizes)) if size[0]]
    outline = outline_of(p.pieces)
    if p.body in ('rim', 'all', 'pin'):
        tools = []
        for k, row, (a, b) in chosen:
            tools.append(scad_band(k, row, p.pieces, rim(a, b, p.height), 'out'))
            if p.body == 'all':
                tools.append(scad_band(k, row, p.pieces, rim(a, b, p.height, True), 'out'))
        if p.body == 'all':
            tools += [scad_block(points, along) for points, along in corner_tools(p)]
        body = 'difference() {\n linear_extrude(%r, convexity = 8) %s\n %s\n}' % (p.height, outline,
                                                                                '\n '.join(tools))
        if p.body == 'pin':
            x, y, r = p.pin
            body = 'union() { %s\n translate([%r, %r, %r]) cylinder(r = %r, h = %r); }' % (
                body, x, y, p.bottom, r, p.top - p.bottom)
        return '\n'.join(text + [body])
    levels = pocket if p.body == 'pocket' else lambda a, b, _height: foot(a, b)
    strips = [scad_band(k, row, p.pieces, levels(a, b, p.height), 'in') for k, row, (a, b) in chosen]
    strip = 'intersection() {\n %s\n }' % '\n '.join(strips)
    plate = outline_of(p.plate, len(p.pieces))
    if p.body == 'pocket':
        body = 'difference() {\n linear_extrude(%r) difference() { %s %s }\n %s\n}' % (p.height, plate, outline, strip)
    else:
        body = ('union() {\n translate([0, 0, %r]) linear_extrude(%r) %s\n'
                ' translate([0, 0, -0.05]) linear_extrude(%r) %s\n %s\n}'
                % (-p.low, p.low, plate, p.height + 0.05, outline, strip))
    return '\n'.join(text + [body])


# ---- the cases ----

def piece(start, major=12.0, minor=8.0):
    """A piece of an ellipse from the angle `start` (radians) to its mirror image, and the line between its ends."""
    a = math.degrees(start)
    x, y = major * math.cos(start), minor * math.sin(start)
    return number([[0, ELLIPSE, 0, 0, major, minor, a, 180 - a], [0, LINE, -x, y, x, y]])


def slot():
    """Two lines of 20 mm with half an ellipse of 9 x 6 at each end."""
    return number([[0, LINE, -10, -6, 10, -6], [0, ELLIPSE, 10, 0, 9, 6, -90, 90], [0, LINE, 10, 6, -10, 6],
                   [0, ELLIPSE, -10, 0, 9, 6, 90, 270]])


ARCH = number([[0, BEZIER, 16, 0, 16, 16, -16, 16, -16, 0], [0, LINE, -16, 0, 16, 0]])


def case(name, why, pieces, sizes, body='rim', height=10.0, formula=None, corner='tip', vertical=0.0, mode='equal',
         fn=(96, 192, 384), **more):
    given = dict(pieces=pieces, sizes=[[float(a), float(b)] for a, b in sizes], height=float(height), body=body,
                 mode=mode, corner=corner, vertical=float(vertical), **more)
    data = type('P', (), given)
    return Case(name, why, given, occt=occt_shape, scad=lambda: scad(data), formula=formula, fn=fn)


def top(name, why, start, d, e=None, mode='equal'):
    """Both edges of the top rim, a on the top face and b on the wall."""
    a, b = d, e or d
    return case(name, why, piece(start), [[a, b], [a, b]], mode=mode, formula=top_rim)


def all_edges(name, why, start, corner, d=1.0):
    return case(name, why, piece(start), [[d, d], [d, d]], body='all', corner=corner, vertical=d)


PLATE = number(rect(60, 40))


def refused_case(name, why, pieces, d, mode='equal'):
    given = dict(pieces=pieces, sizes=[[float(d), float(d)]] * len(pieces), height=10.0, body='refused', mode=mode,
                 corner='tip', vertical=0.0)
    return Case(name, why, given, occt=lambda p: judged(type('P', (), dict(vars(p), body='rim'))), refused=True)


def pin_case():
    """A plate 40 x 20 with corners of radius 4 and a pin of radius 5 on the long edge: lines 2 mm, corner arcs 1 mm."""
    pieces = number([[0, LINE, -16, -10, 16, -10], [0, ARC, 16, -6, 4, -90, 0], [0, LINE, 20, -6, 20, 6],
                     [0, ARC, 16, 6, 4, 0, 90], [0, LINE, 16, 10, -16, 10], [0, ARC, -16, 6, 4, 90, 180],
                     [0, LINE, -20, 6, -20, -6], [0, ARC, -16, -6, 4, 180, 270]])
    sizes = [[2, 2] if row[1] == LINE else [1, 1] for row in pieces]
    return case('pin_on_long_edge', 'A pin stands on the long edge: the lines of 2 mm end inside of it, and flat steps '
                'stand between them and the corner arcs of 1 mm.', pieces, sizes, body='pin', pin=[0.0, 10.0, 5.0],
                bottom=-1.0, top=16.0)


CASES = [
    top('top_at_0_6', 'The top rim over a piece of an ellipse and its chord, which meet at a sharp corner.', 0.6, 1.0),
    top('top_at_0', 'Half an ellipse and its diameter meet square.', 0.0, 1.0),
    top('top_at_minus_0_6', 'The piece is more than half of the ellipse: the corner is obtuse.', -0.6, 1.0),
    all_edges('all_edges_tip', 'All six edges: three bevels in each corner and a flat tip.', 0.6, 'tip'),
    all_edges('all_edges_mitre', 'All six edges, the bevels go on until they cut each other.', 0.6, 'mitre'),
    all_edges('all_edges_tip_obtuse', 'All edges with tips where the corners are obtuse.', -0.6, 'tip'),
    top('top_two_distances', 'Two distances on a sharp corner, the larger one on top.', 0.6, 1.5, 0.8, mode='two'),
    case('top_size_each', 'Another size on each edge: 1 mm along the ellipse and 0.6 mm along the line, sharp corner.',
         piece(0.6), [[1, 1], [0.6, 0.6]], formula=top_rim),
    case('arch_and_line', 'A Bezier arch and the line between its feet, both at the top: the edge turns by a right '
         'angle from crown to foot.', ARCH, [[1.5, 1.5], [1.5, 1.5]], formula=top_rim),
    case('pocket_rim', 'A pocket of this shape in a plate: two bevels meet over an inner edge at each corner.',
         piece(0.6), [[1, 1], [1, 1]], body='pocket', plate=PLATE, formula=around),
    case('pocket_rim_obtuse', 'The same pocket with obtuse corners.', piece(-0.6), [[1.2, 1.2], [1.2, 1.2]],
         body='pocket', plate=PLATE, formula=around),
    case('block_foot', 'The foot of a block of this shape on a plate: material is added around it.', piece(0.6),
         [[1, 1], [1, 1]], body='foot', plate=PLATE, low=5.0, formula=around),
    case('slot_two_sizes', 'Lines and half ellipses that go on smoothly, with 2 mm and 1 mm: a flat step at each of the '
         'four joints.', slot(), [[2, 2], [1, 1], [2, 2], [1, 1]], formula=slot_sizes),
    case('slot_one_end', 'One half ellipse of a slot alone: it ends square at both joints with a flat step.', slot(),
         [[0, 0], [1.5, 1.5], [0, 0], [0, 0]], formula=half_end),
    pin_case(),
    refused_case('too_wide', 'A distance of 4 mm, wider than the piece of the ellipse is high.', piece(0.6), 4.0),
    refused_case('size_zero', 'A size of 0 is refused.', piece(0.6), 0.0, mode='zero'),
]
