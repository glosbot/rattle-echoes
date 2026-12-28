# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Ready shapes of a sketch: lines, rectangles, polygons, slots, circles, arcs, ellipses and conics, as plates."""
from math import acos, acosh, asin, atan2, cos, degrees, hypot, pi, radians, sin, sqrt, tan

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                BRepBuilderAPI_NurbsConvert)
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffset
from OCP.BRepTools import BRepTools, BRepTools_WireExplorer
from OCP.GC import GC_MakeArcOfCircle, GC_MakeArcOfEllipse
from OCP.gce import gce_MakeCirc
from OCP.Geom import Geom_BezierCurve, Geom_TrimmedCurve
from OCP.GeomAbs import GeomAbs_Arc
from OCP.GeomConvert import GeomConvert
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pnt, gp_Vec
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfReal
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
from OCP.TopoDS import TopoDS

from judge import Case
from occt import Refused, done, extrude, line, merged, parts, polygon, spot

H = 4       # the height of all plates
UP = gp_Dir(0, 0, 1)


def face(*edges):
    wire = BRepBuilderAPI_MakeWire()
    for e in edges:
        wire.Add(e)
    if not wire.IsDone():
        raise Refused('the edges make no wire')
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def edge(curve):
    return BRepBuilderAPI_MakeEdge(curve).Edge()


def plate(shape):
    return extrude(shape, H)


def exact(flat):
    """The plate over a flat face, all of it as rational splines with many knots. The shape is the very same.

    OpenCascade measures the side of an extruded ellipse with so few points that its area is wrong by 1.2 % (392.31
    instead of 387.54 for the half axes 20 and 10 and the height 4), and long arcs a little too. Between knots it is
    right to twelve digits.
    """
    wires, walk = BRepBuilderAPI_MakeWire(), BRepTools_WireExplorer(BRepTools.OuterWire_s(flat), flat)
    while walk.More():
        curve = BRep_Tool.Curve_s(walk.Current(), 0.0, 0.0)
        ends = BRepAdaptor_Curve(walk.Current())
        spline = GeomConvert.CurveToBSplineCurve_s(
            Geom_TrimmedCurve(curve, ends.FirstParameter(), ends.LastParameter()))
        first, last = spline.FirstParameter(), spline.LastParameter()
        for i in range(1, 60 if spline.Degree() > 1 else 1):
            spline.InsertKnot(first + (last - first) * i / 60, 1, 1e-9)
        if walk.Orientation() == TopAbs_REVERSED:
            spline.Reverse()
        wires.Add(edge(spline))
        walk.Next()
    if not wires.IsDone():
        raise Refused('the edges make no wire')
    return BRepBuilderAPI_NurbsConvert(plate(BRepBuilderAPI_MakeFace(wires.Wire(), True).Face()), True).Shape()


def refuses(build):
    """Every way in which OpenCascade says that it cannot do it."""
    def tried(p):
        try:
            return build(p)
        except Refused:
            raise
        except Exception as error:
            raise Refused(str(error).split('\n')[0]) from None
    return tried


def with_chord(curve):
    """A piece of a curve and the straight line between its ends."""
    a, b = curve.StartPoint(), curve.EndPoint()
    return exact(face(edge(curve), BRepBuilderAPI_MakeEdge(b, a).Edge()))


def made(maker):
    if not maker.IsDone():
        raise Refused('OpenCascade makes no curve')
    return maker.Value()


# Lines

def middle_line(p):
    (mx, my), (ex, ey) = p.points
    return extrude(line([2 * mx - ex, 2 * my - ey], [ex, ey]), H)


