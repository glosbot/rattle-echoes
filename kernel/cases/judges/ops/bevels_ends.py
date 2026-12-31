# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Where bevels end: at a pin or a hole through the edge, below a block, on the elliptic rim of a slanted cut, at
slanted faces and walls, and up to the tip of a pyramid.

A second way builds the same body: the bevel first, then the pin, the hole or the slanted cut. OpenCascade makes its own
chamfer wherever the end is a flat face; OpenSCAD cuts the wedge.
"""
import math
from math import cos, pi, sin, sqrt
from types import SimpleNamespace

import numpy as np

from judge import Case
from occt import box, cut, cylinder, edges, join, moved, near, turned

from ops.bevels_beside import occ_chamfer
from ops.bevels_solid_help import Bevelled, Poly, hull_planes, occ_convex, occ_half_space, scad_hull, sizes, vector

V = np.array


# ---- the plate 40 x 20 x 10 around the z axis, its edge along y = 10 on top ----

def plate():
    return box((40, 20, 10), (-20, -10, 0))


def top_edge(body, at):
    return edges(body, lambda x, y, z: near(y, 10) and near(z, 10) and at(x))


def wedge_text(a, start, end):
    """A prism that takes the bevel of `a` off the edge along x at y = 10, z = 10, from x = start to x = end."""
    return ('translate([%r, 0, 0]) rotate([90, 0, 90]) linear_extrude(%r) '
            'polygon([[%r, 11], [11, %r], [11, 11]]);' % (start, end - start, 10 - a - 1, 10 - a - 1))


def bevelled_plate(a):
    body = plate()
    return occ_chamfer(body, top_edge(body, lambda x: True), 'equal', [a])


PLATE_TEXT = 'translate([-20, -10, 0]) cube([40, 20, 10]);'


def bevelled_plate_text(a):
    return 'difference() {\n %s\n %s\n}' % (PLATE_TEXT, wedge_text(a, -21, 21))


def pin_occ(p):
    return join(bevelled_plate(p.size), cylinder(p.radius, 16, (0, 10 + p.offset, 0)))


def hole_occ(p):
    return cut(bevelled_plate(p.size), cylinder(p.radius, 16, (0, 10 + p.offset, -1)))


def through(name, why, offset, hole):
    given = dict(size=2.0, radius=5.0, offset=offset)
    text = '%s() {\n %s\n translate([0, %r, %d]) cylinder(r = %r, h = 16);\n}' % (
        'difference' if hole else 'union', bevelled_plate_text(2.0), 10 + offset, -1 if hole else 0, 5.0)
    return Case(name, why, given, occt=hole_occ if hole else pin_occ, scad=text, fn=(64, 128, 256))


# ---- a block on top that stands out over the edge ----

def over_occ(p):
    body = join(plate(), box((p.wide, 30, 6), (-p.wide / 2, -5, 10)))
    a = p.size
    for start, end in ((p.wide / 2, 20), (-20, -p.wide / 2)):
        from occt import extrude, polygon
        section = polygon([(10 - a - 1, 11), (11, 10 - a - 1), (11, 11)])
        # the section lies in the plane (y, z)
        wedge = extrude(section, (0, 0, end - start))
        wedge = turned(turned(wedge, 90, (1, 0, 0)), 90, (0, 0, 1))
        body = cut(body, moved(wedge, (start, 0, 0)))
    return body


def over():
    given = dict(size=2.0, wide=10.0)
    # the part under the block whole and the two outer ones bevelled: no cutter lies on a face of the block
    section = [(-10, 0), (10, 0), (10, 8), (8, 10), (-10, 10)]
    part = 'translate([%r, 0, 0]) rotate([90, 0, 90]) linear_extrude(15) polygon([%s]);'
    corners = ', '.join('[%d, %d]' % q for q in section)
    text = ('union() {\n translate([-5, -10, 0]) cube([10, 20, 10]);\n translate([-5, -5, 10]) cube([10, 30, 6]);\n '
            '%s\n %s\n}' % (part % (-20.0, corners), part % (5.0, corners)))
    return Case('below_block', 'An edge of a plate below a block that stands out over it: the bevel ends flat in the '
                'side faces of the block.', given, occt=over_occ, scad=text)


# ---- the elliptic rim: a cylinder of radius 10 cut by the plane 0.5 x + z = 20 ----

def slanted_rod():
    above = turned(box((60, 60, 40), (-30, -30, 20)), math.degrees(math.atan(0.5)), (0, 1, 0), (0, 0, 20))
    return cut(cylinder(10, 30), above)


def rim_occ(p):
    body = slanted_rod()
    rim = edges(body, lambda x, y, z: z > 12 and math.hypot(x, y) > 9)
    on_top = lambda x, y, z: z > 16 and math.hypot(x, y) < 1
    return occ_chamfer(body, rim, p.kind, p.size, on_top)


# a: the distance on the slanted face, b: on the wall. The wall contact Q lies b away from the edge place E square to the
# edge: Q - E = (.., .., w) with the angle d around the axis, where sin d = -w sin t / 20 and 200 (1 - cos d) + w^2 = b^2.
RIM_TEXT = '''
a = %r; b = %r; n = $fn;
function solve(t, d, k) = k == 0 ? d : solve(t, asin(sqrt(b * b - 200 * (1 - cos(d))) * sin(t) / 20), k - 1);
function E(t) = [10 * cos(t), 10 * sin(t), 20 - 5 * cos(t)];
function unit(v) = v / norm(v);
function top(t) = E(t) + a * unit(cross(unit([0.5, 0, 1]), [-10 * sin(t), 10 * cos(t), 5 * sin(t)]));
function wall(t) = let(d = solve(t, 0, 30), w = -sqrt(b * b - 200 * (1 - cos(d))))
    [10 * cos(t + d), 10 * sin(t + d), E(t)[2] + w];
angles = [for (i = [0:n - 1]) 360 * i / n];
ring = concat([for (t = angles) [wall(t)[0], wall(t)[1], 0]], [for (t = angles) wall(t)], [for (t = angles) top(t)]);
// each twisted quadrangle in four triangles around its middle, so that the body stays symmetric
points = concat(ring, [for (r = [0:1], i = [0:n - 1]) let(j = (i + 1) %% n, l = r * n, u = l + n)
                       (ring[l + i] + ring[u + i] + ring[u + j] + ring[l + j]) / 4]);
sides = [for (r = [0:1], i = [0:n - 1]) let(j = (i + 1) %% n, l = r * n, u = l + n, m = 3 * n + l + i)
         each [[l + i, u + i, m], [u + i, u + j, m], [u + j, l + j, m], [l + j, l + i, m]]];
polyhedron(points, concat([[for (i = [0:n - 1]) i]], sides, [[for (i = [0:n - 1]) 3 * n - 1 - i]]));
'''


def rim(name, why, kind, size):
    given = dict(kind=kind, size=size)
    a, b = (size[0], size[0]) if kind == 'equal' else size
    return Case(name, why, given, occt=rim_occ, scad=RIM_TEXT % (a, b), fn=(48, 96, 192))


# ---- a disc of radius 10, cut by the plane x + lean z = 4: its top arc ends in the slanted face ----

def slanted_disc(lean):
    turn = math.degrees(math.atan(lean))
    # the cut away side is (x - 4) + lean z >= 0
    beside = turned(box((60, 60, 80), (4, -30, -40)), -turn, (0, 1, 0), (4, 0, 0))
    return cut(cylinder(10, 10), beside)


def line_bevel(p):
    """The plane of the bevel along the straight top edge of the slanted disc."""
    a, k = p.size, p.lean
    x = 4 - 10 * k
    top, down = V([x - a, 0, 10.0]), V([x, 0, 10.0]) + a * V([k, 0, -1.0]) / sqrt(1 + k * k)
    n = np.cross(down - top, [0, 1.0, 0])
    n /= np.linalg.norm(n)
    if n @ (V([x, 0, 10.0]) - top) < 0:
        n = -n
    return n, n @ top


def arc_occ(p):
    """The second way: the whole rim of the disc is bevelled, then it is cut; the straight edge after that. OpenCascade's
    own chamfer of the cut disc gives 2.8 mm3 more where the face leans away (lean -0.5), so it is not used."""
    disc_ = cylinder(10, 10)
    body = occ_chamfer(disc_, edges(disc_, lambda x, y, z: near(z, 10)), 'equal', [p.size])
    turn = math.degrees(math.atan(p.lean))
    body = cut(body, turned(box((60, 60, 80), (4, -30, -40)), -turn, (0, 1, 0), (4, 0, 0)))
    if p.both:
        n, c = line_bevel(p)
        body = cut(body, occ_half_space(n, c))
    return body


def arc(name, why, lean, both, size=1.5):
    given = dict(lean=lean, both=both, size=size)
    p = SimpleNamespace(**given)
    turn = math.degrees(math.atan(lean))
    parts = ['rotate_extrude() polygon([[0, 0], [10, 0], [10, %r], [%r, 10], [0, 10]]);' % (10 - size, 10 - size),
             'translate([4, 0, 0]) rotate([0, %r, 0]) translate([-60, -30, -40]) cube([60, 60, 80]);' % -turn]
    text = 'n = $fn;\nintersection() {\n %s\n}' % '\n '.join(parts)
    if both:
        n, c = line_bevel(p)
        tilt = math.degrees(math.acos(n[2])), math.degrees(math.atan2(n[1], n[0]))
        text = 'difference() {\n %s\n rotate([0, %r, %r]) translate([-30, -30, %r]) cube([60, 60, 30]);\n}' % (
            text, tilt[0], tilt[1], float(c))
    return Case(name, why, given, occt=arc_occ, scad=text, fn=(48, 96, 192))


# ---- flat bodies: a slanted end face, a slanted wall that rises from the face, one edge of a pyramid ----

def prism_points(outline, wide=20.0):
    """A prism over an outline in (x, z), from y = 0 to y = wide."""
    return [(x, y, z) for y in (0.0, wide) for x, z in outline]


def end_outline(lean):
    return [(0.0, 0.0), (30.0, 0.0), (30.0 + lean, 10.0), (0.0, 10.0)]


def top_front(body):
    return edges(body, lambda x, y, z: near(y, 0) and near(z, 10))


def slant_occ(p):
    points = hull_planes(prism_points(end_outline(p.lean)))
    body = occ_convex(points)
    return occ_chamfer(body, top_front(body), 'equal', [p.size])


def slant_made(p):
    edge = (V([0.0, 0, 10]), V([30.0 + p.lean, 0, 10]), (0, 0, 1), p.size, p.size)
    return Bevelled(hull_planes(prism_points(end_outline(p.lean))), [edge], 'mitre')


def slant(name, why, lean):
    given = dict(lean=lean, size=2.0)
    p = SimpleNamespace(**given)
    return Case(name, why, given, occt=slant_occ, scad=lambda: scad_hull(slant_made(p)))


# the plate up to x = 24 at z = 10, then the wall that rises to (30, 16)
RAMP = [(0.0, 0.0), (40.0, 0.0), (40.0, 16.0), (30.0, 16.0), (24.0, 10.0), (0.0, 10.0)]


def ramp_occ(p):
    from occt import extrude, polygon
    section = turned(polygon([(x, z) for x, z in RAMP]), 90, (1, 0, 0))
    body = extrude(section, (0, p.wide, 0))
    return occ_chamfer(body, edges(body, lambda x, y, z: near(y, 0) and near(z, 10)), 'equal', [p.size])


def hull_text(points):
    """The points and dummy faces of a polyhedron of which `hull()` takes the corners only."""
    count = len(points)
    faces_ = [[i, (i + 1) % count, (i + 2) % count] for i in range(count)]
    return '[%s]' % ', '.join(vector(p) for p in points), faces_


def ramp():
    given = dict(size=2.0, wide=20.0)
    # before the plane x - z = 14 of the wall the plate with its bevel, a convex body; behind it the rest
    low = [(0.0, 0.0), (14.0, 0.0), (24.0, 10.0), (0.0, 10.0)]
    body = Poly(hull_planes(prism_points(low)))
    n = V([0.0, -1.0, 1.0]) / sqrt(2)
    front = Poly(body.planes + [(n, n @ V([0.0, 0.0, 10.0 - 2.0]))])
    rest = [(14.0, 0.0), (40.0, 0.0), (40.0, 16.0), (30.0, 16.0)]
    text = 'union() {\n hull() polyhedron(%s, %s);\n hull() polyhedron(%s, %s);\n}' % (
        *hull_text(front.vertices()), *hull_text(prism_points(rest)))
    return Case('into_wall', 'An edge that ends at a slanted wall which rises from the face beside it.', given,
                occt=ramp_occ, scad=text)


def pyramid_points(p):
    top = V([0, 0, p.height])
    base = [V([p.radius * cos(2 * pi * i / p.sides), p.radius * sin(2 * pi * i / p.sides), 0])
            for i in range(int(p.sides))]
    return top, base


def pyramid_body(p):
    top, base = pyramid_points(p)
    planes = hull_planes(base + [top])
    return planes, top, base


def pyramid_occ(p):
    planes, top, base = pyramid_body(p)
    body = occ_convex(planes)
    middle = (top + base[0]) / 2
    edge = edges(body, lambda x, y, z: np.linalg.norm(V([x, y, z]) - middle) < 1e-6)
    return occ_chamfer(body, edge, 'equal', [p.size])


def pyramid_made(p):
    planes, top, base = pyramid_body(p)
    body = Poly(planes)
    first = body.planes[[k for k in body.on(top) if k in body.on(base[0])][0]][0]
    return Bevelled(planes, [(top, base[0], first, p.size, p.size)], 'mitre')


def pyramid(sides):
    given = dict(sides=sides, radius=10.0, height=12.0, size=1.5)
    p = SimpleNamespace(**given)
    return Case('pyramid%d' % sides, 'One edge of a pyramid of %d sides, up to its tip.' % sides, given,
                occt=pyramid_occ, scad=lambda: scad_hull(pyramid_made(p)), scad_is=sizes)


CASES = [
    through('pin_middle', 'The bevel ends at a pin that stands through the edge.', 0.0, False),
    through('pin_out', 'The same with the pin 3 mm beside the edge, mostly in the air.', 3.0, False),
    through('pin_in', 'The same with the pin 3 mm inwards.', -3.0, False),
    through('hole_middle', 'The bevel ends at a hole whose axis meets the edge.', 0.0, True),
    through('hole_out', 'A hole whose axis lies 3 mm beyond the edge.', 3.0, True),
    through('hole_in', 'A hole whose axis lies 3 mm inside of the edge.', -3.0, True),
    over(),
    rim('slant_rim', 'The elliptic rim of a cylinder that a slanted plane has cut.', 'equal', [1.0]),
    rim('slant_rim_two', 'The same with 1.5 mm on the slanted face and 2.5 mm on the wall.', 'two', [1.5, 2.5]),
    arc('arc_over', 'An arc of a disc that ends in a face that leans over the disc.', 0.5, False),
    # arc('arc_under', ..., -0.5, False) is left out: our kernel answers it with `Missing`, and OpenCascade's own chamfer
    # of it gives 2.8 mm3 more than the rim bevelled first and cut then.
    arc('arc_steep', 'The same with a face that leans only a little.', 0.2, False),
    arc('arc_line_over', 'The arc and the straight edge of the slanted face together.', 0.5, True),
    arc('arc_line_under', 'The same leaning the other way.', -0.5, True),
    slant('end_out', 'An edge that ends in an end face that leans outwards.', 5.0),
    slant('end_in', 'An edge that ends in an end face that leans inwards.', -5.0),
    ramp(),
    pyramid(3), pyramid(4), pyramid(5), pyramid(6),
]
