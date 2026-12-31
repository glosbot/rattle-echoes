# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shell with round outer edges: around a sharp edge a skin goes as a part of a cylinder or ring, at a corner of a ball.

The parameters are those of walls_vanish.py, and `joins` is 'round'. Outside, the skin stays `outside` away from every
sharp convex edge and corner, inside it stays `inside` away from every concave one. Where a face is taken away, the walls
run on straight and end in its plane. OpenCascade's skin is its offset with round joins of the solid prolonged beyond the
openings; OpenSCAD takes the hull of points on the balls at the corners, which is the sum of a convex body and a ball,
or its round 2D offset.
"""
from math import acos, atan2, hypot, pi, sqrt

import numpy as np

from judge import Case
from occt import Refused, box, common, cone, cut, cylinder, done, edges, extrude, fillet, moved, near, polygon
from ops.walls_vanish import PYRAMID_SIDES, area, plane, prism, pyramid, room, sewn, volume
from OCP.BRepOffset import BRepOffset_Skin
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeOffsetShape
from OCP.GeomAbs import GeomAbs_Arc

LONGER = 6.0        # how far the faces are prolonged beyond an opening, more than any wall here
ELL = [[0, 0], [40, 0], [40, 12], [15, 12], [15, 30], [0, 30]]
TRIANGLE = [[0, 0], [40, 0], [10, 12]]


def offset(shape, by):
    """OpenCascade's skin at the distance `by` around a solid, round at edges and corners, as a solid."""
    maker = BRepOffsetAPI_MakeOffsetShape()
    try:
        maker.PerformByJoin(shape, float(by), 1e-7, BRepOffset_Skin, False, False, GeomAbs_Arc)
        maker.Build()
    except Exception as error:
        raise Refused('offset: %s' % error) from None
    if not maker.IsDone():
        raise Refused('offset: OpenCascade does not finish')
    return solid_of(maker.Shape())


def solid_of(shape):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid
    from OCP.BRepLib import BRepLib
    from OCP.TopAbs import TopAbs_SHELL, TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    if TopExp_Explorer(shape, TopAbs_SOLID).More():
        return shape
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(TopExp_Explorer(shape, TopAbs_SHELL).Current())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


# The solid, `more` millimetres longer beyond its opening. Every body here is open at its top, or at its bottom (the
# pyramids), and stands on z = 0.

def tall(p, more):
    if p.kind == 'box':
        x, y, z = p.size
        return box([x, y, z + more], (-x / 2, -y / 2, 0))
    if p.kind == 'prism':
        return prism(p.outline, p.h + more)
    if p.kind == 'cylinder':
        return cylinder(p.r, p.h + more)
    raise ValueError(p.kind)


def deeper(p, more):
    """A pyramid whose base lies `more` below, on the same faces."""
    apex = np.array(p.corners[4], float)
    k = (apex[2] + more) / apex[2]
    corners = [list(apex + k * (np.array(c, float) - apex)) for c in p.corners[:4]] + [list(apex)]
    return corners


def loops(corners, sides):
    return [[np.array(corners[i], float) for i in s] for s in sides]


def body(p):
    if p.kind == 'flat':
        return sewn(loops(p.corners, p.sides))
    if p.kind == 'cone':
        return cone(p.r, p.top, p.h)
    return tall(p, 0)


def height(p):
    return p.size[2] if p.kind == 'box' else p.h


def outer(p):
    if not p.outside:
        return body(p)
    if not p.open:
        return offset(body(p), p.outside)
    wide = box([400, 400, 200], (-200, -200, 0 if p.kind == 'flat' else -100))
    if p.kind == 'flat':
        return common(offset(sewn(loops(deeper(p, LONGER), p.sides)), p.outside), wide)
    return common(offset(tall(p, LONGER), p.outside), moved(wide, (0, 0, height(p) - 100)))


def hollow(p):
    """The room inside: sharp at convex edges, round at concave ones."""
    t, up = p.inside, len(p.open)
    if p.kind == 'box':
        x, y, z = p.size
        return box([x - 2 * t, y - 2 * t, z - 2 * t + (t + 1 if up else 0)], (t - x / 2, t - y / 2, t))
    if p.kind == 'prism':           # the L: its sharp room, then the concave edge rounded
        x, y = p.outline[3]
        sharp = [[t, t], [40 - t, t], [40 - t, y - t], [x - t, y - t], [x - t, 30 - t], [t, 30 - t]]
        low = moved(prism(sharp, p.h - 2 * t + (t + 1 if up else 0)), (0, 0, t))
        return fillet(low, t, edges(low, lambda a, b, c: near(a, x - t) and near(b, y - t)))
    raise ValueError(p.kind)