def lines():
    for name, why, points in [
        ('plain', 'A level line from its middle.', [[0, 0], [10, 0]]),
        ('upright', 'An upright line.', [[3, 4], [3, 9]]),
        ('slanted', 'A slanted line with crooked numbers.', [[1.37, -2.21], [8.913, 5.077]]),
        ('backwards', 'The end lies to the left of the middle.', [[5, 5], [-7, 2]]),
        ('short', 'A line of a hundredth of a millimetre.', [[1, 1], [1.004, 1.003]]),
        ('long', 'A line of 2 km.', [[0, 0], [600000, 800000]]),
        ('far', 'A small line 10 m away from the origin.', [[10000, -10000], [10003, -9996]]),
        ('through_the_origin', 'It starts in the origin.', [[6, 2.5], [12, 5]]),
        ('almost_level', 'It rises by a thousandth.', [[0, 0], [50, 0.001]]),
        ('decimals', 'Numbers that binary fractions do not hold.', [[0.1, 0.2], [0.3, 0.7]]),
    ]:
        n = 2 * hypot(points[1][0] - points[0][0], points[1][1] - points[0][1])
        # OpenSCAD holds coordinates up to about 32 km and moves corners to a grid, which a tiny plate would feel.
        near = max(abs(x) for p in points for x in p) < 20000 and n > 1
        yield Case('line_middle_' + name, why, dict(how='line_middle', points=points, long=n), occt=middle_line,
                   scad='translate(points[0]) rotate(atan2(points[1].y - points[0].y, points[1].x - points[0].x)) '
                        'translate([-long / 2, 0, 0]) cube([long, 1, 4]);' if near else None,
                   no_scad=None if near else 'OpenSCAD moves corners to a grid and has a cube of 65 m for its fractions',
                   scad_is=lambda m: {'area': m.volume}, formula=lambda p: {'area': p.long * H, 'faces': 1, 'edges': 4})
    yield Case('line_middle_nothing', 'Middle and end in one place are refused.',
               dict(how='line_middle', points=[[2, 3], [2, 3]]), occt=refuses(middle_line), refused=True)


# Rectangles

def corners(p):
    return plate(polygon(p.corners))


def four(points):
    size = abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1]))) / 2
    return lambda p: {'volume': size * H, 'faces': 6, 'edges': 12}


# A flat drawing would have its corners moved to a grid of 1/65536 mm; the corners of a body lie on a finer one.
PRISM = '''module prism(q) {
    n = len(q);
    twice = [for (i = 0, s = 0; i <= n; s = s + (i < n ? q[i].x * q[(i + 1) % n].y - q[i].y * q[(i + 1) % n].x : 0),
              i = i + 1) s][n];
    c = twice > 0 ? q : [for (i = [n - 1 : -1 : 0]) q[i]];
    polyhedron([for (z = [0, 4], p = c) [p.x, p.y, z]],
               [[for (i = [0 : n - 1]) i], [for (i = [n - 1 : -1 : 0]) n + i],
                for (i = [0 : n - 1]) [i, n + i, n + (i + 1) % n, (i + 1) % n]]);
  }
  function on(c, r, from, by, n) = [for (i = [0 : n]) c + r * [cos(from + by * i / $fn), sin(from + by * i / $fn)]];
  '''
SCAD_CORNERS = PRISM + 'prism(corners);'
GRID = 'its grid is too coarse for so thin a plate'
DIGITS = 'it writes the corners of round bodies with six digits, too few so far from the origin'


def seen(name, scad, **more):
    """What OpenSCAD is given; far away from the origin it is too rough for round shapes."""
    if name == 'slanted_ellipse':
        return dict(scad=None, no_scad='its corners of six digits make the volume 85.93699, by the formula it is 85.93608')
    return dict(scad=None, no_scad=DIGITS) if name in ('far', 'long_and_thin') else dict(scad=scad, **more)


