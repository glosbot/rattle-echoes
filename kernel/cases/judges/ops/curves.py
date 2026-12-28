# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Circles, ellipses and arcs through given points. The other files `curves_*.py` take their helpers from here."""
import math

from judge import Case
from occt import Refused, length_of, spot

try:
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.Bnd import Bnd_Box
    from OCP.GC import GC_MakeArcOfCircle, GC_MakeCircle, GC_MakeEllipse
    from OCP.GCPnts import GCPnts_AbscissaPoint
    from OCP.Geom import Geom_Hyperbola, Geom_Parabola, Geom_TrimmedCurve
    from OCP.GeomConvert import GeomConvert
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.GProp import GProp_GProps
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt, gp_Vec
except ImportError:
    pass        # occt.py says that OpenCascade is missing


def pnt(p):
    return spot(p)


def vec(p):
    return gp_Vec(*map(float, p))


def ax2(origin, z, x):
    """A place with its axes z and x."""
    return gp_Ax2(spot(origin), gp_Dir(*map(float, z)), gp_Dir(*map(float, x)))


def value(maker):
    """What a maker of the package GC gives, or a refusal."""
    if not maker.IsDone():
        raise Refused('OpenCascade: %s' % maker.Status())
    return maker.Value()


def built(maker):
    """What a constructor gives; its error becomes a refusal."""
    try:
        return maker()
    except Refused:
        raise
    except Exception as error:
        raise Refused('OpenCascade: %s' % type(error).__name__) from None


def edge(curve, a=None, b=None):
    """A piece of a Geom_Curve as a shape."""
    a, b = curve.FirstParameter() if a is None else a, curve.LastParameter() if b is None else b
    maker = BRepBuilderAPI_MakeEdge(curve, float(a), float(b))
    if not maker.IsDone():
        raise Refused('OpenCascade makes no edge: %s' % maker.Error())
    return maker.Edge()


def told(curve, a=None, b=None, count=5, box=True):
    """What is compared of a Geom_Curve between two parameters: its length, centre and box, and the points
    `p0`, `p1`, ... that part it into `count - 1` pieces of the same length. So it does not matter over which
    parameters a curve runs. `judged::curves::told` in our tests gives the same names."""
    a, b = curve.FirstParameter() if a is None else a, curve.LastParameter() if b is None else b
    if a > b:
        a, b, curve = curve.ReversedParameter(float(a)), curve.ReversedParameter(float(b)), curve.Reversed()
    limits, props = Bnd_Box(), GProp_GProps(pnt([0, 0, 0]))
    # The box of a tilted parabola or hyperbola comes out too small, that of the same curve as a spline is right:
    # 20001 points of a parabola reach down to x = 1.333, its box to 3.000, that of the spline to 1.333
    round_ = isinstance(curve, (Geom_Parabola, Geom_Hyperbola))
    as_spline = GeomConvert.CurveToBSplineCurve_s(Geom_TrimmedCurve(curve, a, b)) if round_ else None
    BRepBndLib.AddOptimal_s(edge(as_spline) if round_ else edge(curve, a, b), limits, False, False)
    limits.SetGap(0.0)
    # In 64 pieces: over one long piece OpenCascade integrates with few places and misses up to 2 %
    for i in range(64):
        props.Add(length_of(edge(curve, a + (b - a) * i / 64, a + (b - a) * (i + 1) / 64)))
    middle = props.CentreOfMass()
    found = {'length': props.Mass(), 'centre': [middle.X(), middle.Y(), middle.Z()]}
    if box:
        found['box'] = list(limits.Get())
    walk = GeomAdaptor_Curve(curve, float(a), float(b))
    whole = GCPnts_AbscissaPoint.Length_s(walk, 1e-10)
    for i in range(count):
        part = GCPnts_AbscissaPoint(1e-10, walk, whole * i / (count - 1), float(a))
        p = curve.Value(float(b) if i == count - 1 else part.Parameter() if i else float(a))
        found['p%d' % i] = [p.X(), p.Y(), p.Z()]
    return found


