# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Corners of bevels: three or more bevels that meet, with a flat tip, a mitre or a soft patch.

The body with its bevels is the body cut by the plane of each bevel (mitre), by the plane through the places at which two
of them meet as well (tip), or less the patch region (soft). An inner corner is the same for the air in it. OpenCascade
gets exact planes and an exact Bezier patch; OpenSCAD gets the hull of the corners of the result, and facets of the
patch. OpenCascade's own MakeChamfer is not the judge: its corner is the same as ours for three equal bevels, but where
the sizes differ or more than three meet it has another shape (the `why` of those cases says by how much).
"""
import itertools
import math
from math import cos, pi, sin

import numpy as np

from judge import Case
from occt import box, common, cut, join

try:
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
except ImportError:
    pass

from ops.bevels_solid_help import (BIG, V, Bevelled, Poly, block_planes, hull_planes, occ_bevelled, occ_half_space,
                                   scad_hull, sizes, solve, unit, vector)


# ---- the bodies ----

def block_edges(size, which, sizes):
    """Edges of the block [0, size], given by the axis and the corner at which they lie; `sizes` per edge."""
    high = V(size, float)
    found = []
    for (axis, at), (d1, d2, first) in zip(which, sizes):
        a = V(at, float) * high
        b = a.copy()
        a[axis], b[axis] = 0, high[axis]
        found.append((a, b, first, d1, d2))
    return found


# the three edges at the corner (X, Y, Z), then the other nine
CORNER = [(0, (0, 1, 1)), (1, (1, 0, 1)), (2, (1, 1, 0))]
EVERY = [(axis, tuple(0 if k == axis else (i if k == (axis + 1) % 3 else j) for k in range(3)))
         for axis in range(3) for i in (0, 1) for j in (0, 1)]
# the normal of the face on which the first of two distances lies, per edge of CORNER
FIRST = [(0, 0, 1), (1, 0, 0), (0, 1, 0)]


def same(d, normals=FIRST):
    return [(d, d, n) for n in normals]


def block_case(p, edges, corner):
    planes = block_planes((0, 0, 0), p.size)
    return Bevelled(planes, edges, corner)


def rhombus_planes(p):
    (L, W, H), turn = p.size, math.radians(p.turn)
    slant = V([cos(turn), sin(turn), 0])
    base = [V([0, 0, 0]), V([L, 0, 0]), V([L, 0, 0]) + slant * W, slant * W]
    return hull_planes(base + [b + V([0, 0, H]) for b in base])


def pyramid_points(p):
    top = V([0, 0, p.height])
    base = [V([p.radius * cos(2 * pi * i / p.sides), p.radius * sin(2 * pi * i / p.sides), 0])
            for i in range(int(p.sides))]
    return top, base


def room_air(p):
    """The air in the corner that is cut out of the block: a block whose faces lie inside the walls of it."""
    low = V(p.size, float) - V(p.room, float)
    return block_planes(low, V(p.size, float) + 1.0)


def rows_edges(p, planes):
    """The edges of a case from its rows: middle, two sizes, normal of the face with the first size."""
    body = Poly(planes)
    found = []
    vertices = body.vertices()
    edges = [(a, b) for a, b in itertools.combinations(vertices, 2) if len([k for k in body.on(a) if k in body.on(b)]) == 2]
    for row in p.edges:
        middle, d1, d2, first = V(row[:3], float), row[3], row[4], row[5:8]
        a, b = next((a, b) for a, b in edges if np.linalg.norm((a + b) / 2 - middle) < 1e-6)
        found.append((a, b, first, d1, d2))
    return found


def rows_of(edges, shift=None):
    """The rows of a case from edges (a, b, first_normal, d1, d2)."""
    return [[float(round(x, 12)) for x in (a + b) / 2] + [float(d1), float(d2)] + [float(x) for x in n]
            for a, b, n, d1, d2 in edges]


def planes_of(p):
    if p.shape == 'block':
        return block_planes((0, 0, 0), p.size)
    if p.shape == 'rhombus':
        return rhombus_planes(p)
    if p.shape == 'pyramid':
        top, base = pyramid_points(p)
        return hull_planes(base + [top])
    raise ValueError(p.shape)


def made(p):
    if p.shape == 'room':
        planes = room_air(p)
        low = V(p.size, float) - V(p.room, float)
        edges = []
        for row in p.edges:
            axis = int(np.argmax(np.abs(V(row[:3]) - low)))
            a = low.copy()
            b = low.copy()
            b[axis] = p.size[axis] + 1.0
            # the first face of the air is the one that the row names, seen from the other side
            edges.append((a, b, [-x for x in row[5:8]], row[3], row[4]))
        return Bevelled(planes, edges, p.corner)
    planes = planes_of(p)
    return Bevelled(planes, rows_edges(p, planes), p.corner)


def occ(p):
    if p.shape == 'room':
        return cut(box(p.size), occ_bevelled(made(p)))
    return occ_bevelled(made(p))


def scad(given):
    """The text for a case, from its parameters."""
    from types import SimpleNamespace
    p = SimpleNamespace(**given)

    def text():
        body = scad_hull(made(p))
        if p.shape == 'room':
            return 'difference() {\n cube(size);\n union() {\n%s\n }\n}' % body
        return body
    return text


FN = (12, 24, 48)


def case(name, why, given, formula=None, **more):
    split = given['shape'] in ('rhombus', 'pyramid') and given['corner'] != 'soft' or name == 'two_distances_mitre'
    if split:
        more['scad_is'] = sizes
    return Case(name, why, given, occt=occ, scad=scad(given), formula=formula, fn=FN, **more)


def block(name, why, which, sizes, corner, size=(30, 20, 12), formula=None, **more):
    size = [float(x) for x in size]
    edges = block_edges(size, which, sizes)
    return case(name, why, dict(shape='block', size=size, corner=corner, edges=rows_of(edges)), formula, **more)


def three(removed):
    """A corner of three bevels of `a` in a block of the lengths [30, 20, 12]."""
    return lambda p: {'volume': 7200 - removed}


def beyond(a, total, count):
    """What the prisms along the edges take beyond the cubes of the corners: `total` of their lengths."""
    return a * a / 2 * (total - count * a)


A = 3.0
REMOVED = {'mitre': beyond(A, 62, 3) + 3 * A ** 3 / 4}
REMOVED['tip'] = REMOVED['mitre'] + A ** 3 / 12
REMOVED['soft'] = REMOVED['mitre'] + A ** 3 / 180
ALL = {'mitre': beyond(A, 4 * 62, 24) + 8 * 3 * A ** 3 / 4}
ALL['tip'] = ALL['mitre'] + 8 * A ** 3 / 12
ALL['soft'] = ALL['mitre'] + 8 * A ** 3 / 180
# An inner corner: three wedges of the lengths 10 fill 3a²L/2 - 3a³/4; the tip a³/12 more, the soft patch a³/180.
ADDED = {'mitre': 3 * 4 * 10 / 2 - 3 * 8 / 4}
ADDED['tip'] = ADDED['mitre'] + 8 / 12
ADDED['soft'] = ADDED['mitre'] + 8 / 180

ROOM = 16000 - 1000


def counts(volume, faces, edges):
    return lambda p: {'volume': volume, 'bodies': 1, 'faces': faces, 'edges': edges}


def room(name, why, corner):
    size, side = [20.0, 40.0, 20.0], [10.0, 10.0, 10.0]
    low = V(size) - V(side)
    edges = []
    # the three inner edges, with the normal of one of the two walls beside each
    for axis, normal in ((0, (0, 0, 1)), (1, (1, 0, 0)), (2, (0, 1, 0))):
        a, b = low.copy(), low.copy()
        b[axis] = size[axis]
        edges.append((a, b, normal, 2.0, 2.0))
    return case(name, why, dict(shape='room', size=size, room=side, corner=corner, edges=rows_of(edges)),
                lambda p: {'volume': 16000 - 1000 + ADDED[corner]})


def pyramid(name, why, sides, which, corner, a=1.5, formula=None):
    from types import SimpleNamespace
    given = dict(shape='pyramid', sides=sides, radius=10.0, height=12.0, corner=corner, edges=[])
    top, base = pyramid_points(SimpleNamespace(**given))
    planes = hull_planes(base + [top])
    body = Poly(planes)
    edges = []
    for i in which:
        first = body.planes[[k for k in body.on(top) if k in body.on(base[i])][0]][0]
        edges.append((top, base[i], first, a, a))
    given['edges'] = rows_of(edges)
    return case(name, why, given, formula)


def rhombus(name, why, corner, d):
    given = dict(shape='rhombus', size=[24.0, 18.0, 10.0], turn=70.0, corner=corner, edges=[])
    from types import SimpleNamespace
    body = Poly(rhombus_planes(SimpleNamespace(**given)))
    vertices = body.vertices()
    tip = next(v for v in vertices if np.linalg.norm(v - V([0, 0, 10.0])) < 1e-6)
    ends = [v for v in vertices if np.linalg.norm(v - tip) > 1 and len([k for k in body.on(tip) if k in body.on(v)]) == 2]
    edges = []
    for v, one in zip(sorted(ends, key=lambda v: tuple(np.round(v, 6))), d):
        first = body.planes[[k for k in body.on(tip) if k in body.on(v)][0]][0]
        edges.append((tip, v, first, one, one))
    given['edges'] = rows_of(edges)
    return case(name, why, given)


NAMES = {'tip': 'a flat face joins them', 'mitre': 'they cut each other', 'soft': 'a soft patch joins them'}

CASES = []
for kind in ('tip', 'mitre', 'soft'):
    CASES.append(block('three_%s' % kind, 'Three equal bevels in the corner of a block: %s.' % NAMES[kind], CORNER,
                       same(A), kind, formula=three(REMOVED[kind])))
    CASES.append(block('all_%s' % kind, 'All twelve edges of a block: in every corner %s.' % NAMES[kind], EVERY,
                       [(A, A, (0, 0, 1) if axis != 2 else (1, 0, 0)) for axis, _ in EVERY], kind,
                       formula=(lambda v: lambda p: {'volume': 7200 - v, 'bodies': 1})(ALL[kind])))
    CASES.append(rhombus('skew_%s' % kind, 'A corner whose faces meet at 70 degrees: %s.' % NAMES[kind], kind,
                         (2.5, 2.5, 2.5)))
    CASES.append(block('unequal_%s' % kind, 'Bevels of 2, 3 and 4 mm in one corner: %s.' % NAMES[kind], CORNER,
                       [(2.0, 2.0, FIRST[0]), (3.0, 3.0, FIRST[1]), (4.0, 4.0, FIRST[2])], kind))
    CASES.append(room('inner_%s' % kind, 'The inner corner of three walls, filled with material: %s.' % NAMES[kind],
                      kind))
for kind in ('tip', 'mitre'):
    CASES.append(block('two_distances_%s' % kind, 'Two distances at each edge of a corner: %s.' % NAMES[kind], CORNER,
                       [(2.0, 4.0, FIRST[0]), (3.0, 2.0, FIRST[1]), (4.0, 3.0, FIRST[2])], kind))
    for sides in (4, 5, 6):
        CASES.append(pyramid('pyramid%d_%s' % (sides, kind),
                             'All edges at the tip of a pyramid of %d sides: %s.' % (sides, NAMES[kind]), sides,
                             range(sides), kind))
CASES += [
    pyramid('pyramid4_two_opposite', 'Two opposite edges at the tip of a pyramid of 4 sides; they meet only there.', 4,
            (0, 2), 'tip'),
    pyramid('pyramid4_two_beside', 'Two edges at the tip of a pyramid of 4 sides that share a face.', 4, (0, 1),
            'mitre'),
    pyramid('pyramid5_three', 'Three of the five edges at the tip of a pyramid.', 5, (0, 1, 2), 'mitre'),
]


# ---- half a cylinder: a face that is round in each corner ----

def half_edges(p):
    """What is bevelled: `line_top`, `line_low` (on the flat face y = 0), `arc_top`, `arc_low` and `wall_r`, `wall_l`
    (the straight edges at x = R and x = -R)."""
    names = dict((tuple(v), k) for k, v in middles(p.radius, p.height).items())
    return [names[tuple(row)] for row in p.edges]


def middles(R, H):
    """The middle of each edge of half a cylinder: the two on the flat face, the two arcs and the two walls."""
    return {'line_top': (0.0, 0.0, H), 'line_low': (0.0, 0.0, 0.0), 'arc_top': (0.0, R, H), 'arc_low': (0.0, R, 0.0),
            'wall_r': (R, 0.0, H / 2), 'wall_l': (-R, 0.0, H / 2)}


def half_planes(p):
    """The flat bevels, and for each arc the height of its cone."""
    R, H, a = p.radius, p.height, p.size
    on = half_edges(p)
    planes = []
    turn = 2 * math.asin(a / (2 * R))       # the contact on the wall lies the chord `a` away from the edge
    contact = V([R * cos(turn), R * sin(turn), 0])
    for name, side in (('wall_r', 1), ('wall_l', -1)):
        if name in on:
            q = V([side * contact[0], contact[1], 0])
            flat = V([side * (R - a), 0, 0])
            n = unit(np.cross(q - flat, V([0, 0, 1.0])))
            if n @ (V([side * R, 0, 0]) - flat) < 0:
                n = -n
            planes.append((n, n @ flat))
    for name, up in (('line_top', 1), ('line_low', -1)):
        if name in on:
            n = unit(V([0.0, -1.0, up * 1.0]))
            planes.append((n, n @ V([0, a, H if up > 0 else 0])))
    return planes


def half_flat_tips(p):
    """Tip: the plane through the three places of each corner of three."""
    R, H, a = p.radius, p.height, p.size
    on = half_edges(p)
    turn = 2 * math.asin(a / (2 * R))
    found = []
    for wall, side in (('wall_r', 1), ('wall_l', -1)):
        for line, arc, up in (('line_top', 'arc_top', 1), ('line_low', 'arc_low', -1)):
            if not (wall in on and line in on and arc in on):
                continue
            z = H - a if up > 0 else a
            points = [V([side * (R - a), 0, z]),
                      V([side * math.sqrt((R - a) ** 2 - a ** 2), a, H if up > 0 else 0]),
                      V([side * R * cos(turn), R * sin(turn), z])]
            n = unit(np.cross(points[1] - points[0], points[2] - points[0]))
            if n @ (V([side * R, 0, H if up > 0 else 0]) - points[0]) < 0:
                n = -n
            found.append((n, n @ points[0]))
    return found


def half_occ(p):
    R, H, a = p.radius, p.height, p.size
    on = half_edges(p)
    shape = common(BRepPrimAPI_MakeCylinder(float(R), float(H)).Shape(), box((2 * R, R, H), (-R, 0, 0)))
    for name, up in (('arc_top', 1), ('arc_low', -1)):
        if name in on:
            axis = gp_Dir(0, 0, 1.0)
            if up > 0:
                keep = join(BRepPrimAPI_MakeCylinder(float(R), float(H - a)).Shape(),
                            BRepPrimAPI_MakeCone(gp_Ax2(gp_Pnt(0, 0, float(H - a)), axis), float(R), float(R - a),
                                                 float(a)).Shape())
            else:
                keep = join(BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(0, 0, float(a)), axis), float(R),
                                                     float(H - a)).Shape(),
                            BRepPrimAPI_MakeCone(float(R - a), float(R), float(a)).Shape())
            shape = common(shape, keep)
    planes = half_planes(p) + (half_flat_tips(p) if p.corner == 'tip' else [])
    for n, c in planes:
        shape = cut(shape, occ_half_space(n, c))
    return shape


def half_scad(given):
    from types import SimpleNamespace
    p = SimpleNamespace(**given)

    def text():
        R, H, a = p.radius, p.height, p.size
        on = half_edges(p)
        turn = math.degrees(2 * math.asin(a / (2 * R)))
        planes = half_planes(p) + (half_flat_tips(p) if p.corner == 'tip' else [])
        lines = [
            'turn = %r; n = $fn / 2; m = $fn / 16;' % turn,
            # the angles of the half circle, with one corner where each straight bevel meets the wall
            'angles = concat([for (i = [0:m - 1]) turn * i / m], [for (i = [0:n]) turn + (180 - 2 * turn) * i / n], '
            '[for (i = [1:m]) 180 - turn + turn * i / m]);',
            'module slab(z, r) translate([0, 0, z]) linear_extrude(0.0000001) '
            'polygon([for (t = angles) r * [cos(t), sin(t)]]);',
            'module half(n, c) { big = %r; t = acos(n[2]); f = atan2(n[1], n[0]); '
            'rotate([0, t, f]) translate([-big, -big, c - 0.0]) cube([2 * big, 2 * big, big]); }' % BIG]
        parts = ['translate([0, 0, 0]) linear_extrude(%r) polygon([for (t = angles) %r * [cos(t), sin(t)]]);' % (H, R)]
        if 'arc_top' in on:
            parts.append('hull() { slab(-1, %r); slab(%r, %r); slab(%r, %r); }' % (R, H - a, R, H - 0.0000001, R - a))
        if 'arc_low' in on:
            parts.append('hull() { slab(0, %r); slab(%r, %r); slab(%r, %r); }' % (R - a, a, R, H + 1, R))
        cuts = ['half(%s, %r);' % (vector(n), float(c)) for n, c in planes]
        lines.append('difference() {\n intersection() {\n  %s\n }\n %s\n}' % ('\n  '.join(parts), '\n '.join(cuts)))
        return '\n'.join(lines)
    return text


def half(name, why, chosen, corner, size=1.5):
    given = dict(radius=10.0, height=8.0, size=size, corner=corner,
                 edges=[list(middles(10.0, 8.0)[name]) for name in chosen])
    return Case(name, why, given, occt=half_occ, scad=half_scad(given), fn=(48, 96, 192))


THREE = ['line_top', 'arc_top', 'wall_r']
ALL_HALF = ['line_top', 'line_low', 'arc_top', 'arc_low', 'wall_r', 'wall_l']
CASES += [
    half('half_three_tip', 'Three bevels in a corner of half a cylinder, one face round: a flat face.', THREE, 'tip'),
    half('half_three_mitre', 'The same, cut to each other.', THREE, 'mitre'),
    half('half_all_tip', 'All six edges of half a cylinder, four corners with a flat face.', ALL_HALF, 'tip'),
    half('half_all_mitre', 'All six edges of half a cylinder, four corners as mitres.', ALL_HALF, 'mitre'),
    half('half_top', 'The straight edge and the arc on the top of half a cylinder, cut to each other at both ends.',
         ['line_top', 'arc_top'], 'tip'),
]


# what OpenCascade's MakeChamfer gives more than the flat face through the meeting places, in mm3
OTHER_CORNER = {'unequal_tip': -3.17, 'pyramid4_tip': 1.40, 'pyramid5_tip': 5.07, 'pyramid6_tip': 13.81,
                'pyramid4_two_beside': -1.24}
for one in CASES:
    if one.name in OTHER_CORNER:
        one.why += " OpenCascade's MakeChamfer gives %+.2f mm3 here: its corner has another shape." % OTHER_CORNER[one.name]