def rectangles():
    for name, why, a, b in [
        ('plain', 'From the lower left to the upper right corner.', [0, 0], [30, 20]),
        ('downwards', 'From the upper right to the lower left corner.', [30, 20], [-5, -7]),
        ('mirrored', 'From the lower right to the upper left corner.', [12, 1], [2, 9]),
        ('thin', 'A strip of a hundredth of a millimetre.', [0, 0], [100, 0.01]),
        ('far', 'A small one far away.', [9000, 9000], [9001.5, 9002.5]),
    ]:
        c = [a, [b[0], a[1]], b, [a[0], b[1]]]
        yield Case('rectangle_two_' + name, why, dict(how='rectangle_two', points=[a, b], corners=c), occt=corners,
                   scad=None if name == 'thin' else SCAD_CORNERS, no_scad=GRID if name == 'thin' else None,
                   formula=four(c))
    for name, why, a, b, c in [
        ('plain', 'Turned by atan(3/4).', [0, 0], [8, 6], [-3, 4]),
        ('beside', 'The third place lies beyond the opposite side.', [1, 2], [13, 7], [30, 40]),
        ('right', 'The third place lies to the right of the first side.', [0, 0], [8, 6], [9, -8]),
        ('level', 'Not turned at all.', [2, 2], [9, 2], [5, 6]),
        ('steep', 'The first side runs almost along y.', [0, 0], [0.001, 25], [-6, 3]),
        ('far', 'Far away, with crooked numbers.', [-7001.13, 5003.7], [-6990.21, 5011.9], [-7005.5, 5020.25]),
    ]:
        ux, uy = b[0] - a[0], b[1] - a[1]
        n = ux * ux + uy * uy
        share = ((c[1] - a[1]) * ux - (c[0] - a[0]) * uy) / n
        up = [-uy * share, ux * share]
        four_ = [a, b, [b[0] + up[0], b[1] + up[1]], [a[0] + up[0], a[1] + up[1]]]
        yield Case('rectangle_three_' + name, why, dict(how='rectangle_three', points=[a, b, c], corners=four_),
                   occt=corners, scad=SCAD_CORNERS, formula=four(four_))
    for name, why, m, c in [
        ('plain', 'Around the origin.', [0, 0], [15, 10]),
        ('square', 'A square, as OpenSCAD draws it with center = true.', [0, 0], [6, 6]),
        ('beside', 'Beside the origin, the corner at the lower left.', [7, -3], [2, -11]),
        ('thin', 'Very flat.', [0, 0], [50, 0.02]),
        ('far', 'Far away.', [8000, 100], [8000.5, 107]),
    ]:
        a, b = c, [2 * m[0] - c[0], 2 * m[1] - c[1]]
        c4 = [a, [b[0], a[1]], b, [a[0], b[1]]]
        size = [abs(b[0] - a[0]), abs(b[1] - a[1])]
        yield Case('rectangle_middle_' + name, why, dict(how='rectangle_middle', points=[m, c], corners=c4, size=size),
                   occt=corners, no_scad=GRID if name == 'thin' else None,
                   scad=None if name == 'thin' else
                   'translate([points[0].x, points[0].y, 2]) cube([size.x, size.y, 4], center = true);',
                   formula=four(c4))
    yield Case('rectangle_two_flat', 'Two corners at one height enclose nothing.',
               dict(how='rectangle_two', points=[[0, 0], [5, 0]], corners=[[0, 0], [5, 0], [5, 0], [0, 0]]),
               occt=refuses(corners), refused=True)
    yield Case('rectangle_three_flat', 'Three places on a line enclose nothing.',
               dict(how='rectangle_three', points=[[0, 0], [5, 5], [9, 9]], corners=[[0, 0], [5, 5], [5, 5], [0, 0]]),
               occt=refuses(corners), refused=True)


# Regular polygons

def regular(n, radius, first, centre):
    return [[centre[0] + radius * cos(first + 2 * pi * i / n), centre[1] + radius * sin(first + 2 * pi * i / n)]
            for i in range(n)]


def polygons():
    def case(kind, name, why, n, centre, radius, angle, outer, first):
        return Case('polygon_%s_%s' % (kind, name), why,
                    dict(how='polygon_' + kind, count=n, centre=centre, radius=radius, angle=angle, outer=outer,
                         first=first),
                    occt=lambda p: plate(polygon(regular(p.count, p.outer, radians(p.first), p.centre))),
                    scad='translate(centre) rotate(first) linear_extrude(4) circle(outer, $fn = count);',
                    formula=lambda p: {'volume': p.count / 2 * p.outer ** 2 * sin(2 * pi / p.count) * H,
                                       'faces': p.count + 2, 'edges': 3 * p.count})
    for name, why, n, centre, radius, angle in [
        ('triangle', 'The fewest sides.', 3, [0, 0], 10, 90), ('square', 'Four sides.', 4, [3, 4], 7.5, 45),
        ('six', 'A hexagon.', 6, [0, 0], 12, 0), ('seven', 'An odd number, turned a little.', 7, [-5, 2.5], 9, 11.3),
        ('many', 'Sixty sides.', 60, [1, 1], 20, 0), ('far', 'Far away and small.', 5, [7000, -7000], 2, -30),
    ]:
        yield case('inside', name, why, n, centre, radius, angle, float(radius), float(angle))
        outer = radius / cos(pi / n)
        yield case('around', name, why + ' The sides touch the circle.', n, centre, radius, angle, outer,
                   angle - 180 / n)
    for name, why, n, a, b in [
        ('triangle', 'On a level side.', 3, [0, 0], [10, 0]), ('square', 'On an upright side.', 4, [2, 1], [2, 9]),
        ('five', 'On a slanted side.', 5, [1, 2], [9, 8]), ('six', 'The side runs backwards.', 6, [5, 5], [-3, 5]),
        ('eleven', 'An odd number with crooked numbers.', 11, [0.31, 0.77], [4.13, -1.9]),
        ('far', 'Far away.', 8, [-6000, 6000], [-5996, 6003]),
    ]:
        side = hypot(b[0] - a[0], b[1] - a[1])
        turn = atan2(b[1] - a[1], b[0] - a[0])
        yield Case('polygon_side_' + name, why, dict(how='polygon_side', count=n, points=[a, b], side=side,
                                                     turn=degrees(turn)),
                   occt=lambda p: plate(polygon(walked(p))),
                   scad='translate(points[0]) rotate(turn) translate([side / 2, side / 2 / tan(180 / count)]) '
                        'rotate(-90 - 180 / count) linear_extrude(4) circle(side / 2 / sin(180 / count), $fn = count);',
                   formula=lambda p: {'volume': p.count * p.side ** 2 / 4 / tan(pi / p.count) * H})
    yield Case('polygon_inside_two', 'Two sides enclose nothing.',
               dict(how='polygon_inside', count=2, centre=[0, 0], radius=5, angle=0),
               occt=refuses(lambda p: plate(polygon(regular(2, 5, 0, [0, 0])))), refused=True)
    yield Case('polygon_inside_nothing', 'A radius of 0 encloses nothing.',
               dict(how='polygon_inside', count=5, centre=[0, 0], radius=0, angle=0),
               occt=refuses(lambda p: plate(polygon(regular(5, 0, 0, [0, 0])))), refused=True)


