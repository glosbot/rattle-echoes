# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Circles, ellipses, extruded and revolved surfaces as NURBS, and crossings with them.

Our kernel turns a circle or an ellipse into a spline, and builds the surfaces from splines; OpenCascade builds the same
with its own surfaces of extrusion and of revolution, so what both measure agrees only when the splines are exact."""
import math

from judge import Case
from occt import Refused
from ops.curves import CHORDS, bar, told
from ops.curves_meet import meet
from ops.curves_near import circle, cylinder, ellipse, line, occ, plane, spline
from ops.validate_rest_shared import section, integral, ellipse_length

try:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.Geom import Geom_RectangularTrimmedSurface, Geom_SurfaceOfLinearExtrusion, Geom_SurfaceOfRevolution
    from OCP.GeomConvert import GeomConvert
    from OCP.Geom import Geom_TrimmedCurve
    from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt
except ImportError:
    pass        # occt.py says that OpenCascade is missing

PI, TAU = math.pi, 2 * math.pi

POINT = '''
function u_(v) = v / norm(v);
e3 = u_(z); e1 = u_(x - e3 * (x * e3)); e2 = cross(e3, e1);
function pt(t) = c + e1 * (major * cos(t)) + e2 * (minor * sin(t));
'''


def arc(name, why, major, minor, c=(0, 0, 0), z=(0, 0, 1), x=(1, 0, 0), first=0.0, last=360.0):
    """An arc of a circle or an ellipse as a spline."""
    kind = 'circle' if major == minor else 'ellipse'
    shape = circle(major, c, z, x, first, last) if kind == 'circle' else ellipse(major, minor, c, z, x, first, last)

    def occt(p):
        curve, (a, b) = occ(shape)
        low, high = min(a, b), max(a, b)
        converted = GeomConvert.CurveToBSplineCurve_s(Geom_TrimmedCurve(curve, low, high))
        a1, b1 = converted.FirstParameter(), converted.LastParameter()
        return told(converted, *((a1, b1) if a <= b else (b1, a1)))

    def formula(p):
        turn = abs(last - first) * PI / 180
        if major == minor:
            return {'length': major * turn}
        if abs(abs(last - first) - 360) < 1e-9:
            return {'length': ellipse_length(major, minor), 'centre': list(c)}
        lo, hi = sorted((math.radians(first), math.radians(last)))
        return {'length': integral(lambda t: math.hypot(major * math.sin(t), minor * math.cos(t)), lo, hi)}
    small = max(major, minor) < 0.1 or max(abs(v) for v in c) > 1000
    scad = dict(no_scad='too small or too far for six digits') if small else dict(
        scad=CHORDS + POINT + 'tell(first, last);', scad_is=bar, fn=(96, 192, 384))
    # OpenCascade cuts a piece of a circle to one turn
    other = dict(no_occt='its pieces of a circle have one turn at most') if abs(last - first) > 360 else dict(occt=occt)
    return Case(name, why, dict(kind=shape[0], shape=shape[1], c=list(c), z=list(z), x=list(x), major=major,
                                minor=minor, first=first, last=last), formula=formula, **other, **scad)


def sheet(name, why, make, curve, formula=None, way=None, axis=None, turn=None):
    """What a curve covers when it moves or turns, as a spline surface."""
    kind, data = curve
    params = dict(make=make, curve_kind=kind, curve=data)
    if make == 'extruded':
        params['way'] = list(way)
    else:
        params.update(origin=list(axis[0]), z=list(axis[1]), turn=list(turn))

    def occt(p):
        geometry, window = occ(curve)
        if make == 'extruded':
            long = math.sqrt(sum(w * w for w in way))
            # Over one face on the surface of extrusion of an ellipse OpenCascade integrates with too few places: its area
            # comes out 343.88 where it is 338.02. As a spline surface with sixteen knots it comes out right.
            walk = GeomConvert.CurveToBSplineCurve_s(Geom_TrimmedCurve(geometry, *window))
            first, last = walk.FirstParameter(), walk.LastParameter()
            for i in range(1, 16):
                walk.InsertKnot(first + (last - first) * i / 16, 1, 1e-12)
            moved = Geom_SurfaceOfLinearExtrusion(walk, gp_Dir(*map(float, way)))
            surface = GeomConvert.SurfaceToBSplineSurface_s(Geom_RectangularTrimmedSurface(moved, first, last, 0.0, long))
            bounds = ()
        else:
            surface = Geom_SurfaceOfRevolution(geometry, gp_Ax1(gp_Pnt(*map(float, axis[0])),
                                                              gp_Dir(*map(float, axis[1]))))
            bounds = (math.radians(turn[0]), math.radians(turn[1]), *window)
        maker = BRepBuilderAPI_MakeFace(surface, *bounds, 1e-9)
        if not maker.IsDone():
            raise Refused('OpenCascade makes no face')
        return maker.Shape()
    return Case(name, why, params, occt=occt, formula=formula, no_scad='OpenSCAD has no surfaces')


def swept(speed, first, last, way):
    """The area of an extrusion: the integral of |r'(t) x d| over the curve, with d the direction of length |way|."""
    def step(t):
        a, b = speed(t), way
        return math.hypot(a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
    return lambda p: {'area': integral(step, first, last)}


def bezier_speed(*points):
    """The speed of a cubic Bezier curve."""
    def speed(t):
        w = [-3 * (1 - t) ** 2, 3 * (1 - t) ** 2 - 6 * (1 - t) * t, 6 * (1 - t) * t - 3 * t * t, 3 * t * t]
        return [sum(k * q[i] for k, q in zip(w, points)) for i in range(3)]
    return speed


def area(a):
    return lambda p: {'area': a}


UP = ((0, 0, 0), (0, 0, 1))
WAVE = spline(3, [5, 0, 0], [9, 0, 3], [4, 0, 6], [8, 0, 10])
CASES = [
    arc('whole_circle', 'A whole circle: four quarters.', 5, 5),
    arc('tilted_arc', 'An arc of 270 degrees in a tilted plane, away from the origin.', 7, 7, c=(3, -2, 5),
        z=(1, 2, 2), x=(2, -1, 0), first=30, last=300),
    arc('backwards_arc', 'An arc that runs against the circle.', 4, 4, first=200, last=-20),
    arc('small_arc', 'A circle of 0.02 mm.', 0.02, 0.02, first=10, last=350),
    arc('far_arc', 'An arc 20 m from the origin.', 3, 3, c=(20000, -15000, 800), first=15, last=195),
    arc('nearly_a_quarter', 'An arc a hair longer than a quarter.', 10, 10, first=0, last=90.000001),
    arc('two_turns', 'An arc of two turns.', 2, 2, first=0, last=720),
    arc('whole_ellipse', 'An ellipse of 12 by 3.', 12, 3),
    arc('tilted_ellipse_arc', 'A piece of a tilted ellipse.', 9, 4, c=(1, 2, 3), z=(0, 1, 1), x=(1, 0, 0),
        first=45, last=260),
    arc('flat_ellipse', 'A very flat ellipse, 20 by 0.5.', 20, 0.5, first=-90, last=90),

    sheet('extruded_circle', 'A circle moved along its axis: a cylinder.', 'extruded', circle(5), area(TAU * 5 * 8),
          way=(0, 0, 8)),
    sheet('extruded_ellipse_aslant', 'An ellipse moved aslant.', 'extruded', ellipse(10, 4), way=(3, 2, 7),
          formula=swept(lambda t: (-10 * math.sin(t), 4 * math.cos(t), 0), 0, TAU, (3, 2, 7))),
    sheet('extruded_arc_far', 'A tilted arc moved 10000 mm from the origin.', 'extruded',
          circle(3, c=(10000, 10000, 0), z=(0, 1, 1), first=20, last=250), way=(0, 0, 4),
          # x of the frame is along x, y is z cross x = (0, 1, -1) / sqrt 2
          formula=swept(lambda t: (-3 * math.sin(t), 3 * math.cos(t) * math.sqrt(.5), -3 * math.cos(t) * math.sqrt(.5)),
                        math.radians(20), math.radians(250), (0, 0, 4))),
    sheet('extruded_wave', 'A free curve moved square to its plane.', 'extruded', WAVE, way=(0, 6, 0),
          formula=swept(bezier_speed((5, 0, 0), (9, 0, 3), (4, 0, 6), (8, 0, 10)), 0, 1, (0, 6, 0))),
    sheet('revolved_line', 'A slanted line turned all around: the wall of a cone.', 'revolved', line([3, 0, 0], [6, 0, 4]),
          area(PI * 9 * 5), axis=UP, turn=(0, 360)),
    sheet('revolved_half_circle', 'A half circle turned all around: a ball.', 'revolved',
          circle(5, z=(0, -1, 0), x=(1, 0, 0), first=-90, last=90), area(4 * PI * 25), axis=UP, turn=(0, 360)),
    sheet('revolved_circle', 'A circle beside the axis turned around: a ring.', 'revolved',
          circle(2, c=(8, 0, 0), z=(0, -1, 0), x=(1, 0, 0)), area(4 * PI * PI * 16), axis=UP, turn=(0, 360)),
    sheet('revolved_part', 'A free curve turned by 135 degrees.', 'revolved', WAVE, axis=UP, turn=(0, 135)),
    sheet('revolved_tilted_axis', 'A free curve turned around a tilted axis away from the origin.', 'revolved', WAVE,
          axis=((1, -2, 1), (1, 1, 3)), turn=(0, 250)),
    sheet('revolved_small', 'A small line turned: a ring 0.1 mm wide.', 'revolved', line([0.2, 0, 0], [0.3, 0, 0]),
          area(PI * (0.09 - 0.04)), axis=UP, turn=(0, 360)),
]


def cross(name, why, a, b, n, formula=None):
    """Two curves, or a curve and a surface, with our kernel from their splines."""
    return Case(name, why, dict(a_kind=a[0], a=a[1], b_kind=b[0], b=b[1]), occt=lambda p: meet(a, b),
                formula=formula, no_scad='OpenSCAD has no search here')


def at(*points):
    return lambda p: {'n': len(points), 'along': 0, **{'%s%d' % (c, i): q[k] for i, q in enumerate(points)
                                                       for k, c in enumerate('xyz')}}


C = 40 / math.sqrt(116)
CASES += [
    cross('nurbs_ellipses', 'Two ellipses as splines meet four times.', ellipse(10, 4), ellipse(10, 4, x=(0, 1, 0)), 4,
          formula=at([C, C, 0], [-C, C, 0], [-C, -C, 0], [C, -C, 0])),
    cross('nurbs_circle_line', 'A circle as a spline and a straight line.', line([3, -20, 0], [3, 20, 0]), circle(5),
          2, formula=at([3, -4, 0], [3, 4, 0])),
    cross('nurbs_circles_in_space', 'Two circles as splines on one ball.', circle(5), circle(5, z=(1, 1, 0), x=(0, 0, 1)),
          2, formula=at([-5 * math.sqrt(.5), 5 * math.sqrt(.5), 0], [5 * math.sqrt(.5), -5 * math.sqrt(.5), 0])),
]
