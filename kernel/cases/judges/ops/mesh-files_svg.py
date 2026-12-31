# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The outlines of an SVG file as a plate: OpenCascade gets the curves that stand in it, OpenSCAD reads it where all is
straight. It makes some 40 facets of every curve in a file, whatever `$fn` says, so round outlines are drawn in its language."""
import os
from math import atan2, cos, degrees, hypot, pi, radians, sin

import occt
from judge import Case
from occt import compound, cut, cylinder, extrude, moved, polygon, turned

FILES = os.path.join(occt.__file__.rsplit(os.sep, 3)[0], 'io', 'tests', 'data', 'outlines')


def curve(points):
    """An edge along a Bezier curve; two points are a line."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.Geom import Geom_BezierCurve
    from OCP.TColgp import TColgp_Array1OfPnt
    if len(points) == 2:
        return occt.line(*points)
    places = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        places.SetValue(i + 1, occt.spot(p))
    return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(places)).Edge()


def arc(a, middle, b):
    """An arc through three points."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.GC import GC_MakeArcOfCircle
    return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*map(occt.spot, (a, middle, b))).Value()).Edge()


def plate(edges, h):
    """What closed edges enclose, given in walking order."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    wire = BRepBuilderAPI_MakeWire()
    for edge in edges:
        wire.Add(edge)
    return extrude(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face(), h)


def up(points, high=60):
    """From the file, where y goes down, into the drawing."""
    return [[x, high - y] for x, y in points]


def path(h, *pieces, high=60):
    return plate([curve(up(piece, high)) for piece in pieces], h)


def slab(at, size, h):
    return moved(occt.box([*size, h]), [*at, 0])


def oval(rx, ry, centre, h, angle=0):
    """An ellipse in four pieces; as one piece its wall gets a wrong area. `rx` is the longer half."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.gp import gp_Elips
    along = (cos(radians(angle)), sin(radians(angle)), 0)
    whole = gp_Elips(occt.frame([*centre, 0], along=along), float(rx), float(ry))
    return plate([BRepBuilderAPI_MakeEdge(whole, i * pi / 2, (i + 1) * pi / 2).Edge() for i in range(4)], h)


def rounded(at, size, rx, ry, h):
    """A slab with an ellipse in each corner: a cross of two slabs and four ovals."""
    (x, y), (a, b) = at, size
    inner = [oval(rx, ry, [cx, cy], h) if rx != ry else cylinder(rx, h, [cx, cy, 0])
             for cx in (x + rx, x + a - rx) for cy in (y + ry, y + b - ry)]
    return occt.join(slab([x + rx, y], [a - 2 * rx, b], h), slab([x, y + ry], [a, b - 2 * ry], h), *inner)


GEAR = [[-4, -20], [4, -20], [6, -14], [12, -16], [16, -9], [11, -5], [16, -1], [12, 6], [6, 4], [4, 10], [-4, 10],
        [-6, 4], [-12, 6], [-16, -1], [-11, -5], [-16, -9], [-12, -16], [-6, -14]]


def slot(x, y, length, r, h):
    """A slab with one round end."""
    return plate([occt.line([x, y - r], [x + length, y - r]),
                  arc([x + length, y - r], [x + length + r, y], [x + length, y + r]),
                  occt.line([x + length, y + r], [x, y + r]), occt.line([x, y + r], [x, y - r])], h)


def length(pieces, steps=20000):
    """Of a border of lines and Bezier curves, as the sum of short lines, together with its area."""
    def at(points, t):
        while len(points) > 1:
            points = [[a[0] * (1 - t) + b[0] * t, a[1] * (1 - t) + b[1] * t] for a, b in zip(points, points[1:])]
        return points[0]
    corners = [at(p, i / steps) for p in pieces for i in range(steps if len(p) > 2 else 1)]
    pairs = list(zip(corners, corners[1:] + corners[:1]))
    return sum(hypot(b[0] - a[0], b[1] - a[1]) for a, b in pairs), abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in pairs)) / 2


def bent(name, why, pieces, **more):
    """A border with Bezier curves. OpenSCAD is asked for the volume and its centre."""
    def formula(p):
        way, area = length(pieces)
        return {'volume': area * p.h, 'area': 2 * area + way * p.h}
    return case(name, why, lambda h: path(h, *pieces), free(pieces), formula=formula,
                scad_is=lambda m: {'volume': m.volume, 'centre': m.centre}, wider={'area': 1e-4},
                wider_why='OpenCascade measures the wall behind a Bezier curve at a fixed number of places; the length of '
                          'the curve as the sum of 20000 lines shows an error of up to 0.006 %', **more)


def case(name, why, build, draw=None, h=4, file=None, area=None, formula=None, **more):
    """`draw` is what OpenSCAD draws, in a file with y down and 60 mm high, or a hull with y up, because it cannot mirror
    a flat one. Without `draw` it reads the file."""
    file = file or name + '.svg'
    path = os.path.join(FILES, file).replace(os.sep, '/')  # OpenSCAD takes a backslash for a sign of its own
    turn = '' if draw and draw.startswith('hull') else 'translate([0, 60]) mirror([0, 1])'
    text = 'linear_extrude(h) %s { %s }' % (turn, draw) if draw else lambda: 'linear_extrude(h) import("%s");' % path
    return Case(name, why, dict(file=file, h=h), occt=lambda p: build(p.h), scad=text if not draw else BEZIER + text,
                formula=formula or ((lambda p: {'volume': area * p.h}) if area else None), **more)


# The points of a Bezier curve but for the last one
BEZIER = """function at(p, t) = len(p) == 1 ? p[0] : at([for (i = [0:len(p) - 2]) p[i] * (1 - t) + p[i + 1] * t], t);
function b(p) = [for (i = [0:$fn - 1]) at(p, i / $fn)];
"""
HEART = [[[50, 50], [10, 30], [20, 5], [38, 5]], [[38, 5], [46, 5], [50, 11], [50, 15]],
         [[50, 15], [50, 11], [54, 5], [62, 5]], [[62, 5], [80, 5], [90, 30], [50, 50]]]
ARCH = [[[10, 50], [50, 10], [90, 50]], [[90, 50], [75, 50]], [[75, 50], [50, 25], [25, 50]], [[25, 50], [10, 50]]]
WAVE = [[[10, 30], [20, 10], [30, 30]], [[30, 30], [40, 50], [50, 30]], [[50, 30], [60, 10], [70, 30]],
        [[70, 30], [70, 50]], [[70, 50], [10, 50]], [[10, 50], [10, 30]]]
RIBBON = [[[10, 20], [20, 0], [30, 40], [40, 20]], [[40, 20], [50, 0], [60, 0], [70, 20]], [[70, 20], [70, 45]],
          [[70, 45], [60, 25], [50, 65], [40, 45]], [[40, 45], [30, 25], [20, 25], [10, 45]], [[10, 45], [10, 20]]]
LEAF = [[[0, 0], [4, -10], [4, -20], [0, -25]], [[0, -25], [-4, -20], [-4, -10], [0, 0]]]


def free(pieces):
    """The outline in OpenSCAD's language."""
    return 'polygon(concat(%s));' % ', '.join('b(%s)' % p if len(p) > 2 else '[%s]' % p[0] for p in pieces)