# For OpenSCAD: `pt(t)` is the curve, a function of the case. `tell(a, b)` draws a bar as long as the $fn chords from
# pt(a) to pt(b), with its middle in the middle of the chords. So its volume is the length and its centre the centre.
# OpenSCAD writes six digits, so what is large or far away is drawn smaller, by `size`, and seen from `base`.
# Where 48 or 96 chords are so near to the curve already that more of them change less than a millionth, judge.py
# takes the body for a flat one and measures it with $fn = 8. Such a curve is drawn with a fixed large number of chords, `n`.
CHORDS = '''
function far(a, b) = norm(b - a);
function total(v, i=0, s=0) = i == len(v) ? s : total(v, i + 1, s + v[i]);
function where(p, l, i=0, s=[0, 0, 0]) = i == len(l) ? s : where(p, l, i + 1, s + (p[i] + p[i + 1]) / 2 * l[i]);
module bar(p) {
    l = [for (i = [0 : len(p) - 2]) far(p[i], p[i + 1])];
    translate(where(p, l) / total(l)) cube([total(l), 1, 1], center=true);
}
module tell(a, b, base=[0, 0, 0], size=1, n=$fn)
    bar([for (i = [0 : n]) (pt(a + (b - a) * i / n) - base) / size]);
'''


def bar(m):
    """What the bar of `tell` means."""
    return {'length': m.volume, 'centre': m.centre}


def bar_length(size=1):
    """What the bar means when it was drawn with another `base` or `size`: the places are then too rough."""
    return lambda m: {'length': m.volume * size}


# Three points in space make a circle: its centre by the formula with the cross product of two sides.
THREE = '''
u = b - a; v = c - a; w = cross(u, v);
o = a + (cross(w, u) * (v * v) + cross(v, w) * (u * u)) / (2 * (w * w));
x = a - o; y = cross(w / norm(w), x);
function pt(t) = o + x * cos(t) + y * sin(t);
function angle(p) = let (t = atan2((p - o) * y, (p - o) * x)) t <= 0 ? t + 360 : t;
'''


def radius(p):
    """Of the circle through a, b and c: the product of the sides over four times the area."""
    sides = [math.dist(p.a, p.b), math.dist(p.b, p.c), math.dist(p.c, p.a)]
    u, v = ([y - x for x, y in zip(p.a, q)] for q in (p.b, p.c))
    across = math.hypot(u[1]*v[2] - u[2]*v[1], u[2]*v[0] - u[0]*v[2], u[0]*v[1] - u[1]*v[0])
    return math.prod(sides) / (2 * across)


def arc(name, why, a, b, c, base=(0, 0, 0), size=1, **more):
    return Case(name, why, dict(what='arc', a=a, b=b, c=c),
                occt=lambda p: told(value(GC_MakeArcOfCircle(pnt(p.a), pnt(p.b), pnt(p.c)))),
                scad=THREE + CHORDS + 'tell(0, angle(c), %s, %s);' % (list(base), size),
                scad_is=bar if tuple(base) == (0, 0, 0) else bar_length(size),
                fn=(192, 384, 768), **more)


def circle(name, why, a, b, c, size=1, **more):
    return Case(name, why, dict(what='circle', a=a, b=b, c=c),
                occt=lambda p: told(value(GC_MakeCircle(pnt(p.a), pnt(p.b), pnt(p.c)))),
                scad=THREE + CHORDS + 'tell(0, 360, size=%s);' % size, scad_is=bar if size == 1 else bar_length(size),
                fn=(192, 384, 768),
                formula=lambda p: {'length': 2 * math.pi * radius(p)}, **more)


def start(name, why, a, way, c, **more):
    return Case(name, why, dict(what='from', a=a, way=way, c=c),
                occt=lambda p: told(value(GC_MakeArcOfCircle(pnt(p.a), vec(p.way), pnt(p.c)))),
                scad='''f = way / norm(way); d = c - a; s = d - f * (d * f); n = s / norm(s);
r = (d * d) / (2 * norm(s)); o = a + n * r;
function pt(t) = o - n * (r * cos(t)) + f * (r * sin(t));
end = let (t = atan2((c - o) * f, (o - c) * n)) t <= 0 ? t + 360 : t;
''' + CHORDS + 'tell(0, end);', scad_is=bar, fn=(192, 384, 768), **more)


def side(p):
    """OpenCascade takes the distance of its second point from the larger axis for the smaller half axis, wherever the
    point lies. The end of the smaller axis is the point for which that is the ellipse through ours."""
    x, d = ([a - b for a, b in zip(q, p.centre)] for q in (p.tip, p.point))
    q = sum(a * b for a, b in zip(x, d)) / sum(a * a for a in x)
    if abs(q) >= 1:
        raise Refused('no ellipse with this axis goes through the point')
    return [c + (b - a * q) / math.sqrt(1 - q * q) for a, b, c in zip(x, d, p.centre)]


