# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Changes of drawn curves: corners rounded and bevelled, trimmed, extended, copied, mirrored, scaled, in rows and circles.

A drawing is a list of curves, each a row of numbers:
  1 x y x y           a line from place to place
  2 x y x y x y       an arc from the first place through the second to the third
  3 x y a b turn t u  a piece of an ellipse: centre, half axes, their angle, first and last parameter in degrees
  4 x y x y x y x y   a cubic Bezier curve
  5 x y r [angle]     a circle; the angle is for OpenCascade alone, whose circles have a seam that parts them
  6 x y a b turn      an ellipse
Curves that follow each other end where the next one begins, and the last one ends where the first one begins.
"""
import importlib.util
import pathlib
from math import acos, atan2, cos, degrees, hypot, pi, radians, sin, sqrt, tan

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform, BRepBuilderAPI_MakeEdge, BRepBuilderAPI_NurbsConvert
from OCP.ChFi2d import ChFi2d_ChamferAPI, ChFi2d_FilletAlgo, ChFi2d_FilletAPI
from OCP.GC import GC_MakeArcOfCircle
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.Geom import Geom_BezierCurve
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_GTrsf, gp_Mat, gp_Pln, gp_XYZ
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.BRepTools import BRepTools, BRepTools_WireExplorer
from OCP.Geom import Geom_TrimmedCurve
from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Line
from OCP.GeomConvert import GeomConvert, GeomConvert_CompCurveToBSplineCurve
from OCP.gp import gp_Pnt, gp_Vec
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
from OCP.TopoDS import TopoDS, TopoDS_Edge

from judge import Case
from occt import Refused, common, compound, cut, edges, extrude, join, length_of, line, merged, mirrored, moved, parts, polygon, spot, turned

_spec = importlib.util.spec_from_file_location('shapes', pathlib.Path(__file__).with_name('sketch-edit-shapes.py'))
_shapes = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_shapes)
exact, face, refuses, made = _shapes.exact, _shapes.face, _shapes.refuses, _shapes.made

H = 4       # the height of all plates


def ellipse(x, y, a, b, turn):
    t = radians(turn)
    return gp_Elips(gp_Ax2(spot([x, y]), gp_Dir(0, 0, 1), gp_Dir(cos(t), sin(t), 0)), float(a), float(b))


def way_of(angle):
    return gp_Dir(cos(radians(angle)), sin(radians(angle)), 0)


def edge(row):
    kind, *n = row
    if kind == 1:
        return line(n[:2], n[2:])
    if kind == 2:
        return BRepBuilderAPI_MakeEdge(made(GC_MakeArcOfCircle(spot(n[:2]), spot(n[2:4]), spot(n[4:])))).Edge()
    if kind == 3:
        t, u = radians(n[5]), radians(n[6])
        if t < u:
            return BRepBuilderAPI_MakeEdge(ellipse(*n[:5]), t, u).Edge()
        return TopoDS.Edge_s(BRepBuilderAPI_MakeEdge(ellipse(*n[:5]), u, t).Edge().Reversed())
    if kind == 4:
        points = TColgp_Array1OfPnt(1, 4)
        for i in range(4):
            points.SetValue(i + 1, spot(n[2 * i:2 * i + 2]))
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(points)).Edge()
    if kind == 5:
        return BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(spot(n[:2]), gp_Dir(0, 0, 1), way_of(n[3] if len(n) > 3 else 0)), float(n[2]))).Edge()
    return BRepBuilderAPI_MakeEdge(ellipse(*n)).Edge()


def flat(rows):
    return face(*map(edge, rows))


def plate(rows):
    return _shapes.plate(flat(rows)) if rows[0][0] == 5 else exact(flat(rows))


# The same in OpenSCAD: `path` gives the corners of a closed drawing, `at` a place on one curve.
PATH = _shapes.PRISM + '''
  function mid(a, b) = (a + b) / 2;
  function hub(a, b, c) = let (d = 2 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y)))
    [((a * a) * (b.y - c.y) + (b * b) * (c.y - a.y) + (c * c) * (a.y - b.y)) / d,
     ((a * a) * (c.x - b.x) + (b * b) * (a.x - c.x) + (c * c) * (b.x - a.x)) / d];
  function turns(a, b, c) = let (m = hub(a, b, c), f = atan2(a.y - m.y, a.x - m.x),
      e = ((atan2(c.y - m.y, c.x - m.x) - f) % 360 + 360) % 360)
    (b - a).x * (c - b).y - (b - a).y * (c - b).x > 0 ? e : e - 360;
  function at(q, s) =
    q[0] == 1 ? [q[1], q[2]] * (1 - s) + [q[3], q[4]] * s :
    q[0] == 2 ? let (a = [q[1], q[2]], b = [q[3], q[4]], c = [q[5], q[6]], m = hub(a, b, c), w = turns(a, b, c) * s)
      m + [(a - m).x * cos(w) - (a - m).y * sin(w), (a - m).x * sin(w) + (a - m).y * cos(w)] :
    q[0] == 3 ? let (t = q[6] + (q[7] - q[6]) * s, x = q[3] * cos(t), y = q[4] * sin(t))
      [q[1] + x * cos(q[5]) - y * sin(q[5]), q[2] + x * sin(q[5]) + y * cos(q[5])] :
    q[0] == 4 ? let (u = 1 - s) u * u * u * [q[1], q[2]] + 3 * u * u * s * [q[3], q[4]]
      + 3 * u * s * s * [q[5], q[6]] + s * s * s * [q[7], q[8]] :
    q[0] == 5 ? [q[1] + q[3] * cos(360 * s), q[2] + q[3] * sin(360 * s)] :
    let (x = q[3] * cos(360 * s), y = q[4] * sin(360 * s))
      [q[1] + x * cos(q[5]) - y * sin(q[5]), q[2] + x * sin(q[5]) + y * cos(q[5])];
  function path(rows) = [for (q = rows) let (n = q[0] == 1 ? 1 : $fn) for (i = [0 : n - 1]) at(q, i / n)];
  '''


# Rounded corners

def rounded(p):
    """Each corner by OpenCascade's own fillet of two edges in a plane."""
    # Two curves that meet at both their ends confuse it, so every curve is parted in its middle first.
    pieces, plane = [half for row in p.curves for half in halves(edge(row))], gp_Pln()
    arcs = {}
    for i, r in p.corners:
        i = 2 * i + 1
        j = (i + 1) % len(pieces)
        one, two = pieces[i], pieces[j]
        ends = [BRepAdaptor_Curve(one), BRepAdaptor_Curve(two)]
        corner = BRep_Tool.Pnt_s(last_of(one))
        # It has a way by formulas for lines and arcs, and one that searches. The first one gives up where arcs bend
        # inwards.
        for maker in (ChFi2d_FilletAPI(one, two, plane), ChFi2d_FilletAlgo(one, two, plane)):
            if maker.Perform(float(r)) and maker.NbResults(corner):
                break
        else:
            raise Refused('OpenCascade finds no arc for the corner')
        new = [TopoDS_Edge(), TopoDS_Edge()]
        arcs[i] = maker.Result(corner, new[0], new[1], -1)
        if arcs[i].IsNull() or any(e.IsNull() for e in new):
            raise Refused('OpenCascade finds no arc for the corner')
        for e, old in zip(new, ends):
            if length_of(e).Mass() > GCPnts_AbscissaPoint.Length_s(old) + 1e-7:
                raise Refused('the arc lies beyond the end of a curve')
        pieces[i], pieces[j] = new
    whole = face(*[e for i, piece in enumerate(pieces) for e in (piece, arcs.get(i)) if e is not None])
    return exact(whole_again(parts(merged(whole), TopAbs_FACE)[0]))


