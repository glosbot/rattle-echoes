# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Join, cut and contact: faces without width, parts that touch, planes that lean, grazing bodies and spline strips."""
# The inputs of body/tests/faults (page.rs, joins.rs) that come from the task page, as far as a judge can build them.
# Where a result is the same shape for every turn of its round parts, OpenSCAD gets that shape and not the operation:
# facets that lie on each other with different turns would leave slivers that are not there.
import math

from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.Geom import Geom_BSplineCurve
from OCP.GC import GC_MakeArcOfCircle
from OCP.gp import gp_Ax3, gp_Trsf
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal

from judge import Case
from occt import (box, common, compound, cut, cylinder, disc, done, extrude, faces, frame, join, line, moved, near,
                  placed, polygon, spot, sphere, torus, turned)


# Two pockets that meet in one upright edge

def pockets(p):
    plate = box((p.size, p.size, p.high))
    half = p.size / 2
    one = box((half + 1, half + 1, p.high), (-1, -1, p.floor))
    two = box((half + 1, half + 1, p.high), (half, half, p.floor))
    return cut(plate, one, two)


CORNER = Case('corner_pockets', 'Two pockets that meet in one upright edge: the upper face is left in two parts that '
              'touch in a corner, and they are two faces.', dict(size=40, high=10, floor=5), occt=pockets,
              scad='difference() { cube([size, size, high]); translate([-1, -1, floor]) cube([size/2+1, size/2+1, high]);\n'
                   '    translate([size/2, size/2, floor]) cube([size/2+1, size/2+1, high]); }',
              formula=lambda p: {'volume': p.size ** 2 * p.high - 2 * (p.size / 2) ** 2 * (p.high - p.floor),
                                 'faces': 13, 'bodies': 1})


# Halves of a rod, each made alone

def half_rod(p, turn, low, high):
    a = math.radians(turn)
    ends = [(p.r * math.cos(a + k * math.pi / 2), p.r * math.sin(a + k * math.pi / 2), 0) for k in (0, 1, 2)]
    arc = BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(spot(ends[0]), spot(ends[1]), spot(ends[2])).Value()).Edge()
    wire = BRepBuilderAPI_MakeWire()
    wire.Add(arc)
    wire.Add(line(ends[2], ends[0]))
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return moved(extrude(face, high - low), (0, 0, low))


def halves(p):
    return join(half_rod(p, p.turn, 0, p.high), half_rod(p, p.turn + 180, p.other[0], p.other[1]))


# The first half is taken with the whole rod of its length, which reaches into the other one and changes nothing.
# The circle as a polygon with a corner at every end of the box and of the half, whatever the turn and the number of
# facets are: without them the box would not run evenly to its value.
HALVES = ('function has(v, a) = len([for (b = v) if (abs(b - a) < 0.001) 1]) > 0;\n'
          'even = [for (k = [0 : $fn - 1]) (turn + 180 + 360 * k / $fn) % 360];\n'
          'ends = [for (a = [0, 90, 180, 270, turn % 360, (turn + 180) % 360]) if (!has(even, a)) a];\n'
          'all = concat(even, ends);\n'
          'function sorted(v) = len(v) == 0 ? [] : let (p = v[0])\n'
          '    concat(sorted([for (a = v) if (a < p) a]), [p], sorted([for (a = v) if (a > p) a]));\n'
          'ring = sorted(all);\n'
          'module whole() polygon([for (a = ring) [r*cos(a), r*sin(a)]]);\n'
          'module other_half() polygon([for (a = sorted([for (b = ring) (b - turn - 180 + 0.0005 + 720) % 360]))\n'
          '    if (a < 180.001) [r*cos(a + turn + 180 - 0.0005), r*sin(a + turn + 180 - 0.0005)]]);\n'
          'linear_extrude(high) whole();\n'
          'translate([0, 0, other[0]]) linear_extrude(other[1] - other[0]) other_half();')


def halves_case(name, why, turn, other, faces_):
    # Two halves of one length are a rod, whatever their turn.
    scad = 'cylinder(r = r, h = high);' if other == [0, 20] else HALVES
    return Case(name, why, dict(r=10, high=20, turn=turn, other=other), occt=halves, scad=scad,
                formula=lambda p: {'volume': math.pi * p.r ** 2 / 2 * (p.high + p.other[1] - p.other[0]),
                                   'faces': faces_})


