# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The tangent chain switched off: only the named edges are rounded; where an edge goes on smoothly into one that is not
named, the rounding ends flat, in the plane square to the edge at the end of the named edge.

Every case has `turn` = [ax, ay, az, degrees] and `at` = [x, y, z]: the body as described here is turned about the axis
(ax, ay, az) through the origin, then moved by `at`. `r` is the radius; `named` lists the numbers of the named edges.
The edges are pieces of a flat path of lines and arcs, numbered from 0 counterclockwise seen from above (+z). The word
`kind` says which body:

plate: a plate 0 <= x <= a, 0 <= y <= b, 0 <= z <= h with its four upright corners rounded with `c`. The path is the
  outline of the top face z = h: 0 the line y = 0 (from x = c to a - c), 1 the arc at the corner (a, 0), 2 the line
  x = a, 3 the arc at (a, b), 4 the line y = b, 5 the arc at (0, b), 6 the line x = 0, 7 the arc at (0, 0).
track: a plate 0 <= z <= h in the form of a racetrack about the line from (0, 0) to (len, 0), radius `radius`. Its top
  outline: 0 the line y = -radius, 1 the half circle about (len, 0), 2 the line y = +radius, 3 the half circle about
  (0, 0). With `t` < 90 the side slopes inwards downwards: t (degrees) is the angle in the material between top and
  side; `radius` holds at the top.
pocket: the block 0 <= x <= a, 0 <= y <= b, 0 <= z <= h with a pocket of depth `depth` open to the top, whose floor is
  the rectangle x0 <= x <= x0 + pw, y0 <= y <= y0 + pd with its upright corners rounded with `c`. The path is the floor
  outline, numbered like that of the plate (0 the line y = y0). The edges are inner: material is added.

