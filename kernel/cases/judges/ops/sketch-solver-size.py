# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sketch, dimensions: what they read, and where a sketch goes when they are given a new value."""
from math import acos, cos, degrees, hypot, radians, sin

from judge import Case
from occt import Refused
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.Geom import (Geom_BSplineCurve, Geom_Circle, Geom_Ellipse, Geom_Line, Geom_TrimmedCurve)
from OCP.GeomAdaptor import GeomAdaptor_Curve
from OCP.GeomAPI import GeomAPI_ExtremaCurveCurve, GeomAPI_ProjectPointOnCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Dir2d, gp_Pnt

NO = 'OpenSCAD measures nothing but volumes and has no splines'
KINDS = ('line', 'circle', 'arc', 'ellipse', 'piece', 'open', 'ring')


def axes(x, y, angle=0.0):
    a = radians(angle)
    return gp_Ax2(gp_Pnt(x, y, 0), gp_Dir(0, 0, 1), gp_Dir(cos(a), sin(a), 0))


def spline(poles, closed):
    n = len(poles)
    knots = list(range(n + 1)) if closed else list(range(n - 2))
    times = [1] * (n + 1) if closed else [4] + [1] * (n - 4) + [4]
    points = TColgp_Array1OfPnt(1, n)
    for i, (x, y) in enumerate(poles):
        points.SetValue(i + 1, gp_Pnt(x, y, 0))
    ks, ms = TColStd_Array1OfReal(1, len(knots)), TColStd_Array1OfInteger(1, len(knots))
    for i, (k, m) in enumerate(zip(knots, times)):
        ks.SetValue(i + 1, k)
        ms.SetValue(i + 1, m)
    return Geom_BSplineCurve(points, ks, ms, 3, closed)


def curve(kind, v):
    """Lines by two points; arcs and pieces by angles in degrees, those of a piece in the parameter of its ellipse."""
    if kind == 'line':
        return Geom_Line(gp_Pnt(v[0], v[1], 0), gp_Dir(v[2] - v[0], v[3] - v[1], 0))
    if kind == 'circle':
        return Geom_Circle(axes(*v[:2]), v[2])
    if kind == 'arc':
        return Geom_TrimmedCurve(Geom_Circle(axes(*v[:2]), v[2]), radians(v[3]), radians(v[4]))
    if kind == 'ellipse':
        return Geom_Ellipse(axes(*v[:3]), v[3], v[4])
    if kind == 'piece':
        return Geom_TrimmedCurve(Geom_Ellipse(axes(*v[:3]), v[3], v[4]), radians(v[5]), radians(v[6]))
    return spline(v, kind == 'ring')


def curves(p):
    """All curves of a case, by their names: the kind, and a second one of it with a 2."""
    return [curve(k.rstrip('2'), v) for k, v in vars(p).items() if k.rstrip('2') in KINDS]


def long(c):
    return GCPnts_AbscissaPoint.Length_s(GeomAdaptor_Curve(c), 1e-12)


def ways(at, c):
    """All ways from a point that meet the curve at a right angle, and those to its ends."""
    q, found = gp_Pnt(at[0], at[1], 0), GeomAPI_ProjectPointOnCurve()
    found.Init(q, c)
    ends = [] if c.IsClosed() else [c.Value(t).Distance(q) for t in (c.FirstParameter(), c.LastParameter())]
    return [found.Distance(i + 1) for i in range(found.NbPoints())] + ends


def length(p):
    return {'size': long(curves(p)[0])}


def near(p):
    """The shortest way from a point or a curve to a curve."""
    if hasattr(p, 'at'):
        return {'size': min(ways(p.at, curves(p)[0]))}
    return {'size': GeomAPI_ExtremaCurveCurve(*curves(p)).LowerDistance()}


def far(p):
    """The longest way from a point to a curve, or from a line to its far side."""
    if hasattr(p, 'at'):
        return {'size': max(ways(p.at, curves(p)[0]))}
    found = GeomAPI_ExtremaCurveCurve(*curves(p))
    return {'size': max(found.Distance(i + 1) for i in range(found.NbExtrema()))}


def ahead(p):
    """A distance along a direction, by a frame that is turned that way."""
    q = gp_Pnt(p.b[0] - p.a[0], p.b[1] - p.a[1], 0)
    a = radians(p.along)
    return {'size': abs(q.X() * cos(a) + q.Y() * sin(a))}