def halves(e):
    """The first and the second half of a curve, as one walks along it."""
    curve, whole = BRepAdaptor_Curve(e), BRep_Tool.Curve_s(e, 0.0, 0.0)
    first, last = curve.FirstParameter(), curve.LastParameter()
    two = [BRepBuilderAPI_MakeEdge(whole, a, b).Edge()
           for a, b in ((first, (first + last) / 2), ((first + last) / 2, last))]
    return [TopoDS.Edge_s(half.Reversed()) for half in two[::-1]] if e.Orientation() == TopAbs_REVERSED else two


def last_of(e):
    from OCP.TopExp import TopExp
    return TopExp.LastVertex_s(e, True)


def whole_again(flat):
    """A face whose ellipses and splines are one edge again where they were parted. OpenCascade does that by itself for
    lines and arcs only. Two pieces belong together when direction and curvature go on from one to the other."""
    walk, runs = BRepTools_WireExplorer(BRepTools.OuterWire_s(flat), flat), []
    while walk.More():
        e = walk.Current()
        curve, ends = BRep_Tool.Curve_s(e, 0.0, 0.0), BRepAdaptor_Curve(e)
        spline = GeomConvert.CurveToBSplineCurve_s(Geom_TrimmedCurve(curve, ends.FirstParameter(), ends.LastParameter()))
        if walk.Orientation() == TopAbs_REVERSED:
            spline.Reverse()
        runs.append((e, ends.GetType() not in (GeomAbs_Line, GeomAbs_Circle), [spline]))
        walk.Next()

    def bend(spline, t):
        at, way, more = gp_Pnt(), gp_Vec(), gp_Vec()
        spline.D2(t, at, way, more)
        return way.Normalized(), way.Crossed(more).Z() / way.Magnitude() ** 3

    def goes_on(one, two):
        if not (one[1] and two[1]) or one is two:
            return False
        (a, k), (b, m) = bend(one[2][-1], one[2][-1].LastParameter()), bend(two[2][0], two[2][0].FirstParameter())
        return a.Dot(b) > 1 - 1e-9 and abs(k - m) < 1e-6 * max(abs(k), 1e-3)
    # Beginning where one edge does not go on into the next, unless they all do.
    first = next((i for i in range(len(runs)) if not goes_on(runs[i - 1], runs[i])), 0)
    joined = []
    for run in runs[first:] + runs[:first]:
        if joined and goes_on(joined[-1], run):
            joined[-1][2].extend(run[2])
        else:
            joined.append(run)
    if len(joined) == len(runs):
        return flat
    edges = []
    for e, _, splines in joined:
        if len(splines) == 1:
            edges.append(e)
            continue
        one = GeomConvert_CompCurveToBSplineCurve(splines[0])
        for spline in splines[1:]:
            if not one.Add(spline, 1e-7, True):
                raise ValueError('two pieces do not go together')
        edges.append(BRepBuilderAPI_MakeEdge(one.BSplineCurve()).Edge())
    return face(*edges)


HALF = [2, 40, 0, 20, 20, 0, 0]


def all_round(rows, r):
    return [[i, r] for i in range(len(rows))]


def half_disc_area(r, big=20.0):
    """Half a disc whose two corners are rounded: between the line and each arc lies a piece that is taken away.

    The centre of a small arc lies r above the line and `big` - r from the middle. The corner piece is the triangle and
    sectors between the three centres."""
    x = sqrt((big - r) ** 2 - r * r)
    a = atan2(r, x)                     # the direction from the middle to the small centre
    corner = big * big * a / 2 - (x * r / 2 + r * r * (pi / 2 + a) / 2)
    return pi * big * big / 2 - 2 * corner


def fillets():
    def case(name, why, rows, r, corners=None, scad=True, formula=None, no_scad=None, **more):
        given = dict(how='round', curves=rows, corners=corners or all_round(rows, r), r=r)
        return Case('fillet_' + name, why, given, occt=refuses(rounded) if more.get('refused') else rounded,
                    scad=PATH + 'linear_extrude(4) offset(r) offset(delta = -r) polygon(path(curves));'
                    if scad and not more.get('refused') else None,
                    no_scad=no_scad if more.get('refused') is None else None, formula=formula, **more)
    base = [1, 0, 0, 40, 0]
    for name, why, r in [('line_arc', 'Half a disc: a line and an arc on both sides.', 3),
                         ('line_arc_large', 'The arcs almost meet on the line.', 9.5),
                         ('line_arc_small', 'A radius of a fiftieth of a millimetre.', 0.02)]:
        yield case(name, why, [base, HALF], r, formula=lambda p: {'volume': half_disc_area(p.r) * H, 'faces': 6},
                   fn=(192, 384, 768))
    lens = [[2, 0, 0, 20, -8, 40, 0], [2, 40, 0, 20, 12, 0, 0]]
    yield case('arc_arc', 'Two arcs that meet in sharp corners.', lens, 2)
    yield case('arc_arc_hollow', 'One arc bends inwards.',
               [[2, 0, 0, 20, 5, 40, 0], [2, 40, 0, 20, 25, 0, 0]], 1.5)
    yield case('three_arcs', 'A triangle of arcs.',
               [[2, 0, 0, 20, -6, 40, 0], [2, 40, 0, 36, 22, 20, 34], [2, 20, 34, 4, 22, 0, 0]], 5)
    yield case('line_ellipse', 'A line and half an ellipse.', [base, [3, 20, 0, 20, 12, 0, 0, 180]], 2,
               fn=(96, 192, 384))
    yield case('line_ellipse_turned', 'Half an ellipse that leans, cut off along its long axis.',
               [[1, -12, -16, 12, 16], [3, 0, 0, 20, 8, degrees(atan2(4, 3)), 0, 180]], 1.5,
               fn=(96, 192, 384))
    yield case('arc_ellipse', 'An arc below half an ellipse.',
               [[2, 0, 0, 20, -9, 40, 0], [3, 20, 0, 20, 14, 0, 0, 180]], 2.5)
    yield case('ellipse_ellipse', 'Half an ellipse and half a circle pass smoothly into each other: nothing to round.',
               [[3, 0, 0, 20, 8, 0, 0, 180], [2, -20, 0, 0, -20, 20, 0]], 1, scad=False,
               no_scad='smooth corners need no arc, and this case is about their refusal', refused=True)
    yield case('line_spline', 'A line and a cubic curve.', [base, [4, 40, 0, 34, 30, 8, 24, 0, 0]], 3)
    yield case('spline_spline', 'Two cubic curves.',
               [[4, 0, 0, 12, -14, 28, -10, 40, 0], [4, 40, 0, 30, 24, 14, 18, 0, 0]], 2)
    yield case('arc_spline', 'An arc and a cubic curve.',
               [[2, 0, 0, 20, -10, 40, 0], [4, 40, 0, 36, 22, 6, 28, 0, 0]], 2.5)
    yield case('ellipse_spline', 'A piece of an ellipse and a cubic curve.',
               [[3, 20, 0, 20, 9, 0, 180, 360], [4, 40, 0, 30, 24, 12, 20, 0, 0]], 2)
    yield case('mixed', 'Line, arc, ellipse and spline in one outline, one corner stays.',
               [base, [2, 40, 0, 44, 10, 40, 20], [3, 25, 20, 15, 8, 0, 0, 180], [4, 10, 20, 6, 16, -4, 8, 0, 0]], 2,
               corners=[[0, 2], [2, 2], [3, 2]], scad=False,
               no_scad='its rounding takes all corners of an outline and leaves none')
    yield case('far', 'Far away.', [[1, 5000, 3000, 5040, 3000], [2, 5040, 3000, 5020, 3020, 5000, 3000]], 3,
               scad=False, no_scad=_shapes.DIGITS, formula=lambda p: {'volume': half_disc_area(p.r) * H, 'faces': 6})
    yield case('too_large', 'The arc would touch the line beyond its end.', [[1, 0, 0, 40, 0], HALF], 25, refused=True)
    yield case('too_large_ellipse', 'No arc of this size fits between line and ellipse.',
               [base, [3, 20, 0, 20, 12, 0, 0, 180]], 30, refused=True)
    yield case('nothing', 'A radius of 0.', [base, HALF], 0, refused=True)