SLOT = 'translate([%r, %r]) { translate([0, %r]) square([%r, %r]); translate([%r, 0]) circle(%r); }'
WASHER = 'translate([50, 30]) difference() { circle(20); circle(10); }'
# The ends of a turned ellipse lie between two corners of the polygon, so that takes more of them
QUARTERS = 'OpenCascade has the wall of an ellipse in four pieces, because one alone gets a wrong area'
TURNED = (512, 1024, 2048)
OVAL = 'translate([40, 30]) rotate(30) scale([25, 10]) circle(1);'


def slot_text(x, y, length, r):
    return SLOT % (x, y, -r, length, 2 * r, length, r)


SKEW = 0.36397023426620234      # tan 20 degrees


def sheared():
    """The halves of the ellipse that a circle of 15 mm becomes, and the way of the longer one in degrees: from the
    singular values of [[1, s], [0, 1]]."""
    middle, half = hypot(2, SKEW) / 2, SKEW / 2
    return 15 * (middle + half), 15 * (middle - half), degrees(atan2(2, SKEW)) / 2


SHEARED = sheared()


def leaves(h):
    leaf = path(h, *LEAF, high=0)
    return compound([moved(turned(moved(leaf, [0, 3, 0]), -angle), [50, 30, 0]) for angle in range(0, 360, 60)])


