# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Ruled surfaces: strips of straight lines from the edges of a face, and between two curves."""
from math import atan2, cos, hypot, pi, sin, sqrt

from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_Sewing
from OCP.BRepFill import BRepFill
from OCP.BRepPrimAPI import BRepPrimAPI_MakeCone
from OCP.GeomAbs import GeomAbs_Cone
from OCP.GeomAPI import GeomAPI_Interpolate
from OCP.TColStd import TColStd_HArray1OfReal
from OCP.TColgp import TColgp_HArray1OfPnt
from OCP.gp import gp_Circ, gp_Pnt

import occt
from judge import Case
from occt import cone, cut, cylinder, disc, faces, frame, join, line, moved, polygon
from ops.sheets_help import around, ring_disc, round_side, scad_like, walls


def sewn(*shapes):
    maker = BRepBuilderAPI_Sewing(1e-6)
    for shape in shapes:
        for face in faces(shape):
            maker.Add(face)
    maker.Perform()
    return maker.SewedShape()


def through(points, closed):
    """An edge that is a spline through points with even parameters. Left alone, OpenCascade would take the distances
    between the points as parameters, and lines between two such edges would join other places."""
    row = TColgp_HArray1OfPnt(1, len(points))
    for i, p in enumerate(points):
        row.SetValue(i + 1, gp_Pnt(*map(float, p)))
    even = TColStd_HArray1OfReal(1, len(points) + closed)
    for i in range(len(points) + closed):
        even.SetValue(i + 1, i / 64)
    maker = GeomAPI_Interpolate(row, even, closed, 1e-9)
    maker.Perform()
    return BRepBuilderAPI_MakeEdge(maker.Curve()).Edge()


def strip(ends, start, end, closed=False, count=400):
    """The strip through lines whose two ends a function gives."""
    places = [ends(start + (end - start) * i / count) for i in range(count if closed else count + 1)]
    return BRepFill.Face_s(*(through([place[i] for place in places], closed) for i in (0, 1)))


def rectangle(x, y, a, b, z=0):
    return polygon([(x, y, z), (a, y, z), (a, b, z), (x, b, z)])


def grown(corners, r):
    """A flat outline with round corners that lies `r` around another one."""
    face = polygon(corners)
    bars = []
    for (x, y), (a, b) in zip(corners, corners[1:] + corners[:1]):
        dx, dy = (b - y) * r / hypot(a - x, b - y), (x - a) * r / hypot(a - x, b - y)
        bars += [polygon([(x + dx, y + dy), (a + dx, b + dy), (a - dx, b - dy), (x - dx, y - dy)]), disc(r, (x, y, 0))]
    return cut(join(face, *bars), face)


def leaning(x, y, out, high):
    """Four strips around a rectangle that lean outwards, and a quarter of a cone at each corner."""
    sides = [polygon([(0, 0, 0), (x, 0, 0), (x, -out, high), (0, -out, high)]),
             polygon([(x, 0, 0), (x, y, 0), (x + out, y, high), (x + out, 0, high)]),
             polygon([(x, y, 0), (0, y, 0), (0, y + out, high), (x, y + out, high)]),
             polygon([(0, y, 0), (0, 0, 0), (-out, 0, high), (-out, y, high)])]
    for (a, b), way in zip([(0, 0), (x, 0), (x, y), (0, y)], [(-1, 0), (0, -1), (1, 0), (0, 1)]):
        maker = BRepPrimAPI_MakeCone(frame((a, b, 0), (0, 0, 1), (*way, 0)), 0.0, float(out), float(high), pi / 2)
        sides.append(round_part(maker.Shape()))
    return sewn(*sides)


def round_part(solid):
    """The round side of a quarter of a cone."""
    return [f for f in faces(solid) if BRepAdaptor_Surface(f).GetType() == GeomAbs_Cone][0]


def trapezes(x, y, out, high):
    low = [(0, 0, 0), (x, 0, 0), (x, y, 0), (0, y, 0)]
    top = [(-out, -out, high), (x + out, -out, high), (x + out, y + out, high), (-out, y + out, high)]
    return sewn(*(polygon([low[i], low[(i + 1) % 4], top[(i + 1) % 4], top[i]]) for i in range(4)))


def curve(c):
    """Six numbers are a line, nine an arc: its centre, its axis, its radius and two angles from the x axis on; twelve
    also say, behind the axis, from where the angles count."""
    if len(c) == 6:
        return line(c[:3], c[3:])
    along, (r, start, end) = c[6:-3] or (1, 0, 0), c[-3:]
    return BRepBuilderAPI_MakeEdge(gp_Circ(frame(c[:3], c[3:6], along), float(r)), float(start), float(end)).Edge()