# Bevelled corners

def bevelled(p):
    """Cut edges at lengths from the corner; between lines by OpenCascade's own bevel."""
    pieces, news = [edge(row) for row in p.curves], {}
    for i, a, b in p.corners:
        j = (i + 1) % len(pieces)
        if p.curves[i][0] == p.curves[j][0] == 1:
            maker, new = ChFi2d_ChamferAPI(pieces[i], pieces[j]), [TopoDS_Edge(), TopoDS_Edge()]
            maker.Perform()
            news[i] = maker.Result(new[0], new[1], float(a), float(b))
            if news[i].IsNull():
                raise Refused('OpenCascade finds no bevel')
            pieces[i], pieces[j] = new
        else:
            one, u = shortened(pieces[i], a, True)
            two, v = shortened(pieces[j], b, False)
            news[i] = BRepBuilderAPI_MakeEdge(u, v).Edge()
            pieces[i], pieces[j] = one, two
    return exact(face(*[e for i, piece in enumerate(pieces) for e in (piece, news.get(i)) if e is not None]))


def shortened(e, by, at_end):
    curve = BRepAdaptor_Curve(e)
    first, last = curve.FirstParameter(), curve.LastParameter()
    if GCPnts_AbscissaPoint.Length_s(curve) <= by:
        raise Refused('the bevel takes more than there is')
    backwards = e.Orientation() == TopAbs_REVERSED
    from_last = at_end != backwards
    t = GCPnts_AbscissaPoint(1e-10, curve, -by if from_last else by, last if from_last else first).Parameter()
    whole = BRep_Tool.Curve_s(e, 0.0, 0.0)
    new = BRepBuilderAPI_MakeEdge(whole, *((first, t) if from_last else (t, last))).Edge()
    return TopoDS.Edge_s(new.Reversed()) if backwards else new, curve.Value(t)


# Walks along the facets of each curve and takes away a length at both ends.
WALK = PATH + '''
  function sums(v) = [for (i = 0, s = 0; i <= len(v); s = s + (i < len(v) ? v[i] : 0), i = i + 1) s];
  function rest(q, a, b) = let (n = q[0] == 1 ? 1 : $fn, v = [for (i = [0 : n]) at(q, i / n)],
      s = sums([for (i = [0 : n - 1]) norm(v[i + 1] - v[i])]), z = s[n] - b,
      spot = function (d) [for (i = [0 : n - 1]) if (d >= s[i] && d <= s[i + 1])
        v[i] + (v[i + 1] - v[i]) * (d - s[i]) / (s[i + 1] - s[i])][0])
    concat([a == 0 ? v[0] : spot(a)], [for (i = [0 : n]) if (s[i] > a + 1e-9 && s[i] < z - 1e-9) v[i]],
           b == 0 ? [] : [spot(z)]);
  function first_of(i) = let (k = [for (c = corners) if ((c[0] + 1) % len(curves) == i) c[2]]) len(k) ? k[0] : 0;
  function last_of(i) = let (k = [for (c = corners) if (c[0] == i) c[1]]) len(k) ? k[0] : 0;
  prism([for (i = [0 : len(curves) - 1]) each rest(curves[i], first_of(i), last_of(i))]);
  '''


def bevels():
    square = [[1, 0, 0, 40, 0], [1, 40, 0, 40, 30], [1, 40, 30, 0, 30], [1, 0, 30, 0, 0]]
    half = [[1, 0, 0, 40, 0], HALF]

    def case(name, why, rows, corners, how='bevel', formula=None, **more):
        refused = more.get('refused')
        return Case('chamfer_' + name, why, dict(how=how, curves=rows, corners=corners, **more.pop('extra', {})),
                    occt=refuses(bevelled) if refused else bevelled, scad=None if refused else WALK, formula=formula,
                    **more)
    yield case('equal', 'Two equal distances on a square corner.', square, [[0, 5, 5]],
               formula=lambda p: {'volume': (1200 - 12.5) * H, 'faces': 7})
    yield case('two_distances', 'Other distances on both lines.', square, [[1, 4, 11]],
               formula=lambda p: {'volume': (1200 - 22) * H, 'faces': 7})
    yield case('all', 'All four corners, which almost use up the short sides.', square,
               [[i, 14.9, 14.9] for i in range(4)], formula=lambda p: {'volume': (1200 - 2 * 14.9 ** 2) * H, 'faces': 10})
    yield case('slanted', 'A sharp corner of a triangle.',
               [[1, 0, 0, 40, 0], [1, 40, 0, 0, 30], [1, 0, 30, 0, 0]], [[0, 6, 9]],
               formula=lambda p: {'volume': (600 - 6 * 9 * 0.6 / 2) * H, 'faces': 6})
    yield case('line_arc', 'A line and an arc: 5 along the arc are an angle of 5 / 20.', half, [[0, 6, 5]])
    yield case('arc_line', 'The arc comes first.', half, [[1, 7, 3]])
    yield case('arc_arc', 'Two arcs.', [[2, 0, 0, 20, -8, 40, 0], [2, 40, 0, 20, 12, 0, 0]], [[0, 5, 8], [1, 3, 3]])
    yield case('ellipse', 'A line and half an ellipse.', [[1, 0, 0, 40, 0], [3, 20, 0, 20, 12, 0, 0, 180]], [[0, 4, 9]])
    yield case('spline', 'A line and a cubic curve.', [[1, 0, 0, 40, 0], [4, 40, 0, 34, 30, 8, 24, 0, 0]],
               [[0, 8, 10], [1, 10, 8]])
    yield case('tiny', 'A bevel of a hundredth of a millimetre on a line of 40 mm.', half, [[0, 0.01, 0.01]])

    # By an angle at the first line: the law of sines gives the second distance.
    for name, why, rows, i, d, angle, second in [
        ('angle_square', '30 degrees on a square corner.', square, 0, 9, 30, 9 * tan(radians(30))),
        ('angle_steep', '80 degrees.', square, 1, 3, 80, 3 * tan(radians(80))),
        ('angle_sharp', 'On a sharp corner with 36.87 degrees.', [[1, 0, 0, 40, 0], [1, 40, 0, 0, 30], [1, 0, 30, 0, 0]],
         0, 6, 50, 6 * sin(radians(50)) / sin(pi - radians(50) - atan2(3, 4))),
    ]:
        yield case(name, why, rows, [[i, d, second]], how='bevel_angle', extra=dict(size=[d, angle]))
    # On an arc the ray meets the circle again: the chord from the corner side.
    yield case('angle_arc', '40 degrees at a line, up to an arc.', half, [[0, 6, 20 * arc_met(6, 40)]], how='bevel_angle',
               extra=dict(size=[6, 40]))
    yield case('too_long', 'More than the line has.', square, [[0, 41, 5]], refused=True)
    yield case('too_long_arc', 'More than the arc has.', half, [[0, 5, 63]], refused=True)


