# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Corners of roundings and bevels: where they end at round walls, at tips and at what has to be refused."""
import math
from math import acos, cos, pi, sin, sqrt

import numpy as np

from judge import Case
from occt import (Refused, box, common, cut, cylinder, edges, extrude, fillet, join, moved, near, placed, polygon,
                  turned)
from ops.roundings_corners_help import (SEC, bevelled, change, numeric, over, plain, put, section_points, sewn,
                                        step_plate, taken, tool, unit)

try:
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
except ImportError:
    pass    # judge.py says so


# ---- a) an outer edge against a round post ----

def post_outer(p):
    body = join(box((30, 10, 10), (0, -5, 0)), cylinder(8, 22, (0, 0, -4)))
    body = change(body, p, edges(body, lambda x, y, z: near(z, 10) and near(y, 5) and x > 8))
    return turned(body, p.angle, p.axis) if hasattr(p, 'angle') else body


def post_outer_formula(p):
    shared = numeric(lambda y: sqrt(64 - y * y), -5, 5) * 10
    whole = 3000 + pi * 64 * 22 - shared
    lost = over(p.r, lambda u: 30 - sqrt(64 - (5 - u) ** 2), bevelled(p))
    return {'volume': whole - lost, 'bodies': 1}


def post_outer_scad(p):
    size, bevel = p['r'], 'true' if p.get('bevel') else 'false'
    # The bar alone is rounded; the post fills what the tool took inside it.
    place = put((-1, 5, 10), (1, 0, 0), [(0, -1, 0), (0, 0, -1)], 'sec(90, r, %s)' % bevel) % '32'
    body = 'union() { difference() { translate([0, -5, 0]) cube([30, 10, 10]); %s }\n' % place
    body += 'translate([0, 0, -4]) cylinder(r = 8, h = 22); }'
    if 'angle' in p:
        body = 'rotate(a = angle, v = axis) ' + body
    assert size > 0
    return SEC + body


# ---- b) an inner edge against a round post ----

def post_inner(p):
    body = join(box((60, 40, 5), (-30, -20, -5)), box((25, 6, 10), (0, -3, 0)), cylinder(8, 12))
    return change(body, p, edges(body, lambda x, y, z: near(z, 0) and near(y, 3) and x > 8))


def post_inner_formula(p):
    shared = numeric(lambda y: sqrt(64 - y * y), -3, 3) * 10
    whole = 60 * 40 * 5 + 25 * 6 * 10 + pi * 64 * 12 - shared
    added = over(p.r, lambda u: 25 - sqrt(64 - (3 + u) ** 2), bevelled(p))
    return {'volume': whole + added, 'bodies': 1}


def post_inner_scad(p):
    bevel = 'true' if p.get('bevel') else 'false'
    fill = put((0, 3, 0), (1, 0, 0), [(0, 1, 0), (0, 0, 1)], 'sec(90, r, %s)' % bevel) % '25'
    return SEC + ('translate([-30, -20, -5]) cube([60, 40, 5]); translate([0, -3, 0]) cube([25, 6, 10]);\n'
                  'cylinder(r = 8, h = 12); ' + fill)


# ---- c) an edge that ends at a round wall in the open ----

ANGLE = [(-10, 0), (10, 0), (10, 4), (-6, 4), (-6, 14), (-10, 14)]     # in y and z


def open_wall(p):
    side = polygon(ANGLE)
    # y and z of the outline, raised along x.
    move = gp_Trsf()
    move.SetTransformation(gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(1, 0, 0), gp_Dir(0, 1, 0)),
                           gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)))
    long = moved(extrude(placed(side, move), (60, 0, 0)), (-30, 0, 0))
    body = common(long, cylinder(20, 25, (0, 0, -5)))
    return change(body, p, edges(body, lambda x, y, z: near(z, 4) and near(y, -6)))


def open_wall_formula(p):
    whole = numeric(lambda y: 2 * sqrt(400 - y * y) * 14, -10, -6)
    whole += numeric(lambda y: 2 * sqrt(400 - y * y) * 4, -6, 10)
    added = over(p.r, lambda u: 2 * sqrt(400 - (6 - u) ** 2), bevelled(p))
    return {'volume': whole + added, 'bodies': 1}


def open_wall_scad(p):
    bevel = 'true' if p.get('bevel') else 'false'
    fill = put((-30, -6, 4), (1, 0, 0), [(0, 1, 0), (0, 0, 1)], 'sec(90, r, %s)' % bevel) % '60'
    shape = ', '.join('[%d, %d]' % q for q in ANGLE)
    return SEC + ('intersection() { union() { translate([-30, 0, 0]) rotate([90, 0, 90]) linear_extrude(height = 60) '
                  'polygon([%s]); %s }\ntranslate([0, 0, -5]) cylinder(r = 20, h = 25); }' % (shape, fill))


# ---- d) one edge of a pyramid ----

RADIUS, HIGH = 20.0, 25.0


def corner_of(k, sides):
    a = 2 * pi * k / sides
    return np.array([RADIUS * cos(a), RADIUS * sin(a), 0.0])