def angle(p):
    """At the corner `at` between the ways to a and b, or of the line from a to b to the x axis."""
    one = gp_Dir2d(p.a[0] - p.at[0], p.a[1] - p.at[1])
    return {'size': degrees(abs(one.Angle(gp_Dir2d(p.b[0] - p.at[0], p.b[1] - p.at[1]))))}


def nearest_root(reads, value, reach, count=600):
    """How far something has to slide until it reads this value: the shortest way in both directions."""
    def miss(t):
        return reads(t) - value
    here = miss(0.0)
    if here == 0.0:
        return 0.0
    before = {1: here, -1: here}
    for i in range(1, count + 1):
        found = []
        for side in (1, -1):
            low, high = side * reach * (i - 1) / count, side * reach * i / count
            now = miss(high)
            if now * before[side] <= 0:
                sign = before[side]
                for _ in range(70):
                    middle = (low + high) / 2
                    low, high = (low, middle) if miss(middle) * sign <= 0 else (middle, high)
                found.append((low + high) / 2)
            before[side] = now
        if found:
            return min(found, key=abs)
    raise Refused('it never reads %s' % value)


def slides(pick):
    """A point on a rail goes to where its shortest or longest way to a curve has the wanted length. `span` is how far it
    is looked for."""
    def work(p):
        c, u = curves(p)[0], (p.rail[0] - p.at[0], p.rail[1] - p.at[1])
        u = (u[0] / hypot(*u), u[1] / hypot(*u))

        def at(t):
            return p.at[0] + t * u[0], p.at[1] + t * u[1]
        t = nearest_root(lambda t: pick(ways(at(t), c)), p.value, getattr(p, 'span', 60))
        return dict(zip('xy', at(t)))
    return work


def stretches(p):
    """The first radius of an ellipse grows until it is as long as wanted."""
    x, y, turn, a, b = p.ellipse
    return {'size': a + nearest_root(lambda t: long(curve('ellipse', (x, y, turn, max(a + t, b), b))), p.value, 40)}


def pulls(p):
    """One pole of a spline goes along x until the spline is as long as wanted."""
    kind = 'ring' if hasattr(p, 'ring') else 'open'
    poles = [list(q) for q in getattr(p, kind)]

    def moved(t):
        return curve(kind, [[x + t * (i == p.pole), y] for i, (x, y) in enumerate(poles)])
    return {'size': poles[p.pole][0] + nearest_root(lambda t: long(moved(t)), p.value, 60)}


def swings(p):
    """The end of an arc goes round until the arc is as long as wanted."""
    x, y, r, a, b = p.arc
    c, t = Geom_Circle(axes(x, y), r), radians(a)
    q = c.Value(GCPnts_AbscissaPoint(GeomAdaptor_Curve(c), p.value, t).Parameter())
    return {'x': q.X(), 'y': q.Y()}


def grows(p):
    """The radius of a circle grows until its shortest way to a curve is as long as wanted."""
    d = min(ways(p.circle[:2], curves(p)[1]))
    return {'size': d - p.value}


WAVE = [[0, 0], [8, 12], [17, -9], [26, 14], [35, 1]]
RING = [[20, 0], [11, 14], [-9, 13], [-21, 1], [-10, -12], [12, -13]]
OVAL = [3, 4, 25, 15, 6]


def given(how, **more):
    """The parameters of a case; `one` and `two` name its curves."""
    kinds = [k for k in more if k.rstrip('2') in KINDS] + ['none', 'none']
    return dict(how=how, one=kinds[0], two=kinds[1], **more)


def case(name, why, how, occt, formula=None, **more):
    return Case(name, why, given(how, **more), occt=occt, no_scad=NO, formula=formula)