HALF_CASES = []
for number, angle in ((0, 0.0), (1, 0.3), (2, 1.0)):
    degrees = math.degrees(angle)
    HALF_CASES.append(halves_case('halves_%d' % number, 'Two halves of a rod, each made alone, meet along two lines.',
                                  degrees, [0, 20], 3))
    HALF_CASES.append(halves_case('halves_longer_%d' % number, 'The second half is longer at both ends: the two walls '
                                  'meet along a line and are one face.', degrees, [-5, 30], 7))


def stack(p):
    return join(*[cylinder(p.r, p.long, (0, 0, i * p.long)) for i in range(p.count)])


HALF_CASES.append(Case('rod_stack', 'Four lengths of one rod end to end are one rod of three faces.',
                       dict(r=7, long=5, count=4), occt=stack, scad='cylinder(r = r, h = long * count);',
                       formula=lambda p: {'volume': math.pi * p.r ** 2 * p.long * p.count, 'faces': 3, 'edges': 2}))


# Two blocks side by side whose upper faces differ by a small angle

def leaning(p):
    first = box((20, 20, 10))
    outline = polygon([(20, 0, 0), (40, 0, 0), (40, 0, 10 + 20 * p.lean), (20, 0, 10)])
    return join(first, extrude(outline, (0, 20, 0)))


def leaning_numbers(p):
    from occt import measure
    found = measure(leaning(p))
    return {'volume': found['volume'], 'area': found['area']}


# One polygon pushed along y, so that no face of the two blocks lies on the other.
LEANING = ('rotate([90, 0, 0]) translate([0, 0, -20]) linear_extrude(20)\n'
           '    polygon([[0, 0], [40, 0], [40, 10 + 20*lean], [20, 10], [0, 10]]);')


def leaning_formula(p):
    # The outline is 40 by 10 and a triangle of 20 by 20 lean; the body is it, twice, and a band of 20 around it.
    across = 400 + 200 * p.lean
    around = 40 + (10 + 20 * p.lean) + math.hypot(20, 20 * p.lean) + 20 + 10
    return {'volume': 20 * across, 'area': 2 * across + 20 * around}


LEAN_CASES = [
    # OpenCascade keeps the two upper faces apart, where the page asks for one face and our test counts six.
    Case('lean_joined', 'Upper faces that differ by 1e-6 rad are one face for us, without moving the volume.',
         dict(lean=1e-6), occt=leaning_numbers, scad=LEANING, scad_is=lambda m: {'volume': m.volume, 'area': m.area},
         formula=leaning_formula),
    # The two upper faces pass into each other smoothly, so OpenCascade counts no edge there and OpenSCAD does.
    Case('lean_apart', 'Upper faces that differ by 0.0001 rad stay two.', dict(lean=1e-4), occt=leaning, scad=LEANING,
         scad_is=lambda m: {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'box': m.box},
         formula=leaning_formula),
]


# Two balls that graze each other

def way_of(turn):
    v = (math.cos(turn), math.sin(turn), 0.3 * turn)
    long = math.hypot(*v)
    return [x / long for x in v]


def middle_of(p):
    """Where the plane of the circle in which the two spheres cross lies on the way from the first ball to the second."""
    d = p.r + p.s - p.deep
    return (d * d + p.r * p.r - p.s * p.s) / (2 * d)


def grazing(p):
    """The balls lie on both sides of the origin, so that the thin lens between them is around it: the corners of an STL
    file have 24 bits, which 10 mm away leave too few for a body of 0.01 mm."""
    way, x = way_of(p.turn), middle_of(p)
    return common(sphere(p.r, [-c * x for c in way]), sphere(p.s, [c * (p.r + p.s - p.deep - x) for c in way]))


def lens_volume(r, s, deep):
    d = r + s - deep
    return math.pi * deep * deep * (d * d + 2 * d * (r + s) - 3 * (r - s) ** 2) / (12 * d)


def lens_area(r, s, deep):
    d = r + s - deep
    x = (d * d + r * r - s * s) / (2 * d)
    return 2 * math.pi * (r * (r - x) + s * (s - (d - x)))