def arc(p):
    out = outer(p)
    if not p.inside:
        return cut(out, body(p))
    return cut(out, hollow(p))


# Formulas

def steiner(V, S, M, t):
    return V + S * t + M * t * t + 4 / 3 * pi * t ** 3


def convex(corners, sides):
    """Volume, area and the integral of the mean curvature of a flat convex body."""
    planes = [plane(corners, s) for s in sides]
    V = volume(loops(corners, sides))
    S = M = 0.0
    seen = {}
    for s, (n, _d) in zip(sides, planes):
        p = np.array([corners[i] for i in s], float)
        S += np.linalg.norm(sum(np.cross(a - p[0], b - p[0]) for a, b in zip(p[1:], p[2:]))) / 2
        for a, b in zip(s, s[1:] + s[:1]):
            key = frozenset((a, b))
            if key in seen:
                length = np.linalg.norm(np.subtract(corners[a], corners[b]))
                m = seen[key]
                M += length * atan2(np.linalg.norm(np.cross(m, n)), m @ n) / 2
            seen[key] = n
    return V, S, M


def prism_corners(outline, h):
    n = len(outline)
    corners = [[x, y, z] for z in (0, h) for x, y in outline]
    sides = [list(range(n))[::-1], [n + i for i in range(n)]]
    sides += [[i, (i + 1) % n, (i + 1) % n + n, i + n] for i in range(n)]
    return corners, sides


def closed_formula(p):
    """Steiner for a convex body without an opening, and the room inside is not there: the body is taken away."""
    if p.kind == 'box':
        a, b, c = p.size
        V, S, M = a * b * c, 2 * (a * b + b * c + c * a), pi * (a + b + c)
    elif p.kind == 'flat':
        V, S, M = convex(p.corners, p.sides)
    elif p.kind == 'prism':
        V, S, M = convex(*prism_corners(p.outline, p.h))
    elif p.kind == 'cylinder':
        V, S, M = pi * p.r ** 2 * p.h, 2 * pi * p.r * (p.h + p.r), pi * p.h + pi * pi * p.r
    else:
        r, top, h = p.r, p.top, p.h
        slant = hypot(r - top, h)
        V, S = pi * h / 3 * (r * r + r * top + top * top), pi * (r * r + top * top + (r + top) * slant)
        # The lateral face bends with pi h in all; the rims turn by the angles between the normals.
        turn = (r - top) / slant
        M = pi * h + pi * (r * acos(-turn) + top * acos(turn))
    out = {'volume': steiner(V, S, M, p.outside) - V, 'bodies': 1, 'cavities': 1}
    return out


def box_open_formula(p):
    """The outer body: a rounded rectangle up to the opening, and below it half a rounded edge around the bottom."""
    (a, b, c), t, i = p.size, p.outside, p.inside
    out = (a * b + 2 * (a + b) * t + pi * t * t) * c + a * b * t + 2 * (a + b) * pi * t * t / 4 + pi * 2 * t ** 3 / 3
    inner = (a - 2 * i) * (b - 2 * i) * (c - i) if i else a * b * c
    return {'volume': out - inner, 'bodies': 1, 'cavities': 0}


def can_open_formula(p):
    r, h, t = p.r, p.h, p.outside
    out = pi * (r + t) ** 2 * h + pi * (r * r * t + r * pi * t * t / 2 + 2 * t ** 3 / 3)
    return {'volume': out - pi * r * r * h, 'bodies': 1, 'cavities': 0, 'faces': 6}


# OpenSCAD