CASES = [
    case('length_of_a_spline', 'The length of an open spline has no formula.', 'length', length, open=WAVE),
    case('length_of_a_ring', 'The same around a closed spline.', 'length', length, ring=RING),
    case('length_of_an_ellipse', 'Around a whole ellipse.', 'length', length, ellipse=OVAL),
    case('length_of_a_flat_ellipse', 'An ellipse that is almost a line there and back.', 'length', length,
         ellipse=[0, 0, 0, 100, 0.1]),
    case('length_of_a_piece', 'A piece of an ellipse over its flat side and one tip.', 'length', length,
         piece=[3, 4, 25, 15, 6, -40, 130]),
    case('length_of_an_arc', 'Angle times radius.', 'length', length, arc=[2, -1, 12, 30, 250],
         formula=lambda p: {'size': 12 * radians(220)}),
    case('near_an_ellipse', 'The shortest way from a point.', 'near', near, ellipse=OVAL, at=[21, -7]),
    case('near_a_spline_end', 'The shortest way ends at the end of the spline.', 'near', near, open=WAVE, at=[45, -9]),
    case('inside_a_ring', 'From inside, several ways compete.', 'near', near, ring=RING, at=[2, 1]),
    case('from_spline_to_ellipse', 'Both ends of the shortest way are looked for.', 'near', near, open=WAVE,
         ellipse=[18, 24, 10, 14, 5]),
    case('from_ellipse_to_ellipse', 'Two ellipses beside each other.', 'near', near, ellipse=OVAL,
         ellipse2=[30, 22, 80, 12, 4]),
    case('from_line_to_ring', 'From a line to the near side of a closed spline.', 'near', near,
         line=[-30, 30, 30, 36], ring=RING),
    case('far_side_of_an_ellipse', 'The longest way from a point.', 'far', far, ellipse=OVAL, at=[21, -7]),
    case('far_side_from_a_line', 'From a line to the far side of an ellipse, as for the height of a part.', 'far', far,
         line=[-30, 30, 30, 36], ellipse=OVAL),
    case('along_a_direction', 'A distance along a slanted direction.', 'along', ahead, a=[1, 2], b=[14, -5], along=35),
    case('angle_at_a_corner', 'An obtuse angle.', 'angle', angle, at=[1, 1], a=[14, 3], b=[-9, 12],
         formula=lambda p: {'size': degrees(acos((13 * -10 + 2 * 11) / hypot(13, 2) / hypot(10, 11)))}),
    case('slides_to_an_ellipse', 'A point on a rail goes to a new distance from an ellipse.', 'slides_near',
         slides(min), ellipse=OVAL, at=[24, 18], rail=[24, 0], value=7.5),
    case('slides_to_a_spline', 'The same beside a spline.', 'slides_near', slides(min), open=WAVE, at=[16, 20],
         rail=[18, 0], value=5),
    case('slides_from_a_spline_end', 'The shortest way ends at the end of the spline.', 'slides_near', slides(min),
         open=WAVE, at=[48, 6], rail=[48, -20], value=14),
    case('slides_from_the_far_side', 'The longest way from the point gets a new length.', 'slides_far', slides(max),
         ellipse=OVAL, at=[24, 18], rail=[24, 0], value=42),
    case('stretched_ellipse', 'An ellipse gets longer by its first radius.', 'stretches', stretches,
         ellipse=[3, 4, 0, 15, 6], value=90),
    case('pulled_spline', 'A spline gets longer because one of its poles moves.', 'pulls', pulls, open=WAVE, pole=4,
         value=55),
    case('pulled_ring', 'The same with a closed spline.', 'pulls', pulls, ring=RING, pole=0, value=100),
    case('swinging_arc', 'An arc gets longer at its end.', 'swings', swings, arc=[2, -1, 12, 30, 100], value=31),
    case('growing_circle', 'A circle grows until it is one millimetre from an ellipse.', 'grows', grows,
         circle=[24, 18, 4], ellipse=OVAL, value=1),
    case('far_away', 'The first of the sliding points ten metres from the origin.', 'slides_near', slides(min),
         ellipse=[10003, -9996, 25, 15, 6], at=[10024, -9982], rail=[10024, -10000], value=7.5),
    case('tiny_on_huge', 'A hundredth of a millimetre from an ellipse of fifteen metres.', 'slides_near', slides(min),
         ellipse=[0, 0, 0, 15000, 6000], at=[0, 6000.05], rail=[0, 0], value=0.01, span=0.2,
         formula=lambda p: {'x': 0, 'y': 6000.01}),
    Case('too_short', 'No ellipse with this second radius is so short.',
         given('stretches', ellipse=[3, 4, 0, 15, 6], value=20), occt=stretches, refused=True),
    Case('too_near', 'The line runs nowhere so near to the ellipse.',
         given('slides_near', ellipse=OVAL, at=[40, 18], rail=[40, 0], value=7), occt=slides(min), refused=True),
]
