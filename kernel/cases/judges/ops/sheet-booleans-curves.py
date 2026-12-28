# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Curves divided by solids, surface bodies and each other: the pieces and how long they are in, on and outside.

Parameters: `curves` curves, each a word `c0` with its numbers `p0` (line: two points; arc: centre, radius, two angles,
axis, x direction; ellipse: centre, two radii, two angles, axis, x direction; spline: the points of a cubic one), and
`n` bodies `k0` with `b0` (block: size, lowest corner; ball: radius, centre; pin: radius, height, foot, direction; cone:
two radii, height, foot, direction; torus: two radii, centre; sheet: a corner and two sides; tube: a round wall by
centre, radius and two heights). `base` is a place near them: the centres of the pieces are told from there.

The pieces of curve i are numbered by the place of their centre. For each: `len`, `x`, `y`, `z`, and `in` and `on`,
which add 1, 2, 4 for the first, second, third body. `in_length0` is what lies inside of body 0 of all curves.
"""
import math

import numpy as np
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepAlgoAPI import BRepAlgoAPI_BuilderAlgo
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeVertex
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.Geom import Geom_BSplineCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.TopAbs import TopAbs_EDGE, TopAbs_IN, TopAbs_ON
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Circ, gp_Elips, gp_Pnt

import occt
from judge import Case

SIDE = 0.5      # OpenSCAD: a straight line is a square rod so thick; its volume in a flat body tells the length


def spline(v):
    poles = [v[i:i + 3] for i in range(0, len(v), 3)]
    points = TColgp_Array1OfPnt(1, len(poles))
    for i, p in enumerate(poles):
        points.SetValue(i + 1, gp_Pnt(*map(float, p)))
    spans = len(poles) - 3
    knots, times = TColStd_Array1OfReal(1, spans + 1), TColStd_Array1OfInteger(1, spans + 1)
    for i in range(spans + 1):
        knots.SetValue(i + 1, float(i))
        times.SetValue(i + 1, 4 if i in (0, spans) else 1)
    return Geom_BSplineCurve(points, knots, times, 3)


def edge_of(kind, v):
    try:
        return made(kind, v)
    except Exception as error:      # OpenCascade says in many ways that it makes no edge
        raise occt.Refused('no edge: %s' % error) from None


def made(kind, v):
    if kind == 'line':
        return occt.line(v[:3], v[3:6])
    if kind == 'spline':
        return BRepBuilderAPI_MakeEdge(spline(v)).Edge()
    if kind == 'arc':
        curve, turn = gp_Circ(occt.frame(v[:3], v[6:9], v[9:12]), float(v[3])), v[4:6]
    else:
        curve, turn = gp_Elips(occt.frame(v[:3], v[7:10], v[10:13]), float(v[3]), float(v[4])), v[5:7]
    return BRepBuilderAPI_MakeEdge(curve, math.radians(turn[0]), math.radians(turn[1])).Edge()


def body_of(kind, v):
    if kind == 'block':
        return occt.box(v[:3], v[3:6])
    if kind == 'ball':
        return occt.sphere(v[0], v[1:4])
    if kind == 'pin':
        return occt.cylinder(v[0], v[1], v[2:5], v[5:8])
    if kind == 'cone':
        return occt.cone(v[0], v[1], v[2], v[3:6], v[6:9])
    if kind == 'torus':
        return occt.torus(v[0], v[1], v[2:5])
    if kind == 'sheet':
        o, a, b = np.array(v[:3], float), np.array(v[3:6], float), np.array(v[6:9], float)
        return occt.polygon([o, o + a, o + a + b, o + b])
    cx, cy, r, low, high = v
    circle = gp_Circ(occt.frame((cx, cy, low)), float(r))
    return occt.extrude(BRepBuilderAPI_MakeEdge(circle).Edge(), (0, 0, high - low))


def point(p):
    return BRepBuilderAPI_MakeVertex(gp_Pnt(p.X(), p.Y(), p.Z())).Vertex()


def pieces(p):
    """(curve, length, centre, in, on) of every piece."""
    edges = [edge_of(getattr(p, 'c%d' % i), getattr(p, 'p%d' % i)) for i in range(p.curves)]
    bodies = [body_of(getattr(p, 'k%d' % i), getattr(p, 'b%d' % i)) for i in range(p.n)]
    work = BRepAlgoAPI_BuilderAlgo()
    arguments = TopTools_ListOfShape()
    for s in edges + bodies:
        arguments.Append(s)
    work.SetArguments(arguments)
    work.Build()
    if not work.IsDone():
        raise occt.Refused('OpenCascade cannot divide these curves')
    found = []
    for number, edge in enumerate(edges):
        parts = list(work.Modified(edge)) or [edge]
        parts = [e for e in (occt.CAST[TopAbs_EDGE](s) for s in parts) if not BRep_Tool.Degenerated_s(e)]
        each = []
        for part in parts:
            curve = BRepAdaptor_Curve(part)
            first, last = curve.FirstParameter(), curve.LastParameter()
            props = occt.length_of(part)
            middle = point(curve.Value(first + 0.47 * (last - first)))
            inside = on = 0
            for j, body in enumerate(bodies):
                if occt.solids(body):
                    where = BRepClass3d_SolidClassifier(occt.solids(body)[0])
                    where.Perform(curve.Value(first + 0.47 * (last - first)), 1e-6)
                    inside += (where.State() == TopAbs_IN) << j
                    on += (where.State() == TopAbs_ON) << j
                else:
                    on += (occt.distance(middle, body) < 1e-6) << j
            # The length by its own method: the one of GProp is off by 1e-5 on half an ellipse.
            length = GCPnts_AbscissaPoint.Length_s(curve, first, last, 1e-10)
            each.append((number, length, np.array(occt.centre_of(props)), inside, on, first, last))
        found += [f[:5] for f in whole_again(each, edge, edges, bodies, number)]
    return found, len(bodies)


def whole_again(each, edge, edges, bodies, number):
    """OpenCascade also ends a piece where a closed curve begins. Where nothing meets it there, the two are one."""
    curve = BRepAdaptor_Curve(edge)
    start, end = curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())
    if len(each) < 2 or start.Distance(end) > 1e-7:
        return each
    seam = point(start)
    others = [e for i, e in enumerate(edges) if i != number]
    others += [f for b in bodies for f in occt.parts(b, occt.TopAbs_FACE)]
    if any(occt.distance(seam, other) < 1e-6 for other in others):
        return each
    a = min(range(len(each)), key=lambda i: each[i][5])
    b = max(range(len(each)), key=lambda i: each[i][6])
    one, two = each[a], each[b]
    length = one[1] + two[1]
    joined = (number, length, (one[1] * one[2] + two[1] * two[2]) / length, one[3], one[4], 0, 0)
    return [f for i, f in enumerate(each) if i not in (a, b)] + [joined]


def table(found, count, curves, base):
    """The numbers of the pieces (curve, length, centre, in, on)."""
    out = {'pieces': len(found)}
    for i in range(curves):
        own = sorted((f for f in found if f[0] == i), key=lambda f: [round(float(c - o), 5) for c, o in zip(f[2], base)])
        out['pieces%d' % i] = len(own)
        for k, (_, length, centre, inside, on) in enumerate(own):
            tag = '%d_%d' % (i, k)
            out['len' + tag] = length
            out.update({a + tag: float(c - o) for a, c, o in zip('xyz', centre, base)})
            out['in' + tag], out['on' + tag] = inside, on
    for j in range(count):
        out['in_length%d' % j] = sum(f[1] for f in found if f[3] >> j & 1)
        out['on_length%d' % j] = sum(f[1] for f in found if f[4] >> j & 1)
        out['out_length%d' % j] = sum(f[1] for f in found if not (f[3] | f[4]) >> j & 1)
    out['in_total'] = sum(out['in_length%d' % j] for j in range(count))
    return out


def divided(p):
    found, count = pieces(p)
    return table(found, count, p.curves, np.array(getattr(p, 'base', (0, 0, 0)), float))


def rods(given, over):
    """Each straight line as a rod cut to each flat block, the cuts side by side. A rod is `over` longer at both ends
    where the line ends on a face, so that the face cuts it off and not its end."""
    text, k = [], 0
    for i in range(given['curves']):
        a, b = np.array(given['p%d' % i][:3], float), np.array(given['p%d' % i][3:6], float)
        way = (b - a) / np.linalg.norm(b - a)
        a, b = a - over * way, b + over * way
        d, length = b - a, float(np.linalg.norm(b - a))
        for j in range(given['n']):
            text.append('translate([0, 0, %d]) intersection() { translate([%r, %r, %r]) '
                        'rotate([0, %r, %r]) translate([%r, %r, 0]) cube([%r, %r, %r]); '
                        'translate([b%d[3], b%d[4], b%d[5]]) cube([b%d[0], b%d[1], b%d[2]]); }'
                        % (k * 200, *map(float, a), math.degrees(math.acos(d[2] / length)),
                           math.degrees(math.atan2(d[1], d[0])), -SIDE / 2, -SIDE / 2, SIDE, SIDE, length,
                           j, j, j, j, j, j))
            k += 1
    return '\n'.join(text)


def case(name, why, curves, bodies=(), rod=None, base=None, **more):
    given = dict(curves=len(curves), n=len(bodies))
    for i, (kind, numbers) in enumerate(curves):
        given.update({'c%d' % i: kind, 'p%d' % i: numbers})
    for i, (kind, numbers) in enumerate(bodies):
        given.update({'k%d' % i: kind, 'b%d' % i: numbers})
    if base:
        given['base'] = base
    if rod is not None:
        more.update(scad=rods(given, rod), scad_is=lambda m: {'in_total': m.volume / SIDE ** 2})
    else:
        more.setdefault('no_scad', 'OpenSCAD has no curves; a rod tells a length only across flat faces')
    return Case(name, why, given, occt=divided, **more)


def line(a, b):
    return ('line', [*a, *b])


def arc(centre, r, start=0, end=360, axis=(0, 0, 1), along=(1, 0, 0)):
    return ('arc', [*centre, r, start, end, *axis, *along])


def ellipse(centre, major, minor, start=0, end=360, axis=(0, 0, 1), along=(1, 0, 0)):
    return ('ellipse', [*centre, major, minor, start, end, *axis, *along])


def wavy(*points):
    return ('spline', [c for p in points for c in p])


def block(size, at=(0, 0, 0)):
    return ('block', [*size, *at])


def ball(r, at=(0, 0, 0)):
    return ('ball', [r, *at])


def pin(r, h, at, way=(0, 0, 1)):
    return ('pin', [r, h, *at, *way])


def cone(r1, r2, h, at, way=(0, 0, 1)):
    return ('cone', [r1, r2, h, *at, *way])


def sheet(corner, one, two):
    return ('sheet', [*corner, *one, *two])


TEN = block((10, 10, 10))
chord = lambda r, d: 2 * math.sqrt(r * r - d * d)

CASES = [
    case('curves_through_block', 'A line straight through a block: three pieces.', [line((-5, 4, 6), (15, 4, 6))], [TEN],
         rod=0, formula=lambda p: {'pieces': 3, 'in_length0': 10, 'out_length0': 10}),
    case('curves_slanted', 'A slanted line through two blocks that overlap: five pieces.',
         [line((-4, 2, 1), (20, 9, 12))], [TEN, block((10, 10, 10), (6, 2, 3))], rod=0),
    case('curves_ball_and_wall', 'A line through a ball and then across a flat wall.', [line((-10, 3, 0), (10, 3, 0))],
         [ball(5), sheet((8, -3, -3), (0, 7, 0), (0, 0, 6))],
         formula=lambda p: {'pieces': 4, 'in_length0': 8, 'out_length0': 12}),
    case('curves_tangent_ball', 'A line that only touches a ball is divided where it does.',
         [line((-10, 5, 0), (10, 5, 0))], [ball(5)], formula=lambda p: {'pieces': 2, 'in_length0': 0, 'len0_0': 10}),
    case('curves_tangent_pin', 'A line that touches a pin from outside.', [line((-10, 3, 4), (6, 3, 4))],
         [pin(3, 10, (0, 0, 0))], formula=lambda p: {'pieces': 2, 'len0_0': 10, 'len0_1': 6}),
    case('curves_along_face', 'A line that runs on the top of a block and beyond.', [line((-5, 3, 10), (15, 7, 10))],
         [TEN], formula=lambda p: {'pieces': 3, 'on_length0': math.hypot(10, 2), 'in_length0': 0}),
    case('curves_along_edge', 'A line that runs along an edge of a block.', [line((-5, 0, 10), (15, 0, 10))], [TEN],
         formula=lambda p: {'pieces': 3, 'on_length0': 10, 'out_length0': 10}),
    case('curves_through_corners', 'A line through two opposite corners of a block.', [line((-5, -5, -5), (15, 15, 15))],
         [TEN], formula=lambda p: {'pieces': 3, 'in_length0': 10 * math.sqrt(3)}),
    case('curves_on_ruling', 'A line that lies on the round face of a pin.', [line((0, 4, -5), (0, 4, 15))],
         [pin(4, 10, (0, 0, 0))], formula=lambda p: {'pieces': 3, 'on_length0': 10, 'out_length0': 10}),
    case('curves_circle_block', 'A circle that crosses two side faces of a block.', [arc((0, 5, 5), 6)],
         [block((10, 20, 10), (0, -5, 0))],
         formula=lambda p: {'pieces': 2, 'in_length0': 6 * math.pi, 'out_length0': 6 * math.pi}),
    case('curves_circle_touches', 'A circle that touches a face of a block from outside in one point.',
         [arc((-4, 5, 5), 4)], [TEN], formula=lambda p: {'pieces': 1, 'out_length0': 8 * math.pi}),
    case('curves_circle_on_pin', 'A circle all on the round face of a pin: nothing divides it.', [arc((0, 0, 4), 3)],
         [pin(3, 10, (0, 0, 0))], formula=lambda p: {'pieces': 1, 'on_length0': 6 * math.pi}),
    case('curves_circle_on_ball', 'A great circle of a ball through a block: on the ball, partly in the block.',
         [arc((0, 0, 0), 5, axis=(0, 1, 1), along=(1, 0, 0))], [ball(5), block((20, 20, 20), (-10, -10, 0))],
         formula=lambda p: {'pieces': 2, 'on_length0': 10 * math.pi, 'in_length1': 5 * math.pi}),
    case('curves_arc_on_face', 'An arc on the top of a block that leaves over an edge.',
         [arc((0, 5, 10), 4, -135, 135)], [TEN], formula=lambda p: {'on_length0': 4 * math.pi}),
    case('curves_ellipse_ball', 'An ellipse through a ball.', [ellipse((0, 0, 1), 10, 4, 0, 360, (0, 0, 1))],
         [ball(6)]),
    case('curves_spline_block', 'A cubic spline in and out of a block and a pin.',
         [wavy((-5, 5, 5), (3, 20, 4), (7, -12, 6), (11, 16, 5), (16, 5, 5))], [TEN, pin(2, 20, (8, 5, -5))]),
    case('curves_torus', 'A line through a ring: four crossings.', [line((-12, 0.5, 0), (12, 0.5, 0))],
         [('torus', [6, 2, 0, 0, 0])]),
    case('curves_cone_tip', 'A line across the tip of a cone.', [line((-5, 0, 6), (5, 0, 6))], [cone(4, 0, 6, (0, 0, 0))],
         formula=lambda p: {'pieces': 2, 'len0_0': 5, 'len0_1': 5, 'in_length0': 0}),
    case('curves_ball_poles', 'A line through the two poles of a ball, where the face of a turned body has a point.',
         [line((0, 0, -9), (0, 0, 9))], [ball(5)], formula=lambda p: {'pieces': 3, 'in_length0': 10}),
    case('curves_pole_touch', 'A line that touches a ball in its pole.', [line((-6, 0, 5), (6, 0, 5))], [ball(5)],
         formula=lambda p: {'pieces': 2, 'len0_0': 6, 'out_length0': 12}),
    case('curves_cone_ruling', 'A line along the slanted face of a cone up to its tip and on.',
         [line((6, 0, -3), (-2, 0, 9))], [cone(4, 0, 6, (0, 0, 0))],
         formula=lambda p: {'pieces': 3, 'on_length0': math.hypot(4, 6)}),
    case('curves_cone_axis', 'A line along the axis of a cone, through its base and its tip.',
         [line((0, 0, -3), (0, 0, 9))], [cone(4, 0, 6, (0, 0, 0))], formula=lambda p: {'pieces': 3, 'in_length0': 6}),
    case('curves_tube', 'A circle and a line across a round wall without caps.',
         [arc((5, 0, 0), 5), line((-10, 1, 0), (10, 1, 0))], [('tube', [0, 0, 5, -3, 3])]),
    case('curves_three_bodies', 'A line through a ball, a pin and a block that overlap: round on round.',
         [line((-12, 0.5, 1), (20, 0.5, 1))], [ball(5), pin(3, 12, (-1, 0, 0), (1, 0, 0)), block((8, 8, 8), (7, -4, -4))]),
    case('curves_cross', 'Three curves and no body divide each other.',
         [line((-8, 0, 0), (8, 0, 0)), line((1, -8, 0), (1, 8, 0)), arc((0, 0, 0), 5)], [],
         formula=lambda p: {'pieces0': 4, 'pieces1': 4, 'pieces2': 4}),
    case('curves_touch_each_other', 'Two circles that touch, and a line that touches both.',
         [arc((-3, 0, 0), 3, 0, 360, (0, 0, 1), (0, 1, 0)), arc((3, 0, 0), 3, 0, 360, (0, 0, 1), (0, 1, 0)),
          line((-9, 3, 0), (9, 3, 0))], [], formula=lambda p: {'pieces0': 2, 'pieces1': 2, 'pieces2': 3}),
    case('curves_overlap', 'Two lines on each other in part.',
         [line((0, 0, 0), (10, 0, 0)), line((6, 0, 0), (18, 0, 0))], [],
         formula=lambda p: {'pieces': 4, 'pieces0': 2, 'pieces1': 2}),
    case('curves_never_meets', 'One line inside of a block and one far from it: nothing divides them.',
         [line((2, 2, 2), (8, 7, 6)), line((20, 0, 0), (30, 0, 0))], [TEN], rod=0,
         formula=lambda p: {'pieces': 2, 'in_length0': math.sqrt(77)}),
    case('curves_ends_on_faces', 'A line that begins and ends on faces of a block is not divided.',
         [line((0, 4, 4), (10, 6, 7))], [TEN], rod=1,
         formula=lambda p: {'pieces': 1, 'in_length0': math.sqrt(113)}),
    case('curves_tiny_slab', 'A line of a metre through a slab a thousandth of a millimetre thick.',
         [line((0, 1, 1), (1000, 1, 1))], [block((0.001, 10, 10), (700, -4, -4))],
         formula=lambda p: {'pieces': 3, 'in_length0': 0.001, 'out_length0': 999.999}),
    case('curves_far_away', 'A line and a circle through a pin five metres from the origin.',
         [line((4990, 5001, 5005), (5010, 5001, 5005)), arc((5004, 5000, 5005), 4)], [pin(5, 10, (5000, 5000, 5000))],
         base=[5000, 5000, 5000],
         formula=lambda p: {'in_length0': chord(5, 1) + 8 * math.acos(7 / 32)}),
    case('curves_no_length', 'A line from a point to itself is refused.', [line((1, 2, 3), (1, 2, 3))], [TEN],
         refused=True),
]