def pyramid(sides):
    ground = [corner_of(k, sides) for k in range(sides)]
    sides_ = [[ground[k], ground[(k + 1) % sides], (0, 0, HIGH)] for k in range(sides)]
    return sewn([ground[::-1]] + sides_, 'pyramid')


def beside_edge(sides):
    """The first edge of the pyramid, from the ground to the tip, and the ways into its two faces."""
    foot, tip = corner_of(0, sides), np.array([0, 0, HIGH])
    along = unit(tip - foot)
    into = []
    for k in (1, -1):
        other = corner_of(k, sides) - foot
        into.append(unit(other - along * (other @ along)))
    return foot, along, into


def pyramid_edge(p):
    """The pyramid without what the prism of the section, long at both ends, holds of it."""
    foot, along, into = beside_edge(p.sides)
    return cut(pyramid(p.sides), tool(foot - along * 8, along, into, p.r, 60.0, bevelled(p)))


def halves(sides):
    """The half spaces of the pyramid as normals n and numbers c with n x <= c."""
    found = [(np.array([0, 0, -1.0]), 0.0)]
    tip = np.array([0, 0, HIGH])
    for k in range(sides):
        a, b = corner_of(k, sides), corner_of(k + 1, sides)
        n = unit(np.cross(b - a, tip - a))
        found.append((n, float(n @ a)))
    return found


def over_section(into, size, bevel, long):
    """The integral of `long(point)` over a section, the point given from the edge."""
    one, two, half, middle, reach = section_points(into, size, bevel)
    xs, ws = np.polynomial.legendre.leggauss(60)
    xs, ws = (xs + 1) / 2, ws / 2
    total = 0.0
    if bevel:       # a triangle
        for a, wa in zip(xs, ws):
            for b, wb in zip(xs, ws):
                q = one * reach * a * (1 - b) + two * reach * a * b
                total += wa * wb * a * long(q)
        return total * reach * reach * sin(2 * half)
    centre = middle * (size / sin(half))
    turn = pi / 2 - half
    for side in (one, two):
        start = unit(side * reach - centre)
        across = unit(-middle - start * float(-middle @ start))
        for s, ws_ in zip(xs, ws):
            a = turn * s
            way = start * cos(a) + across * sin(a)
            far = size / cos(a)
            for t, wt in zip(xs, ws):
                at = size + (far - size) * t
                total += ws_ * wt * turn * (far - size) * at * long(centre + way * at)
    return total


def pyramid_formula(p):
    foot, along, into = beside_edge(p.sides)
    planes = halves(p.sides)

    def long(q):
        start = foot + q
        low, high = -1e9, 1e9
        for n, c in planes:
            fall, room = float(n @ along), c - float(n @ start)
            if abs(fall) < 1e-12:
                continue
            if fall > 0:
                high = min(high, room / fall)
            else:
                low = max(low, room / fall)
        return max(0.0, high - low)
    whole = p.sides / 2 * RADIUS ** 2 * sin(2 * pi / p.sides) * HIGH / 3
    return {'volume': whole - over_section(into, p.r, bevelled(p), long), 'bodies': 1}


def pyramid_scad(p):
    sides, bevel = p['sides'], 'true' if p.get('bevel') else 'false'
    foot, along, into = beside_edge(sides)
    angle = math.degrees(acos(float(into[0] @ into[1])))
    points = [corner_of(k, sides) for k in range(sides)] + [np.array([0, 0, HIGH])]
    faces = [list(range(sides))] + [[(k + 1) % sides, k, sides] for k in range(sides)]
    listed = ', '.join('[%r, %r, %r]' % tuple(map(float, q)) for q in points)
    place = put(foot - along * 8, along, into, 'sec(%r, r, %s)' % (angle, bevel)) % '60'
    return SEC + 'difference() { polyhedron([%s], %s); %s }' % (listed, faces, place)


# ---- h) what has to be refused ----

def refused_post(p):
    if p.r <= 0:
        raise Refused('nothing settles the answer')
    return post_outer(p)


def refused_smooth(p):
    """The line where the flat side of a rounded plate passes into its corner."""
    body = step_plate()
    found = edges(body, lambda x, y, z: near(x, 10) and near(y, 12) and near(z, 5))
    fillet(body, p.r, found)
    raise Refused('nothing settles the answer')


# ---- i) edges of other angles ----

def wedge_outline(p):
    h = math.radians(p.angle / 2)
    if p.inner:
        x, y = 15 * sin(h), 15 * cos(h)
        wide = x + 3
        return [(0, 0), (x, y), (wide, y), (wide, -5), (-wide, -5), (-wide, y), (-x, y)]
    return [(0, 0), (15 * cos(h), -15 * sin(h)), (15 * cos(h), 15 * sin(h))]


def wedge_into(p):
    h = math.radians(p.angle / 2)
    if p.inner:
        return [(sin(h), cos(h), 0), (-sin(h), cos(h), 0)]
    return [(cos(h), -sin(h), 0), (cos(h), sin(h), 0)]