# The sum of a convex flat body with a ball is the hull of the points `corner + outside * u`, for the directions u between
# the normals of the faces at that corner. The same directions are taken at both ends of an edge, so the round parts
# between flat faces are prisms, and finer steps only add points: the error falls evenly with their number.
SUM = '''function unit(v) = v / norm(v);
function add(u, i = 0) = i == len(u) - 1 ? u[i] : u[i] + add(u, i + 1);
function normal(c, s) = unit(add([for (i = [1 : len(s) - 2]) cross(c[s[i]] - c[s[0]], c[s[i + 1]] - c[s[0]])]));
module sum(c, sides) { m = $fn / 4;
  p = [for (k = [0 : len(c) - 1])
         let(n = [for (s = sides) if (len([for (i = s) if (i == k) 1]) > 0) normal(c, s)], mid = unit(add(n)))
         for (a = [0 : len(n) - 2], b = [a + 1 : len(n) - 1], i = [0 : m], j = [0 : m - i])
           c[k] + outside * unit(mid * (1 - (i + j) / m) + n[a] * (i / m) + n[b] * (j / m))];
  // The farthest points along the axes, for the box; every point at this distance from a corner lies in the sum.
  e = [for (q = c, u = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]) q + outside * u];
  r = concat(p, e);
  hull() polyhedron(r, [for (i = [0 : len(r) - 3]) [i, i + 1, i + 2]]); }
module body(c, s) polyhedron(c, [for (f = s) [for (i = [len(f) - 1 : -1 : 0]) f[i]]]);
function ring(o, z) = [for (q = o) [q[0], q[1], z]];
function prism_corners(o, h) = concat(ring(o, 0), ring(o, h));
function prism_sides(n) = concat([[for (i = [n - 1 : -1 : 0]) i], [for (i = [0 : n - 1]) n + i]],
  [for (i = [0 : n - 1]) [i, (i + 1) % n, (i + 1) % n + n, i + n]]);
'''
BLOCK = SUM + '''o = [[-size[0] / 2, -size[1] / 2], [size[0] / 2, -size[1] / 2], [size[0] / 2, size[1] / 2],
  [-size[0] / 2, size[1] / 2]];
module block(h) body(prism_corners(o, h), prism_sides(4));
'''
BLOCK_CLOSED = BLOCK + 'difference() { sum(prism_corners(o, size[2]), prism_sides(4)); block(size[2]); }'
# The sum of the longer body, cut at the opening; inside the sharp room.
BLOCK_OPEN = BLOCK + '''difference() { intersection() { sum(prism_corners(o, size[2] + 6), prism_sides(4));
  translate([-200, -200, -100]) cube([400, 400, 100 + size[2]]); }
  if (inside > 0) translate([inside - size[0] / 2, inside - size[1] / 2, inside])
    cube([size[0] - 2 * inside, size[1] - 2 * inside, size[2]]);
  else block(size[2] + 1); }'''
FLAT_CLOSED = SUM + 'difference() { sum(corners, sides); body(corners, sides); }'
FLAT_OPEN = SUM + '''k = (corners[4][2] + 6) / corners[4][2];
low = [for (i = [0 : 4]) i < 4 ? corners[4] + k * (corners[i] - corners[4]) : corners[4]];
difference() { intersection() { sum(low, sides); translate([-200, -200, 0]) cube([400, 400, 200]); }
  body(corners, sides); }'''
CAN = '''module half(h, t) rotate_extrude() intersection() { offset(r = t) square([r, h]);
  translate([0, -50]) square([100, 200]); }
'''
CAN_CLOSED = CAN + 'difference() { half(h, outside); cylinder(r = r, h = h); }'
CAN_OPEN = CAN + '''difference() { intersection() { half(h + 6, outside); translate([-50, -50, -50]) cube([100, 100, h + 50]); }
  cylinder(r = r, h = h + 1); }'''
CONE_CLOSED = '''difference() { rotate_extrude() intersection() { offset(r = outside) polygon([[0, 0], [r, 0], [top, h],
  [0, h]]); translate([0, -50]) square([100, 200]); }
  cylinder(r1 = r, r2 = top, h = h); }'''
PRISM_CLOSED = SUM + '''difference() { sum(prism_corners(outline, h), prism_sides(len(outline)));
  linear_extrude(h) polygon(outline); }'''
# The L is two blocks: the sum with a ball of their union is the union of the two sums.
ELL_SUM = SUM + '''module both(h) union() {
  sum(prism_corners([outline[0], outline[1], outline[2], [outline[0][0], outline[2][1]]], h), prism_sides(4));
  sum(prism_corners([outline[0], [outline[3][0], outline[0][1]], outline[4], outline[5]], h), prism_sides(4)); }
'''
ELL_CLOSED = ELL_SUM + 'difference() { both(h); linear_extrude(h) polygon(outline); }'
ELL_OPEN = ELL_SUM + '''difference() { intersection() { both(h + 6); translate([-50, -50, -50]) cube([200, 200, h + 50]); }
  linear_extrude(h + 1) polygon(outline); }'''