def walked(p):
    """The corners, one side after the other, each turned a little more."""
    (x, y), found = p.points[0], []
    for i in range(p.count):
        found.append([x, y])
        a = radians(p.turn) + 2 * pi * i / p.count
        x, y = x + p.side * cos(a), y + p.side * sin(a)
    return found


# Slots: OpenCascade widens the middle line

def straight_slot(p):
    """Two lines and two half circles."""
    (ax, ay), (bx, by) = p.ends
    n, r = hypot(bx - ax, by - ay), p.width / 2
    ux, uy = (bx - ax) / n * r, (by - ay) / n * r
    a, b, c, d = [ax + uy, ay - ux], [bx + uy, by - ux], [bx - uy, by + ux], [ax - uy, ay + ux]
    cap = lambda one, by, two: edge(made(GC_MakeArcOfCircle(spot(one), spot(by), spot(two))))
    return plate(face(line(a, b), cap(b, [bx + ux, by + uy], c), line(c, d), cap(d, [ax - ux, ay - uy], a)))


def widened(e, width):
    maker = BRepOffsetAPI_MakeOffset()
    maker.Init(GeomAbs_Arc, False)
    maker.AddWire(BRepBuilderAPI_MakeWire(e).Wire())
    maker.Perform(width / 2)
    shape = done(maker, 'offset')
    return exact(parts(merged(BRepBuilderAPI_MakeFace(TopoDS.Wire_s(shape), True).Face()), TopAbs_FACE)[0])