OpenCascade's BRepFilletAPI always follows the chain, so the body is built a second way: the curved triangle between the
two faces and the circle, extruded along a named line or turned along a named arc, is cut from the body (added in the
pocket). OpenSCAD: the same with polygons and polyhedra (the straight pieces reach 0.02 mm into a named neighbour).
Where the ball is larger than the arc of a plate (tight_arc), the triangle ends on the axis of the arc: so it is where the
whole chain is rounded, and the two flat ends stand upright in that axis.
Formulas: the area of the triangle times the length (for an arc: times the way of its centre of area).
"""
import math
from math import pi

from judge import Case
from occt import box, common, cut, cylinder, edges, fillet, join, near
import occt
from ops.roundings_rules_help import (Outline, plain, place, scad_place, scad_rings, scad_fn_rings, refuse,
                                      spandrel, solid_of)


# ---- the path ----

def rect_path(x0, y0, a, b, c):
    """Eight pieces: ('L', start, end) and ('A', centre, radius, first angle, turn), angles in degrees."""
    x1, y1 = x0 + a, y0 + b
    return [('L', (x0 + c, y0), (x1 - c, y0)), ('A', (x1 - c, y0 + c), c, -90, 90),
            ('L', (x1, y0 + c), (x1, y1 - c)), ('A', (x1 - c, y1 - c), c, 0, 90),
            ('L', (x1 - c, y1), (x0 + c, y1)), ('A', (x0 + c, y1 - c), c, 90, 90),
            ('L', (x0, y1 - c), (x0, y0 + c)), ('A', (x0 + c, y0 + c), c, 180, 90)]


def track_path(length, radius):
    return [('L', (0, -radius), (length, -radius)), ('A', (length, 0), radius, -90, 180),
            ('L', (length, radius), (0, radius)), ('A', (0, 0), radius, 90, 180)]


def path_of(p):
    if p.kind == 'plate':
        return rect_path(0, 0, p.a, p.b, p.c)
    if p.kind == 'track':
        return track_path(p.len, p.radius)
    return rect_path(p.x0, p.y0, p.pw, p.pd, p.c)


def flat_outline(path, more=0.0):
    """The path as an outline in (x, y), moved outwards by `more`."""
    def on(piece, turn):
        _k, c, rr, a0, d = piece
        a = math.radians(a0 + d * turn)
        return c[0] + (rr + more) * math.cos(a), c[1] + (rr + more) * math.sin(a)

    def line_point(piece, end):
        _k, p, q = piece
        dx, dy = q[0] - p[0], q[1] - p[1]
        size = math.hypot(dx, dy)
        at = (p, q)[end]
        return at[0] + more * dy / size, at[1] - more * dx / size
    out = Outline(line_point(path[0], 0))
    for piece in path:
        if piece[0] == 'L':
            out.line(line_point(piece, 1))
        else:
            out.arc(piece[1], on(piece, 1), True)
    return out


# ---- the curved triangle, in (u, z): u inwards from the side, towards the middle of the path ----

def is_tight(p):
    """Is the arc of the plate narrower than the ball?"""
    return p.kind == 'plate' and p.r > p.c


def tip(p):
    """There the triangle ends on the axis of such an arc."""
    return p.c, p.h - p.r + math.sqrt(p.r ** 2 - (p.r - p.c) ** 2)


def triangle_exact(p):
    """Between the two faces and the circle."""
    r = p.r
    if p.kind == 'pocket':
        z = p.h - p.depth
        return Outline((0, z)).line((r, z)).arc((r, z + r), (0, z + r), False)
    if is_tight(p):
        return Outline((0, p.h)).line((0, p.h - r)).arc((r, p.h - r), tip(p), False).line((p.c, p.h))
    t = math.radians(getattr(p, 't', 90))
    reach = r / math.tan(t / 2)
    side = (reach * math.cos(t), p.h - reach * math.sin(t))
    return Outline((0, p.h)).line(side).arc((reach, p.h - r), (reach, p.h), False)


def triangle_tool(p):
    """The same, reaching beyond the body where nothing changes by it (cut) or into it by 0.02 (join)."""
    r = p.r
    if p.kind == 'pocket':
        z = p.h - p.depth
        out = Outline((-0.02, z - 0.02)).line((r, z - 0.02)).line((r, z))
        return out.arc((r, z + r), (0, z + r), False).line((-0.02, z + r))
    if is_tight(p):
        out = Outline((-1, p.h - r)).line((0, p.h - r)).arc((r, p.h - r), tip(p), False)
        return out.line((p.c, p.h + 1)).line((-1, p.h + 1))
    t = math.radians(getattr(p, 't', 90))
    reach = r / math.tan(t / 2)
    side = (reach * math.cos(t), p.h - reach * math.sin(t))
    beyond = (side[0] - math.sin(t), side[1] - math.cos(t))
    out = Outline(beyond).line(side).arc((reach, p.h - r), (reach, p.h), False)
    return out.line((reach, p.h + 1)).line((-1 - reach, p.h + 1)).line((-1 - reach, beyond[1]))


def along_piece(p, outline, piece):
    """The triangle extruded along a line or turned along an arc, for OpenCascade."""
    if piece[0] == 'L':
        _k, a, b = piece
        dx, dy = b[0] - a[0], b[1] - a[1]
        size = math.hypot(dx, dy)
        n = (-dy / size, dx / size)
        face = outline.face(lambda u, z: (a[0] + n[0] * u, a[1] + n[1] * u, z))
        return occt.extrude(face, (dx, dy, 0))
    _k, c, rr, a0, d = piece
    e = (math.cos(math.radians(a0)), math.sin(math.radians(a0)))
    face = outline.face(lambda u, z: (c[0] + e[0] * (rr - u), c[1] + e[1] * (rr - u), z))
    return occt.revolve(face, d, (c[0], c[1], 0))


def scad_piece(p, number, named, path):
    piece = path[number]
    outline = triangle_tool(p)
    if piece[0] == 'L':
        _k, a, b = piece
        dx, dy = b[0] - a[0], b[1] - a[1]
        size = math.hypot(dx, dy)
        back = 0.02 if (number - 1) % len(path) in named else 0.0
        over = 0.02 if (number + 1) % len(path) in named else 0.0
        return ('translate([%r, %r, 0]) rotate([0, 0, %r]) translate([%r, 0, 0]) rotate([90, 0, 90]) '
                'linear_extrude(%r) %s' % (a[0], a[1], math.degrees(math.atan2(dy, dx)), -back, size + back + over,
                                           outline.polygon()))
    _k, c, rr, a0, d = piece
    if is_tight(p):          # it reaches the axis, where rings would have no width
        return ('translate([%r, %r, 0]) rotate([0, 0, %r]) rotate_extrude(angle = %r) translate([%r, 0]) mirror([1, 0]) %s'
                % (c[0], c[1], a0, d, rr, outline.polygon()))

    def rings(n):
        steps = int(round(n * d / 90))          # the same stations as the arcs of the body
        steps = 2 * n if d == 180 and p.kind == 'track' else steps
        section = outline.sample(n)
        out = []
        for i in range(steps + 1):
            a = math.radians(a0 + d * i / steps)
            out.append([(c[0] + (rr - u) * math.cos(a), c[1] + (rr - u) * math.sin(a), z) for u, z in section])
        return out, False
    return scad_fn_rings(rings)


# ---- the bodies ----

def body_of(p):
    if p.kind == 'plate':
        return occt.extrude(flat_outline(path_of(p)).face(lambda u, v: (u, v, 0)), p.h)
    if p.kind == 'pocket':
        floor = flat_outline(path_of(p)).face(lambda u, v: (u, v, p.h - p.depth))
        return cut(box((p.a, p.b, p.h)), occt.extrude(floor, p.depth + 1))
    R, L = p.radius, p.len
    low = R - p.h / math.tan(math.radians(p.t))
    if p.t == 90:
        return occt.extrude(flat_outline(path_of(p)).face(lambda u, v: (u, v, 0)), p.h)
    section = plain([(0, 0), (low, 0), (R, p.h), (0, p.h)])          # (distance from the middle line, z)
    front = occt.extrude(section.face(lambda q, z: (0, -q, z)), (L, 0, 0))
    back = occt.extrude(section.face(lambda q, z: (0, q, z)), (L, 0, 0))
    far = occt.revolve(section.face(lambda q, z: (L, -q, z)), 180, (L, 0, 0))
    near_end = occt.revolve(section.face(lambda q, z: (0, q, z)), 180)
    return join(front, back, far, near_end)


def scad_body(p):
    path = path_of(p)
    if p.kind == 'plate':
        return 'linear_extrude(h) %s' % flat_outline(path).polygon()
    if p.kind == 'pocket':
        return 'difference() { cube([a, b, h]); translate([0, 0, h - depth]) linear_extrude(depth + 1) %s }' % (
            flat_outline(path).polygon())

    def rings(n):
        out = []
        for z, rr in ((0, p.radius - p.h / math.tan(math.radians(p.t))), (p.h, p.radius)):
            ring = []
            for cx, a0 in ((p.len, -90), (0, 90)):
                for i in range(2 * n + 1):
                    a = math.radians(a0 + 180 * i / (2 * n))
                    ring.append((cx + rr * math.cos(a), rr * math.sin(a), z))
            out.append(ring)
        return out, False
    if p.t == 90:
        return 'linear_extrude(h) %s' % flat_outline(path).polygon()
    return scad_fn_rings(rings)


def shape(p):
    path, body = path_of(p), body_of(p)
    section = triangle_exact(p)
    for number in p.named:
        piece = along_piece(p, section, path[int(number)])
        body = join(body, piece) if p.kind == 'pocket' else cut(body, piece)
    return place(body, p)


def scad(p):
    path = path_of(p)
    tools = '\n'.join(scad_piece(p, int(i), [int(k) for k in p.named], path) for i in p.named)
    word = 'union' if p.kind == 'pocket' else 'difference'
    return '%s() {\n%s\n%s\n}' % (word, scad_body(p), tools)


# ---- formulas ----

def sharp_volume(p):
    if p.kind == 'plate':
        return (p.a * p.b - (4 - pi) * p.c ** 2) * p.h
    if p.kind == 'pocket':
        return p.a * p.b * p.h - (p.pw * p.pd - (4 - pi) * p.c ** 2) * p.depth
    low = p.radius - p.h / math.tan(math.radians(p.t))
    # Straight part with a trapezoid as section, and a truncated cone made of the two ends.
    return p.len * (p.radius + low) * p.h + pi * p.h * (p.radius ** 2 + p.radius * low + low ** 2) / 3


def volume(p):
    area, mu, _ = triangle_exact(p).moments()
    far = mu / area                                 # of the centre of area from the side
    total = 0
    for number in p.named:
        piece = path_of(p)[int(number)]
        if piece[0] == 'L':
            total += area * math.dist(piece[1], piece[2])
        else:
            total += area * math.radians(piece[4]) * (piece[2] - far)
    v = sharp_volume(p) + total * (1 if p.kind == 'pocket' else -1)
    faces = {'plate': 10, 'pocket': 15, 'track': 6}[p.kind]
    named, count = [int(i) for i in p.named], len(path_of(p))
    runs = sum((i - 1) % count not in named for i in named)
    return {'volume': v, 'bodies': 1, 'faces': faces + len(named) + 2 * runs}


def case(name, why, kind, named, turn=(0, 0, 1, 0), at=(0, 0, 0), **given):
    given = dict(kind=kind, named=named, **given, turn=list(turn), at=list(at))
    p = type('P', (), given)
    return Case(name, why, given, occt=shape, scad=scad_place(scad(p)), formula=volume)


PLATE = dict(a=40, b=30, c=8, h=10, r=3)
POCKET = dict(a=50, b=40, h=20, x0=9, y0=8, pw=32, pd=24, c=7, depth=12, r=4)


# ---- refused ----

def radius_zero(p):
    body = body_of(p)
    return fillet(body, p.r, edges(body, lambda x, y, z: near(y, 0) and near(z, p.h)))


def refused(name, why, occt, **given):
    return Case(name, why, dict(kind='plate', **given, turn=[0, 0, 1, 0], at=[0, 0, 0]), occt=occt, refused=True)


CASES = [
    case('one_line', 'One straight upper edge of a plate with rounded corners: it ends flat on both sides.', 'plate',
         [0], **PLATE),
    case('one_arc', 'One arc alone.', 'plate', [1], **PLATE),
    case('line_and_arc', 'A line and the arc after it: they pass into each other, the outer ends are flat.', 'plate',
         [0, 1], **PLATE),
    case('all_but_one', 'Seven of the eight edges: one straight gap.', 'plate', [0, 1, 2, 3, 4, 5, 6], **PLATE),
    case('two_apart', 'Two opposite arcs: two roundings that do not touch.', 'plate', [1, 5], **PLATE),
    case('turned', 'A line and an arc on a plate turned in space.', 'plate', [2, 3], turn=(2, 1, 3, 55), at=(10, -4, 7),
         a=36, b=28, c=9, h=12, r=4),
    case('track_line', 'A racetrack: one straight edge named.', 'track', [0], len=30, radius=12, h=9, t=90, r=3),
    case('track_arc', 'A racetrack: one half circle named.', 'track', [1], len=30, radius=12, h=9, t=90, r=3),
    case('wall60_line', 'A wall that meets the top at 60 degrees: one line.', 'track', [0], len=30, radius=16, h=10,
         t=60, r=2.5),
    case('wall60_arc', 'The same: one half circle, on a cone.', 'track', [1], len=30, radius=16, h=10, t=60, r=2.5),
    case('pocket_line', 'One straight floor edge of a pocket: material is added, with flat ends.', 'pocket', [0],
         **POCKET),
    case('pocket_arc', 'One arc of the floor of a pocket.', 'pocket', [1], **POCKET),
    case('pocket_line_arc', 'A line and an arc of the floor.', 'pocket', [2, 3], **POCKET),
    case('tight_arc', 'An arc narrower than the ball: the rounding reaches to the axis of the arc.', 'plate', [1],
         a=40, b=30, c=3, h=10, r=5),
    refused('radius_zero', 'A radius of 0.', radius_zero, a=40, b=30, c=8, h=10, r=0, named=[0]),
]