# The lens as one turned outline: facets of two spheres would cross each other at another place for each number of them.
# It is a polyhedron, because OpenSCAD moves the corners of a flat polygon that it turns (its volume then ran away).
LENS = ('d = r + s - deep; x = (d*d + r*r - s*s) / (2*d); n = $fn;\n'
        'far = [for (i = [1 : n]) let (a = i * acos((d - x) / s) / n) [s*sin(a), d - s*cos(a) - x]];\n'
        'here = [for (i = [n - 1 : -1 : 1]) let (a = i * acos(x / r) / n) [r*sin(a), r*cos(a) - x]];\n'
        'p = concat(far, here); m = len(p);\n'
        'points = concat([for (q = p, j = [0 : n - 1]) [q[0]*cos(360*j/n), q[0]*sin(360*j/n), q[1]]],\n'
        '    [[0, 0, d - s - x], [0, 0, r - x]]);\n'
        'low = m*n; high = m*n + 1;\n'
        'function at(i, j) = i*n + (j % n);\n'
        'faces = concat([for (j = [0 : n - 1]) [low, at(0, j + 1), at(0, j)]],\n'
        '    [for (i = [0 : m - 2], j = [0 : n - 1]) [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]],\n'
        '    [for (j = [0 : n - 1]) [high, at(m - 1, j), at(m - 1, j + 1)]]);\n'
        'w = [cos(turn * 180 / PI), sin(turn * 180 / PI), 0.3 * turn];\n'
        'rotate([0, acos(w[2] / norm(w)), atan2(w[1], w[0])])\n'
        '    polyhedron(points, [for (f = faces) [for (k = [len(f) - 1 : -1 : 0]) f[k]]], convexity = 4);')
TWO_BALLS = ('d = r + s - deep; x = (d*d + r*r - s*s) / (2*d);\n'
             'intersection() { translate(-x / norm(w) * w) sphere(r); translate((d - x) / norm(w) * w) sphere(s); }\n')


def lens_case(name, deep, turn):
    given = dict(r=10, s=15, deep=deep, turn=turn)
    judge_two = dict(no_scad='OpenSCAD moves each corner to a multiple of 1/1048576 mm, which is more than 0.00001 of '
                             'the volume of a lens 0.01 mm thick') if deep < 0.1 else dict(scad=LENS)
    # OpenCascade measures a face of the thin lens 0.00007 mm2 off (the cap 2 pi r h of formula), though the sum of the
    # two is right, so its faces are not compared one by one; the formula counts them.
    thin = 'OpenCascade measures each cap of a lens 0.01 mm thick 0.00007 mm2 off, though their sum is right' \
        if deep < 0.1 else None
    return Case(name, 'Two balls that go into each other a little share a thin lens; such a lens once came out with a '
                'negative volume.', given, occt=grazing, pieces=thin, **judge_two,
                formula=lambda p: {'volume': lens_volume(p.r, p.s, p.deep), 'area': lens_area(p.r, p.s, p.deep),
                                   'faces': 2, 'edges': 1})


def apart_case(name, why, deep, turn):
    return Case(name, why, dict(r=10, s=15, deep=deep, turn=turn), occt=grazing,
                scad='w = [cos(turn * 180 / PI), sin(turn * 180 / PI), 0.3 * turn];\n' + TWO_BALLS)


def grazing_other(p):
    way = way_of(p.turn)
    across = [way[1], -way[0], 0]
    long = math.hypot(*across)
    across = [x / long for x in across]
    if p.kind == 'rod':
        middle = [x * (16 - p.deep) for x in way]
        other = cylinder(6, 40, [m - 20 * a for m, a in zip(middle, across)], across)
    else:
        other = torus(16, 4, [x * (30 - p.deep) for x in way], across)
    return common(sphere(10), other)


def other_case(name, why, kind):
    return Case(name, why, dict(kind=kind, deep=0.01, turn=0.7), occt=grazing_other,
                no_scad='the common part is 0.01 mm thick, less than the facets of two curved walls are off')


