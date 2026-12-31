# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Files of arcs turned about an axis that lies across their centre (lemon, apple) and of an elliptical head."""
from math import acos, cos, log, pi, radians, sin, sqrt

from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                BRepBuilderAPI_NurbsConvert)
from OCP.GC import GC_MakeArcOfCircle
from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt

from judge import Case
from occt import box, common, cut, join, line, revolve
from occt import turned as spun

# The outline lies in x and y and turns about the y axis, from x towards -z, as in revolve.py.


def tips(p):
    """The angles of the two ends of the arc, in radians. `from_` and `to` in degrees; 180 means: up to the axis."""
    end = acos(-p.centre / p.r)
    return (-end if p.first == 180 else radians(p.first)), (end if p.last == 180 else radians(p.last))


def profile(p):
    a, b = tips(p)
    at = lambda t: (p.centre + p.r * cos(t), p.r * sin(t), 0)
    arc = GC_MakeArcOfCircle(gp_Pnt(*at(a)), gp_Pnt(*at((a + b) / 2)), gp_Pnt(*at(b))).Value()
    low, high = (0, at(a)[1], 0), (0, at(b)[1], 0)
    wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(arc).Edge())
    corners = [at(b), high] + ([low] if p.first != 180 or p.last != 180 else []) + [at(a)]
    for one, two in zip(corners, corners[1:]):
        if sum((x - y) ** 2 for x, y in zip(one, two)) > 1e-12:
            wire.Add(line(one, two))
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def formula(p):
    a, b = tips(p)
    c, r, part = p.centre, p.r, p.turn / 360
    sines = lambda t: (sin(t), t / 2 + sin(2 * t) / 4, sin(t) - sin(t) ** 3 / 3)
    one, two, three = (y - x for x, y in zip(sines(a), sines(b)))
    volume = pi * r * (c * c * one + 2 * c * r * two + r * r * three)
    round_area = 2 * pi * r * (c * (b - a) + r * (sin(b) - sin(a)))
    ends = sum(pi * (c + r * cos(t)) ** 2 for t, value in ((a, p.first), (b, p.last)) if value != 180)
    area = part * (round_area + ends)
    if part < 1:
        area += 2 * r * (c * one + r * two)
    return {'volume': part * volume, 'area': area, 'bodies': 1}


SCAD = '''end = acos(-centre / r);
a = first == 180 ? -end : first;
b = last == 180 ? end : last;
n = $fn;
from = first == 180 ? 1 : 0;
to = last == 180 ? n - 1 : n;
arc = [for (i = [from : to]) let(t = a + (b - a) * i / n) [centre + r * cos(t), r * sin(t)]];
module outline() polygon(concat([[0, r * sin(a)]], arc, [[0, r * sin(b)]]));
// Another part of a turn than quarters is cut out of the whole one: OpenSCAD 2025 leaves the end at 135 degrees open
rotate([-90, 0, 0]) if (turn % 90 == 0) rotate_extrude(angle = turn) outline();
else difference() {
    rotate_extrude() outline();
    translate([0, 0, -2 * r]) linear_extrude(4 * r)
        polygon(concat([[0, 0]], [for (i = [0 : 8]) let(t = turn + (360 - turn) * i / 8) [4 * r * cos(t), 4 * r * sin(t)]]));
}'''


def round_about(face, angle):
    """Turned about the y axis in two halves that are joined. OpenCascade's integration of the whole surface of some of
    these arcs is rough: the moments of the lemon about x and z, which are the same, came out 0.08 % apart."""
    half = revolve(face, angle / 2, axis=(0, 1, 0))
    return join(half, spun(half, angle / 2, (0, 1, 0)))


HALVES = 'turned in two halves, so that the judge integrates right: it has two faces where ours has one'


def turned(name, why, centre, r, turn=360, first=180, last=180, halves=None):
    """`halves` are the faces and edges of the body, counted by hand, where the judge needs the two halves."""
    def occt(p):
        return round_about(profile(p), p.turn) if halves else revolve(profile(p), p.turn, axis=(0, 1, 0))

    def both(p):
        counts = {'faces': halves[0], 'edges': halves[1]} if halves else {}
        return {**formula(p), **counts}
    return Case(name, why, dict(centre=centre, r=r, turn=turn, first=first, last=last), occt=occt, scad=SCAD,
                formula=both, pieces=HALVES if halves else None)


