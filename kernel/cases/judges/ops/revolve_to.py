# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Revolve up to something: a plane, a round face, a point or a body.

A limit is a row of numbers, in millimetres:

    [1, x, y, z, a, b, c]                       a plane through a point, with a normal (into what is cut away)
    [2, x, y, z, a, b, c, radius, length]       a cylinder from a point along a direction
    [3, x, y, z, radius]                        a ball
    [4, x, y, z, a, b, c, r1, r2, length]       a cone from a point along a direction, with the radii of both ends
    [5, x, y, z, a, b, c, major, minor]         a ring around a direction
    [6, x, y, z, a, b, c]                       a box from its lowest corner, with its sizes
    [7, x, y, z]                                a point

`turn` says how far the judges turn, in degrees: until the whole outline has entered the limit and before any of it
comes out. We are not told this. With `sides`, our kernel gets the open line `path` and makes the wall itself; the
judges get the finished wall as `outline`. The judges cut the limit away; the ways to find it are ours alone.
"""
import os
import sys
from math import cos, radians, sin

import numpy as np

sys.path.append(os.path.dirname(__file__))

from judge import Case  # noqa: E402
from occt import MISSING, Refused, common, cut, join, revolve  # noqa: E402
from revolve_outline import (ARC, LINE, SCAD_POINTS, SCAD_QUARTERS, SPLINE, area, at_start, path, polygon,  # noqa: E402
                             samples, wire)

if not MISSING:
    from OCP.BRepGProp import BRepGProp
    from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder,
                                 BRepPrimAPI_MakeSphere, BRepPrimAPI_MakeTorus)
    from OCP.GProp import GProp_GProps
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

PLANE, CYLINDER, BALL, CONE, RING, BOX, POINT, ANGLE = range(1, 9)


def tool(row):
    """What the judges cut away; nothing for a point and an angle, which `turn` already says."""
    kind, at = row[0], [float(x) for x in row[1:]]
    if kind in (POINT, ANGLE):
        return None
    start = gp_Pnt(*at[:3])
    if kind == BOX:
        return BRepPrimAPI_MakeBox(start, *at[3:]).Shape()
    if kind == BALL:
        # Its seam lies on the side away from the axis, where it divides no edge.
        axes = gp_Ax2(start, gp_Dir(0, 1, 0), gp_Dir(at[0], 0, at[2]))
        return BRepPrimAPI_MakeSphere(axes, at[3]).Shape()
    axes = gp_Ax2(start, gp_Dir(*at[3:6]))
    if kind == PLANE:
        # A cylinder so wide and high that it stands for the half space.
        return BRepPrimAPI_MakeCylinder(axes, 2000.0, 2000.0).Shape()
    maker = {CYLINDER: BRepPrimAPI_MakeCylinder, CONE: BRepPrimAPI_MakeCone, RING: BRepPrimAPI_MakeTorus}[kind]
    return maker(axes, *at[6:]).Shape()


def size(shape):
    found = GProp_GProps()
    BRepGProp.SurfaceProperties_s(shape, found)
    return found.Mass()


def apart(p):
    """Each limit counts only on its own side of the outline. Faces that go on over it are one."""
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    low, high = p.turn
    face = area(p.outline)
    whole = join(cut(revolve(face, high, axis=(0, 1, 0)), tool(p.end)),
                 cut(revolve(face, low, axis=(0, 1, 0)), tool(p.start)))
    one = ShapeUpgrade_UnifySameDomain(whole, True, True, False)
    one.Build()
    return at_start(p, one.Shape(), 0)


def skin_to(p):
    """The faces of an outline that need not be closed."""
    low, high = p.turn
    whole = at_start(p, revolve(wire(p.outline), high - low, axis=(0, 1, 0)), low)
    for limit in (tool(p.start), tool(p.end)):
        whole = cut(whole, limit) if limit is not None else whole
    return whole


def turned_to(p):
    low, high = p.turn
    whole = at_start(p, revolve(area(p.outline), high - low, axis=(0, 1, 0)), low)
    for row, angle in ((p.start, low), (p.end, high)):
        limit = tool(row)
        if limit is None:
            continue
        if not p.between or row is p.end:
            end = at_start(p, area(p.outline), angle)
            if size(common(end, limit)) < size(end) * (1 - 1e-9):
                raise Refused('the end of the turn does not lie inside of the limit')
        whole = cut(whole, limit)
    return whole


SCAD = SCAD_POINTS + SCAD_QUARTERS + """
module along(d) { rotate([0, 0, atan2(d[1], d[0])]) rotate([0, acos(d[2] / norm(d)), 0]) children(); }
module limit(p) {
    d = [p[4], p[5], p[6]];
    if (p[0] < 7) translate([p[1], p[2], p[3]]) {
        if (p[0] == 1) along(d) translate([-60, -60, 0]) cube(120);
        if (p[0] == 2) along(d) cylinder(r = p[7], h = p[8]);
        if (p[0] == 3) rotate_extrude() intersection() { circle(p[4]); translate([0, -2 * p[4]]) square(4 * p[4]); }
        if (p[0] == 4) along(d) cylinder(r1 = p[7], r2 = p[8], h = p[9]);
        if (p[0] == 5) along(d) rotate_extrude() translate([p[7], 0]) circle(p[8]);
        if (p[0] == 6) cube(d);
    }
}
difference() {
    rotate([-90, 0, 0]) scale(1 / 256) quarters(turn[0], turn[1]) polygon(256 * points(outline));
    limit(start);
    limit(end);
}
"""


def inside(row, p):
    """Above 0 inside of what is cut away, for many points at once."""
    kind, at = row[0], np.array(row[1:], dtype=float)
    q = p - at[:3]
    if kind == BALL:
        return at[3] - np.linalg.norm(q, axis=-1)
    if kind == BOX:
        return np.minimum(q, at[3:] - q).min(axis=-1)
    d = at[3:6] / np.linalg.norm(at[3:6])
    along = q @ d
    if kind == PLANE:
        return along
    beside = np.linalg.norm(q - along[..., None] * d, axis=-1)
    if kind == RING:
        return at[7] - np.hypot(beside - at[6], along)
    radius = at[6] if kind == CYLINDER else at[6] + (at[7] - at[6]) * along / at[8]
    return radius - beside


def reached(row, a, b, place, shape):
    """Between a, outside of the limit, and b, inside of it, by halving."""
    a, b = np.full(shape, a), np.full(shape, b)
    if row[0] in (POINT, ANGLE):
        return b
    assert (inside(row, place(a)) < 0).all() and (inside(row, place(b)) > 0).all()
    for _ in range(60):
        m = (a + b) / 2
        into = inside(row, place(m)) > 0
        a, b = np.where(into, a, m), np.where(into, m, b)
    return a


def by_skin(p):
    """The area: the way of every point of the outline times the length around it."""
    all_ = [(q, np.hypot(*d)) for piece in p.outline for q, d in samples(piece)]
    r, h, w = (np.array(x) for x in zip(*((q[0], q[1], size_) for q, size_ in all_)))

    def place(a):
        return np.stack([r * np.cos(a), h + 0 * a, -r * np.sin(a)], axis=-1)
    low, high = (radians(t) for t in p.turn)
    way = reached(p.end, 0.0, high, place, r.shape) - reached(p.start, 0.0, low, place, r.shape)
    return {'area': (w * r * way).sum()}


def by_way(p):
    """Volume and centre: Gauss' rule over the outline, a rectangle or a circle, of the way from limit to limit, found
    by halving. Nothing of either judge is in it."""
    nodes, weights = np.polynomial.legendre.leggauss(60)
    s, w = (nodes + 1) / 2, weights / 2
    if p.outline[0][0] == ARC:
        _, x, y, size, *_ = p.outline[0]
        t = np.arange(120) * 2 * np.pi / 120
        r, h = x + size * np.outer(s, np.cos(t)), y + size * np.outer(s, np.sin(t))
        dA = np.outer(w * s * size ** 2, np.full(120, 2 * np.pi / 120))
    else:
        corners = np.array([row[1:3] for row in p.outline], dtype=float)
        (x0, y0), (x1, y1) = corners.min(axis=0), corners.max(axis=0)
        r, h = np.meshgrid(x0 + (x1 - x0) * s, y0 + (y1 - y0) * s, indexing='ij')
        dA = np.outer(w, w) * (x1 - x0) * (y1 - y0)

    def place(a):
        return np.stack([r * np.cos(a), h, -r * np.sin(a)], axis=-1)

    low, high = (radians(t) for t in p.turn)
    if p.between:
        begin, end = reached(p.start, high, low, place, r.shape), reached(p.end, low, high, place, r.shape)
    else:
        begin, end = reached(p.start, 0.0, low, place, r.shape), reached(p.end, 0.0, high, place, r.shape)
    volume = (dA * r * (end - begin)).sum()
    return {'volume': volume, 'bodies': 1,
            'centre': [(dA * r * r * (np.sin(end) - np.sin(begin))).sum() / volume,
                       (dA * r * h * (end - begin)).sum() / volume,
                       (dA * r * r * (np.cos(end) - np.cos(begin))).sum() / volume]}


BLOCK = polygon((5, -2), (9, -2), (9, 2), (5, 2))
DISC = [[ARC, 7, 0, 2, 0, 360]]
HERE = [ANGLE, 0]


def given(end, turn, outline=BLOCK, start=HERE, between=0, face=1):
    turn = turn if isinstance(turn, list) else [0, turn]
    return dict(outline=outline, start=start, end=end, turn=turn, between=between, face=face)


def case(name, why, params, **more):
    return Case(name, why, params, **{**dict(occt=turned_to, scad=SCAD, formula=by_way, fn=(144, 288, 576)), **more})


def sheet(name, why, params):
    return case(name, why, dict(params, sheet=1), occt=skin_to, scad=None, no_scad='it makes only solids',
                formula=by_skin)


def wall(name, why, path_, sides, outline, end, turn, start=HERE, between=0, **more):
    params = given(end, turn, outline=outline, start=start, between=between, face=0)
    return case(name, why, dict(params, path=path_, sides=sides), **more)


CASES = [
    case('crooked_plane', 'An endless plane that leans to all sides: every point turns by another angle.',
         given([PLANE, -4, 0, -6, -0.8, 0.3, 0.7], 175)),
    case('plane_through_the_axis', 'A plane that holds the axis is reached by all points at once: flat ends.',
         given([PLANE, 0, 0, 0, -1, 0, 0], 135)),
    case('point', 'The half plane through a point.', given([POINT, -5, 3, -5], 135)),
    case('cylinder', 'The round side of a pin beside the axis: a hollow end.',
         given([CYLINDER, 0, -10, -7, 0, 1, 0, 5, 20], 90), fn=(360, 720, 1440)),
    case('slanted_cylinder', 'A pin that leans: the end is bent in both directions.',
         given([CYLINDER, -5, -20, -9, 0.1, 1, 0.15, 5, 40], 115)),
    case('ball', 'The skin of a ball.', given([BALL, 0, 0.5, -7, 6], 90)),
    case('cone', 'The side of a cone.', given([CONE, -2, -10, -7, 0, 1, 0, 8, 4, 20], 105)),
    case('ring', 'The tube of a ring.', given([RING, 0, 0, -19, 0, 1, 0, 12, 5], 90), scad=None,
         no_scad='with 288 facets it is off by 0.00001, and more do not fit into the memory'),
    case('box', 'A body, of which one face is met.', given([BOX, -14, -6, -13, 13, 12, 12.5], 140, face=0)),
    case('two_faces', 'A body whose edge runs through the end: two faces are met.',
         given([BOX, -14, -6, -14, 19, 12, 8], 90, face=0, outline=polygon((7, -2), (9, -2), (9, 2), (7, 2)))),
    case('disc_to_ball', 'A round outline and a round end: two curved faces and a flat one.',
         given([BALL, 0, 0.5, -7, 6], 90, outline=DISC), fn=(72, 144, 288)),
    case('spline_to_plane', 'An outline with a spline: a turned spline surface is cut by a crooked plane.',
         given([PLANE, -4, 0, -6, -0.8, 0.3, 0.7], 175,
               outline=[[LINE, 5, -3, 9, -3], [SPLINE, 3, 9, -3, 12, -1, 6, 1, 9, 3], [LINE, 9, 3, 5, 3],
                        [LINE, 5, 3, 5, -3]]), formula=None),
    case('two_limits', 'Backwards to a ball and forwards to a crooked plane.',
         given([PLANE, -4, 0, 0, -1, 0.3, 0.2], [-90, 175], start=[BALL, 0, 0.5, 7, 6]), fn=(72, 144, 288)),
    case('limit_behind', 'Backwards to a pin, and forwards by an angle.',
         given([ANGLE, 40], [-90, 40], start=[CYLINDER, 0, -10, 7, 0, 1, 0, 5, 20])),
    case('from_until', 'From one limit to the next one: the outline itself lies outside of the body.',
         given([CYLINDER, -7, -10, 0, 0, 1, 0, 5, 20], [0, 180], start=[PLANE, 3, 0, -6, 0.9, 0.2, 0.3], between=1)),
    case('in_the_way', 'The plane in front also cuts the way back to the ball: there it does not count.',
         given([PLANE, -4, 0, -6, -0.8, 0.3, 0.7], [-90, 175], start=[BALL, 0, 0.5, 7, 6]), occt=apart, scad=None,
         no_scad='the case is for the choice of the side, and the ball costs it many minutes'),
    sheet('open_to_ball', 'Two lines and an arc between them, up to a ball: a surface without ends.',
          given([BALL, 0, 0.5, -7, 6], 90, outline=[[LINE, 5, -2, 7, -2], [ARC, 7, 0, 2, -90, 90], [LINE, 7, 2, 6, 2]])),
    sheet('open_to_plane', 'A bent line that runs the other way round, from a pin to a crooked plane.',
          given([PLANE, -4, 0, 0, -1, 0.3, 0.2], [-90, 175], outline=path((9, 2), (6, 1), (8, -2)),
                start=[CYLINDER, 0, -10, 7, 0, 1, 0, 5, 20])),
    sheet('tube_to_box', 'A closed outline without ends, up to a body.',
          given([BOX, -14, -6, -13, 13, 12, 12.5], 140, face=0)),
    sheet('spline_sheet', 'An open spline up to a crooked plane.',
          given([PLANE, -4, 0, -6, -0.8, 0.3, 0.7], 175, outline=[[SPLINE, 3, 9, -3, 12, -1, 6, 1, 9, 3]])),
    case('tiny_to_huge', 'An outline of 0.1 mm up to a ball of 81 mm.',
         given([BALL, 0, 0, -87, 81], 90, outline=polygon((6.95, -0.05), (7.05, -0.05), (7.05, 0.05), (6.95, 0.05))),
         scad=None,
         no_scad='the facets of a ball of 81 mm are too rough for a body of 0.1 mm'),
    case('far_out', 'An outline 300 mm away from the axis, up to a pin.',
         given([CYLINDER, 0, -10, -300, 0, 1, 0, 5, 20], 90, outline=polygon((298, -2), (302, -2), (302, 2), (298, 2))), scad=None,
         no_scad='it writes six digits, here a thousandth of a millimetre'),
    case('too_small', 'A ball that does not cover the outline: a part of it passes by.',
         given([BALL, 0, 0.5, -7, 1.5], 90), refused=True, scad=None, formula=None),
    case('beside', 'A plane square to the axis is never met.',
         given([PLANE, 0, 5, 0, 0, 1, 0], 180), refused=True, scad=None, formula=None),
    case('through_the_outline', 'The limit already runs through the outline.',
         given([PLANE, 7, 0, 0, 1, 0, -0.2], 90), refused=True, scad=None, formula=None),
    wall('wall_to_ball', 'A thin wall along an upright line, up to a ball.', path((7, -2), (7, 2)), [0.5, 0.3],
         polygon((6.5, -2), (7.3, -2), (7.3, 2), (6.5, 2)), [BALL, 0, 0.5, -7, 6], 90),
    wall('wall_with_a_corner', 'Two lines with a sharp corner between them, up to a crooked plane.',
         path((5, -2), (9, -2), (9, 2)), [0, 1], polygon((5, -3), (10, -3), (10, 2), (9, 2), (9, -2), (5, -2)),
         [PLANE, -4, 0, 0, -1, 0.3, 0.2], 190, formula=None),
    wall('wall_along_an_arc', 'Half a circle, up to a box.', [[ARC, 7, 0, 2, -90, 90]], [0, 0.5],
         [[ARC, 7, 0, 2.5, -90, 90], [LINE, 7, 2.5, 7, 2], [ARC, 7, 0, 2, 90, -90], [LINE, 7, -2, 7, -2.5]],
         [BOX, -14, -6, -13, 13, 12, 12.5], 140, formula=None),
    wall('wall_to_both_sides', 'Backwards to a ball and forwards to a crooked plane.', path((5, 0), (9, 0)), [0.4, 0.4],
         polygon((5, -0.4), (9, -0.4), (9, 0.4), (5, 0.4)), [PLANE, -4, 0, 0, -1, 0.3, 0.2], [-90, 175],
         start=[BALL, 0, 0.5, 7, 6], fn=(72, 144, 288)),
    wall('wall_that_misses', 'The line meets the ball, a part of the wall passes above it.', path((5, 1), (9, 1)), [6, 0],
         polygon((5, 1), (9, 1), (9, 7), (5, 7)), [BALL, 0, 0.5, -7, 6], 90, refused=True, scad=None, formula=None),
]