LENS_CASES = [lens_case('lens_%d' % i, 0.01, turn) for i, turn in enumerate((0.0, 0.7, 2.1))] + [
    lens_case('lens_deeper', 0.5, 0.7),
    apart_case('lens_touching', 'Two balls that touch in one point share nothing.', 0.0, 0.7),
    apart_case('lens_apart', 'Two balls that miss each other by 0.00001 mm share nothing.', -1e-5, 2.1),
    other_case('graze_rod', 'A ball and a rod that graze each other by 0.01 mm.', 'rod'),
    other_case('graze_ring', 'A ball and a ring that graze each other by 0.01 mm.', 'ring'),
]


# Strips over one spline

def strip(p, low, start, end):
    points, knots = TColgp_Array1OfPnt(1, len(p.points)), sorted(set(p.knots))
    for i, (x, z) in enumerate(p.points):
        points.SetValue(i + 1, spot((x, -start, z)))
    values, often = TColStd_Array1OfReal(1, len(knots)), TColStd_Array1OfInteger(1, len(knots))
    for i, k in enumerate(knots):
        values.SetValue(i + 1, float(k))
        often.SetValue(i + 1, p.knots.count(k))
    curve = BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(points, values, often, 3)).Edge()
    wide = p.points[-1][0]
    a, b = (0, -start, -low), (wide, -start, -low)
    wire = BRepBuilderAPI_MakeWire()
    for edge in (line(a, b), line(b, (wide, -start, 0)), curve, line((0, -start, 0), a)):
        wire.Add(edge)
    face = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
    return extrude(face, (0, -(end - start), 0))


def strips(p):
    return join(strip(p, p.first, 0, 10), strip(p, p.low, p.start, 20))


def under(p, count=1):
    """The area between the spline and z = 0: Gauss with four places on each span is exact for it."""
    def base(i, k, t):
        knots = p.knots
        if k == 0:
            return 1.0 if knots[i] <= t < knots[i + 1] else 0.0
        out = 0.0
        if knots[i + k] > knots[i]:
            out += (t - knots[i]) / (knots[i + k] - knots[i]) * base(i, k - 1, t)
        if knots[i + k + 1] > knots[i + 1]:
            out += (knots[i + k + 1] - t) / (knots[i + k + 1] - knots[i + 1]) * base(i + 1, k - 1, t)
        return out

    def at(t):
        return [sum(base(i, 3, t) * q[j] for i, q in enumerate(p.points)) for j in (0, 1)]
    nodes = ((-0.8611363115940526, 0.3478548451374538), (-0.3399810435848563, 0.6521451548625461),
             (0.3399810435848563, 0.6521451548625461), (0.8611363115940526, 0.3478548451374538))
    total = 0.0
    spans = sorted(set(p.knots))
    for a, b in zip(spans, spans[1:]):
        for x, w in nodes:
            t, h = (a + b) / 2 + x * (b - a) / 2, 1e-5 * (b - a)
            slope = (at(t + h)[0] - at(t - h)[0]) / (2 * h)
            total += w * (b - a) / 2 * at(t)[1] * slope
    return total


def strips_volume(p):
    wide = p.points[-1][0]
    one = wide * p.first + under(p)
    two = one + wide * (p.low - p.first)
    # The second strip from 10 to 20 is alone; before that it adds what reaches below the first one.
    return 10 * one + 10 * two + (10 - p.start) * wide * max(p.low - p.first, 0)


CURVE = ('function N(i, k, t) = k == 0 ? (t >= knots[i] && t < knots[i+1] ? 1 : 0) :\n'
         '    (knots[i+k] > knots[i] ? (t - knots[i]) / (knots[i+k] - knots[i]) * N(i, k-1, t) : 0) +\n'
         '    (knots[i+k+1] > knots[i+1] ? (knots[i+k+1] - t) / (knots[i+k+1] - knots[i+1]) * N(i+1, k-1, t) : 0);\n'
         'function sum(v, i = 0) = i == len(v) ? [0, 0] : v[i] + sum(v, i + 1);\n'
         'last = knots[len(knots) - 1]; wide = points[len(points) - 1][0];\n'
         'function at(t) = sum([for (i = [0 : len(points) - 1]) N(i, 3, t) * points[i]]);\n'
         'module strip(low, from, to) translate([0, -from, 0]) rotate([90, 0, 0]) linear_extrude(to - from)\n'
         '    polygon(concat([[0, -low], [wide, -low], [wide, 0]],\n'
         '        [for (j = [2*$fn - 1 : -1 : 1]) at(j * last / (2*$fn))], [[0, 0]]));\n')