def between(p):
    return BRepFill.Face_s(curve(p.one), curve(p.two))


def case(name, why, sheet, s, length, how, area, like=None, *, lean='along', angle=0, way=(0, 0, 1), bend='round',
         take=((),), plane=(),
         no_scad='the lines are no part of the skin of a solid that it makes'):
    given = dict(sheet=sheet, s=s, length=length, lean=lean, angle=angle, way=list(way), bend=bend,
                 take=[list(p) for p in take], plane=list(plane))
    scad, means = scad_like(*like) if like else (None, None)
    more = {} if scad else dict(no_scad=no_scad)
    return Case(name, why, given, occt=lambda _: how(), scad=scad, scad_is=means, formula=lambda p: {'area': area}, **more)


def joined(name, why, one, two, area=None, like=None, how=between):
    scad, means = scad_like(*like) if like else (None, None)
    more = {} if scad else dict(no_scad='the lines are no part of the skin of a solid that it makes')
    return Case(name, why, dict(sheet='between', one=one, two=two), occt=how, scad=scad, scad_is=means,
                formula=area and (lambda p: {'area': area}), **more)


def grid(f, a, b, n=600):
    """The integral over a rectangle, with three places of Gauss in each of n parts of x and one part of y."""
    nodes = [(0.5 - sqrt(0.15), 5 / 18), (0.5, 8 / 18), (0.5 + sqrt(0.15), 5 / 18)]
    parts = 20
    return sum(f(a * (i + u) / n, b * (j + v) / parts) * wu * wv for i in range(n) for j in range(parts)
               for u, wu in nodes for v, wv in nodes) * a * b / n / parts


H = sqrt(0.5)
PLATE = [0, 0, 8, 5]
L = [(0, 0), (9, 0), (9, 4), (4, 4), (4, 8), (0, 8)]


def collar(length):
    """Square to a tube of the radius 5 along its slanted end: z = 10 - 5 cos t."""
    def ends(t):
        z = 10 - 5 * cos(t)
        return (5 * cos(t), 5 * sin(t), z), ((5 + length) * cos(t), (5 + length) * sin(t), z)
    return strip(ends, 0, 2 * pi, True)


def collar_area(length):
    # For the edge (r cos t, r sin t, 10 - 5 cos t) the piece is hypot(r, 5 sin t); it is even in v up to degree 5
    nodes = [(0.5 - sqrt(0.15), 5 / 18), (0.5, 8 / 18), (0.5 + sqrt(0.15), 5 / 18)]
    return around(lambda t: sum(w * length * hypot(5 + v * length, 5 * sin(t)) for v, w in nodes))


def slanted(high):
    """The tube between two slanted planes."""
    whole = round_side(cylinder(5, 30, (0, 0, -5)))

    def block(z):
        return occt.extrude(polygon([(-50, -50, z + 50), (50, -50, z - 50), (50, 50, z - 50), (-50, 50, z + 50)]), 200)
    return cut(occt.common(whole, block(10)), block(10 + high))


def slot(r):
    return join(rectangle(0, -r, 8, r), disc(r), disc(r, (8, 0, 0)))


