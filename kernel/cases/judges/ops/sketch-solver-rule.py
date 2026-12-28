# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sketch, rules on curves: middle, smooth, mirrored, equal, at a distance, perpendicular and parallel."""
import os
import types
from math import cos, hypot, pi, radians, sin

import judge
from judge import Case
from occt import Refused
from OCP.Geom import Geom_OffsetCurve, Geom_TrimmedCurve
from OCP.GeomAPI import GeomAPI_ExtremaCurveCurve, GeomAPI_ProjectPointOnCurve
from OCP.GeomLProp import GeomLProp_CLProps
from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

# The curves are those of the cases about sizes.
SIZE = types.ModuleType('size')
with open(os.path.join(os.path.dirname(os.path.abspath(judge.__file__)), 'ops', 'sketch-solver-size.py')) as f:
    exec(f.read(), SIZE.__dict__)
curve, curves, given, long = SIZE.curve, SIZE.curves, SIZE.given, SIZE.long
NO, WAVE, RING, OVAL = SIZE.NO, SIZE.WAVE, SIZE.RING, SIZE.OVAL


def place(q):
    return {'x': q.X(), 'y': q.Y()}


def pnt(p):
    return gp_Pnt(p[0], p[1], 0)


def middle(p):
    """Half of the length from the start. The way of OpenCascade's own GCPnts_AbscissaPoint to a place lands 0.00006 mm
    beside it on an open spline, 0.00001 mm on an ellipse (Gauss-Legendre with 40 points on 40 pieces says so), its lengths are right to 1e-9."""
    c = curves(p)[0]
    a, b = c.FirstParameter(), c.LastParameter()
    low, high, whole = a, b, long(c)
    for _ in range(60):
        half = (low + high) / 2
        low, high = (low, half) if long(Geom_TrimmedCurve(c, a, half)) > whole / 2 else (half, high)
    return place(c.Value(low))


def smooth(p):
    """An arc that goes on from the end of a curve without a jump of its bend: around the centre of the curvature."""
    c = curves(p)[0]
    bend, q = GeomLProp_CLProps(c, c.LastParameter(), 2, 1e-12), gp_Pnt()
    if bend.Curvature() < 1e-9:
        raise Refused('the curve is straight there')
    bend.CentreOfCurvature(q)
    return dict(place(q), r=1 / bend.Curvature())


def mirrored(p):
    """Where a place on the mirrored curve lies: `part` of the parameters from its start."""
    c, axis, turn = curves(p)[0], p.axis, gp_Trsf()
    turn.SetMirror(gp_Ax1(pnt(axis), gp_Dir(axis[2] - axis[0], axis[3] - axis[1], 0)))
    q = c.Value(c.FirstParameter() + p.part * (c.LastParameter() - c.FirstParameter()))
    return place(q.Transformed(turn))


def as_long(p):
    """A circle as long as a curve."""
    return {'r': long(curves(p)[0]) / (2 * pi)}


def beside(p):
    """Two points on rails, both at one distance from a curve: where the rails cross the curve beside it."""
    c, found = curves(p)[0], {}
    for i, rail in enumerate((p.rail, p.wall)):
        line = curve('line', rail)
        places = []
        for side in (p.value, -p.value):
            meet = GeomAPI_ExtremaCurveCurve(Geom_OffsetCurve(c, side, gp_Dir(0, 0, 1)), line)
            for k in range(meet.NbExtrema()):
                a, b = gp_Pnt(), gp_Pnt()
                meet.Points(k + 1, a, b)
                if a.Distance(b) < 1e-6:
                    places.append(b)
        # Where the curve bends more than the distance, the one beside it comes too near to it.
        places = [q for q in places if abs(GeomAPI_ProjectPointOnCurve(q, c).LowerDistance() - p.value) < 1e-6]
        if not places:
            raise Refused('the rail never comes so near')
        q = min(places, key=lambda q: q.Distance(pnt(rail)))
        found.update({'xy'[k] + str(i): (q.X(), q.Y())[k] for k in (0, 1)})
    return found