# The strip with less below it goes 0.02 into the other one, which holds it there.
STRIPS = CURVE + ('e = start == 10 && low != first ? 0.02 : 0;\n'
                  'union() { strip(first, 0, 10 + (first < low ? e : 0));\n'
                  '    strip(low, start - (first > low ? e : 0), 20); }')


def strips_case(name, low, start, faces_):
    # One span: OpenCascade's integrals over a B-spline face with a knot inside did not settle (5412 to 5434 mm3 for one
    # strip with finer and finer limits, where the formula gives 5427.5).
    given = dict(points=[[0, 0], [15, 16], [35, -6], [55, 0]], knots=[0, 0, 0, 0, 1, 1, 1, 1], first=5, low=low,
                 start=start)
    return Case(name, 'Two strips whose upper faces lie over the same spline; joining them left splinter faces.', given,
                occt=strips, scad=STRIPS, formula=lambda p: {'volume': strips_volume(p), 'faces': faces_})


STRIP_CASES = [strips_case('strips_end', 5, 10, 7), strips_case('strips_over', 5, 7, 7),
               strips_case('strips_deeper', 8, 10, 9), strips_case('strips_deeper_over', 8, 7, 9),
               strips_case('strips_shallower', 3, 6.5, 9)]


# Contact surfaces

def rounded(p):
    """The face of a rectangle around the origin with round corners, at z = 0."""
    x, y, r = p.wide / 2, p.deep / 2, p.r
    s = math.sqrt(0.5)

    def arc(a, b, c):
        return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(spot(a), spot(b), spot(c)).Value()).Edge()
    wire = BRepBuilderAPI_MakeWire()
    for edge in (line((r - x, -y), (x - r, -y)), arc((x - r, -y), (x - r + r*s, -y + r - r*s), (x, r - y)),
                 line((x, r - y), (x, y - r)), arc((x, y - r), (x - r + r*s, y - r + r*s), (x - r, y)),
                 line((x - r, y), (r - x, y)), arc((r - x, y), (r - x - r*s, y - r + r*s), (-x, y - r)),
                 line((-x, y - r), (-x, r - y)), arc((-x, r - y), (r - x - r*s, r - y - r*s), (r - x, -y))):
        wire.Add(edge)
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


HOLES = ((-37, -24), (37, -24), (37, 24), (-37, 24))


def foot_contact(p):
    flange = extrude(rounded(p), p.high)
    for x, y in HOLES:
        flange = cut(flange, cylinder(p.upper, p.high + 2, (x, y, -1)))
    plate = box((132, 88, 10), (-66, -44, -10))
    for x, y in HOLES:
        plate = cut(plate, cylinder(p.lower, 12, (x, y, -11)))
    groove = cut(cylinder(p.outer, 3, (0, 0, -2)), cylinder(p.inner, 5, (0, 0, -3)))
    plate = cut(plate, groove)
    at_zero = [faces(s, lambda x, y, z: near(z, 0)) for s in (flange, plate)]
    return common(*[compound(f) for f in at_zero])


def foot_area(p):
    return (p.wide * p.deep - (4 - math.pi) * p.r ** 2 - 4 * math.pi * p.upper ** 2 -
            math.pi * (p.outer ** 2 - p.inner ** 2))


FOOT = Case('contact_foot', 'The surface on which a foot with round corners rests on a plate with a groove; its area was '
            '0.4 % wrong.', dict(wide=90, deep=64, r=8, high=7, upper=4.5, lower=3, inner=18.5, outer=23.5),
            occt=foot_contact,
            scad='linear_extrude(1) difference() { offset(r = r) square([wide - 2*r, deep - 2*r], center = true);\n'
                 '    for (x = [-37, 37], y = [-24, 24]) translate([x, y]) circle(upper);\n'
                 '    difference() { circle(outer); circle(inner); } }',
            scad_is=lambda m: {'area': m.volume}, formula=lambda p: {'area': foot_area(p)})