CASES = [
    case('plate', 'A rectangle with round corners.', lambda h: rounded([10, 15], [60, 40], 8, 8, h),
         'hull() for (x = [18, 62], y = [23, 47]) translate([x, y]) circle(8);', area=2400 - (4 - pi) * 64),
    case('oval_corners', 'Its corners are quarters of an ellipse.', lambda h: rounded([10, 15], [60, 40], 12, 6, h),
         'hull() for (x = [22, 58], y = [21, 49]) translate([x, y]) scale([12, 6]) circle(1);',
         area=2400 - (4 - pi) * 72),
    case('washer', 'A ring of two paths with the even-odd rule, in arcs of half a turn.',
         lambda h: cut(cylinder(20, h, [50, 30, 0]), cylinder(10, h, [50, 30, 0])), WASHER, area=300 * pi),
    case('ellipse', 'A turned ellipse stays one.', lambda h: oval(25, 10, [40, 30], h, -30), OVAL, area=250 * pi, fn=TURNED, pieces=QUARTERS),
    bent('heart', 'Cubic curves, relative and absolute.', HEART),
    bent('arch', 'Two parabolas.', ARCH),
    bent('wave', 'Smooth quadratic curves that mirror the last corner.', WAVE),
    bent('ribbon', 'Smooth cubic curves.', RIBBON),
    case('gear', 'Numbers without spaces between them.',
         lambda h: moved(extrude(polygon([[x, -y] for x, y in GEAR]), h), [50, 30, 0])),
    case('mirrored', 'A mirror turns the way around, not the inside.',
         lambda h: extrude(polygon(up([[80, 10], [50, 10], [50, 20], [70, 20], [70, 50], [80, 50]])), h), area=600),
    case('steps', 'A turn inside of a step.',
         lambda h: extrude(polygon(up([[80 - y, x - 10] for x, y in
                                       ((20, 10), (60, 10), (60, 20), (50, 20), (50, 30), (40, 30), (40, 40), (20, 40))])), h),
         area=900),
    case('window', 'Two holes that run against the frame and with it: only the first one is a hole.',
         lambda h: cut(slab([10, 10], [80, 40], h), slab([20, 20], [25, 20], h)),
         'difference() { translate([10, 10]) square([80, 40]); translate([20, 20]) square([25, 20]); }', area=2700),
    case('slanted', 'A circle becomes an ellipse.',
         lambda h: oval(*SHEARED[:2], [20 + 25 * SKEW, 35], h, -SHEARED[2]),
         'multmatrix([[1, %r, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]]) translate([20, 25]) circle(15);' % SKEW, area=225 * pi, fn=TURNED, pieces=QUARTERS),
    case('inches', 'A size in inches with units of its own.',
         lambda h: slot(20 * .254, 50 * .254, 100 * .254, 30 * .254, h),
         slot_text(20 * .254, 60 - 50 * .254, 100 * .254, 30 * .254), area=.254 ** 2 * (6000 + 450 * pi)),
    case('points', 'A size in points.', lambda h: extrude(polygon([[5, 20.4], [45, 20.4], [45, 10.4], [25, 5.4], [5, 10.4]]), h),
         'polygon([[5, 39.6], [45, 39.6], [45, 49.6], [25, 54.6], [5, 49.6]]);', area=500),
    case('used', 'One leaf at six places.', leaves,
         'translate([50, 30]) for (a = [0:60:359]) rotate(a) translate([0, -3]) ' + free(LEAF), area=6 * 102),
    case('three', 'Three shapes are three bodies.',
         lambda h: compound([slab([5, 35], [20, 20], h), cylinder(10, h, [50, 40, 0]),
                             extrude(polygon(up([[70, 30], [95, 30], [95, 50]])), h)]),
         'translate([5, 5]) square(20); translate([50, 20]) circle(10); polygon([[70, 30], [95, 30], [95, 50]]);',
         area=400 + 100 * pi + 250),
    case('small', 'A slot of 7 mm on a page of 10 mm that has 1000 units.', lambda h: slot(1, 7, 5, 2, h), slot_text(1, 53, 5, 2), h=1,
         area=20 + 2 * pi),
    case('own_washer', 'The ring as we write it.',
         lambda h: cut(cylinder(20, h, [50, 30, 0]), cylinder(10, h, [50, 30, 0])), WASHER, area=300 * pi),
    bent('own_heart', 'Curves as we write them.', HEART),
    case('own_ellipse', 'An ellipse as we write it.', lambda h: oval(25, 10, [40, 30], h, -30), OVAL, area=250 * pi, fn=TURNED, pieces=QUARTERS),
    case('own_gear', 'A file of ours that OpenSCAD reads.',
         lambda h: moved(extrude(polygon([[x, -y] for x, y in GEAR]), h), [50, 30, 0])),
    case('own_mirrored', 'Another one.',
         lambda h: extrude(polygon(up([[80, 10], [50, 10], [50, 20], [70, 20], [70, 50], [80, 50]])), h), area=600),
]