def arc_met(d, angle):
    """Where a ray from (40 - d, 0) under an angle towards the corner (40, 0) meets the circle with r = 20 around (20, 0)."""
    x, w = 20 - d, radians(angle)
    s = -x * cos(w) + sqrt((x * cos(w)) ** 2 + 400 - x * x)
    return atan2(s * sin(w), x + s * cos(w))


# Trimmed and extended curves enclose what booleans cut out of whole bodies

def trims():
    def case(name, why, rows, steps, occt, scad, formula=None, **more):
        return Case('trim_' + name, why, dict(how='steps', curves=rows, steps=steps), occt=occt, scad=scad,
                    formula=formula, **more)
    disc = lambda x, y, r: face(edge([5, x, y, r]))
    oval = lambda *n: face(edge([6, *n]))
    half_plane = lambda x, y, w, h: polygon([[x, y], [x + w, y], [x + w, y + h], [x, y + h]])
    TRIM, EXTEND, TO = 1, 2, 3
    common_, cut_, join_ = (lambda one, other, work=work: exact(whole_again(parts(merged(work(one, other)), TopAbs_FACE)[0]))
                            for work in (common, cut, join))
    segment = lambda r, d: r * r * acos(d / r) - d * sqrt(r * r - d * d)
    yield case('circle_line', 'A circle and a line that crosses it: the smaller piece stays.',
               [[5, 0, 0, 15], [1, -30, 5, 30, 5]], [[TRIM, 0, 0, -15], [TRIM, 1, -25, 5], [TRIM, 1, 25, 5]],
               lambda p: common_(disc(0, 0, 15), half_plane(-20, 5, 40, 20)),
               PATH + 'prism(let (w = asin(1 / 3)) [for (i = [0 : $fn]) 15 * [cos(w + (180 - 2 * w) * i / $fn),'
               ' sin(w + (180 - 2 * w) * i / $fn)]]);', lambda p: {'volume': segment(15, 5) * H, 'faces': 4})
    yield case('two_circles', 'The lens between two circles.',
               [[5, 0, 0, 12], [5, 15, 0, 10]], [[TRIM, 0, -12, 0], [TRIM, 1, 25, 0]],
               lambda p: common_(disc(0, 0, 12), disc(15, 0, 10)),
               '''intersection() { cylinder(4, 12, 12, $fn = 4 * $fn); translate([15, 0, 0]) cylinder(4, 10, 10, $fn = 4 * $fn); }''',
               lambda p: {'volume': (segment(12, (225 + 144 - 100) / 30) + segment(10, 15 - (225 + 144 - 100) / 30)) * H})
    yield case('two_circles_outside', 'What one circle leaves of the other.',
               [[5, 0, 0, 12], [5, 15, 0, 10]], [[TRIM, 0, 12, 0], [TRIM, 1, 25, 0]],
               lambda p: cut_(disc(0, 0, 12), disc(15, 0, 10)),
               'difference() { cylinder(4, 12, 12); translate([15, 0, -1]) cylinder(6, 10, 10); }')
    yield case('circle_ellipse', 'A circle and an ellipse.',
               [[5, 0, 0, 12], [6, 14, 2, 14, 7, 20]], [[TRIM, 0, -12, 0], [TRIM, 1, 27, 7]],
               lambda p: common_(disc(0, 0, 12), oval(14, 2, 14, 7, 20)),
               '''intersection() { cylinder(4, 12, 12);
                 translate([14, 2, -1]) rotate(20) scale([14, 7, 1]) cylinder(6, 1, 1); }''',
               fn=(192, 384, 768))
    yield case('two_ellipses', 'A cross of two ellipses with everything outside of both, four pieces each time.',
               [[6, 0, 0, 20, 8, 0], [6, 0, 0, 20, 8, 90]],
               [[TRIM, 0, 0, 8], [TRIM, 0, 0, -8], [TRIM, 1, 8, 0], [TRIM, 1, -8, 0]],
               lambda p: join_(oval(0, 0, 20, 8, 0), oval(0, 0, 20, 8, 90)),
               'union() for (a = [0, 90]) rotate(a) scale([20, 8, 1]) cylinder(4, 1, 1);')
    bow = [4, -5, 8, 10, 28, 30, -16, 45, 10]
    yield case('spline_lines', 'A cubic curve between two walls: both ends go, and the ends of the walls.',
               [bow, [1, 5, -10, 5, 30], [1, 35, -10, 35, 30], [1, 0, -5, 40, -5]],
               [[TRIM, 0, -4, 9], [TRIM, 0, 44, 9], [TRIM, 1, 5, 29], [TRIM, 2, 35, 29], [TRIM, 1, 5, -9],
                [TRIM, 2, 35, -9], [TRIM, 3, 1, -5], [TRIM, 3, 39, -5]],
               lambda p: common_(flat([bow, [1, 45, 10, 45, -30], [1, 45, -30, -5, -30], [1, -5, -30, -5, 8]]),
                                half_plane(5, -5, 30, 60)),
               PATH + '''intersection() { translate([5, -5, 0]) cube([30, 60, 4]);
                 prism(concat([for (i = [0 : $fn]) at(curves[0], i / $fn)], [[45, -30], [-5, -30]])); }''')
    yield case('corner_of_lines', 'Four lines that cross each other: eight ends go.',
               [[1, -5, 0, 25, 0], [1, 20, -5, 20, 15], [1, 25, 10, -5, 10], [1, 0, 15, 0, -5]],
               [[TRIM, 0, -4, 0], [TRIM, 0, 24, 0], [TRIM, 1, 20, -4], [TRIM, 1, 20, 14], [TRIM, 2, 24, 10],
                [TRIM, 2, -4, 10], [TRIM, 3, 0, 14], [TRIM, 3, 0, -4]],
               lambda p: _shapes.plate(half_plane(0, 0, 20, 10)), 'cube([20, 10, 4]);', lambda p: {'volume': 800, 'faces': 6})
    yield case('arc_twice', 'An arc loses both its ends.',
               [[2, 20, -5, 0, 20, -20, -5], [1, -30, 3, 30, 3]],
               [[TRIM, 0, 20, -4], [TRIM, 0, -20, -4], [TRIM, 1, -29, 3], [TRIM, 1, 29, 3]],
               lambda p: common_(disc(0, -0.5, 20.5), half_plane(-30, 3, 60, 40)),
               PATH + '''prism(let (w = asin(3.5 / 20.5)) [for (i = [0 : $fn])
                 [0, -0.5] + 20.5 * [cos(w + (180 - 2 * w) * i / $fn), sin(w + (180 - 2 * w) * i / $fn)]]);''',
               lambda p: {'volume': segment(20.5, 3.5) * H})
    yield case('touching', 'A line that only touches the circle parts it too: the piece between touch and crossing goes.',
               [[5, 0, 0, 10], [1, -20, 10, 20, 10], [1, 6, -20, 6, 20]],
               [[TRIM, 0, -10, 0], [TRIM, 0, 10, 0], [TRIM, 1, -15, 10], [TRIM, 1, 15, 10], [TRIM, 2, 6, -15],
                [TRIM, 2, 6, 15]],
               lambda p: cut_(half_plane(0, 8, 6, 2), disc(0, 0, 10)),
               PATH + '''prism(concat([[6, 10]], let (w = acos(0.6)) [for (i = [0 : $fn])
                 10 * [cos(90 - (90 - w) * i / $fn), sin(90 - (90 - w) * i / $fn)]]));''',
               lambda p: {'volume': (60 - (6 * 8 / 2 + 50 * atan2(6, 8))) * H, 'faces': 5})
    yield case('tiny_on_huge', 'A circle of 1 mm on a line of 10 m.',
               [[5, 0, 0, 1], [1, -5000, 0, 5000, 0]], [[TRIM, 0, 0, -1], [TRIM, 1, -4000, 0], [TRIM, 1, 4000, 0]],
               lambda p: common_(disc(0, 0, 1), half_plane(-2, 0, 4, 3)),
               'intersection() { cylinder(4, 1, 1); translate([-2, 0, 0]) cube([4, 3, 4]); }',
               lambda p: {'volume': pi / 2 * H, 'faces': 4})
    refused = lambda p: _shapes.plate(face(*[]))
    yield case('at_a_crossing', 'Where two pieces meet nobody can say which one goes.',
               [[1, -5, 0, 5, 0], [1, 0, -5, 0, 5]], [[TRIM, 0, 0, 0]], refuses(refused), None, refused=True)

    # Extended
    yield Case('extend_lines', 'Four lines that stop before their corners go on to a place or to the next curve.',
               dict(how='steps', curves=[[1, 0, 0, 15, 0], [1, 20, 0, 20, 8], [1, 20, 10, 5, 10], [1, 0, 10, 0, 0]],
                    steps=[[EXTEND, 0, 15, 0], [TO, 1, 20, 10], [EXTEND, 2, 5, 10]]),
               occt=lambda p: _shapes.plate(half_plane(0, 0, 20, 10)), scad='cube([20, 10, 4]);', formula=lambda p: {'volume': 800})
    yield Case('extend_arc', 'An arc goes on around its centre to a line.',
               dict(how='steps', curves=[[2, 0, 10, -8, 6, -10, 0], [1, 0, 10, 0, -10]], steps=[[EXTEND, 0, -10, 0]]),
               occt=lambda p: common_(disc(0, 0, 10), half_plane(-20, -20, 20, 40)),
               scad='intersection() { cylinder(4, 10, 10); translate([-20, -20, 0]) cube([20, 40, 4]); }',
               formula=lambda p: {'volume': 50 * pi * H})
    yield Case('extend_arc_to', 'An arc goes on to a place from the end that is nearer to it, here by more than a third of a turn.',
               dict(how='steps', curves=[[2, 10, 0, 6, 8, 0, 10], [1, -8, -6, 10, 0]], steps=[[TO, 0, -8, -6]]),
               occt=lambda p: plate([[2, 10, 0, 0, 10, -8, -6], [1, -8, -6, 10, 0]]),
               scad=PATH + 'prism(path([[2, 10, 0, 0, 10, -8, -6], [1, -8, -6, 10, 0]]));',
               formula=lambda p: {'volume': 50 * (pi + atan2(6, 8) + 0.6) * H})
    yield Case('extend_ellipse', 'A piece of an ellipse goes on to a line.',
               dict(how='steps', curves=[[3, 0, 0, 20, 9, 0, 0, 100], [1, -25, 0, 20, 0]],
                    steps=[[EXTEND, 0, -3, 9], [TRIM, 1, -24, 0]]),
               occt=lambda p: common_(oval(0, 0, 20, 9, 0), half_plane(-30, 0, 60, 30)),
               scad='intersection() { scale([20, 9, 1]) cylinder(4, 1, 1); translate([-30, 0, 0]) cube([60, 30, 4]); }',
               formula=lambda p: {'volume': 90 * pi * H})
    # The cubic curve y = x^3 / 400 from 0 to 10 goes on to the line x = 16, where it is 10.24 high.
    cubic = lambda w: [4, 0, 0, w / 3, 0, 2 * w / 3, 0, w, w ** 3 / 400]
    yield Case('extend_spline', 'A cubic curve of one piece goes on as what it is.',
               dict(how='steps', curves=[cubic(10), [1, 16, 0, 16, 20], [1, 16, 0, 0, 0]],
                    steps=[[EXTEND, 0, 10, 2.5], [TRIM, 1, 16, 19]]),
               occt=lambda p: plate([cubic(16), [1, 16, 10.24, 16, 0], [1, 16, 0, 0, 0]]),
               scad=PATH + 'prism(concat([for (i = [0 : $fn]) let (x = 16 * i / $fn) [x, x * x * x / 400]], [[16, 0]]));',
               formula=lambda p: {'volume': 16 ** 4 / 1600 * H})
    yield Case('extend_far', 'A line of 1 mm goes on over 1 m.',
               dict(how='steps', curves=[[1, 0, 0, 1, 0], [1, 1000, 0, 1000, 5], [1, 1000, 5, 0, 5], [1, 0, 5, 0, 0]],
                    steps=[[EXTEND, 0, 1, 0]]),
               occt=lambda p: _shapes.plate(half_plane(0, 0, 1000, 5)), scad='cube([1000, 5, 4]);', formula=lambda p: {'volume': 20000})
    for name, why, rows, step in [
        ('nothing', 'Nothing lies in the way.', [[1, 0, 0, 5, 0], [1, 10, 3, 10, 9]], [EXTEND, 0, 5, 0]),
        ('closed', 'A circle has no end.', [[5, 0, 0, 5], [1, 10, -3, 10, 9]], [EXTEND, 0, 5, 0]),
        ('back', 'A place that lies on the line already.', [[1, 0, 0, 5, 0]], [TO, 0, 4, 0])]:
        yield Case('extend_' + name, why, dict(how='steps', curves=rows, steps=[step]), occt=refuses(refused),
                   refused=True)