ELL_ROOM = '''difference() { linear_extrude(h) polygon(outline);
  translate([0, 0, inside]) linear_extrude(h) offset(r = -inside) polygon(outline); }'''

BLOCK_SIZE = [40, 30, 20]


def case(name, why, scad, formula=None, **given):
    """`joins` says how the skin goes round the edges; `corners` are the points of a flat body, as in walls_vanish.py."""
    fn = (96, 192, 384) if name == 'triangle_closed' else (64, 128, 256) if 'module sum' in scad else (48, 96, 192)
    return Case(name, why, dict(given, joins='round'), occt=arc, scad=scad, formula=formula, fn=fn)


PYR20 = pyramid(20, 20, 15)
PYR40 = pyramid(40, 24, 15)

CASES = [
    case('block_closed', 'A block with round outer edges and a closed room: eight balls, twelve cylinders.',
               BLOCK_CLOSED, closed_formula, kind='box', size=BLOCK_SIZE, inside=0, outside=2, open=[]),
    case('block_open', 'A block open at the top: the edges at the opening stay sharp.', BLOCK_OPEN,
               box_open_formula, kind='box', size=BLOCK_SIZE, inside=0, outside=2, open=[[0, 0, 20]]),
    case('block_both', 'Walls inwards and outwards: round outside, sharp inside.', BLOCK_OPEN, box_open_formula,
               kind='box', size=BLOCK_SIZE, inside=1, outside=1.5, open=[[0, 0, 20]]),
    case('cylinder_closed', 'A cylinder: rings around both rims.', CAN_CLOSED, closed_formula, kind='cylinder',
               r=10, h=20, inside=0, outside=2, open=[]),
    case('cylinder_open', 'A cylinder open at the top: a ring below, the wall ends flat.', CAN_OPEN,
               can_open_formula, kind='cylinder', r=10, h=20, inside=0, outside=2, open=[[0, 0, 20]]),
    case('cone_closed', 'A cone frustum: rings at rims that are not square.', CONE_CLOSED, closed_formula,
               kind='cone', r=12, top=5, h=20, inside=0, outside=1.5, open=[]),
    case('triangle_closed', 'A prism with a sharp edge: a wide turn around it.', PRISM_CLOSED, closed_formula,
               kind='prism', outline=TRIANGLE, h=20, inside=0, outside=2, open=[]),
    case('ell_closed', 'An L: round outside, the concave edge stays sharp.', ELL_CLOSED, kind='prism',
               outline=ELL, h=20, inside=0, outside=2, open=[]),
    case('ell_open', 'The L open at the top.', ELL_OPEN, kind='prism', outline=ELL, h=20, inside=0, outside=2,
               open=[[5, 5, 20]]),
    case('ell_inside', 'Walls inwards: the inner skin goes round the concave edge.', ELL_ROOM, kind='prism',
               outline=ELL, h=20, inside=2, outside=0, open=[[5, 5, 20]]),
    case('pyramid_square_closed', 'A square pyramid: a piece of a ball at its tip of four faces.', FLAT_CLOSED, closed_formula, kind='flat', corners=PYR20,
         sides=PYRAMID_SIDES, inside=0, outside=2, open=[]),
    case('pyramid_square_open', 'A square pyramid open at the bottom: its walls run on to the plane of the base.', FLAT_OPEN, kind='flat',
         corners=PYR20, sides=PYRAMID_SIDES, inside=0, outside=2, open=[[0, 0, 0]]),
    case('pyramid_wide_closed', 'A pyramid over a rectangle: the tip stays one piece of a ball.', FLAT_CLOSED, closed_formula, kind='flat', corners=PYR40,
         sides=PYRAMID_SIDES, inside=0, outside=2, open=[]),
    case('pyramid_wide_open', 'A pyramid over a rectangle open at the bottom: its walls run on to the plane of the base.', FLAT_OPEN, kind='flat',
         corners=PYR40, sides=PYRAMID_SIDES, inside=0, outside=2, open=[[0, 0, 0]]),
]