def ellipsoid_area(a, c):
    """Half of the surface of an ellipsoid of revolution with the radius a and the half axis c < a."""
    e = sqrt(1 - c * c / (a * a))
    return (2 * pi * a * a + pi * c * c / e * log((1 + e) / (1 - e))) / 2


def head_shape(p):
    def quarter(a, c):
        frame = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(0, 1, 0))
        return BRepBuilderAPI_MakeEdge(gp_Elips(frame, a, c), -pi / 2, 0.0).Edge()
    wire = BRepBuilderAPI_MakeWire(quarter(p.a, p.c))
    wire.Add(line((0, p.a, 0), (0, p.a - p.thick, 0)))
    wire.Add(quarter(p.a - p.thick, p.c - p.thick))
    wire.Add(line((p.c - p.thick, 0, 0), (p.c, 0, 0)))
    whole = revolve(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face(), 360, axis=(1, 0, 0))
    if p.quarters == 1:
        return common(whole, box((200, 200, 200), (-100, 0, 0)))
    if p.quarters == 2:
        return common(whole, box((200, 200, 200), (-100, 0, -100)))
    # OpenCascade integrates the face of three quarters roughly (its moment Iyz was 0.27 % off, a formula and OpenSCAD
    # agree with each other); written as splines of the same shape it is right
    return BRepBuilderAPI_NurbsConvert(cut(whole, box((200, 100, 100), (-100, -100, 0))), True).Shape()


def head_formula(p):
    counts = {'faces': 5, 'edges': 9} if p.quarters == 3 else {}
    part = p.quarters / 4
    a, c, b, d = p.a, p.c, p.a - p.thick, p.c - p.thick
    area = part * (ellipsoid_area(a, c) + ellipsoid_area(b, d) + pi * (a * a - b * b))
    return {'volume': part * 2 * pi / 3 * (a * a * c - b * b * d),
            'area': area + 2 * pi / 4 * (a * c - b * d), 'bodies': 1, **counts}


HEAD_SCAD = '''n = $fn;
function arc(a, c) = [for (i = [0 : n]) let(t = -90 + 90 * i / n) [a * cos(t), -c * sin(t)]];
b = a - thick; d = c - thick;
inner = [for (i = [n : -1 : 0]) arc(b, d)[i]];
module head() rotate([0, 90, 0]) rotate_extrude() polygon(concat(arc(a, c), inner));
if (quarters == 1) intersection() { head(); translate([-100, 0, 0]) cube(200); }
if (quarters == 2) intersection() { head(); translate([-100, 0, -100]) cube(200); }
if (quarters == 3) difference() { head(); translate([-100, -100, 0]) cube([200, 100, 100]); }'''


def head(name, why, quarters):
    split = None
    if quarters == 3:
        split = 'written as splines, so that the judge integrates right, the shape has more faces'
    return Case(name, why, dict(a=49, c=26.5, thick=4, quarters=quarters), occt=head_shape, scad=HEAD_SCAD,
                formula=head_formula, pieces=split)


CASES = [
    turned('lemon', 'An arc whose centre lies across the axis: the ring surface has a negative large radius.',
           -5, 10, halves=(1, 0)),
    turned('lemon_quarter', 'A quarter of the lemon, with two flat faces.', -5, 10, turn=90),
    turned('apple', 'An arc around a centre on the near side that runs to the axis: a ring that crosses itself.',
           10, 24, halves=(1, 0)),
    turned('apple_three_quarters', 'Three quarters of the apple.', 10, 24, turn=270, halves=(3, 3)),
    turned('lemon_flat_end', 'The lower half of the lemon, closed by a level disk.', -5, 10, last=0, halves=(2, 1)),
    turned('lemon_band', 'A piece of the lemon without its tips.', -5, 10, first=-30, last=0, halves=(3, 2)),
    turned('apple_flat_end', 'The lower half of the apple.', 10, 24, last=0, halves=(2, 1)),
    turned('spindle_part', 'A part of a turn of an arc whose centre lies far across the axis.', -17, 45, turn=135),
    head('head_quarter', 'A quarter of an elliptical head, a shell of half an ellipsoid.', 1),
    head('head_half', 'Half of the head, cut through its axis.', 2),
    head('head_three_quarters', 'The head without one quarter: a line of the surface meets two faces in the pole only.',
         3),
]