def slots():
    def straight(kind, name, why, points, a, b, width):
        n = hypot(b[0] - a[0], b[1] - a[1])
        return Case('slot_%s_%s' % (kind, name), why,
                    dict(how='slot_' + kind, points=points, width=width, ends=[a, b], long=n),
                    occt=straight_slot,
                    **seen(name, PRISM + '''turn = atan2(ends[1].y - ends[0].y, ends[1].x - ends[0].x);
                      prism(concat(on(ends[1], width / 2, turn - 90, 180, $fn), on(ends[0], width / 2, turn + 90, 180, $fn)));'''),
                    formula=lambda p: {'volume': (p.long * p.width + pi * p.width ** 2 / 4) * H, 'faces': 6, 'edges': 4 * 2})
    for name, why, a, b, w in [
        ('plain', 'Level.', [0, 0], [30, 0], 10), ('slanted', 'Slanted.', [2, 3], [14, 8], 6),
        ('short', 'The centres are nearer than the width.', [0, 0], [2, 0], 10),
        ('long_and_thin', 'Long and thin.', [0, 0], [120, 50], 0.5), ('back', 'Backwards.', [10, 10], [-5, 2], 7),
        ('far', 'Far away.', [5000, 5000], [5003, 5004], 3),
    ]:
        yield straight('centres', name, why, [a, b], a, b, w)
        if name in ('plain', 'slanted', 'short', 'back'):
            m = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]
            yield straight('middle', name, why + ' From its middle.', [m, b], a, b, w)
            n = hypot(b[0] - a[0], b[1] - a[1])
            u = [(b[0] - a[0]) / n * w / 2, (b[1] - a[1]) / n * w / 2]
            yield straight('overall', name, why + ' From its farthest points.',
                           [[a[0] - u[0], a[1] - u[1]], [b[0] + u[0], b[1] + u[1]]], a, b, w)
    for name, why, points, w in [
        ('too_wide', 'Longer than wide it has to be.', [[0, 0], [8, 0]], 8.5),
        ('round', 'As long as wide it is a circle and no slot.', [[0, 0], [8, 0]], 8)]:
        yield Case('slot_overall_' + name, why, dict(how='slot_overall', points=points, width=w),
                   occt=refuses(lambda p: line([p.width / 2, 0], [max(p.points[1][0] - p.width / 2, p.width / 2), 0])),
                   refused=True)

    def bent(kind, name, why, points, c, r, first, sweep, width, extra=None):
        given = dict(how='slot_' + kind, points=points, width=width, centre=c, r=r, first=first, sweep=sweep)
        return Case('slot_%s_%s' % (kind, name), why, given,
                    occt=lambda p: widened(arc_edge(p.centre, p.r, p.first, p.sweep), p.width),
                    **seen(name, PRISM + '''last = first + sweep;
                      prism(concat(on(centre, r + width / 2, first, sweep, $fn - 1),
                                   on(centre + r * [cos(last), sin(last)], width / 2, last, 180, $fn - 1),
                                   on(centre, r - width / 2, last, -sweep, $fn - 1),
                                   on(centre + r * [cos(first), sin(first)], width / 2, first + 180, 180, $fn - 1)));'''),
                    formula=lambda p: {'volume': (radians(p.sweep) * p.r * p.width + pi * p.width ** 2 / 4) * H,
                                       'faces': 6, 'edges': 8})
    for name, why, c, r, first, sweep, w in [
        ('quarter', 'A quarter.', [0, 0], 20, 0, 90, 8), ('half', 'Half a turn.', [3, 4], 15, 30, 180, 5),
        ('long', 'Three quarters.', [0, 0], 20, 0, 270, 6), ('short', 'The round ends overlap.', [0, 0], 30, 45, 7.5, 9),
        ('thick', 'The inner side is almost a point.', [1, 1], 5, 0, 120, 9.5),
        ('thin', 'Thin on a large arc.', [-200, 0], 200, -11.25, 22.5, 0.8),
        ('far', 'Far away.', [4000, -4000], 6, 90, 135, 2),
    ]:
        at = lambda a: [c[0] + r * cos(radians(a)), c[1] + r * sin(radians(a))]
        points = [at(first), at(first + 0.4 * sweep), at(first + sweep)]
        yield bent('three', name, why, points, c, r, first, sweep, w)
        yield bent('centre', name, why + ' From its centre.', [c, points[0]], c, r, first, sweep, w)
    yield Case('slot_three_line', 'Three places on a line have no arc.',
               dict(how='slot_three', points=[[0, 0], [5, 5], [9, 9]], width=2),
               occt=refuses(lambda p: edge(made(GC_MakeArcOfCircle(*map(spot, p.points))))), refused=True)
    yield Case('slot_centre_too_wide', 'Wider than twice the radius: the inner side is gone.',
               dict(how='slot_centre', points=[[0, 0], [5, 0]], width=10, sweep=90),
               occt=refuses(lambda p: plate(face(arc_edge([0, 0], 10, 0, 90), arc_edge([0, 0], 0, 0, 90)))), refused=True)


def arc_edge(c, r, first, sweep):
    circle = gp_Circ(gp_Ax2(spot(c), UP), float(r))
    return BRepBuilderAPI_MakeEdge(circle, radians(first), radians(first + sweep)).Edge()


# Circles

def round_plate(maker):
    if not maker.IsDone():
        raise Refused('OpenCascade makes no circle')
    return plate(face(BRepBuilderAPI_MakeEdge(maker.Value()).Edge()))