def wedge(p):
    body = extrude(polygon(wedge_outline(p)), 20)
    return change(body, p, edges(body, lambda x, y, z: near(x, 0) and near(y, 0) and near(z, 10)))


def wedge_formula(p):
    points = wedge_outline(p)
    area = abs(sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(points, points[1:] + points[:1]))) / 2
    change_ = taken(p.angle, p.r, bevelled(p))
    return {'volume': 20 * (area + change_ if p.inner else area - change_), 'bodies': 1}


def wedge_scad(p):
    bevel = 'true' if p.get('bevel') else 'false'
    given = type('P', (), p)
    shape = ', '.join('[%r, %r]' % q for q in wedge_outline(given))
    body = 'raised([%s], 20);' % shape
    place = put((0, 0, 0), (0, 0, 1), wedge_into(given), 'sec(angle, r, %s)' % bevel)
    longer, place = place % '22', place % '20'
    if p['inner']:
        return SEC + body + ' ' + place
    return SEC + 'difference() { %s translate([0, 0, -1]) %s }' % (body, longer)


def angled(name, why, angle, inner, r, **more):
    given = dict(angle=angle, inner=inner, r=r, **more)
    return Case(name, why, given, occt=wedge, scad=lambda: wedge_scad(given), formula=wedge_formula,
                fn=FEW if angle >= 120 else (48, 96, 192))


def post(name, why, maker, scad, formula, **given):
    return plain(name, why, given, maker, scad, formula)


def peak(name, why, sides, r, fn=(48, 96, 192), **more):
    given = dict(sides=sides, r=r, **more)
    return Case(name, why, given, occt=pyramid_edge, scad=lambda: pyramid_scad(given), formula=pyramid_formula, fn=fn)


# Where a rounding takes very little, many facets change too little for the judge to see that the body is curved.
FEW = (8, 16, 32)


OUTER = (post_outer, post_outer_scad, post_outer_formula)
INNER = (post_inner, post_inner_scad, post_inner_formula)
WALL = (open_wall, open_wall_scad, open_wall_formula)

CASES = [
    # a)
    post('end_post_outer_r05', 'An outer edge of a bar that runs against a round post: the rounding ends on the '
         'round face.', *OUTER, r=0.5),
    post('end_post_outer_r2', 'The same with a radius of 2.', *OUTER, r=2),
    post('end_post_outer_r3', 'A radius of 3, more than half of the way to the middle of the post.', *OUTER, r=3),
    post('end_post_outer_turned', 'The same turned about an oblique axis.', *OUTER, r=2, angle=35, axis=[1, 2, 3]),
    post('end_post_outer_bevel', 'A bevel against the round post.', *OUTER, r=2, bevel=1),
    # b)
    post('end_post_inner_r04', 'The inner edge at the foot of a wall, from a post into the open.', *INNER, r=0.4),
    post('end_post_inner_r1', 'The same with a radius of 1.', *INNER, r=1),
    post('end_post_inner_r2', 'The same with a radius of 2: the ball reaches far round the post.', *INNER, r=2),
    post('end_post_inner_bevel', 'A bevel at the foot of the wall.', *INNER, r=2, bevel=1),
    # c)
    post('end_wall_open_r1', 'The inner edge of an angle whose ends are turned: both ends lie on one cylinder.',
         *WALL, r=1),
    post('end_wall_open_r2', 'The same with a radius of 2.', *WALL, r=2),
    post('end_wall_open_bevel', 'A bevel that ends on the cylinder.', *WALL, r=2, bevel=1),
    # d)
    peak('end_pyramid_r05', 'One edge of a square pyramid: at the tip four faces meet. OpenCascade cuts the prism '
         'of the section, which is what the rounding takes.', 4, 0.5, fn=FEW),
    peak('end_pyramid_r1', 'The same with a radius of 1.', 4, 1),
    peak('end_pyramid_six', 'One edge of a pyramid with six sides: six faces in the tip.', 6, 1, fn=FEW),
    peak('end_pyramid_bevel', 'A bevel of one edge of the square pyramid.', 4, 1, bevel=1),
    # h)
    Case('end_refused_radius', 'A radius larger than the room beside the post.', dict(r=10.5), occt=refused_post,
         refused=True),
    Case('end_refused_zero', 'A radius of 0.', dict(r=0), occt=refused_post, refused=True),
    Case('end_refused_smooth', 'An edge between two faces that go on smoothly into each other.', dict(r=1),
         occt=refused_smooth, refused=True),
]

CASES += [angled('end_angle_%s_%d' % ('inner' if inner else 'outer', angle),
                 'A prism with flat ends and an %s edge of %d degrees.' % ('inner' if inner else 'outer', angle),
                 angle, inner, (5 if inner else 3) if angle == 170 else 1)
          for inner in (0, 1) for angle in (20, 60, 90, 120, 170)]
CASES += [angled('end_angle_bevel_60', 'A bevel of an outer edge of 60 degrees.', 60, 0, 2, bevel=1),
          angled('end_angle_bevel_120', 'A bevel of an inner edge of 120 degrees.', 120, 1, 2, bevel=1)]