# Broken, split and joined: how many pieces, and how long the shortest and the longest one is

def long(curve, first, last):
    """The length in 64 parts. In one go OpenCascade is wrong by 0.25 % for a cubic curve with a turning point, 57.528
    instead of 57.38697."""
    ts = [first + (last - first) * i / 64 for i in range(65)]
    return sum(GCPnts_AbscissaPoint.Length_s(curve, a, b) for a, b in zip(ts, ts[1:]))


def cubic_length(row, first=0.0, last=1.0):
    """The same without OpenCascade: Gauss' rule with two places in each of 4000 parts of a cubic Bezier curve."""
    steps = [3 * (row[i + 3] - row[i + 1]) for i in range(6)]

    def speed(t):
        u = 1 - t
        return hypot(*(u * u * steps[i] + 2 * u * t * steps[2 + i] + t * t * steps[4 + i] for i in (0, 1)))
    half = (last - first) / 8000
    middles = [first + (2 * i + 1) * half for i in range(4000)]
    return sum(half * (speed(m - half / sqrt(3)) + speed(m + half / sqrt(3))) for m in middles)


def pieces():
    from OCP.BOPAlgo import BOPAlgo_Builder

    def broken(p):
        """OpenCascade puts all edges together, which parts them where they cross."""
        work = BOPAlgo_Builder()
        for row in p.curves:
            work.AddArgument(edge(row))
        work.Perform()
        if work.HasErrors():
            raise Refused('OpenCascade cannot part the curves')
        ends = [BRepAdaptor_Curve(e) for e in edges(work.Shape())]
        found = [long(c, c.FirstParameter(), c.LastParameter()) for c in ends]
        return {'pieces': len(found), 'shortest': min(found), 'longest': max(found), 'together': sum(found)}
    NO = 'its curves have no lengths'
    alls = lambda n: [[4, i, 0, 0] for i in range(n)]

    def case(name, why, rows, formula):
        # OpenCascade parts no closed curve at a place where nothing crosses it, and neither do we.
        return Case('break_' + name, why, dict(how='pieces', curves=rows, steps=alls(len(rows))), occt=broken, scad=None,
                    no_scad=NO, formula=formula)
    yield case('cross', 'Two lines.', [[1, -5, 0, 15, 0], [1, 0, -4, 0, 12]],
               lambda p: {'pieces': 4, 'shortest': 4, 'longest': 15, 'together': 36})
    yield case('circle_line', 'A line through the centre of a circle.', [[5, 0, 0, 10], [1, -20, 0, 25, 0]],
               lambda p: {'pieces': 5, 'shortest': 10, 'longest': 10 * pi, 'together': 45 + 20 * pi})
    yield case('two_circles', 'Two circles through the centre of each other.', [[5, 0, 0, 10, 60], [5, 10, 0, 10, 120]],
               lambda p: {'pieces': 4, 'shortest': 20 * pi / 3, 'longest': 40 * pi / 3, 'together': 40 * pi})
    yield case('ellipse_line', 'An ellipse and its long axis.', [[6, 0, 0, 20, 10, 0], [1, -30, 0, 30, 0]], None)
    yield case('spline_line', 'A cubic curve that crosses a line three times.',
               [[4, 0, 0, 10, 40, 20, -40, 30, 0], [1, -5, 1, 35, 1]],
               lambda p: {'together': cubic_length(p.curves[0]) + 40})
    yield case('touch', 'A line that touches a circle, and one that ends on it.',
               [[5, 0, 0, 10], [1, -20, 10, 20, 10], [1, 10, 0, 30, 0]],
               lambda p: {'pieces': 5, 'shortest': 5 * pi, 'longest': 15 * pi, 'together': 60 + 20 * pi})
    yield case('grid', 'Six lines.', [[1, -1, y, 30, y] for y in (0, 10, 20)] + [[1, x, -2, x, 23] for x in (0, 10, 20)],
               lambda p: {'pieces': 24, 'shortest': 1, 'longest': 10, 'together': 168})

    def parts_of(p):
        """The curve parted at the place nearest to each of the given ones."""
        e = edge(p.curves[0])
        curve, found = BRepAdaptor_Curve(e), []
        from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve
        whole = BRep_Tool.Curve_s(e, 0.0, 0.0)
        first, last = curve.FirstParameter(), curve.LastParameter()
        ts = [first, last]
        for _op, _c, x, y in p.steps:
            foot = GeomAPI_ProjectPointOnCurve(spot([x, y]), whole, first, last)
            if not foot.NbPoints() or min(abs(foot.LowerDistanceParameter() - t) for t in (first, last)) < 1e-9:
                raise Refused('the place is an end of the curve')
            ts.append(foot.LowerDistanceParameter())
        ts.sort()
        found = [long(curve, a, b) for a, b in zip(ts, ts[1:])]
        return {'pieces': len(found), 'shortest': min(found), 'longest': max(found), 'together': sum(found)}
    for name, why, row, x, y, formula in [
        ('line', 'A line, by a place beside it.', [1, 0, 0, 30, 0], 10, 7,
         {'pieces': 2, 'shortest': 10, 'longest': 20, 'together': 30}),
        ('arc', 'An arc of 180 degrees at 60.', [2, 10, 0, 0, 10, -10, 0], 5, 5 * sqrt(3),
         {'pieces': 2, 'shortest': 10 * pi / 3, 'longest': 20 * pi / 3, 'together': 10 * pi}),
        ('ellipse', 'A piece of an ellipse.', [3, 0, 0, 20, 10, 0, 0, 180], 3, 12, None),
        ('spline', 'A cubic curve.', [4, 0, 0, 10, 40, 20, -40, 30, 0], 8, 10,
         {'together': cubic_length([4, 0, 0, 10, 40, 20, -40, 30, 0])}),
    ]:
        yield Case('split_' + name, why, dict(how='pieces', curves=[row], steps=[[5, 0, x, y]]), occt=parts_of, scad=None,
                   no_scad=NO, formula=(lambda f: lambda p: f)(formula) if formula else None)
    yield Case('split_end', 'At its end a line has nothing to part.',
               dict(how='pieces', curves=[[1, 0, 0, 30, 0]], steps=[[5, 0, 30, 0]]), occt=refuses(parts_of), refused=True)

    def joined(p):
        """OpenCascade puts neighbours into one wire; its length and the number of curves that are left."""
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
        wire = BRepBuilderAPI_MakeWire()
        for row in p.curves:
            wire.Add(edge(row))
        if not wire.IsDone():
            raise Refused('the curves do not meet')
        ends = [BRepAdaptor_Curve(e) for e in edges(wire.Wire())]
        return {'pieces': 1, 'together': sum(long(c, c.FirstParameter(), c.LastParameter()) for c in ends)}
    for name, why, rows, formula in [
        ('lines', 'Two lines along each other become one line.', [[1, 0, 0, 10, 5], [1, 10, 5, 30, 15]],
         {'pieces': 1, 'together': hypot(30, 15)}),
        ('arcs', 'Two arcs of one circle.', [[2, 10, 0, 8, 6, 0, 10], [2, 0, 10, -8, 6, -10, 0]],
         {'pieces': 1, 'together': 10 * pi}),
        ('circle', 'Two halves become the whole circle.', [[2, 10, 0, 0, 10, -10, 0], [2, -10, 0, 0, -10, 10, 0]],
         {'pieces': 1, 'together': 20 * pi}),
        ('line_arc', 'A line and an arc without a corner become one spline.', [[1, -10, -10, 0, -10], [2, 0, -10, 10, 0, 0, 10]],
         {'pieces': 1, 'together': 10 + 10 * pi}),
        ('spline_ellipse', 'A cubic curve and a piece of an ellipse without a corner.', [[4, 0, 0, 5, -9, 20, -9, 20, 0], [3, 40, 0, 20, 8, 0, 180, 60]],
         None),
        ('spline_spline', 'Two halves of one cubic curve, which are x = 30 t each time.',
         [[4, 0, 0, 5, 20, 10, 10, 15, 0], [4, 15, 0, 20, -10, 25, -20, 30, 0]],
         {'pieces': 1, 'together': 2 * cubic_length([4, 0, 0, 5, 20, 10, 10, 15, 0])}),
        ('line_spline', 'A line and a cubic curve that begins in its direction.',
         [[1, -12, -16, 0, 0], [4, 0, 0, 6, 8, 20, 9, 30, 0]],
         {'pieces': 1, 'together': 20 + cubic_length([4, 0, 0, 6, 8, 20, 9, 30, 0])}),
        ('ellipse_whole', 'Two pieces become the whole ellipse.',
         [[3, 5, 5, 20, 8, 30, 10, 150], [3, 5, 5, 20, 8, 30, 150, 370]], None),
        ('ellipses', 'Two pieces of one ellipse.', [[3, 0, 0, 20, 8, 30, 0, 70], [3, 0, 0, 20, 8, 30, 70, 200]], None),
    ]:
        yield Case('join_' + name, why, dict(how='pieces', curves=rows, steps=[[6, 0, 1, 0]]), occt=joined, scad=None,
                   no_scad=NO, formula=(lambda f: lambda p: f)(formula) if formula else None)
    yield Case('join_apart', 'Two lines that do not meet.',
               dict(how='pieces', curves=[[1, 0, 0, 10, 0], [1, 11, 0, 20, 0]], steps=[[6, 0, 1, 0]]),
               occt=refuses(joined), refused=True)