def corners(p):
    return [(p.r * math.cos(math.radians(p.phase) + 2 * math.pi * i / p.count),
             p.r * math.sin(math.radians(p.phase) + 2 * math.pi * i / p.count), 0.0) for i in range(p.count)]


def post_contact(p):
    post = extrude(polygon(corners(p)), 9)
    plate = box((60, 30 - p.from_, 5), (-30, p.from_, -5))
    return common(compound(faces(post, lambda x, y, z: near(z, 0))), compound(faces(plate, lambda x, y, z: near(z, 0))))


def post_area(p):
    """The part of the polygon above the line y = from_."""
    points = [c[:2] for c in corners(p)]
    kept = []
    for i, a in enumerate(points):
        b = points[(i + 1) % len(points)]
        if a[1] >= p.from_:
            kept.append(a)
        if (a[1] >= p.from_) != (b[1] >= p.from_):
            t = (p.from_ - a[1]) / (b[1] - a[1])
            kept.append((a[0] + (b[0] - a[0]) * t, p.from_))
    return abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(kept, kept[1:] + kept[:1]))) / 2


def post_case(name, count, from_, why):
    return Case(name, why, dict(count=count, r=10, phase=7, from_=from_), occt=post_contact,
                scad='linear_extrude(1) intersection() {\n'
                     '    polygon([for (i = [0 : count - 1]) let (a = phase + 360*i/count) [r*cos(a), r*sin(a)]]);\n'
                     '    translate([-30, from_]) square([60, 30 - from_]); }',
                scad_is=lambda m: {'area': m.volume}, formula=lambda p: {'area': post_area(p)})


def discs_contact(p):
    below = cylinder(p.r, 5, (0, 0, -5))
    above = cylinder(p.r, 4, (p.x, p.y, 0))
    return common(compound(faces(above, lambda x, y, z: near(z, 0))), compound(faces(below, lambda x, y, z: near(z, 0))))


def discs_area(p):
    d = math.hypot(p.x, p.y)
    return 2 * p.r * p.r * math.acos(d / (2 * p.r)) - d / 2 * math.sqrt(4 * p.r * p.r - d * d)


def discs_case(name, x):
    return Case(name, 'The contact of two discs: its round outlines end on each other where neither mesh has a point.',
                dict(r=20, x=x, y=0.7), occt=discs_contact,
                scad='linear_extrude(1) intersection() { circle(r); translate([x, y]) circle(r); }',
                scad_is=lambda m: {'area': m.volume}, formula=lambda p: {'area': discs_area(p)})


CONTACTS = [FOOT] + [post_case('contact_post_%d' % n, n, -30, 'A prism of many corners is no cylinder.')
                     for n in (6, 24, 60)] + [
    post_case('contact_post_cut', 16, 0, 'The post stands over the end of the plate, half of it beside.'),
] + [discs_case('contact_discs_%d' % i, x) for i, x in enumerate((7.3, 18.0, 31.1))]


# Plugs and rods of the radius that is there already: nothing without width may be left

def place(p, shape, spin=0.0):
    """A shape made around the z axis, turned about it by `spin` radians and set into the frame that is turned by
    `about` and leans by `lean`."""
    a, l = p.about, p.lean
    x = (math.cos(a), math.sin(a), 0)
    z = (-math.sin(a) * math.sin(l), math.cos(a) * math.sin(l), math.cos(l))
    change = gp_Trsf()
    at = frame(p.origin, z, x)
    change.SetDisplacement(gp_Ax3(), gp_Ax3(at))
    return placed(turned(shape, math.degrees(spin)) if spin else shape, change)


def pieces(p):
    plate = cut(box((40, 40, p.high), (-20, -20, 0)), cylinder(p.r, p.high + 2, (0, 0, -1)))
    whole = box((40, 40, p.high), (-20, -20, 0))
    plug = cylinder(p.r, p.high)
    out = {'plate': place(p, plate), 'whole': place(p, whole), 'plug': place(p, plug, 0.3),
           'longer': place(p, cylinder(p.r, p.high + 2, (0, 0, -1))),
           'long': place(p, cylinder(p.r, 26, (0, 0, 4)))}
    return out