def upright(p):
    """A line turns around a fixed end until it meets a curve at a right angle; its other end goes straight onto it."""
    pivot, found = pnt(p.pivot), GeomAPI_ProjectPointOnCurve()
    found.Init(pnt(p.pivot), curves(p)[0])
    ends = [turned(p, gp_Vec(pivot, found.Point(i + 1))) for i in range(found.NbPoints())]
    if not ends:
        raise Refused('no way from there meets the curve at a right angle')
    return place(min(ends, key=lambda q: q.Distance(pnt(p.at))))


def turned(p, direction):
    line = curve('line', [*p.pivot, p.pivot[0] + direction.X(), p.pivot[1] + direction.Y()])
    return GeomAPI_ProjectPointOnCurve(pnt(p.at), line).NearestPoint()


def by(angle):
    """A line turns around a fixed end until it has this angle to the line `other` or to the axis of an ellipse."""
    def work(p):
        a = radians(p.ellipse[2] if hasattr(p, 'ellipse') else 0)
        d = gp_Vec(cos(a), sin(a), 0) if not hasattr(p, 'other') else gp_Vec(pnt(p.other[:2]), pnt(p.other[2:]))
        if d.Magnitude() < 1e-9:
            raise Refused('a line without length')
        return place(turned(p, d.Rotated(gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), radians(angle))))
    return work


def onto_line(p):
    """Both ends of a free line go straight onto the line `other`."""
    line, found = curve('line', p.other), {}
    for i, end in enumerate((p.at, p.end)):
        q = GeomAPI_ProjectPointOnCurve(pnt(end), line).NearestPoint()
        found.update({'x%d' % i: q.X(), 'y%d' % i: q.Y()})
    return found


def around(p):
    """A point turned around another one."""
    return place(pnt(p.first).Rotated(gp_Ax1(pnt(p.pivot), gp_Dir(0, 0, 1)), radians(p.angle)))


def beside_axis(p):
    """A point goes straight away from an axis until it is half of the wanted diameter beside it."""
    foot = GeomAPI_ProjectPointOnCurve(pnt(p.at), curve('line', p.other)).NearestPoint()
    out = gp_Vec(foot, pnt(p.at)).Normalized()
    return place(foot.Translated(out.Multiplied(p.value / 2)))


def same_middle(p):
    """The centre of a circle goes into that of an ellipse, and its radius to the wanted gap around a held circle."""
    middle = curves(p)[0].Circ().Location()
    return dict(place(middle), r=curves(p)[0].Circ().Radius() + p.value)


def case(name, why, how, occt, formula=None, **more):
    return Case(name, why, given(how, **more), occt=occt, no_scad=NO, formula=formula)


PIECE = [3, 4, 25, 15, 6, -40, 130]

