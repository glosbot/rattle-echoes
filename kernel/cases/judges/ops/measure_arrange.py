# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Nesting of outlines: the judges have none, so they look at layouts that are written here: the area that the parts
cover (the sum of their areas, when no two lie on each other) and the smallest distance between two of them.

Each part is a list of rows of `shapes`, [part, hole, kind, numbers...]: kind 0 a polygon of x, y pairs, kind 1 a circle
of centre and radius, kind 2 an ellipse of centre, major and minor radius (along x and y), kind 3 a cubic Bézier spline of
four points closed by straight lines through the further pairs. Each row of `places` is one copy, [part, angle in
degrees, mirrored, x, y]: mirrored at the y axis, then turned, then shifted."""
import itertools
import math

from judge import Case
from occt import distance, extrude, join, measure

try:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                    BRepBuilderAPI_Transform)
    from OCP.Geom import Geom_BezierCurve
    from OCP.ShapeFix import ShapeFix_Face
    from OCP.TColgp import TColgp_Array1OfPnt
    from OCP.gp import gp_Ax1, gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt, gp_Trsf, gp_Vec
except ImportError:
    pass


def point(x, y):
    return gp_Pnt(float(x), float(y), 0.0)


def wire(row):
    kind, n = int(row[2]), row[3:]
    maker = BRepBuilderAPI_MakeWire()

    def line(a, b):
        maker.Add(BRepBuilderAPI_MakeEdge(point(*a), point(*b)).Edge())
    if kind == 0:
        corners = list(zip(n[0::2], n[1::2]))
        for a, b in zip(corners, corners[1:] + corners[:1]):
            line(a, b)
    elif kind == 1:
        axes = gp_Ax2(point(n[0], n[1]), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
        maker.Add(BRepBuilderAPI_MakeEdge(gp_Circ(axes, float(n[2]))).Edge())
    elif kind == 2:
        axes = gp_Ax2(point(n[0], n[1]), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
        maker.Add(BRepBuilderAPI_MakeEdge(gp_Elips(axes, float(n[2]), float(n[3]))).Edge())
    else:
        poles = TColgp_Array1OfPnt(1, 4)
        for i in range(4):
            poles.SetValue(i + 1, point(n[2 * i], n[2 * i + 1]))
        maker.Add(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge())
        rest = [tuple(n[6:8])] + list(zip(n[8::2], n[9::2])) + [tuple(n[0:2])]
        for a, b in zip(rest, rest[1:]):
            line(a, b)
    return maker.Wire()


def face(p, part):
    rows = [row for row in p.shapes if int(row[0]) == part]
    maker = BRepBuilderAPI_MakeFace(wire(rows[0]), True)
    for row in rows[1:]:
        maker.Add(wire(row))
    fixed = ShapeFix_Face(maker.Face())
    fixed.FixOrientation()
    return fixed.Face()


def placed(p):
    result = []
    for part, angle, mirrored, x, y in p.places:
        shape = face(p, int(part))
        if mirrored:
            mirror = gp_Trsf()
            mirror.SetMirror(gp_Ax2(point(0, 0), gp_Dir(1, 0, 0)))
            shape = BRepBuilderAPI_Transform(shape, mirror, True).Shape()
        turn = gp_Trsf()
        turn.SetRotation(gp_Ax1(point(0, 0), gp_Dir(0, 0, 1)), math.radians(angle))
        shape = BRepBuilderAPI_Transform(shape, turn, True).Shape()
        shift = gp_Trsf()
        shift.SetTranslation(gp_Vec(float(x), float(y), 0.0))
        result.append(BRepBuilderAPI_Transform(shape, shift, True).Shape())
    return result


def occt(p):
    shapes = placed(p)
    near = min(distance(a, b) for a, b in itertools.combinations(shapes, 2))
    plates = [extrude(s, 1) for s in shapes]
    return {'volume': measure(join(*plates) if len(plates) > 1 else plates[0])['volume'], 'distance': near}


def scad(p):
    """The parts as plates of 1 mm, joined. Splines are not drawn."""
    text = []
    for part in sorted({int(row[0]) for row in p.shapes}):
        rows = [row for row in p.shapes if int(row[0]) == part]
        outlines = []
        for row in rows:
            kind, n = int(row[2]), row[3:]
            if kind == 0:
                outlines.append('polygon([%s]);' % ','.join('[%r,%r]' % c for c in zip(n[0::2], n[1::2])))
            elif kind == 1:
                outlines.append('translate([%r,%r]) circle(r=%r);' % (n[0], n[1], n[2]))
            else:
                outlines.append('translate([%r,%r]) scale([%r,%r]) circle(r=1);' % tuple(n[0:4]))
        body = outlines[0] if len(outlines) == 1 else 'difference() { %s }' % ' '.join(outlines)
        text.append('module part%d() { %s }' % (part, body))
    text.append('linear_extrude(1) union() {')
    for part, angle, mirrored, x, y in p.places:
        flip = 'mirror([1,0,0]) ' if mirrored else ''
        text.append('  translate([%r,%r]) rotate([0,0,%r]) %spart%d();' % (x, y, angle, flip, int(part)))
    text.append('}')
    return '\n'.join(text)


def case(name, why, shapes, places, formula=None, spline=False, **more):
    given = dict(shapes=shapes, places=places)
    if spline:
        return Case(name, why, given, occt=occt, no_scad='OpenSCAD has no splines', formula=formula, **more)
    return Case(name, why, given, occt=occt, scad=scad(type('P', (), given)), scad_is=lambda m: {'volume': m.volume},
                formula=formula, **more)


def square(part, a, hole=0):
    return [part, hole, 0, 0, 0, a, 0, a, a, 0, a]


ELL = [0, 0, 0, 0, 0, 30, 0, 30, 10, 10, 10, 10, 30, 0, 30]

CASES = [
    case('squares_apart', 'Two squares side by side with a gap of 5.', [square(0, 20)],
         [[0, 0, 0, 0, 0], [0, 0, 0, 25, 0]], formula=lambda p: {'volume': 800, 'distance': 5}),
    case('corner_to_corner', 'Nearest at two corners: the gap is aslant.', [square(0, 20)],
         [[0, 0, 0, 0, 0], [0, 0, 0, 23, 24]], formula=lambda p: {'volume': 800, 'distance': 5}),
    case('two_discs', 'Two discs: the nearest points lie inside their arcs.', [[0, 0, 1, 0, 0, 10]],
         [[0, 0, 0, 0, 0], [0, 0, 0, 18, 24]], formula=lambda p: {'volume': 200 * math.pi, 'distance': 10}),
    case('disc_beside_square', 'A disc beside a side of a square.', [square(0, 20), [1, 0, 1, 0, 0, 6]],
         [[0, 0, 0, 0, 0], [1, 0, 0, 28.5, 11]],
         formula=lambda p: {'volume': 400 + 36 * math.pi, 'distance': 2.5}),
    case('square_in_hole', 'A square in the hole of a frame, nearer to one side than to the others.',
         [square(0, 100), [0, 1, 0, 20, 20, 20, 80, 80, 80, 80, 20], square(1, 50)],
         [[0, 0, 0, 0, 0], [1, 0, 0, 23, 26]], formula=lambda p: {'volume': 10000 - 3600 + 2500, 'distance': 3}),
    case('disc_in_ring', 'A disc beside the middle of a ring: the gap is between two arcs.',
         [[0, 0, 1, 0, 0, 40], [0, 1, 1, 0, 0, 33], [1, 0, 1, 0, 0, 30]], [[0, 0, 0, 0, 0], [1, 0, 0, 1.2, 1.6]],
         formula=lambda p: {'volume': (1600 - 1089 + 900) * math.pi, 'distance': 1}),
    case('angles_touching', 'Two L shapes that interlock and touch: no area twice.', [ELL],
         [[0, 0, 0, 0, 0], [0, 180, 0, 30, 40]], formula=lambda p: {'volume': 1000, 'distance': 0}),
    case('mirrored_triangles', 'A triangle and its mirror image, turned.', [[0, 0, 0, 0, 0, 25, 0, 0, 18]],
         [[0, 0, 0, 0, 0], [0, 0, 1, -3, 0], [0, 90, 1, 60, 30]],
         formula=lambda p: {'volume': 675, 'distance': 3}),
    case('ellipse_and_square', 'An ellipse beside a square: its end is the nearest point.',
         [[0, 0, 2, 0, 0, 20, 8], square(1, 10)], [[0, 0, 0, 0, 0], [1, 0, 0, 24, -5]],
         formula=lambda p: {'volume': 160 * math.pi + 100, 'distance': 4}),
    case('blade_and_square', 'A shape with a spline side beside a square.',
         [[0, 0, 3, 0, 0, 10, 25, 30, 10, 40, 0, 20, -15], square(1, 10)], [[0, 0, 0, 0, 0], [1, 0, 0, 5, 20]],
         spline=True),
    case('far_away', 'Two squares far from the origin.', [square(0, 2)],
         [[0, 0, 0, 10000, -10000], [0, 0, 0, 10002.25, -10000]],
         formula=lambda p: {'volume': 8, 'distance': 0.25}),
    case('tiny_on_huge', 'A tiny square 0.01 from a huge one.', [square(0, 1000), square(1, 0.5)],
         [[0, 0, 0, 0, 0], [1, 0, 0, 1000.01, 500]], formula=lambda p: {'volume': 1000000.25, 'distance': 0.01}),
    case('nested_layout', 'A layout of our own search with gap 2: ring, angles, triangles (one turned over), discs.',
         [[0, 0, 1, 0, 0, 30], [0, 1, 1, 0, 0, 22], [1] + ELL[1:], [2, 0, 0, 0, 0, 25, 0, 0, 18], [3, 0, 1, 0, 0, 9]],
         [[0, 0, 0, 63.050000000000004, 34.501397762309], [1, 0, 0, 1, 21.049999999999997],
          [1, 180, 0, 31, 63.05], [1, 180, 0, 101.61330460280864, 79],
          [2, 180, 0, 37.27978879615983, 79], [2, 180, 1, 39.27978879615983, 74.84240402129956],
          [2, 90, 1, 70.68717387719725, 51.514188582516375], [3, 0, 0, 10, 10], [3, 0, 0, 30.099999999999998, 10],
          [3, 0, 0, 52.24505880072214, 33.21635431059861]]),
]