def circles():
    scad = 'translate([centre.x, centre.y, 0]) cylinder(4, r, r);'
    formula = lambda p: {'volume': pi * p.r ** 2 * H, 'faces': 3, 'edges': 2}
    for name, why, a, b in [
        ('plain', 'A level diameter.', [0, 0], [20, 0]), ('slanted', 'Slanted.', [1, 2], [7, 10]),
        ('tiny', 'A hundredth of a millimetre.', [0, 0], [0.006, 0.008]),
        ('large', 'Two metres.', [-1000, 0], [1000, 0]), ('far', 'Far away.', [9000, 9000], [9003, 8996]),
    ]:
        c, r = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], hypot(b[0] - a[0], b[1] - a[1]) / 2
        yield Case('circle_two_' + name, why, dict(how='circle_two', points=[a, b], centre=c, r=r),
                   occt=lambda p: plate(face(arc_edge(p.centre, p.r, 0, 360))),
                   **seen(name, scad) if r > 1 else dict(scad=None, no_scad='its grid is too coarse for so small a circle'),
                   formula=formula)
    for name, why, c, r, angles in [
        ('plain', 'Three places all around.', [0, 0], 10, [0, 120, 240]),
        ('near', 'All three on a tenth of the circle.', [3, 4], 12, [10, 25, 46]),
        ('clockwise', 'Named clockwise.', [-2, 5], 7, [200, 90, -30]),
        ('half', 'Two of them across.', [1, 1], 5, [0, 180, 77]),
        ('flat', 'Almost on a line.', [0, -500], 500, [89, 90, 91]),
        ('far', 'Far away.', [6000, 7000], 4, [15, 100, 300]),
    ]:
        points = [[c[0] + r * cos(radians(a)), c[1] + r * sin(radians(a))] for a in angles]
        yield Case('circle_three_' + name, why, dict(how='circle_three', points=points, centre=c, r=r),
                   occt=lambda p: round_plate(gce_MakeCirc(*map(spot, p.points))), **seen(name, scad), formula=formula)
    yield Case('circle_three_line', 'Three places on a line.', dict(how='circle_three', points=[[0, 0], [1, 1], [3, 3]]),
               occt=refuses(lambda p: round_plate(gce_MakeCirc(*map(spot, p.points)))), refused=True)
    yield Case('circle_two_nothing', 'Twice the same place.', dict(how='circle_two', points=[[4, 1], [4, 1]]),
               occt=refuses(lambda p: line(*p.points)), refused=True)


# Arcs, each closed by its chord

SCAD_ARC = PRISM + 'prism(on(centre, r, first, sweep, $fn));'


def segment_of(p):
    a = radians(p.sweep)
    return {'volume': p.r ** 2 / 2 * (a - sin(a)) * H, 'faces': 4, 'edges': 6}


def arcs():
    for name, why, c, r, first, sweep in [
        ('quarter', 'A quarter.', [0, 0], 10, 0, 90), ('half', 'Half a circle.', [2, 3], 8, 20, 180),
        ('most', 'Five sixths of a circle.', [0, 0], 10, -40, 300),
        ('flat', 'Two degrees of a large circle.', [0, -1000], 1000, 89, 2),
        ('across', 'Over the place where angles begin again.', [5, -5], 6, 150, 100),
        ('far', 'Far away.', [-8000, 3000], 5, 10, 200),
    ]:
        at = lambda a: [c[0] + r * cos(radians(a)), c[1] + r * sin(radians(a))]
        a, b, d = at(first), at(first + 0.3 * sweep), at(first + sweep)
        given = dict(centre=c, r=r, first=first, sweep=sweep)
        yield Case('arc_three_' + name, why, dict(how='arc_three', points=[a, b, d], **given),
                   occt=lambda p: with_chord(made(GC_MakeArcOfCircle(*map(spot, p.points)))), **seen(name, SCAD_ARC),
                   formula=segment_of)
        yield Case('arc_centre_' + name, why + ' By its centre, start and end.',
                   dict(how='arc_centre', points=[c, a, [c[0] + 3 * (d[0] - c[0]), c[1] + 3 * (d[1] - c[1])]], **given),
                   occt=lambda p: with_chord(made(GC_MakeArcOfCircle(
                       gp_Circ(gp_Ax2(spot(p.centre), UP), float(p.r)), radians(p.first), radians(p.first + p.sweep),
                       True))), **seen(name, SCAD_ARC), formula=segment_of)
        yield Case('arc_swept_' + name, why + ' By its angle.', dict(how='arc_swept', points=[c, a], **given),
                   occt=lambda p: with_chord(made(GC_MakeArcOfCircle(
                       gp_Circ(gp_Ax2(spot(p.centre), UP), float(p.r)), radians(p.first), radians(p.first + p.sweep),
                       True))), **seen(name, SCAD_ARC), formula=segment_of)
        # The curve before is a line that ends in the start of the arc, against the radius there.
        t = [-sin(radians(first)), cos(radians(first))]
        before = [a[0] - 5 * t[0], a[1] - 5 * t[1]]
        yield Case('arc_onwards_' + name, why + ' It goes on from a line without a corner.',
                   dict(how='arc_onwards', points=[before, a, d], **given),
                   occt=lambda p: with_chord(made(GC_MakeArcOfCircle(
                       spot(p.points[1]), gp_Vec(spot(p.points[0]), spot(p.points[1])), spot(p.points[2])))),
                   **seen(name, SCAD_ARC), formula=segment_of)
    yield Case('arc_three_line', 'Three places on a line.', dict(how='arc_three', points=[[0, 0], [2, 1], [4, 2]]),
               occt=refuses(lambda p: edge(made(GC_MakeArcOfCircle(*map(spot, p.points))))), refused=True)
    yield Case('arc_centre_nothing', 'The start is the centre.',
               dict(how='arc_centre', points=[[0, 0], [0, 0], [4, 2]]),
               occt=refuses(lambda p: line(*p.points[:2])), refused=True)
    yield Case('arc_onwards_ahead', 'No arc leads straight ahead.',
               dict(how='arc_onwards', points=[[0, 0], [5, 0], [9, 0]]),
               occt=refuses(lambda p: edge(made(GC_MakeArcOfCircle(spot(p.points[1]), gp_Vec(1, 0, 0), spot(p.points[2]))))),
               refused=True)