CASES = [
    case('plate_round', 'Around a plate in its own plane, with round corners.', 'plate', PLATE, 2,
         lambda: grown([(0, 0), (8, 0), (8, 5), (0, 5)], 2), 52 + 4 * pi,
         [('plate', [0, 0, 26, 2]), ('disc', [2])]),
    case('plate_sharp', 'The same with sharp corners.', 'plate', PLATE, 2,
         lambda: cut(rectangle(-2, -2, 10, 7), rectangle(*PLATE)), 68, [('plate', [0, 0, 26, 2]), ('plate', [0, 0, 4, 4])],
         bend='sharp'),
    case('plate_square', 'A wall around a plate.', 'plate', PLATE, 3,
         lambda: sewn(walls([(0, 0), (8, 0), (8, 5), (0, 5), (0, 0)], 3)), 78,
         [('walls', [3, 0, 0, 8, 0, 8, 5, 0, 5, 0, 0])], lean='square'),
    case('plate_one_edge', 'One edge alone.', 'plate', PLATE, 3, lambda: rectangle(8, 0, 11, 5), 15,
         [('plate', [0, 0, 3, 5])], take=[(8, 2.5, 0)]),
    case('plate_two_apart', 'Two edges that do not touch: two sheets.', 'plate', PLATE, 3,
         lambda: occt.compound([rectangle(8, 0, 11, 5), rectangle(-3, 0, 0, 5)]), 30, [('plate', [0, 0, 6, 5])],
         take=[(8, 2.5, 0), (0, 2.5, 0)]),
    case('plate_leaning', 'Half way up: a quarter of a cone at each corner.', 'plate', PLATE, 2,
         lambda: leaning(8, 5, 2 * H, 2 * H), 52 + 4 * pi * H, [('plate', [0, 0, 26, 2]), ('cone', [2 * H, 0, 2 * H])],
         lean='angle', angle=pi / 4),
    case('plate_hopper', 'Leaning outwards by 30 degrees from the upright, with sharp corners.', 'plate', PLATE, 4,
         lambda: trapezes(8, 5, 2, 4 * sin(pi / 3)), 104 + 32, None, lean='angle', angle=pi / 3, bend='sharp'),
    case('plate_roof', 'Back over the plate: the strips cut each other.', 'plate', PLATE, 2,
         lambda: trapezes(8, 5, -2 * H, 2 * H), 52 - 16 * H, None, lean='angle', angle=3 * pi / 4),
    case('plate_direction', 'All lines aslant in one direction.', 'plate', PLATE, 7,
         lambda: sewn(*(polygon([a, b, [q + w for q, w in zip(b, (2, 3, 6))], [q + w for q, w in zip(a, (2, 3, 6))]])
                        for a, b in [((0, 0, 0), (8, 0, 0)), ((8, 0, 0), (8, 5, 0)), ((8, 5, 0), (0, 5, 0)),
                                     ((0, 5, 0), (0, 0, 0))])),
         16 * hypot(3, 6) + 10 * hypot(2, 6), None, lean='direction', way=(2, 3, 6)),
    case('far_plate', 'Far away, with thin strips around a large plate.', 'far_plate', [1000, 1e5, -2e5, 3e4], 0.5,
         lambda: cut(rectangle(1e5 - 1000.5, -2e5 - 1000.5, 1e5 + 1000.5, -2e5 + 1000.5, 3e4),
                     rectangle(1e5 - 1000, -2e5 - 1000, 1e5 + 1000, -2e5 + 1000, 3e4)), 4001,
         bend='sharp', no_scad='it is too long for the place where the others lie beside each other'),
    case('disc_along', 'Around a disc: a flat ring.', 'disc', [6], 2, lambda: ring_disc(8, 6, 0), 28 * pi,
         [('flat_ring', [8, 6])]),
    case('disc_square', 'Square to a disc: a tube.', 'disc', [6], 5, lambda: round_side(cylinder(6, 5)), 60 * pi,
         [('tube', [6, 5])], lean='square'),
    case('disc_down', 'Square to its back.', 'disc', [6], 5, lambda: round_side(cylinder(6, 5, (0, 0, -5))), 60 * pi,
         [('tube', [6, 5])], lean='angle', angle=-pi / 2),
    case('disc_leaning', 'Leaning outwards: a cone.', 'disc', [6], 5, lambda: round_side(cone(6, 9, 4)), 75 * pi,
         [('cone', [6, 9, 4])], lean='angle', angle=atan2(4, 3)),
    case('disc_hat', 'As far as the tip: a cone without an upper border.', 'disc', [6], 10,
         lambda: round_side(cone(6, 0, 8)), 60 * pi, [('cone', [6, 0, 8])], lean='angle', angle=pi - atan2(8, 6)),
    case('disc_direction', 'A circle pushed aslant: a surface that is no tube.', 'disc', [6], 5,
         # Its own surface for this is integrated with too few places over a whole turn
         lambda: strip(lambda t: ((6 * cos(t), 6 * sin(t), 0), (6 * cos(t) + 3, 6 * sin(t), 4)), 0, 2 * pi, True),
         around(lambda t: 6 * hypot(4, 3 * cos(t))), None,
         lean='direction', way=(3, 0, 4)),
    case('tube_along', 'Both ends of a tube go on.', 'tube', [5, 8], 2,
         lambda: occt.compound([round_side(cylinder(5, 2, (0, 0, 8))), round_side(cylinder(5, 2, (0, 0, -2)))]),
         40 * pi, [('tube', [5, 2]), ('tube', [5, 2])]),
    case('tube_square', 'A flat ring at one end of a tube.', 'tube', [5, 8], 2, lambda: ring_disc(7, 5, 8), 24 * pi,
         [('flat_ring', [7, 5])], lean='square', take=[(5, 0, 8)]),
    case('tube_inwards', 'As far as the axis: a lid.', 'tube', [5, 8], 5, lambda: disc(5, (0, 0, 8)), 25 * pi,
         [('disc', [5])], lean='angle', angle=-pi / 2, take=[(5, 0, 8)]),
    case('cap_along', 'A ball cut at the height 3 goes on as a cone.', 'ball', [5], 5,
         lambda: round_side(moved(cone(7, 4, 4), (0, 0, -1))), 55 * pi, [('cone', [7, 4, 4])],
         plane=[0, 0, 3, 0, 0, 1]),
    case('slanted_square', 'A collar around the slanted end of a tube: no line leans as the next one.', 'tube', [5, 20],
         2, lambda: collar(2), collar_area(2), None, lean='square', plane=[0, 0, 10, -1, 0, -1], take=[(5, 0, 5)]),
    case('slanted_up', 'The slanted end pushed along the axis is a tube with two slanted ends.', 'tube', [5, 20], 2,
         lambda: slanted(2), 20 * pi, None, lean='direction', plane=[0, 0, 10, -1, 0, -1], take=[(5, 0, 5)]),
    case('angle_plate', 'A corner that goes inwards: there the strips are cut, elsewhere they turn.', 'outline',
         [v for p in L for v in p], 1.5, lambda: grown(L, 1.5), 34 * 1.5 + 5 * pi / 4 * 2.25 - 2.25, None),
    case('slot_along', 'Sides that go on into round ends without a corner.', 'slot', [8, 2], 1,
         lambda: cut(slot(3), slot(2)), 16 + 5 * pi, [('plate', [0, 0, 16, 1]), ('flat_ring', [3, 2])]),
    case('slot_square', 'The same as a wall.', 'slot', [8, 2], 3,
         lambda: sewn(*[f for f in faces(occt.extrude(occt.merged(slot(2)), 3), lambda x, y, z: abs(z - 1.5) < 0.1)]),
         48 + 12 * pi, [('plate', [0, 0, 16, 3]), ('tube', [2, 3])], lean='square'),
    joined('lines_level', 'Two lines in one plane.', [0, 0, 0, 6, 0, 0], [1, 4, 0, 4, 4, 0], 18,
           [('outline', [0, 0, 6, 0, 4, 4, 1, 4])]),
    joined('lines_twisted', 'Two lines in no plane: a saddle, z = x y / 4.', [0, 0, 0, 4, 0, 0], [0, 4, 0, 4, 4, 4],
           grid(lambda x, y: sqrt(1 + (x * x + y * y) / 16), 4, 4)),
    joined('circles_level', 'Two circles in one plane.', [0, 0, 1, 0, 0, 1, 3, 0, 2 * pi],
           [0, 0, 1, 0, 0, 1, 6, 0, 2 * pi], 27 * pi, [('flat_ring', [6, 3])]),
    joined('circles_equal', 'Two equal circles: a tube.', [0, 0, 0, 0, 0, 1, 3, 0, 2 * pi],
           [0, 0, 4, 0, 0, 1, 3, 0, 2 * pi], 24 * pi, [('tube', [3, 4])]),
    joined('circles_cone', 'Two circles around one axis: a cone.', [0, 0, 0, 0, 0, 1, 3, 0, 2 * pi],
           [0, 0, 4, 0, 0, 1, 6, 0, 2 * pi], 45 * pi, [('cone', [3, 6, 4])]),
    joined('circles_aside', 'Two circles whose centres are not above each other.', [0, 0, 0, 0, 0, 1, 3, 0, 2 * pi],
           [2, 0, 4, 0, 0, 1, 5, 0, 2 * pi],
           # The way across is (2 + 2 cos t, 2 sin t, 4), and r grows from 3 to 5
           around(lambda t: hypot(4, 2 * cos(t) + 2) * 4)),
    joined('arcs', 'Two quarters of circles: a piece of a cone.', [0, 0, 0, 0, 0, 1, 3, 0, pi / 2],
           [0, 0, 4, 0, 0, 1, 6, 0, pi / 2], 45 / 4 * pi),
    joined('line_and_arc', 'A line and a half circle above it, by equal shares of the angle.', [-4, 0, 0, 4, 0, 0],
           [0, 0, 5, 0, 0, 1, 4, -pi, 0],
           how=lambda p: strip(lambda s: ((8 * s - 4, 0, 0), (-4 * cos(pi * s), -4 * sin(pi * s), 5)), 0, 1)),
]