def made(p):
    s = pieces(p)
    again = cut(s['whole'], s['plug'])
    return {'full': lambda: join(s['plate'], s['plug']), 'hole': lambda: again, 'gone': lambda: cut(again, s['plate']),
            'rod_gone': lambda: cut(s['plug'], s['longer']), 'short': lambda: cut(s['plug'], s['long']),
            'rest': lambda: cut(s['long'], s['plug'])}[p.kind]()


# The result itself, set where the frame is: x, then the lean about x, then the turn about z.
# A circle as a polygon that has a corner at every end of the box in the turned frame: without them the box would not run
# evenly to its value.
ROUND = ('function has(v, a) = len([for (b = v) if (abs(b - a) < 0.001) 1]) > 0;\n'
         'c = cos(lean * 180 / PI); s = sin(lean * 180 / PI); u = cos(about * 180 / PI); w = sin(about * 180 / PI);\n'
         'even = [for (k = [0 : $fn - 1]) 360 * k / $fn];\n'
         'tops = [for (a = [atan2(-c*w, u), atan2(c*u, w), atan2(-s, 0)], h = [0, 180]) (a + h + 720) % 360];\n'
         'all = concat(even, [for (a = tops) if (!has(even, a)) a]);\n'
         'function sorted(v) = len(v) == 0 ? [] : let (p = v[0])\n'
         '    concat(sorted([for (a = v) if (a < p - 0.0005) a]), [p], sorted([for (a = v) if (a > p + 0.0005) a]));\n'
         'module rod(z, h) translate([0, 0, z]) linear_extrude(h) polygon([for (a = sorted(all)) [r*cos(a), r*sin(a)]]);\n')
PLACED = 'translate(origin) rotate([0, 0, about * 180 / PI]) rotate([-lean * 180 / PI, 0, 0]) '
SHAPE = {'full': 'translate([-20, -20, 0]) cube([40, 40, high]);',
         'hole': 'difference() { translate([-20, -20, 0]) cube([40, 40, high]);\n'
                 '    translate([0, 0, -1]) cylinder(r = r, h = high + 2); }',
         'gone': '', 'rod_gone': '', 'short': 'rod(0, 4);', 'rest': 'rod(high, 30 - high);'}
WHY = {'full': 'A plug joined into the hole that it fits: no wall and no slit is left.',
       'hole': 'The plug cut out of the whole plate again.',
       'gone': 'The plate with a hole cut away from itself leaves nothing.',
       'rod_gone': 'A longer rod of the same radius cuts the plug away without a crumb.',
       'short': 'A long rod of the same radius cuts the plug short.',
       'rest': 'What is left of the long rod after the plug is cut from it.'}
FACES = {'full': 6, 'hole': 7, 'short': 3, 'rest': 3}
VOLUME = {'full': lambda p: 1600 * p.high, 'hole': lambda p: (1600 - math.pi * p.r ** 2) * p.high,
          'short': lambda p: math.pi * p.r ** 2 * 4, 'rest': lambda p: math.pi * p.r ** 2 * (30 - p.high)}


def width_case(kind, turn, about, lean):
    given = dict(kind=kind, r=10, high=12, origin=[3.1, -2.7, 1.9], about=about, lean=lean)
    scad = (ROUND + PLACED + '{ %s }' % SHAPE[kind] if SHAPE[kind] else
            'difference() { cube(1); translate([-1, -1, -1]) cube(3); }')
    # The corners of a turned box are moved to OpenSCAD's grid, which leaves its faces in two triangles each.
    means = (lambda m: {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'box': m.box}) if kind == 'full' and lean \
        else None
    formula = (lambda p, kind=kind: {'volume': VOLUME[kind](p), 'faces': FACES[kind]}) if kind in VOLUME else None
    return Case('%s_%s' % (kind, turn), WHY[kind], given, occt=made, scad=scad, scad_is=means, formula=formula)


WIDTHS = [width_case(kind, turn, about, lean) for turn, about, lean in (('upright', 0.0, 0.0), ('turned', 0.4, 1.1))
          for kind in SHAPE]

CASES = [CORNER] + HALF_CASES + LEAN_CASES + LENS_CASES + STRIP_CASES + CONTACTS + WIDTHS