# Ellipses

def oval(p):
    turn = radians(p.turn)
    a, b, x = p.a, p.b, gp_Dir(cos(turn), sin(turn), 0)
    if b > a:
        a, b, x = b, a, gp_Dir(-sin(turn), cos(turn), 0)
    return gp_Elips(gp_Ax2(spot(p.centre), UP, x), float(a), float(b))


def ellipses():
    for name, why, c, a, b, turn in [
        ('plain', 'Along x.', [0, 0], 20, 10, 0), ('turned', 'Turned.', [4, 5], 15, 9, 33),
        ('upright', 'The second axis is the longer one.', [0, 0], 6, 14, 10),
        ('flat', 'A hundred times as long as wide.', [0, 0], 50, 0.5, 5),
        ('almost_round', 'Almost a circle.', [1, 2], 10, 9.999, 70), ('far', 'Far away.', [5000, 6000], 7, 3, -40),
    ]:
        fine = (192, 384, 768) if name == 'flat' else (96, 192, 384)
        yield Case('ellipse_whole_' + name, why, dict(how='ellipse', centre=c, a=a, b=b, turn=turn),
                   occt=lambda p: exact(face(BRepBuilderAPI_MakeEdge(oval(p)).Edge())),
                   **seen(name, 'translate([centre.x, centre.y, 0]) rotate(turn) scale([a, b, 1]) cylinder(4, 1, 1);', fn=fine),
                   formula=lambda p: {'volume': pi * p.a * p.b * H, 'faces': 3, 'edges': 2})

    scad = PRISM + '''translate([centre.x, centre.y, 0]) rotate(turn) prism([for (i = [0 : $fn])
                let (t = low + (high - low) * i / $fn) [a * cos(t), b * sin(t)]]);'''
    for name, why, c, a, b, turn, first, sweep in [
        ('quarter', 'A quarter between the axes.', [0, 0], 20, 10, 0, 0, 90),
        ('slanted', 'Between two slanted directions.', [3, 1], 20, 10, 25, 30, 100),
        ('most', 'Almost all of it.', [0, 0], 12, 7, 0, 200, 320),
        ('upright', 'The second axis is the longer one.', [0, 0], 6, 14, 0, -50, 170),
        ('flat', 'A flat one, around its sharp end.', [0, 0], 30, 3, 15, -20, 40),
        ('far', 'Far away.', [-4000, 2000], 9, 4, 80, 100, 150),
    ]:
        # The angle as one sees it from the centre, and the parameter that belongs to it.
        def parameter(angle):
            t = degrees(atan2(a * sin(radians(angle)), b * cos(radians(angle))))
            return t + 360 * round((angle - t) / 360)
        low, high = parameter(first), parameter(first + sweep)
        given = dict(centre=c, a=a, b=b, turn=turn, first=first, sweep=sweep, low=low, high=high)

        def judged(p):
            u, v = p.low, p.high
            shift = 90 if p.b > p.a else 0
            curve = made(GC_MakeArcOfEllipse(oval(p), radians(u - shift), radians(v - shift), True))
            return with_chord(curve)

        def formula(p):
            t = radians(p.high - p.low)
            return {'volume': p.a * p.b / 2 * (t - sin(t)) * H, 'faces': 4, 'edges': 6}
        yield Case('ellipse_angles_' + name, why, dict(how='ellipse_angles', **given), occt=judged,
                   **seen('slanted_ellipse' if name == 'slanted' else name, scad),
                   formula=formula)

        def on(t, far=1.0):
            x, y, w = a * cos(radians(t)) * far, b * sin(radians(t)) * far, radians(turn)
            return [c[0] + x * cos(w) - y * sin(w), c[1] + x * sin(w) + y * cos(w)]
        yield Case('ellipse_ends_' + name, why + ' By its ends.',
                   dict(how='ellipse_ends', points=[on(low), on(high, 1.5)], **given), occt=judged,
                   **seen('slanted_ellipse' if name == 'slanted' else name, scad),
                   formula=formula)
    yield Case('ellipse_nothing', 'A second radius of 0.', dict(how='ellipse', centre=[0, 0], a=5, b=0, turn=0),
               occt=refuses(lambda p: exact(face(BRepBuilderAPI_MakeEdge(oval(p)).Edge()))), refused=True)