CASES = [
    case('middle_of_a_spline', 'The middle by length, which is not that of the parameter.', 'middle', middle, open=WAVE,
         at=[20, 9]),
    case('middle_of_a_piece', 'The middle of a piece of an ellipse.', 'middle', middle, piece=PIECE, at=[14, 14]),
    case('middle_of_an_arc', 'The middle of an arc of more than half a turn.', 'middle', middle,
         arc=[2, -1, 12, 30, 250], at=[-3, 9], formula=lambda p: {
             'x': 2 + 12 * cos(radians(140)), 'y': -1 + 12 * sin(radians(140))}),
    case('smooth_at_a_spline', 'An arc goes on from a spline with the same bend.', 'smooth', smooth, open=WAVE,
         at=[20, -9]),
    case('smooth_at_a_piece', 'An arc goes on from a piece of an ellipse.', 'smooth', smooth, piece=PIECE, at=[5, 3]),
    case('smooth_at_the_tip', 'At the tip of an ellipse the radius is b^2 / a.', 'smooth', smooth,
         piece=[0, 0, 0, 10, 5, -80, 0], at=[4, 1], formula=lambda p: {'x': 7.5, 'y': 0, 'r': 2.5}),
    case('mirrored_spline', 'A spline mirrored at a slanted line.', 'mirrored', mirrored, open=WAVE,
         axis=[-5, -20, 40, -12], part=0.3),
    case('mirrored_ring', 'A closed one.', 'mirrored', mirrored, ring=RING, axis=[30, -5, 34, 20], part=0.7),
    case('mirrored_ellipse', 'An ellipse changes its direction in a mirror.', 'mirrored', mirrored, ellipse=OVAL,
         axis=[-5, -20, 40, -12], part=0.2),
    case('as_long_as_a_spline', 'A circle as long as a spline.', 'as_long', as_long, open=WAVE, at=[0, 30], r=4),
    case('as_long_as_an_ellipse', 'A circle as long as an ellipse.', 'as_long', as_long, ellipse=OVAL, at=[0, 30], r=4),
    case('beside_a_spline', 'Two points at the same distance from a spline, on both sides.', 'beside', beside,
         open=WAVE, rail=[13, 12, 13, 0], wall=[24, -4, 23, 10], value=3),
    case('beside_an_ellipse', 'Two points at the same distance from an ellipse.', 'beside', beside, ellipse=OVAL,
         rail=[22, 20, 3, 4], wall=[-18, 6, 3, 4], value=4),
    case('upright_on_a_spline', 'A line from a point meets a spline at a right angle.', 'upright', upright, open=WAVE,
         pivot=[12, 25], at=[17, 4]),
    case('upright_on_an_ellipse', 'The same at an ellipse.', 'upright', upright, ellipse=OVAL, pivot=[28, 20],
         at=[14, 12]),
    case('parallel', 'A line turns around its fixed end.', 'parallel', by(0), other=[0, 0, 30, 11], pivot=[2, 9],
         at=[33, 5]),
    case('perpendicular', 'The same to a right angle.', 'perpendicular', by(90), other=[0, 0, 30, 11], pivot=[2, 9],
         at=[1, 40]),
    case('parallel_to_an_axis', 'Parallel to the first axis of an ellipse.', 'parallel', by(0), ellipse=OVAL,
         pivot=[2, 19], at=[33, 25]),
    case('horizontal', 'Along the x axis.', 'horizontal', by(0), pivot=[2, 9], at=[33, 5],
         formula=lambda p: {'x': 33, 'y': 9}),
    case('vertical', 'Along the y axis.', 'vertical', by(90), pivot=[2, 9], at=[5, -33],
         formula=lambda p: {'x': 2, 'y': -33}),
    case('far_away', 'The perpendicular line ten metres from the origin.', 'perpendicular', by(90),
         other=[10000, 10000, 10030, 10011], pivot=[10002, 10009], at=[10001, 10040]),
    case('collinear', 'Both ends of a line go onto another line.', 'collinear', onto_line, other=[0, 0, 30, 11],
         at=[33, 5], end=[50, 24]),
    case('turned', 'A copy of a point, turned by 200 degrees.', 'turned', around, first=[14, 3], pivot=[2, 9], angle=200,
         at=[-9, 11]),
    case('diameter_across_an_axis', 'Half of a diameter beside a centre line, as on a turned part.', 'across',
         beside_axis, other=[0, 0, 30, 11], at=[12, 14], value=31),
    case('concentric_with_a_gap', 'A circle goes around another one, with a gap between them.', 'concentric',
         same_middle, circle=[3, 4, 9], at=[5, 1], value=2.5,
         formula=lambda p: {'x': 3, 'y': 4, 'r': 11.5}),
    Case('beside_too_far', 'The rail never comes so near to the ellipse.',
         given('beside', ellipse=OVAL, rail=[40, 20, 40, 4], wall=[-18, 6, 3, 4], value=4), occt=beside,
         refused=True),
    Case('smooth_at_a_straight_end', 'An arc cannot be as straight as this spline.',
         given('smooth', open=[[0, 0], [5, 0], [10, 0], [15, 0]], at=[15, 9]), occt=smooth, refused=True),
    Case('parallel_to_nothing', 'A line without length has no direction.',
         given('parallel', other=[4, 4, 4, 4], pivot=[2, 9], at=[33, 5]), occt=by(0), refused=True),
]