def ellipse(name, why, centre, tip, point, **more):
    return Case(name, why, dict(what='ellipse', centre=centre, tip=tip, point=point),
                occt=lambda p: told(value(GC_MakeEllipse(pnt(p.tip), pnt(side(p)), pnt(p.centre)))),
                scad='''x = tip - centre; d = point - centre; q = (d * x) / (x * x);
y = (d - x * q) / sqrt(1 - q * q);
function pt(t) = centre + x * cos(t) + y * sin(t);
''' + CHORDS + 'tell(0, 360);', scad_is=bar, fn=(192, 384, 768), **more)


def refused(name, why, maker, **given):
    return Case(name, why, given, occt=maker, no_scad='only OpenCascade can refuse', refused=True)


CASES = [
    arc('half_a_circle', 'The middle point lies at the top.', [5, 0, 0], [0, 5, 0], [-5, 0, 0],
        formula=lambda p: {'length': 5 * math.pi}),
    arc('long_way_round', 'The middle point leads the long way: more than half a turn.',
        [5, 0, 0], [-4, -3, 0], [0, -5, 0],
        formula=lambda p: {'length': 7.5 * math.pi}),
    arc('in_space', 'A tilted plane, unlike distances.', [1, 2, 3], [9, 4, 1], [6, 11, 2]),
    arc('nearly_straight', 'The middle lies 0.001 mm beside the chord of 100 mm: the radius is over a kilometre.',
        [0, 0, 0], [50, 0.001, 0], [100, 0, 0]),
    arc('middle_near_the_start', 'The middle point lies very near to the start.',
        [5, 0, 0], [4.9999, 0.031622618487, 0],
        [0, 5, 0], formula=lambda p: {'length': 2.5 * math.pi}),
    arc('far_away', 'A small arc a kilometre away.', [1e6, 1e6, 0], [1000003, 1000001, 0], [1000004, 1000004, 0],
        base=[1e6, 1e6, 0]),
    circle('through_three', 'A whole circle in a tilted plane.', [1, 2, 3], [9, 4, 1], [6, 11, 2]),
    circle('large', 'A circle of 5 km.', [0, 0, 0], [3e6, 1e6, 0], [0, 8e6, 0], size=1e5),
    start('leaves_across', 'The arc leaves at a right angle to the chord: half a circle.',
          [0, 0, 0], [0, 2, 0], [8, 0, 0], formula=lambda p: {'length': 4 * math.pi}),
    start('leaves_backwards', 'It leaves away from its end, so it is longer than half a circle.', [0, 0, 0], [-1, 1, 0],
          [6, 0, 0], formula=lambda p: {'length': 4.5 * math.pi * math.sqrt(2)}),
    start('leaves_in_space', 'With all directions oblique.', [1, 2, 3], [1, 3, -2], [7, 5, 9]),
    ellipse('ellipse', 'The point lies between the axes.', [0, 0, 0], [10, 0, 0], [6, 4, 0]),
    ellipse('tilted_ellipse', 'In a tilted plane.', [1, 2, 3], [9, 6, 11], [3, 6, 2]),
    ellipse('thin_ellipse', 'A hundred times as long as it is wide.', [0, 0, 0], [100, 0, 0], [0, 1, 0],
            formula=lambda p: {'centre': [0, 0, 0], 'box': [-100, -1, 0, 100, 1, 0]}),
    refused('on_a_line', 'Three points on a line have no circle.',
            lambda p: value(GC_MakeArcOfCircle(pnt(p.a), pnt(p.b), pnt(p.c))),
            what='arc', a=[0, 0, 0], b=[1, 2, 3], c=[3, 6, 9]),
    refused('twice_the_same', 'Two of the points are one.',
            lambda p: value(GC_MakeCircle(pnt(p.a), pnt(p.b), pnt(p.c))),
            what='circle', a=[0, 0, 0], b=[1, 2, 3], c=[1, 2, 3]),
    refused('axis_too_small', 'The axis to the given end would be the smaller one.',
            lambda p: value(GC_MakeEllipse(pnt(p.tip), pnt(p.point), pnt(p.centre))),
            what='ellipse', centre=[0, 0, 0], tip=[5, 0, 0], point=[1, 7, 0]),
]
