# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Convex hull of flat areas, pushed up by 10 mm so that it can be measured.

A shape is a row of `parts`: [0, x, y, r] a disc, [1, x, y, a, b] an ellipse along the axes, [2, x, y, x, y, ...] a
polygon. `points` are single points. OpenCascade has no hull: the face is built from tangent lines and arcs worked out
here with support functions, which is a second way of its own (every corner is a circle of radius 0).
"""
import math
from math import cos, pi, sin, sqrt

from judge import Case
from occt import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire, Refused, extrude
from occt import join, merged, spot
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.GC import GC_MakeArcOfCircle
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt

HEIGHT = 10


# The hull of circles as pieces in order: ('arc', x, y, r, from, to) and ('line', (x, y), (x, y)).

def around(circles):
    """The hull of circles [(x, y, r)], r = 0 for a point, walked counter-clockwise."""
    ways = {0.0}
    for i, (x, y, r) in enumerate(circles):
        for u, v, s in circles[i + 1:]:
            dx, dy, k = x - u, y - v, s - r
            far = math.hypot(dx, dy)
            if far > 0 and abs(k) <= far:
                first, turn = math.atan2(dy, dx), math.acos(max(-1.0, min(1.0, k / far)))
                ways.update(((first + turn) % (2 * pi), (first - turn) % (2 * pi)))
    ways = sorted(ways)
    spans = []
    for a, b in zip(ways, ways[1:] + [ways[0] + 2 * pi]):
        if b - a < 1e-12:
            continue
        t = (a + b) / 2
        best = max(circles, key=lambda c: c[0] * cos(t) + c[1] * sin(t) + c[2])
        if spans and spans[-1][0] == best:
            spans[-1][2] = b
        else:
            spans.append([best, a, b])
    if len(spans) > 1 and spans[0][0] == spans[-1][0]:
        spans[0][1] = spans.pop()[1] - 2 * pi
    if len(spans) == 1:
        (x, y, r), _, _ = spans[0]
        return [('arc', x, y, r, 0.0, 2 * pi)]
    pieces = []
    for n, ((x, y, r), a, b) in enumerate(spans):
        if r > 0:
            pieces.append(('arc', x, y, r, a, b))
        (u, v, s), _, _ = spans[(n + 1) % len(spans)]
        p, q = (x + r * cos(b), y + r * sin(b)), (u + s * cos(b), v + s * sin(b))
        if math.dist(p, q) > 1e-9:
            pieces.append(('line', p, q))
    return pieces


def edge(piece):
    if piece[0] == 'line':
        return BRepBuilderAPI_MakeEdge(spot(piece[1]), spot(piece[2])).Edge()
    _, x, y, r, a, b = piece
    if b - a > 2 * pi - 1e-9:
        circle = gp_Circ(gp_Ax2(gp_Pnt(x, y, 0), gp_Dir(0, 0, 1)), r)
        return BRepBuilderAPI_MakeEdge(circle).Edge()
    at = lambda t: spot((x + r * cos(t), y + r * sin(t)))
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(at(a), at((a + b) / 2), at(b)).Value()).Edge()


def prism(edges):
    wire = BRepBuilderAPI_MakeWire()
    for e in edges:
        wire.Add(e)
    if not wire.IsDone():
        raise Refused('a wire of the hull: the edges do not hang together')
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True)
    if not face.IsDone():
        raise Refused('a face of the hull')
    return extrude(face.Face(), (0, 0, HEIGHT))


def circles_of(part):
    kind, *rest = part
    if kind == 0:
        return [(rest[0], rest[1], rest[2])]
    return [(rest[i], rest[i + 1], 0.0) for i in range(0, len(rest), 2)]


def body_of(circles):
    pieces = around(circles)
    if len(pieces) < 2 and (pieces[0][0] == 'line' or pieces[0][3] == 0):
        raise Refused('the points lie on one line')
    return prism([edge(p) for p in pieces])


def hand(p):
    circles = [c for part in p.parts for c in circles_of(part)] + [(x, y, 0.0) for x, y in getattr(p, 'points', [])]
    return merged(body_of(circles))


def two_ellipses(p):
    """Equal ellipses side by side: a half of each and the two lines that touch both."""
    (_, x, y, a, b), (_, u, _, _, _) = p.parts
    halves = []
    for centre, start in ((u, -pi / 2), (x, pi / 2)):
        elips = gp_Elips(gp_Ax2(gp_Pnt(centre, y, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), a, b)
        halves.append(BRepBuilderAPI_MakeEdge(elips, start, start + pi).Edge())
    lines = [BRepBuilderAPI_MakeEdge(spot((x, y - b)), spot((u, y - b))).Edge(),
             BRepBuilderAPI_MakeEdge(spot((u, y + b)), spot((x, y + b))).Edge()]
    body = prism([halves[0], lines[1], halves[1], lines[0]])
    return BRepBuilderAPI_NurbsConvert(merged(body), True).Shape()


SHAPE = '''
module shape(p) {
    if (p[0] == 0) translate([p[1], p[2]]) circle(p[3]);
    else if (p[0] == 1) translate([p[1], p[2]]) scale([p[3], p[4]]) circle(1);
    else polygon([for (i = [0 : (len(p) - 1) / 2 - 1]) [p[1 + 2 * i], p[2 + 2 * i]]]);
}
'''


def scad(points=False):
    more = 'polygon(points);' if points else ''
    return 'linear_extrude(10) hull() { for (p = parts) shape(p); %s }' % more + SHAPE


def volume(area, **more):
    return dict(volume=HEIGHT * area, **more)


def two(r, s, d):
    """The area of the hull of two discs d apart."""
    a = math.acos((r - s) / d)
    return r * r * (pi - a) + s * s * a + (r + s) * d * sin(a)


def box(x, y, w, h):
    return [2, x, y, x + w, y, x + w, y + h, x, y + h]


def case(name, why, parts, points=None, occt=hand, fn=(192, 384, 768), **more):
    given = dict(parts=parts) if points is None else dict(parts=parts, points=points)
    return Case(name, why, given, occt=occt, scad=scad(points is not None), fn=fn, **more)


CASES = [
    case('two_discs', 'The belt around a large and a small pulley; the lines touch, not cross.',
         [[0, 0, 0, 12], [0, 40, 0, 5]], formula=lambda p: volume(two(12, 5, 40), faces=6, bodies=1)),
    case('three_discs', 'Three pulleys of different sizes, none on one line.',
         [[0, 0, 0, 10], [0, 45, 5, 6], [0, 20, 30, 8]]),
    case('disc_and_point', 'A sharp tip and two tangent lines to a disc.', [[0, 0, 0, 5]],
         [[13, 0], [0, 1], [0, -1]], formula=lambda p: volume(25 * (pi - math.acos(5 / 13)) + 5 * 13 * sin(
             math.acos(5 / 13)))),
    case('one_disc', 'A disc that holds everything else comes back whole.',
         [[0, 0, 0, 9], [0, 3, 2, 4], box(-2, -2, 4, 4)], formula=lambda p: volume(81 * pi)),
    case('touching_discs', 'A small disc that touches the large one from inside.', [[0, 0, 0, 9], [0, 5, 0, 4]],
         formula=lambda p: volume(81 * pi)),
    case('crossing_discs', 'Equal discs that cross: a slot.', [[0, 0, 0, 6], [0, 4, 0, 6]],
         formula=lambda p: volume(36 * pi + 48)),
    case('four_discs', 'A rounded rectangle from discs at its corners.',
         [[0, 0, 0, 3], [0, 30, 0, 3], [0, 30, 20, 3], [0, 0, 20, 3]],
         formula=lambda p: volume(600 + 100 * 3 + 9 * pi, faces=10)),
    case('notch', 'A polygon with a notch: the hull bridges it.',
         [[2, 0, 0, 6, 0, 6, 2, 2, 2, 2, 8, 0, 8]], formula=lambda p: volume(36, faces=7)),
    case('squares', 'Two squares apart from each other.', [box(0, 0, 4, 4), box(10, 5, 3, 3)]),
    case('square_and_disc', 'A disc whose top is level with a side of the square: a tangent that lies on a side.',
         [box(0, 0, 10, 10), [0, 20, 5, 5]], formula=lambda p: volume(100 + 100 + 25 * pi / 2)),
    case('tiny_and_huge', 'A disc of half a millimetre just beyond a disc of 100.', [[0, 0, 0, 100], [0, 100, 0, 0.5]],
         formula=lambda p: volume(two(100, 0.5, 100))),
    case('far_away', 'Two discs far from the origin.', [[0, 150, -90, 3], [0, 160, -90, 1]],
         formula=lambda p: volume(two(3, 1, 10))),
    case('two_ellipses', 'Equal ellipses side by side.', [[1, 0, 0, 8, 3], [1, 30, 0, 8, 3]], occt=two_ellipses,
         formula=lambda p: volume(pi * 24 + 30 * 6)),
    Case('ellipse_and_disc', 'A lines-and-curves hull of an ellipse and a disc.', dict(parts=[[1, 0, 0, 10, 4],
         [0, 16, 3, 2]]), scad=scad(), no_occt='OpenCascade has no common tangent of an ellipse and a circle to build from',
         fn=(192, 384, 768)),
    Case('on_one_line', 'Points on one line have no hull with an area.', dict(parts=[], points=[[0, 0], [1, 1], [2, 2]]),
         occt=lambda p: body_of([(x, y, 0.0) for x, y in p.points]), refused=True),
]