# Conics

def bezier(p):
    points, weights = TColgp_Array1OfPnt(1, 3), TColStd_Array1OfReal(1, 3)
    for i, at in enumerate((p.points[0], p.points[2], p.points[1]), 1):
        points.SetValue(i, spot(at))
        weights.SetValue(i, 1.0)
    if p.rho >= 1:
        raise Refused('no weight of the middle point leads through the corner')
    weights.SetValue(2, p.rho / (1 - p.rho))
    return Geom_BezierCurve(points, weights)


def conic_area(rho):
    """Between the conic and its chord, as a part of the triangle with the apex."""
    w = rho / (1 - rho)
    if abs(w - 1) < 1e-12:
        return 2 / 3
    # Half the integral of x dy - y dx along the rational curve: w times the integral of 1 / (1 + 2 (w - 1) t (1 - t))^2.
    k = 1 - w * w
    if k > 0:
        s = sqrt(k)
        whole = (acos(w) - w * s) / (s ** 3)
    else:
        s = sqrt(-k)
        whole = (w * s - acosh(w)) / (s ** 3)
    return w * whole


def conics():
    scad = PRISM + '''w = rho / (1 - rho);
              prism([for (i = [0 : $fn]) let (t = i / $fn, u = 1 - t)
                (u * u * points[0] + 2 * u * t * w * points[2] + t * t * points[1]) / (u * u + 2 * u * t * w + t * t)]);'''
    for name, why, a, b, top, rho in [
        ('parabola', 'A parabola.', [0, 0], [20, 0], [10, 15], 0.5),
        ('ellipse', 'A piece of an ellipse.', [0, 0], [20, 0], [10, 15], 0.3),
        ('hyperbola', 'A piece of a hyperbola.', [0, 0], [20, 0], [10, 15], 0.75),
        ('quarter', 'A quarter of a circle, exactly.', [10, 0], [0, 10], [10, 10], sqrt(2) - 1),
        ('leaning', 'The corner of the tangents lies to one side.', [0, 0], [20, 3], [26, 14], 0.6),
        ('flat', 'Almost the straight line.', [0, 0], [30, 0], [12, 9], 0.02),
        ('full', 'Almost the corner.', [0, 0], [30, 0], [12, 20], 0.95),
        ('right', 'To the right of the way.', [0, 0], [10, 10], [12, 0], 0.4),
        ('far', 'Far away.', [3000, 3000], [3010, 3000], [3004, 3009], 0.55),
        ('small', 'Smaller than a millimetre.', [0, 0], [0.8, 0], [0.4, 0.6], 0.5),
    ]:
        def formula(p):
            (ax, ay), (bx, by), (cx, cy) = p.points
            return {'volume': abs((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)) / 2 * conic_area(p.rho) * H, 'faces': 4}
        rough = name in ('small', 'full')
        yield Case('conic_' + name, why, dict(how='conic', points=[a, b, top], rho=rho),
                   occt=lambda p: with_chord(bezier(p)), formula=formula,
                   **seen(name, scad, fn=(192, 384, 768) if rough else (48, 96, 192)))
    yield Case('conic_line', 'The corner of the tangents lies on the chord.',
               dict(how='conic', points=[[0, 0], [10, 0], [5, 0]], rho=0.5), occt=refuses(lambda p: with_chord(bezier(p))),
               refused=True)
    yield Case('conic_too_full', 'A fullness of 1 would be the corner itself.',
               dict(how='conic', points=[[0, 0], [10, 0], [5, 5]], rho=1), occt=refuses(lambda p: with_chord(bezier(p))),
               refused=True)


CASES = [*lines(), *rectangles(), *polygons(), *slots(), *circles(), *arcs(), *ellipses(), *conics()]
