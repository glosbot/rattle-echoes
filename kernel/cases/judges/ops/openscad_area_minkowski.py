# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Minkowski sum of flat areas, pushed up by 10 mm so that it can be measured.

`a` and `b` are lists of parts: [0, x, y, r] a disc, [2, x, y, x, y, ...] a convex polygon, [3, x, y, a, b] an ellipse.
Each area is the union of its parts, which OpenSCAD takes too. OpenCascade has no Minkowski sum: it joins the sums of
all pairs of parts, each built from tangent lines and arcs (`openscad_area_hull.py`), which is a second way of its own.
Cases whose shape is no union of convex parts use its offset with round corners or are built by hand.
"""
import importlib.machinery
import importlib.util
import math
import os
from math import pi

from judge import Case
from occt import TopoDS, BRepBuilderAPI_MakeEdge, compound, cut, extrude, join, merged, spot
from OCP.BRepBuilderAPI import BRepBuilderAPI_NurbsConvert
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffset
from OCP.GeomAbs import GeomAbs_Arc
from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt


def helpers(name):
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), name)
    loader = importlib.machinery.SourceFileLoader(name.replace('.py', '_helpers'), path)
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    return module


hull = helpers('openscad_area_hull.py')


def by_pairs(p):
    sums = []
    for one in p.a:
        for other in p.b:
            circles = [(x + u, y + v, r + s) for x, y, r in hull.circles_of(one) for u, v, s in hull.circles_of(other)]
            sums.append(hull.body_of(circles))
    return merged(sums[0] if len(sums) == 1 else join(*sums))


def rounded(p):
    """The first area, one polygon with the arc of a notch, moved out by the radius of the disc."""
    wire = hull.BRepBuilderAPI_MakeWire()
    for piece in notch_pieces(p):
        wire.Add(hull.edge(piece))
    maker = BRepOffsetAPI_MakeOffset()
    maker.Init(GeomAbs_Arc, False)
    maker.AddWire(wire.Wire())
    maker.Perform(float(p.b[0][3]))
    face = hull.BRepBuilderAPI_MakeFace(TopoDS.Wire_s(maker.Shape()), True).Face()
    return merged(extrude(face, (0, 0, hull.HEIGHT)))


def notch_pieces(p):
    """A rectangle, the first row of `a`, with a half disc, the second, cut out of its upper side."""
    _, x, y, u, _, _, t, _, _ = p.a[0]
    _, cx, cy, r = p.a[1]
    return [('line', (x, y), (u, y)), ('line', (u, y), (u, t)), ('line', (u, t), (cx + r, cy)),
            ('arc', cx, cy, r, -pi, 0), ('line', (cx - r, cy), (x, t)), ('line', (x, t), (x, y))]


def ring_sum(p):
    """A ring, the first disc of `a` without the second, and a disc: a ring again, or a disc."""
    r, outer, inner = p.b[0][3], p.a[0][3], p.a[1][3]
    body = hull.body_of([(0.0, 0.0, float(outer + r))])
    if r < inner:
        body = cut(body, hull.body_of([(0.0, 0.0, float(inner - r))]))
    return merged(body)


def ellipse_square(p):
    """An ellipse moved along the sides of a square: four quarters and four lines."""
    (_, x, y, a, b), = p.a
    (_, u, v, _, _, s, t, _, _), = p.b
    edges = []
    corners = [(s, v), (s, t), (u, t), (u, v)]
    elips = lambda c: gp_Elips(gp_Ax2(gp_Pnt(x + c[0], y + c[1], 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), a, b)
    place = lambda c, angle: (x + c[0] + a * math.cos(angle), y + c[1] + b * math.sin(angle))
    for k, corner in enumerate(corners):
        start = (k - 1) * pi / 2
        edges.append(BRepBuilderAPI_MakeEdge(elips(corner), start, start + pi / 2).Edge())
        following = corners[(k + 1) % 4]
        edges.append(BRepBuilderAPI_MakeEdge(spot(place(corner, start + pi / 2)), spot(place(following, start + pi / 2))).Edge())
    return BRepBuilderAPI_NurbsConvert(merged(hull.prism(edges)), True).Shape()


SHAPE = '''
module shape(p) {
    if (p[0] == 0) translate([p[1], p[2]]) circle(p[3]);
    else if (p[0] == 3) translate([p[1], p[2]]) scale([p[3], p[4]]) circle(1);
    else polygon([for (i = [0 : (len(p) - 1) / 2 - 1]) [p[1 + 2 * i], p[2 + 2 * i]]]);
}
'''
SCAD = '''linear_extrude(10) minkowski() { union() { for (p = a) shape(p); } union() { for (p = b) shape(p); } }
''' + SHAPE
NOTCH = '''linear_extrude(10) minkowski() {
    difference() { shape(a[0]); shape(a[1]); }
    shape(b[0]);
}
''' + SHAPE
RING = '''linear_extrude(10) minkowski() { difference() { shape(a[0]); shape(a[1]); } shape(b[0]); }
''' + SHAPE


def box(x, y, w, h):
    return [2, x, y, x + w, y, x + w, y + h, x, y + h]


def volume(area, **more):
    return dict(volume=hull.HEIGHT * area, **more)


def case(name, why, a, b, occt=by_pairs, scad=SCAD, **more):
    return Case(name, why, dict(a=a, b=b), occt=occt, scad=scad, **more)


# A frame of 30 by 20 with walls of 5, as four bars.
FRAME = [box(0, 0, 30, 5), box(0, 15, 30, 5), box(0, 0, 5, 20), box(25, 0, 5, 20)]
# An L and a small triangle.
ELL = [box(0, 0, 8, 3), box(0, 0, 3, 9)]
TRIANGLE = [2, 0, 0, 2, 0.5, 1, 2]

CASES = [
    case('squares', 'Two rectangles: the sum of their sides.', [box(0, 0, 10, 6)], [box(1, 1, 3, 2)],
         formula=lambda p: volume(13 * 8, faces=6)),
    case('triangle_and_square', 'Parallel sides and others.', [[2, 0, 0, 12, 1, 3, 9]], [box(0, 0, 2, 2)]),
    case('two_discs', 'Two discs give one of the sum of their radii.', [[0, 0, 0, 5]], [[0, 20, 3, 2]],
         formula=lambda p: volume(49 * pi)),
    case('square_and_disc', 'Round corners of the radius of the disc.', [box(0, 0, 10, 10)], [[0, 0, 0, 2]],
         formula=lambda p: volume(180 + 4 * pi, faces=10)),
    case('ell_and_triangle', 'An L that is not convex.', ELL, [TRIANGLE]),
    case('ell_and_disc', 'An inner corner stays sharp.', ELL, [[0, 0, 0, 1.5]]),
    case('two_ells', 'Two L shapes.', ELL, [box(0, 0, 2, 1), box(0, 0, 1, 3)]),
    case('frame_and_square', 'A hole that gets smaller.', FRAME, [box(0, 0, 3, 3)],
         formula=lambda p: volume(33 * 23 - 17 * 7)),
    case('frame_closes', 'A square as wide as the hole closes it exactly.', FRAME, [box(0, 0, 10, 10)],
         formula=lambda p: volume(40 * 30, bodies=1, faces=6)),
    case('slot_closes', 'A square exactly fills the gap between two bars.', [box(0, 0, 10, 4), box(0, 6, 10, 4)],
         [box(0, 0, 2, 2)], formula=lambda p: volume(12 * 12, bodies=1)),
    case('discs_and_disc', 'A shape of arcs with inner corners.', [[0, 0, 0, 6], [0, 9, 0, 5], [0, 4, 8, 4]],
         [[0, 0, 0, 2]]),
    case('discs_and_square', 'Arcs moved along the sides of a square.', [[0, 0, 0, 6], [0, 9, 0, 5]], [box(0, 0, 3, 3)]),
    case('tiny_on_huge', 'A disc of a tenth of a millimetre on a rectangle of 90 by 60.', [box(0, 0, 90, 60)],
         [[0, 0, 0, 0.1]], formula=lambda p: volume(5400 + 300 * 0.1 + pi * 0.01), fn=(192, 384, 768)),
    case('far_away', 'Far from the origin.', [box(2000, -3000, 10, 10)], [[0, 4000, 1000, 1]],
         formula=lambda p: volume(140 + pi)),
    case('ellipse_and_square', 'An ellipse moved along a square.', [[3, 0, 0, 8, 3]], [box(0, 0, 2, 2)],
         occt=ellipse_square, formula=lambda p: volume(24 * pi + 4 + 32 + 12)),
    case('ring_and_disc', 'A hole that the disc does not fill stays.', [[0, 0, 0, 10], [0, 0, 0, 6]], [[0, 0, 0, 2]],
         occt=ring_sum,
         scad=RING, formula=lambda p: volume(pi * (144 - 16), faces=4)),
    case('ring_filled', 'A disc larger than the hole fills it.', [[0, 0, 0, 10], [0, 0, 0, 6]], [[0, 0, 0, 7]],
         occt=ring_sum,
         scad=RING, formula=lambda p: volume(pi * 289, faces=3)),
    case('arc_notch', 'A concave arc and a disc: the arc gets a smaller radius.', [box(0, 0, 20, 10), [0, 10, 10, 6]],
         [[0, 0, 0, 2]], occt=rounded, scad=NOTCH, formula=lambda p: volume(296 - 2 * pi)),
    Case('no_area', 'A line has no inside to move.', dict(a=[[2, 0, 0, 5, 0]], b=[[0, 0, 0, 1]]),
         occt=lambda p: hull.body_of(hull.circles_of(p.a[0])), refused=True),
]
