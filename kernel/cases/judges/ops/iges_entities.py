# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Kinds of entries that few programs write, in files made by hand after the standard: solids built from simple ones, turned and
pushed outlines, patterns, surfaces and curves of every kind."""
import math
import types

import numpy as np

import occt
from judge import Case
from occt import (box, common, compound, cone, cut, cylinder, extrude, frame, join, line, moved, polygon, revolve, sphere, torus,
                  turned)
from ops.iges_help import bezier, edge, filled, wire
from ops.iges_help.text import File

pi = math.pi
FILES = {}       # What `make.py` writes: the name of a case and the function of its parameters that fills a file


def case(name, why, given, fill, made, unit=None, **more):
    def write(p):
        file = File(*unit) if unit else File()
        fill(file, p)
        return file.text()
    FILES[name] = lambda: write(types.SimpleNamespace(**given))
    return Case(name, why, {'file': 'tests/iges/data/made/%s.igs' % name, **given}, occt=made, **more)


def lines(file, points, closed=True):
    ends = points[1:] + points[:1] if closed else points[1:]
    return [file.add(110, *a, *b, inner=True) for a, b in zip(points, ends)]


def chain(file, pieces, inner=True):
    return file.add(102, len(pieces), *pieces, inner=inner)


def flat(points, z=0):
    return [(x, y, z) for x, y in points]


def tree(file, *words):
    """Bodies by their entries, and '+', '*' and '-' for what is done with the last two."""
    known = {'+': 1, '*': 2, '-': 3}
    return file.add(180, len(words), *[known[w] if isinstance(w, str) else -w for w in words])


# --- solids ---------------------------------------------------------------------------------------------------------------

def bracket(file, p):
    x, y = p.at
    plate = file.add(150, *p.size, 0, 0, 0, 1, 0, 0, 0, 0, 1, inner=True)
    boss = file.add(154, p.high, p.r, x, y, 0, 0, 0, 1, inner=True)
    hole = file.add(154, p.high + 10, p.hole, x, y, -5, 0, 0, 1, inner=True)
    tree(file, plate, boss, '+', hole, '-')


def dome(file, p):
    tree(file, file.add(150, *p.size, 0, 0, 0, 1, 0, 0, 0, 0, 1, inner=True), file.add(158, p.r, *p.at, inner=True), '*')


def flat_is(p):
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
    return occt.done(BRepPrimAPI_MakeBox(*p.size), 'a block')


def nothing_is(p):
    """OpenCascade gives an empty shape without an error."""
    shape = common(box(p.size), sphere(p.r, p.at))
    if not occt.faces(shape):
        raise occt.Refused('OpenCascade finds nothing that both have')
    return shape


def wedge(file, p):
    file.add(152, *p.size, p.short, *p.at, *p.along, *p.up)


def wedge_is(p):
    x, y, z = p.size
    corners = [(0, 0, 0), (x, 0, 0), (p.short, y, 0), (0, y, 0)]
    body = extrude(polygon(corners), (0, 0, z))
    from OCP.gp import gp_Ax3, gp_Trsf
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(frame(p.at, p.up, p.along)), gp_Ax3(frame()))
    return occt.placed(body, change)


def slot(file, p):
    a, r = p.long / 2, p.r
    outline = chain(file, [file.add(110, -a, -r, 0, a, -r, 0, inner=True), file.add(100, 0, a, 0, a, -r, a, r, inner=True),
                           file.add(110, a, r, 0, -a, r, 0, inner=True), file.add(100, 0, -a, 0, -a, r, -a, -r, inner=True)])
    file.add(164, outline, p.h, *p.by)


def arc(r, start, end, at=(0, 0, 0)):
    from OCP.gp import gp_Circ
    return edge(gp_Circ(frame(at), r), start, end)


def slot_is(p):
    a, r = p.long / 2, p.r
    outline = filled(line((-a, -r, 0), (a, -r, 0)), arc(r, -pi / 2, pi / 2, (a, 0, 0)), line((a, r, 0), (-a, r, 0)),
                     arc(r, pi / 2, 3 * pi / 2, (-a, 0, 0)))
    return extrude(outline, [p.h * x / math.hypot(*p.by) for x in p.by])


def groove(file, p):
    outline = chain(file, lines(file, [(x, 0, z) for x, z in p.profile]))
    file.add(162, outline, p.part, 0, 0, 0, 0, 0, 1, form=1)


def bobbin(file, p):
    outline = chain(file, lines(file, [(x, 0, z) for x, z in p.profile], closed=False))
    file.add(162, outline, p.part, 0, 0, 0, 0, 0, 1, form=0)


def egg_is(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform
    from OCP.gp import gp_GTrsf
    change = gp_GTrsf()
    for i, half in enumerate(p.half):
        change.SetValue(i + 1, i + 1, half)
    return occt.done(BRepBuilderAPI_GTransform(sphere(1), change, True), 'an ellipsoid')


def turn(degrees, at):
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return [[c, -s, 0, at[0]], [s, c, 0, at[1]], [0, 0, 1, at[2]]]


def group(file, p):
    pin = file.add(154, p.h, p.r, 0, 0, 0, 0, 0, 1, inner=True)
    brick = file.add(150, *p.size, 0, 0, 0, 1, 0, 0, 0, 0, 1, inner=True)
    there = file.add(430, brick, place=file.matrix(turn(p.turn, p.at)), inner=True)
    file.add(184, 2, pin, there, file.matrix(turn(0, p.at2)), 0)


def row(file, p):
    pin = file.add(154, p.h, p.r, 0, 0, 0, 0, 0, 1, inner=True)
    one = file.add(308, 0, 'pin', 1, pin, inner=True)
    base = file.add(408, one, 0, 0, 0, 1.0, inner=True)
    # Columns, rows, steps, angle, then which places are left out
    file.add(412, base, 1.0, *p.at, p.columns, p.rows, *p.step, math.radians(p.turn), 1, 1, p.without)


def row_is(p):
    places = [(i * p.step[0], k * p.step[1], 0) for k in range(p.rows) for i in range(p.columns)]
    del places[p.without - 1]
    return compound([moved(turned(moved(cylinder(p.r, p.h), at), p.turn), p.at) for at in places])


def circle_of(file, p):
    pin = file.add(154, p.h, p.r, 0, 0, 0, 0, 0, 1, inner=True)
    one = file.add(308, 0, 'pin', 1, pin, inner=True)
    base = file.add(408, one, 0, 0, 0, 1.0, inner=True)
    file.add(414, base, p.count, *p.at, p.ring, math.radians(p.start), math.radians(p.step), 0)


def circle_is(p):
    return compound([moved(cylinder(p.r, p.h), (p.at[0] + p.ring * math.cos(math.radians(p.start + i * p.step)),
                                                p.at[1] + p.ring * math.sin(math.radians(p.start + i * p.step)), p.at[2]))
                     for i in range(p.count)])


LOZENGE = 'linear_extrude(size[2]) polygon([[0, 0], [size[0], 0], [short, size[1]], [0, size[1]]]);'
SOLIDS = [
    case('csg_bracket', 'A tree of operations: a block and a cylinder joined, a hole through both.',
         {'size': [40, 30, 10], 'at': [20, 15], 'high': 25, 'r': 8, 'hole': 5}, bracket,
         lambda p: cut(join(box(p.size), cylinder(p.r, p.high, (*p.at, 0))), cylinder(p.hole, p.high + 10, (*p.at, -5))),
         scad='''difference() { union() { cube(size); translate([at[0], at[1], 0]) cylinder(r = r, h = high); }
  translate([at[0], at[1], -5]) cylinder(r = hole, h = high + 10); }''',
         formula=lambda p: {'volume': 12000 + 64 * pi * 15 - 25 * pi * 25, 'bodies': 1, 'faces': 9}),
    case('csg_dome', 'What a block and a ball have in common; the file is in inches.',
         {'size': [20, 20, 20], 'at': [10, 10, 4], 'r': 11},
         lambda file, p: dome(file, types.SimpleNamespace(size=[x / 25.4 for x in p.size], at=[x / 25.4 for x in p.at], r=p.r / 25.4)),
         lambda p: common(box(p.size), sphere(p.r, p.at)), unit=(1, 'IN'),
         scad='''intersection() { cube(size);
  translate(at) rotate_extrude() intersection() { circle(r); translate([0, -r]) square([r, 2 * r]); } }''',
         formula=lambda p: {'bodies': 1}),
    case('wedge', 'A wedge at a place with directions of its own.',
         {'size': [20, 12, 9], 'short': 7, 'at': [3, 4, 5], 'along': [0, 1, 0], 'up': [1, 0, 0]}, wedge, wedge_is,
         scad='translate(at) multmatrix([[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0]]) ' + LOZENGE,
         formula=lambda p: {'volume': 27 / 2 * 12 * 9, 'faces': 6, 'edges': 12}),
    case('wedge_edge', 'A wedge that ends in an edge: one of its six faces vanishes.',
         {'size': [20, 12, 9], 'short': 0, 'at': [0, 0, 0], 'along': [1, 0, 0], 'up': [0, 0, 1]}, wedge,
         lambda p: extrude(polygon([(0, 0, 0), (20, 0, 0), (0, 12, 0)]), (0, 0, 9)),
         scad='linear_extrude(size[2]) polygon([[0, 0], [size[0], 0], [0, size[1]]]);',
         formula=lambda p: {'volume': 1080, 'faces': 5, 'edges': 9}),
    case('spike', 'A cone to its tip that lies along a slanted axis.', {'h': 15, 'r': 4, 'at': [1, 2, 3], 'up': [1, 0, 1]},
         lambda file, p: file.add(156, p.h, p.r, 0, *p.at, *p.up), lambda p: cone(p.r, 0, p.h, p.at, p.up),
         scad='translate(at) rotate([0, 45, 0]) cylinder(r1 = r, r2 = 0, h = h);',
         formula=lambda p: {'volume': pi * 16 * 5, 'faces': 2}),
    case('ring', 'A ring with its axis along x.', {'ring': 10, 'tube': 2, 'at': [0, 5, 0], 'up': [1, 0, 0]},
         lambda file, p: file.add(160, p.ring, p.tube, *p.at, *p.up), lambda p: torus(p.ring, p.tube, p.at, p.up),
         scad='translate(at) rotate([0, 90, 0]) rotate_extrude() translate([ring, 0]) circle(tube);',
         formula=lambda p: {'volume': 2 * pi * pi * 40, 'area': 4 * pi * pi * 20, 'faces': 1}),
    case('slot', 'An outline of lines and arcs, pushed along a slanted way.', {'long': 20, 'r': 5, 'h': 13, 'by': [3, 0, 4]}, slot,
         slot_is, scad='''multmatrix([[1, 0, by[0] / by[2], 0], [0, 1, by[1] / by[2], 0], [0, 0, 1, 0]])
linear_extrude(h * by[2] / norm(by)) hull() for (x = [-long / 2, long / 2]) translate([x, 0]) circle(r);''',
         formula=lambda p: {'volume': (200 + 25 * pi) * 13 * 0.8, 'faces': 6}),
    case('groove', 'A closed outline beside the axis, turned by a quarter.',
         {'profile': [[6, 0], [12, 0], [12, 4], [8, 7]], 'part': 0.25}, groove,
         lambda p: revolve(polygon([(x, 0, z) for x, z in p.profile]), 360 * p.part),
         scad='rotate_extrude(angle = 360 * part) polygon(profile);', formula=lambda p: {'faces': 6, 'edges': 12}),
    case('bobbin', 'An open outline: lines to the axis close it, and the whole turn needs no ends.',
         {'profile': [[9, 0], [9, 2], [4, 2], [4, 10], [9, 14]], 'part': 1.0}, bobbin,
         lambda p: revolve(polygon([(0, 0, 0)] + [(x, 0, z) for x, z in p.profile] + [(0, 0, 14)])),
         scad='rotate_extrude() polygon(concat([[0, 0]], profile, [[0, 14]]));',
         formula=lambda p: {'volume': pi * (81 * 2 + 16 * 8 + 4 / 3 * (16 + 36 + 81)), 'faces': 6}),
    case('egg', 'A ball that is stretched in three ways.', {'half': [9, 6, 4]},
         lambda file, p: file.add(168, *p.half, 0, 0, 0, 1, 0, 0, 0, 0, 1), egg_is,
         scad='scale(half / 100) rotate_extrude() intersection() { circle(100); translate([0, -100]) square([100, 200]); }',
         formula=lambda p: {'volume': 4 / 3 * pi * 216, 'bodies': 1}),
    case('assembly', 'A solid assembly: a pin with a place, and a brick that is used through an instance with another.',
         {'h': 20, 'r': 3, 'at2': [0, 0, -5], 'size': [10, 6, 4], 'at': [12, 3, 1], 'turn': 25}, group,
         lambda p: compound([moved(turned(box(p.size), p.turn), p.at), moved(cylinder(p.r, p.h), p.at2)]),
         scad='translate(at2) cylinder(r = r, h = h); translate(at) rotate(turn) cube(size);',
         formula=lambda p: {'volume': 180 * pi + 240, 'bodies': 2}),
    case('rows', 'A pattern in rows and columns that is turned and leaves one place out.',
         {'h': 5, 'r': 2, 'at': [1, 1, 0], 'columns': 3, 'rows': 2, 'step': [10, 8], 'turn': 20, 'without': 2}, row, row_is,
         scad='''translate(at) rotate(turn) for (k = [0 : rows - 1], i = [0 : columns - 1]) if (k * columns + i + 1 != without)
  translate([i * step[0], k * step[1], 0]) cylinder(r = r, h = h);''',
         formula=lambda p: {'volume': 5 * 20 * pi, 'bodies': 5}),
    case('circle', 'A pattern around a point.', {'h': 5, 'r': 2, 'at': [4, 0, 1], 'ring': 12, 'start': 15, 'step': 50, 'count': 6},
         circle_of, circle_is,
         scad='''translate(at) for (i = [0 : count - 1]) translate([ring * cos(start + i * step), ring * sin(start + i * step), 0])
  cylinder(r = r, h = h);''', formula=lambda p: {'volume': 6 * 20 * pi, 'bodies': 6}),
    case('flat_block', 'A block without a height is no body.', {'size': [20, 10, 0]},
         lambda file, p: file.add(150, *p.size, 0, 0, 0, 1, 0, 0, 0, 0, 1), flat_is, refused=True),
    case('nothing', 'What a block and a ball far away from it have in common is nothing.',
         {'size': [20, 20, 20], 'at': [60, 10, 4], 'r': 11}, dome, nothing_is, refused=True),
    case('flat_push', 'An outline that is pushed along its own plane.', {'long': 20, 'r': 5, 'h': 13, 'by': [1, 0, 0]}, slot,
         slot_is, refused=True),
]


# --- surfaces -------------------------------------------------------------------------------------------------------------

SHEET = 'OpenSCAD has no surface bodies'


def spline_curve(file, poles, weights=None, inner=True, form=0):
    n = len(poles)
    weights = weights or [1.0] * n
    return file.add(126, n - 1, n - 1, 0, 0, 0 if len(set(weights)) > 1 else 1, 0, *[0.0] * n, *[1.0] * n, *weights,
                    *[x for p in poles for x in p], 0.0, 1.0, 0.0, 0.0, 0.0, inner=inner, form=form)


def bezier_patch(rows, weights=None):
    from OCP.Geom import Geom_BezierSurface
    from OCP.gp import gp_Pnt
    from OCP.TColgp import TColgp_Array2OfPnt
    from OCP.TColStd import TColStd_Array2OfReal
    poles = TColgp_Array2OfPnt(1, len(rows), 1, len(rows[0]))
    heavy = TColStd_Array2OfReal(1, len(rows), 1, len(rows[0]))
    for i, row_ in enumerate(rows):
        for k, p in enumerate(row_):
            poles.SetValue(i + 1, k + 1, gp_Pnt(*p))
            heavy.SetValue(i + 1, k + 1, weights[i][k] if weights else 1.0)
    return Geom_BezierSurface(poles, heavy)


def face(surface, bounds=None):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    maker = BRepBuilderAPI_MakeFace(surface, *bounds, 1e-7) if bounds else BRepBuilderAPI_MakeFace(surface, 1e-7)
    return occt.done(maker, 'a face')


def net(p):
    """Four by four points in rows, from a list of heights."""
    return [[(p.step * i, p.step * k, p.heights[i][k]) for k in range(4)] for i in range(4)]


def spline_patch(file, p, weights=None, inner=False):
    rows = net(p)
    flat_ = [w for k in range(4) for i in range(4) for w in [weights[i][k] if weights else 1.0]]
    points = [x for k in range(4) for i in range(4) for x in rows[i][k]]
    ends = [0.0] * 4 + [1.0] * 4
    return file.add(128, 3, 3, 3, 3, 0, 0, 0 if weights else 1, 0, 0, *ends, *ends, *flat_, *points, 0.0, 1.0, 0.0, 1.0, inner=inner)


def cubic_patch(file, p):
    """The same net as polynomials (114): one patch from 0 to 1 in both ways."""
    def powers(b):
        return [b[0], 3 * (b[1] - b[0]), 3 * (b[0] - 2 * b[1] + b[2]), b[3] - 3 * b[2] + 3 * b[1] - b[0]]
    words = []
    for axis in range(3):
        rows = [[q[axis] for q in row_] for row_ in net(p)]
        by_v = [powers(row_) for row_ in rows]                          # rows[i] in powers of t
        both = [powers([by_v[i][j] for i in range(4)]) for j in range(4)]       # then in powers of s
        words += [both[j][i] for j in range(4) for i in range(4)]
    # The standard asks for the places after the last patch too; nobody reads them
    file.add(114, 3, 1, 1, 1, 0.0, 1.0, 0.0, 1.0, *words, *[0.0] * 48, *[0.0] * 96)


def ruled(p):
    from OCP.BRepFill import BRepFill
    from OCP.TopoDS import TopoDS
    high = p.high[::-1] if p.against else p.high
    return BRepFill.Face_s(TopoDS.Edge_s(edge(bezier(p.low))), TopoDS.Edge_s(edge(bezier(high))))


def holed(file, p):
    outer = chain(file, lines(file, flat(p.outline)))
    file.add(108, 0, 0, 1, 0, outer, 0, 0, 0, 0, form=1)


def trimmed(file, p):
    surface = file.add(108, 0, 0, 1, p.z, 0, 0, 0, 0, 0, inner=True)
    outer = chain(file, lines(file, flat(p.outline, p.z)))
    inner = file.add(100, p.z, *p.at, p.at[0] + p.r, p.at[1], p.at[0] + p.r, p.at[1], inner=True)
    rings = [file.add(142, 0, surface, 0, curve, 2, inner=True) for curve in (outer, inner)]
    file.add(144, surface, 1, 1, *rings)


def window(file, p):
    """The border is known only by u and v: a circle in the square of the spline surface."""
    skin = spline_patch(file, p, inner=True)
    ring = file.add(100, 0, *p.middle, p.middle[0] + p.r, p.middle[1], p.middle[0] + p.r, p.middle[1], inner=True)
    file.add(144, skin, 1, 0, file.add(142, 0, skin, ring, 0, 1, inner=True))


def window_is(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace
    from OCP.BRepLib import BRepLib
    from OCP.Geom2d import Geom2d_Circle
    from OCP.gp import gp_Ax2d, gp_Dir2d, gp_Pnt2d
    from OCP.TopoDS import TopoDS
    skin = bezier_patch(net(p))
    ring = Geom2d_Circle(gp_Ax2d(gp_Pnt2d(*p.middle), gp_Dir2d(1, 0)), p.r)
    border = wire(occt.done(BRepBuilderAPI_MakeEdge(ring, skin), 'an edge'))
    made = occt.done(BRepBuilderAPI_MakeFace(skin, TopoDS.Wire_s(border), True), 'a face')
    BRepLib.BuildCurves3d_s(made, 1e-7)
    return made


def bounded(file, p):
    surface = file.add(108, 0, 0, 1, p.z, 0, 0, 0, 0, 0, inner=True)
    sides = lines(file, flat(p.outline, p.z))
    words = [w for side in sides for w in (side, 1, 0)]
    border = file.add(141, 0, 2, surface, len(sides), *words, inner=True)
    file.add(143, 0, surface, 1, border)


def plate(p):
    points = flat(p.outline, getattr(p, 'z', 0))
    body = polygon(points)
    return cut(body, cylinder(p.r, 2, (*p.at, p.z - 1))) if hasattr(p, 'r') else body


def shifted(file, p):
    outline = file.add(110, p.r, 0, 0, p.r, 0, p.h, inner=True)
    axis = file.add(110, 0, 0, 0, 0, 0, 1, inner=True)
    skin = file.add(120, axis, outline, 0.0, math.radians(p.angle), inner=True)
    # The normal at the middle, on the side to which it goes
    middle = math.radians(p.angle / 2)
    file.add(140, math.cos(middle), math.sin(middle), 0, p.by, skin)


def shifted_is(p):
    from OCP.Geom import Geom_CylindricalSurface
    from OCP.gp import gp_Ax3
    return face(Geom_CylindricalSurface(gp_Ax3(frame()), p.r + p.by), (0, math.radians(p.angle), 0, p.h))


def bumpy_shifted(file, p):
    skin = spline_patch(file, p, inner=True)
    file.add(140, 0, 0, 1, p.by, skin)


def bumpy_shifted_is(p):
    from OCP.Geom import Geom_OffsetSurface
    return face(Geom_OffsetSurface(bezier_patch(net(p)), p.by))


HEIGHTS = [[0, 1, 1, 0], [2, 5, 3, 1], [1, 3, -2, 0], [0, 0, 1, 2]]
HEAVY = [[1, 1, 1, 1], [1, 2, 0.5, 1], [1, 0.8, 3, 1], [1, 1, 1, 1]]
CURVES = {'low': [[0, 0, 0], [3, 4, 0], [7, -2, 0], [10, 1, 0]], 'high': [[0, 1, 8], [4, 1, 9], [6, 5, 7], [9, 2, 8]]}
OUTLINE = [[0, 0], [12, 0], [15, 6], [7, 11], [0, 8]]
AREA = 0.5 * abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(OUTLINE, OUTLINE[1:] + OUTLINE[:1])))
SURFACES = [
    case('patch', 'A spline surface.', {'step': 4, 'heights': HEIGHTS}, spline_patch, lambda p: face(bezier_patch(net(p))),
         no_scad=SHEET),
    case('patch_heavy', 'A rational spline surface.', {'step': 4, 'heights': HEIGHTS, 'heavy': HEAVY},
         lambda file, p: spline_patch(file, p, p.heavy), lambda p: face(bezier_patch(net(p), p.heavy)), no_scad=SHEET),
    case('patch_powers', 'The same surface as polynomials in powers.', {'step': 4, 'heights': HEIGHTS}, cubic_patch,
         lambda p: face(bezier_patch(net(p))), no_scad=SHEET),
    case('ruled', 'Straight lines between two curves at the same parameters.', {**CURVES, 'against': 0},
         lambda file, p: file.add(118, spline_curve(file, p.low), spline_curve(file, p.high), 0, 0, form=1), ruled, no_scad=SHEET),
    case('ruled_against', 'The second curve runs the other way, and the file says so.', {**CURVES, 'high': CURVES['high'][::-1], 'against': 1},
         lambda file, p: file.add(118, spline_curve(file, p.low), spline_curve(file, p.high), 1, 0, form=1), ruled, no_scad=SHEET),
    case('turned', 'A free curve turned by 200 degrees.', {'poles': [[4, 0], [8, 3], [1, 6], [5, 10]], 'angle': 200},
         lambda file, p: file.add(120, file.add(110, 0, 0, 0, 0, 0, 1, inner=True),
                                  spline_curve(file, [(r, 0, z) for r, z in p.poles]), 0.0, math.radians(p.angle)),
         lambda p: revolve(edge(bezier([(r, 0, z) for r, z in p.poles])), p.angle), no_scad=SHEET),
    case('pushed', 'A free curve pushed along a line.', {'low': [[0, 0, 0], [3, 5, 0], [8, 4, 1], [10, 0, 0]], 'by': [1, 2, 9]},
         lambda file, p: file.add(122, spline_curve(file, p.low), *[a + b for a, b in zip(p.low[0], p.by)]),
         lambda p: face(bezier_patch([[q, [a + b for a, b in zip(q, p.by)]] for q in p.low])), no_scad=SHEET),
    case('shifted', 'A part of a cylinder, set off by 2 mm to the outside.', {'r': 5, 'h': 8, 'angle': 100, 'by': 2}, shifted,
         shifted_is, no_scad=SHEET, formula=lambda p: {'area': 7 * math.radians(100) * 8, 'faces': 1, 'edges': 4}),
    case('shifted_patch', 'A free surface, set off by half a millimetre.', {'step': 4, 'heights': HEIGHTS, 'by': 0.5}, bumpy_shifted,
         bumpy_shifted_is, no_scad=SHEET),
    case('plane', 'A plane with its border (108).', {'outline': OUTLINE}, holed, plate, no_scad=SHEET,
         formula=lambda p: {'area': AREA, 'faces': 1, 'edges': 5}),
    case('trimmed', 'A trimmed plane with a hole (144).', {'outline': OUTLINE, 'z': 3, 'at': [7, 5], 'r': 2}, trimmed, plate,
         no_scad=SHEET, formula=lambda p: {'area': AREA - 4 * pi, 'faces': 1, 'edges': 6}),
    case('window', 'A spline surface trimmed by a circle in u and v, without any curve in space.',
         {'step': 4, 'heights': HEIGHTS, 'middle': [0.5, 0.45], 'r': 0.3}, window, window_is, no_scad=SHEET),
    case('bounded', 'A bounded plane (143) whose border has a direction for each curve (141).', {'outline': OUTLINE, 'z': 3}, bounded,
         plate, no_scad=SHEET, formula=lambda p: {'area': AREA, 'faces': 1, 'edges': 5}),
]


# --- curves ---------------------------------------------------------------------------------------------------------------

WIRE = 'OpenSCAD has no curves'


def conic(file, form, words, start, end):
    file.add(104, *words, 0.0, *start, *end, form=form)


def hyperbola(file, p):
    def at(t):
        return p.a * math.cosh(t), p.b * math.sinh(t)
    conic(file, 2, [1 / p.a ** 2, 0, -1 / p.b ** 2, 0, 0, -1], at(p.start), at(p.end))


def hyperbola_is(p):
    from OCP.gp import gp_Hypr
    return edge(gp_Hypr(frame(), p.a, p.b), p.start, p.end)


def parabola(file, p):
    # y = x * x / (4 f)
    conic(file, 3, [1, 0, 0, 0, -4 * p.focal, 0], *[(x, x * x / 4 / p.focal) for x in (p.start, p.end)])


def parabola_is(p):
    from OCP.gp import gp_Parab
    return edge(gp_Parab(frame((0, 0, 0), (0, 0, 1), (0, 1, 0)), p.focal), -p.end, -p.start)


def ellipse(file, p):
    at = [(p.a * math.cos(math.radians(t)), p.b * math.sin(math.radians(t))) for t in (p.start, p.end)]
    conic(file, 1, [1 / p.a ** 2, 0, 1 / p.b ** 2, 0, 0, -1], *at)


def ellipse_is(p):
    from OCP.gp import gp_Elips
    return edge(gp_Elips(frame(), p.a, p.b), math.radians(p.start), math.radians(p.end))


def cubic(file, p):
    """Two pieces of a spline in powers (112)."""
    words = [3, 2, 3, 2, 0.0, 1.0, 2.5]
    for i in range(2):
        words += [x for axis in range(3) for x in p.pieces[2 * axis + i]]
    file.add(112, *words)


def powers_curve(p):
    """The pieces as Bezier curves: x, y and z have two rows each, of four numbers for each piece."""
    made = []
    for i, long in enumerate((1.0, 1.5)):
        rows = [p.pieces[2 * axis + i] for axis in range(3)]
        poles = []
        for k in range(4):
            poles.append([sum(math.comb(k, j) / math.comb(3, j) * a[j] * long ** j for j in range(k + 1)) for a in rows])
        made.append(edge(bezier(poles)))
    return wire(*made)


PIECES = [[0, 1, 0, 0.5], [1.5, 2.5, 1.5, -0.4], [0, 2, -1, 0], [1, 0, -1, 0.7], [1, 0, 0, 0.2], [1.2, 0.6, 0.6, 0]]


def long(poles):
    """The length of a Bezier curve of degree 3, by the rule of Gauss with 200 places."""
    at, weight = np.polynomial.legendre.leggauss(200)
    t, steps = (at[:, None] + 1) / 2, 3 * np.diff(np.array(poles, dtype=float), axis=0)
    speed = (1 - t) ** 2 * steps[0] + 2 * t * (1 - t) * steps[1] + t * t * steps[2]
    return float(np.sum(weight / 2 * np.linalg.norm(speed, axis=1)))


LINES = [
    case('arc', 'An arc of a circle in a plane of its own.', {'at': [2, 3], 'r': 5, 'z': 4, 'start': 20, 'end': 250},
         lambda file, p: file.add(100, p.z, *p.at, *[p.at[k] + p.r * (math.cos, math.sin)[k](math.radians(t))
                                                      for t in (p.start, p.end) for k in (0, 1)]),
         lambda p: arc(p.r, math.radians(p.start), math.radians(p.end), (*p.at, p.z)),
         no_scad=WIRE, formula=lambda p: {'length': 5 * math.radians(230)}),
    case('ellipse', 'A piece of an ellipse.', {'a': 9, 'b': 4, 'start': -40, 'end': 100}, ellipse, ellipse_is, no_scad=WIRE),
    case('hyperbola', 'A piece of a hyperbola.', {'a': 3, 'b': 2, 'start': -1.0, 'end': 1.5}, hyperbola, hyperbola_is, no_scad=WIRE),
    case('parabola', 'A piece of a parabola.', {'focal': 1.5, 'start': -4, 'end': 2}, parabola, parabola_is, no_scad=WIRE,
         formula=lambda p: {'length': sum(1.5 * (s * math.hypot(1, s) + math.asinh(s)) for s in (4 / 3, 2 / 3))}),
    case('polyline', 'Points in space that are joined with lines.', {'points': [[0, 0, 0], [5, 0, 1], [6, 4, 2], [1, 7, 3]]},
         lambda file, p: file.add(106, 2, len(p.points), *[x for q in p.points for x in q], form=12),
         lambda p: wire(*[line(a, b) for a, b in zip(p.points, p.points[1:])]), no_scad=WIRE,
         formula=lambda p: {'length': sum(math.dist(a, b) for a, b in zip(p.points, p.points[1:]))}),
    case('spline', 'A rational spline.', {'low': CURVES['low']}, lambda file, p: spline_curve(file, p.low, inner=False),
         lambda p: edge(bezier(p.low)), no_scad=WIRE, formula=lambda p: {'length': long(p.low)}, wider={'length': 3e-5},
         wider_why='OpenCascade measures the length of a spline with too few steps: 10.914430, and 200 places of Gauss say 10.914224'),
    case('powers', 'A spline of two pieces in powers.', {'pieces': PIECES}, cubic, powers_curve, no_scad=WIRE),
    case('beside', 'A curve that is set off beside an arc, to its left.', {'r': 6, 'by': 1.5, 'angle': 90},
         lambda file, p: file.add(130, file.add(100, 0, 0, 0, p.r, 0, 0, p.r, inner=True), 1, 0, 0, 0, p.by, 0.0, 0.0, 0.0, 0, 0, 1, 0.0,
                                  math.radians(p.angle)),
         lambda p: arc(p.r - p.by, 0, math.radians(p.angle)), no_scad=WIRE),
]
CASES = SOLIDS + SURFACES + LINES