# Copies

FLAG = [[1, 0, 0, 16, 0], [2, 16, 0, 20, 8, 14, 14], [1, 14, 14, 0, 0]]
LEAF = [[3, 10, 0, 10, 6, 0, 180, 360], [4, 20, 0, 17, 12, 6, 9, 0, 0]]


def stretched(shape, centre, sx, sy):
    change = gp_GTrsf(gp_Mat(sx, 0, 0, 0, sy, 0, 0, 0, 1), gp_XYZ(centre[0] * (1 - sx), centre[1] * (1 - sy), 0))
    return BRepBuilderAPI_GTransform(shape, change, True).Shape()


def shifted(rows, x, y):
    """The rows with every place moved."""
    places = {1: 4, 2: 6, 3: 2, 4: 8, 5: 2, 6: 2}
    return [[r[0]] + [n + (0 if i >= places[r[0]] else (x, y)[i % 2]) for i, n in enumerate(r[1:])] for r in rows]


def copies():
    one = 'module one() prism(path(curves));\n'

    def case(kind, name, why, rows, numbers, occt, scad, **more):
        far = name == 'far'
        return Case('%s_%s' % (kind, name), why, dict(how=kind, curves=rows, **numbers), occt=occt,
                    scad=None if far else PATH + one + scad, no_scad=_shapes.DIGITS if far else None,
                    fn=(96, 192, 384) if rows[0][0] == 6 else (24, 48, 96) if name == 'circles' else (48, 96, 192), **more)
    for name, why, rows, by, turn in [
        ('moved', 'Moved.', FLAG, [30, 7], 0), ('turned', 'Turned by a right angle.', FLAG, [-4, 0], 90),
        ('both', 'Turned and moved, with ellipse and spline.', LEAF, [40, 10], 33),
        ('back', 'Turned the other way.', LEAF, [-5, 30], -120), ('beside', 'A copy that shares nothing.', FLAG, [200, 0], 1),
        ('circle', 'A circle.', [[5, 3, 4, 5]], [20, 1], 70), ('ellipse', 'A whole ellipse.', [[6, 0, 0, 9, 4, 20]], [25, 0], 45),
        ('small', 'A step of 0.5 mm: the copy lies almost on its original.', [[1, 0, 0, 10, 0], [1, 10, 0, 10, 0.25],
         [1, 10, 0.25, 0, 0.25], [1, 0, 0.25, 0, 0]], [0, 0.5], 0),
    ]:
        yield case('copy', name, why, rows, dict(by=by, turn=turn),
                   lambda p: compound([plate(p.curves), moved(turned(plate(p.curves), p.turn), [*p.by, 0])]),
                   'one(); translate([by.x, by.y, 0]) rotate(turn) one();')
    for name, why, rows, centre, scale in [
        ('even', 'Twice as large.', FLAG, [0, 0], [2, 2]), ('smaller', 'By 0.3 around a place beside it.', LEAF, [50, 20], [0.3, 0.3]),
        ('uneven', 'Along x only: arcs become pieces of ellipses.', FLAG, [0, 0], [2, 1]),
        ('uneven_leaf', 'Ellipse and spline, flat.', LEAF, [5, 5], [1.5, 0.4]),
        ('circle', 'A circle becomes an ellipse.', [[5, 3, 4, 5]], [0, 0], [3, 1]),
        ('circle_upright', 'And one that is longer along y.', [[5, 3, 4, 5]], [3, 4], [1, 2.5]),
        ('ellipse', 'A slanted ellipse, whose axes turn.', [[6, 0, 0, 9, 4, 30]], [0, 0], [1, 2]),
        ('mirrored', 'A negative factor mirrors.', LEAF, [0, 0], [-1, 1]),
        ('turned', 'Two negative ones turn by half a turn.', FLAG, [3, 3], [-1.2, -1.2]),
        ('tiny', 'By a thousandth.', [[5, 0, 0, 1000]], [0, 0], [0.01, 0.01]),
    ]:
        yield case('scale', name, why, rows, dict(centre=centre, scale=scale),
                   lambda p: exact_again(stretched(exact(flat(p.curves)), p.centre, *p.scale)),
                   'translate([centre.x, centre.y, 0]) scale([scale.x, scale.y, 1]) translate([-centre.x, -centre.y, 0]) one();')
    yield Case('scale_nothing', 'By 0.', dict(how='scale', curves=FLAG, centre=[0, 0], scale=[1, 0]),
               occt=refuses(lambda p: _shapes.done(BRepBuilderAPI_NurbsConvert(stretched(exact(flat(p.curves)), [0, 0], 1, 0), True), '')),
               refused=True)
    mirrors = [
        ('upright', 'At an upright line.', FLAG, [25, 0], [25, 10]), ('slanted', 'At a slanted line.', FLAG, [30, 0], [20, 30]),
        ('level', 'At a level line.', LEAF, [0, -20], [7, -20]), ('left', 'The line lies on the other side.', LEAF, [-3, 0], [-10, 40]),
        ('circle', 'A circle.', [[5, 3, 4, 5]], [20, 0], [15, 30]), ('ellipse', 'A slanted ellipse.', [[6, 0, 0, 9, 4, 30]], [15, 0], [12, 9]),
        ('far', 'The mirror is a meter away.', FLAG, [1000, 0], [1000, 1]),
        ('short', 'The mirror is a line of 0.1 mm.', FLAG, [25, 3], [25.06, 3.08]),
    ]
    image = lambda p, rows: compound([plate(rows), mirrored(plate(rows), [p.line[0][1] - p.line[1][1], p.line[1][0] - p.line[0][0], 0], [*p.line[0], 0])])
    mirror_scad = '''one(); translate([line[0].x, line[0].y, 0])
        mirror([line[0].y - line[1].y, line[1].x - line[0].x, 0]) translate([-line[0].x, -line[0].y, 0]) one();'''
    for name, why, rows, a, b in mirrors:
        yield case('mirror', name, why, rows, dict(line=[a, b], start=[0, 0]), lambda p: image(p, p.curves), mirror_scad)
    # Linked: drawn somewhere else, copied, then moved to where the judges have it.
    yield case('mirror', 'followed', 'The original moved after it was mirrored.', FLAG, dict(line=[[30, 0], [20, 30]], start=[-9, 4]),
               lambda p: image(p, p.curves), mirror_scad)
    yield case('mirror', 'followed_leaf', 'The same with ellipse and spline.', LEAF, dict(line=[[30, 0], [32, 30]], start=[-20, 3]),
               lambda p: image(p, p.curves), mirror_scad)
    yield Case('mirror_no_line', 'A mirror without a length.', dict(how='mirror', curves=FLAG, line=[[5, 5], [5, 5]], start=[0, 0]),
               occt=refuses(lambda p: mirrored(plate(p.curves), [0, 0, 0])), refused=True)

    def grid(p):
        (ax, ay, n, a), (bx, by, m, b) = p.rows
        ways = [[ax / hypot(ax, ay) * a, ay / hypot(ax, ay) * a], [bx / hypot(bx, by) * b, by / hypot(bx, by) * b]]
        base = plate(p.curves)
        gone = [tuple(x) for x in p.gone]
        return compound([moved(base, [ways[0][0] * i + ways[1][0] * j, ways[0][1] * i + ways[1][1] * j, 0])
                         for i in steps(n, p.middle[0]) for j in steps(m, p.middle[1]) if (i, j) not in gone])
    grid_scad = '''u = [rows[0][0], rows[0][1]]; v = [rows[1][0], rows[1][1]]; n = rows[0][2]; m = rows[1][2];
        f = middle[0] * (n - 1) / 2; g = middle[1] * (m - 1) / 2;
        for (i = [-f : n - 1 - f], j = [-g : m - 1 - g]) if (len([for (x = gone) if (x == [i, j]) 1]) == 0)
          translate([each (u / norm(u) * rows[0][3] * i + v / norm(v) * rows[1][3] * j), 0]) one();'''
    for name, why, rows, two, middle, gone, start in [
        ('one', 'Four in a row.', FLAG, [[1, 0, 4, 25], [0, 1, 1, 1]], [0, 0], [], [0, 0]),
        ('two', 'Three by four.', FLAG, [[1, 0, 4, 25], [0, 1, 3, 20]], [0, 0], [], [0, 0]),
        ('slanted', 'Rows that do not stand square.', LEAF, [[3, 1, 3, 26], [-1, 2, 2, 24]], [0, 0], [], [0, 0]),
        ('backwards', 'A negative distance.', FLAG, [[1, 0, 3, -25], [0, 1, 2, -20]], [0, 0], [], [0, 0]),
        ('middle', 'To both sides of the original.', FLAG, [[1, 0, 5, 25], [0, 1, 3, 20]], [1, 1], [], [0, 0]),
        ('middle_one', 'To both sides in one row only.', FLAG, [[1, 0, 3, 25], [0, 1, 2, 20]], [1, 0], [], [0, 0]),
        ('gaps', 'Two places stay empty.', FLAG, [[1, 0, 4, 25], [0, 1, 3, 20]], [0, 0], [[1, 1], [3, 0]], [0, 0]),
        ('circles', 'Twenty circles.', [[5, 0, 0, 2]], [[1, 0, 5, 5], [0, 1, 4, 5]], [0, 0], [], [0, 0]),
        ('followed', 'The original moved after it was copied.', LEAF, [[1, 0, 3, 25], [0, 1, 2, 24]], [0, 0], [], [7, -30]),
        ('close', 'Only 0.01 mm lie between the copies.', [[5, 0, 0, 5]], [[1, 0, 3, 10.01], [0, 1, 1, 1]], [0, 0], [], [0, 0]),
    ]:
        yield case('rows', name, why, rows, dict(rows=two, middle=middle, gone=gone or [[99, 99]], start=start), grid, grid_scad)
    yield Case('rows_on_one_place', 'A distance of 0.',
               dict(how='rows', curves=FLAG, rows=[[1, 0, 3, 0], [0, 1, 1, 1]], middle=[0, 0], gone=[[99, 99]], start=[0, 0]),
               occt=refuses(lambda p: moved_apart(p)), refused=True)

    def wheel(p):
        full = abs(abs(p.total) - 360) < 1e-9
        share = p.total / (p.count if full else p.count - 1)
        base = plate(p.curves)
        return compound([turned(base, share * i, origin=[*p.centre, 0]) for i in steps(p.count, p.middle and not full)
                         if i not in p.gone])
    wheel_scad = '''full = abs(abs(total) - 360) < 1e-9; share = total / (full ? count : count - 1);
        f = middle && !full ? (count - 1) / 2 : 0;
        for (i = [-f : count - 1 - f]) if (len([for (x = gone) if (x == i) 1]) == 0)
          translate([centre.x, centre.y, 0]) rotate(share * i) translate([-centre.x, -centre.y, 0]) one();'''
    for name, why, rows, centre, count, total, middle, gone, start in [
        ('six', 'Six over a full turn.', FLAG, [-14, 4], 6, 360, 0, [99], [0, 0]),
        ('leaves', 'Five leaves.', LEAF, [-10, 0], 5, 360, 0, [99], [0, 0]),
        ('part', 'Four over 120 degrees, one at its end.', FLAG, [-40, 0], 4, 120, 0, [99], [0, 0]),
        ('clockwise', 'Clockwise.', FLAG, [-40, 0], 4, -100, 0, [99], [0, 0]),
        ('middle', 'To both sides.', FLAG, [-40, 0], 5, 150, 1, [99], [0, 0]),
        ('gap', 'One stays empty.', FLAG, [-14, 4], 6, 360, 0, [2], [0, 0]),
        ('two', 'Two are opposite each other.', FLAG, [-1, 0], 2, 360, 0, [99], [0, 0]),
        ('circles', 'Twenty circles.', [[5, 30, 0, 2]], [0, 0], 20, 360, 0, [99], [0, 0]),
        ('own_centre', 'An ellipse around a place on its long axis.', [[6, 12, 0, 10, 2, 0]], [0, 0], 4, 360, 0, [99], [0, 0]),
        ('followed', 'The original moved after it was copied.', LEAF, [-10, 0], 5, 360, 0, [99], [13, 6]),
    ]:
        yield case('around', name, why, rows, dict(centre=centre, count=count, total=total, middle=middle, gone=gone,
                                                   start=start), wheel, wheel_scad)
    yield Case('around_too_far', 'Two full turns put copies onto each other.', dict(how='around', curves=FLAG, centre=[-14, 4], count=4,
               total=720, middle=0, gone=[99], start=[0, 0]), occt=refuses(moved_apart), refused=True)


def steps(n, middle):
    first = -(n - 1) // 2 if middle else 0
    return range(first, first + n)


def moved_apart(p):
    """Copies that lie in each other are no proper body: OpenCascade's check says so."""
    base = plate(p.curves)
    if p.how == 'around':
        return compound([turned(base, p.total / (p.count - 1) * i, origin=[*p.centre, 0]) for i in range(p.count)])
    return compound([moved(base, [0, 0, 0]), moved(base, [p.rows[0][3], 0, 0])])


def exact_again(shape):
    """After an uneven scale OpenCascade keeps splines; their number of knots stays."""
    from occt import check
    check(shape)
    return shape


CASES = [*fillets(), *bevels(), *trims(), *pieces(), *copies()]
