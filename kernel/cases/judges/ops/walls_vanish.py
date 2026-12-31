# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shell: faces that vanish inside although they are no roundings, and corners of four faces that fall apart.

`kind` names the solid, `open` holds a place on each face that is taken away, and the walls reach `inside` into the solid
and `outside` out of it. Every skin is made of the faces moved along their normals and extended until they cross.
kind='flat': `corners` and `sides` (the numbers of the corners of each face, counter-clockwise from outside), convex.
OpenCascade's own walls fail on most of these bodies, so the room inside is built from half spaces and cut out.
"""
from itertools import combinations
from math import pi, sqrt

import numpy as np

from judge import Case
from occt import Refused, box, chamfer, common, cone, cut, cylinder, done, edges, extrude, faces, join, moved, near, polygon, spot
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepLib import BRepLib
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.BRepOffset import BRepOffset_Skin
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeThickSolid
from OCP.GeomAbs import GeomAbs_Intersection
from OCP.TopTools import TopTools_ListOfShape


# Convex flat bodies

def plane(corners, side):
    """The normal out of the body and the distance of a face from the origin."""
    p = np.array([corners[i] for i in side], float)
    n = np.cross(p - p[0], np.roll(p, -1, axis=0) - p[0]).sum(axis=0)
    n /= np.linalg.norm(n)
    return n, float(n @ p[0])


def room(planes):
    """The common part of half spaces n.x <= d: the loops of its faces, each counter-clockwise from outside."""
    size = max(abs(d) for _n, d in planes) + 1.0
    tight = 1e-10 * size
    found = []
    for three in combinations(planes, 3):
        m = np.array([n for n, _d in three])
        if abs(np.linalg.det(m)) < 1e-9:
            continue
        x = np.linalg.solve(m, [d for _n, d in three])
        if all(n @ x <= d + tight for n, d in planes) and not any(np.linalg.norm(x - y) < 100 * tight for y in found):
            found.append(x)
    loops = []
    for n, d in planes:
        on = [x for x in found if abs(n @ x - d) <= 10 * tight]
        if len(on) < 3:
            continue
        mid = np.mean(on, axis=0)
        u = on[0] - mid
        u /= np.linalg.norm(u)
        v = np.cross(n, u)
        on.sort(key=lambda x: np.arctan2((x - mid) @ v, (x - mid) @ u))
        if np.linalg.norm(sum(np.cross(a - mid, b - mid) for a, b in zip(on, on[1:] + on[:1]))) > 100 * tight * size:
            loops.append(on)
    return loops


def volume(loops):
    """By the pyramids from a corner of the body, so that a body far away keeps its digits."""
    o = loops[0][0]
    return float(sum((l[0] - o) @ np.cross(a - o, b - o) for l in loops for a, b in zip(l[1:], l[2:])) / 6)


def sewn(loops):
    """A solid from flat loops."""
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for loop in loops:
        sewing.Add(polygon([list(x) for x in loop]))
    sewing.Perform()
    shell = TopoDS.Shell_s(TopExp_Explorer(sewing.SewedShape(), TopAbs_SHELL).Current())
    solid = BRepBuilderAPI_MakeSolid(shell).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def on_face(corners, side, point):
    n, d = plane(corners, side)
    return abs(n @ point - d) < 1e-6


def walls(p):
    """For each face of the body: its plane, the wall inside, and whether it is taken away."""
    own = dict(zip(map(tuple, getattr(p, 'own_at', [])), [getattr(p, 'own_wall', 0)]))
    out = []
    for side in p.sides:
        n, d = plane(p.corners, side)
        gone = any(on_face(p.corners, side, np.array(q, float)) for q in p.open)
        t = next((w for q, w in own.items() if on_face(p.corners, side, np.array(q, float))), p.inside)
        out.append((n, d, t, gone))
    return out


def skins(p, far=0.0):
    """The outer solid and the room, as half spaces. `far` moves open faces of the room out of the body."""
    all_ = walls(p)
    outer = [(n, d if gone else d + p.outside) for n, d, _t, gone in all_]
    inner = [(n, d + far if gone else d - t) for n, d, t, gone in all_]
    return outer, inner


def flat(p):
    """The second way: the outer solid minus the room, both from half spaces."""
    outer, inner = skins(p, far=1.0 if not p.outside else p.outside + 1.0)
    body = sewn(room(outer)) if p.outside else sewn([[np.array(p.corners[i], float) for i in s] for s in p.sides])
    if not p.inside:
        return cut(body, sewn([[np.array(p.corners[i], float) for i in s] for s in p.sides]))
    if p.outside:
        raise ValueError('walls on both sides are not built here')
    return cut(body, sewn(room(inner)))


def flat_formula(p):
    """The volume of the outer solid minus that of the room, by hand: pyramids over the faces."""
    outer, inner = skins(p)
    a, b = room(outer), room(inner)
    n = len(p.open)
    return {'volume': volume(a) - volume(b), 'faces': len(a) + len(b) - n, 'bodies': 1, 'cavities': 0 if n else 1}


FLAT = '''
function normal(s) = let(c = corners, u = [for (i = [1 : len(s) - 2]) cross(c[s[i]] - c[s[0]], c[s[i + 1]] - c[s[0]])],
                         v = sum(u, 0)) v / norm(v);
function sum(u, i) = i == len(u) - 1 ? u[i] : u[i] + sum(u, i + 1);
function at(s) = normal(s) * corners[s[0]];
function gone(s) = len([for (q = open) if (abs(normal(s) * q - at(s)) < 1e-6) 1]) > 0;
reach = 4 * max([for (c = corners) norm(c - corners[0])]);
module half(s, t) { n = normal(s); h = abs(n[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0]; x0 = cross(h, n); x = x0 / norm(x0);
  y = cross(n, x); o = corners[s[0]] + t * n;
  multmatrix([[x[0], y[0], n[0], o[0]], [x[1], y[1], n[1], o[1]], [x[2], y[2], n[2], o[2]]])
    translate([-reach, -reach, -reach]) cube([2 * reach, 2 * reach, reach]); }
module body() polyhedron(corners, [for (s = sides) [for (i = [len(s) - 1 : -1 : 0]) s[i]]]);
'''
ROOM = 'intersection_for(s = sides) half(s, gone(s) ? reach / 8 : -inside);'
HOLLOW = FLAT + 'difference() { body(); %s }' % ROOM
OUTWARDS = FLAT + 'difference() { intersection_for(s = sides) half(s, gone(s) ? 0 : outside); body(); }'
OWN = FLAT + '''function mine(s) = abs(normal(s) * own_at[0] - at(s)) < 1e-6;
difference() { body(); intersection_for(s = sides) half(s, gone(s) ? reach / 8 : -(mine(s) ? own_wall : inside)); }'''


def flat_case(name, why, corners, sides, inside, outside=0, open=[], scad=None, **more):
    given = dict(kind='flat', corners=corners, sides=sides, inside=inside, outside=outside, open=open, **more)
    return Case(name, why, given, occt=flat, scad=scad or (OUTWARDS if outside else HOLLOW), formula=flat_formula)


# Bodies

BOX_SIDES = [[0, 3, 2, 1], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7], [4, 5, 6, 7]]


def frustum(a, b, c, d, h, at=(0, 0, 0)):
    """A rectangle a x b below, c x d at the height h, both centred."""
    low = [[-a / 2, -b / 2, 0], [a / 2, -b / 2, 0], [a / 2, b / 2, 0], [-a / 2, b / 2, 0]]
    top = [[-c / 2, -d / 2, h], [c / 2, -d / 2, h], [c / 2, d / 2, h], [-c / 2, d / 2, h]]
    return [[q[i] + at[i] for i in range(3)] for q in low + top]


PYRAMID_SIDES = [[0, 3, 2, 1], [0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]


def pyramid(a, b, h, at=(0, 0, 0)):
    q = [[-a / 2, -b / 2, 0], [a / 2, -b / 2, 0], [a / 2, b / 2, 0], [-a / 2, b / 2, 0], [0, 0, h]]
    return [[float(q[k][i]) + at[i] for i in range(3)] for k in range(5)]


def all_bevelled(a, b, c, e):
    """A block a x b x c standing on z = 0 with all its edges bevelled by e: 24 corners, 26 faces."""
    half, mid = (a / 2, b / 2, c / 2), (0, 0, c / 2)
    corners, number = [], {}
    for axis in range(3):
        for sx in (-1, 1):
            for sy in (-1, 1):
                for sz in (-1, 1):
                    s = (sx, sy, sz)
                    number[axis, s] = len(corners)
                    corners.append([mid[i] + s[i] * (half[i] if i == axis else half[i] - e) for i in range(3)])
    groups = [[number[axis, s] for s in number_signs() if s[axis] == v] for axis in range(3) for v in (-1, 1)]
    for one, two in ((0, 1), (1, 2), (2, 0)):
        for u in (-1, 1):
            for v in (-1, 1):
                groups.append([number[k, s] for s in number_signs() if s[one] == u and s[two] == v for k in (one, two)])
    groups += [[number[k, s] for k in range(3)] for s in number_signs()]
    return corners, [turned_out(corners, g, mid) for g in groups]


def number_signs():
    return [(x, y, z) for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]


def turned_out(corners, group, mid):
    """The corners of a face in turn, counter-clockwise from outside."""
    p = np.array([corners[i] for i in group], float)
    c = p.mean(axis=0)
    n = c - np.array(mid)
    # The normal of its plane, out of the body.
    m = np.cross(p[1] - p[0], p[2] - p[0])
    m /= np.linalg.norm(m)
    m = m if m @ n > 0 else -m
    u = p[0] - c
    v = np.cross(m, u)
    turn = [group[i] for i in sorted(range(len(group)), key=lambda i: np.arctan2((p[i] - c) @ v, (p[i] - c) @ u))]
    # Which corner comes first hangs on the last digit of an angle of half a turn: always begin with the smallest number.
    first = turn.index(min(turn))
    return turn[first:] + turn[:first]


# Prisms

def prism(outline, h, at=(0, 0, 0)):
    return extrude(polygon([[x, y, 0] for x, y in outline]), h)


def area(outline):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1])) / 2


def inwards(outline, t):
    """Every edge moved inwards by t, neighbours extended or cut until they cross."""
    lines = []
    for a, b in zip(outline, outline[1:] + outline[:1]):
        e = np.subtract(b, a) / np.linalg.norm(np.subtract(b, a))
        n = np.array([-e[1], e[0]])
        lines.append((n, n @ a + t))
    return [list(np.linalg.solve([m, n], [c, d])) for (m, c), (n, d) in zip(lines[-1:] + lines[:-1], lines)]


def bevelled_outline(a, b, e):
    return [[e, 0], [a - e, 0], [a, e], [a, b - e], [a - e, b], [e, b], [0, b - e], [0, e]]


OUTLINE = bevelled_outline(40, 30, 3)
LIMIT = 3 / (2 - sqrt(2))


def inner_outline(p):
    """The room of the convex outline: what is left of the outline after every edge moved."""
    planes = [(np.array([e[1], -e[0], 0]) / np.linalg.norm(e), None) for e in
              (np.subtract(b, a) for a, b in zip(p.outline, p.outline[1:] + p.outline[:1]))]
    planes = [(n, n[:2] @ a - p.inside) for (n, _), a in zip(planes, p.outline)]
    top, low = p.h + (1 if p.open else -p.inside), p.inside
    return room(planes + [(np.array([0, 0, 1.0]), top), (np.array([0, 0, -1.0]), -low)])


def convex_prism(p):
    return cut(prism(p.outline, p.h), sewn(inner_outline(p)))


def convex_prism_formula(p):
    loops = inner_outline(p)
    inner = volume(loops) - (area([list(x[:2]) for x in loops[-2]]) if p.open else 0)
    inner_faces = len(loops) - (1 if p.open else 0)
    return {'volume': area(p.outline) * p.h - inner, 'faces': len(p.outline) + 2 + inner_faces, 'bodies': 1,
            'cavities': 0 if p.open else 1}


SLABS = '''module body() linear_extrude(h) polygon(outline);
function e(i) = outline[(i + 1) % len(outline)] - outline[i];
module half(i) { translate([outline[i][0], outline[i][1], inside]) rotate([0, 0, atan2(e(i)[1], e(i)[0])])
  translate([-500, inside, 0]) cube([1000, 500, h - inside - (len(open) > 0 ? -1 : inside)]); }
difference() { body(); intersection_for(i = [0 : len(outline) - 1]) half(i); }'''


def bevels(name, why, inside):
    return Case(name, why, dict(kind='prism', outline=OUTLINE, h=20, inside=inside, outside=0, open=[[20, 15, 20]]),
                occt=convex_prism, scad=SLABS, formula=convex_prism_formula)


STEP = [[0, 0], [40, 0], [40, 10], [20, 10], [20, 11], [0, 11]]


def step(p):
    return cut(prism(p.outline, p.h), moved(prism(inwards(p.outline, p.inside), p.h - 2 * p.inside), (0, 0, p.inside)))


def step_formula(p):
    return {'volume': area(p.outline) * p.h - area(inwards(p.outline, p.inside)) * (p.h - 2 * p.inside), 'faces': 16,
            'bodies': 1, 'cavities': 1}


STEP_SCAD = 'difference() { linear_extrude(h) polygon(outline); translate([0, 0, inside]) ' \
            'linear_extrude(h - 2 * inside) offset(delta = -inside) polygon(outline); }'


# Round bodies

def cone_room(p):
    """The side r(z) = r - k z moved by the wall: its radius falls by inside * sqrt(1 + k k)."""
    k = (p.r - p.top) / p.h
    low = p.r - p.inside * sqrt(1 + k * k) - k * p.inside
    return low, low / k


def small_top(p):
    low, high = cone_room(p)
    return cut(cone(p.r, p.top, p.h), cone(low, 0, high, (0, 0, p.inside)))


def small_top_formula(p):
    low, high = cone_room(p)
    whole = pi * p.h / 3 * (p.r ** 2 + p.r * p.top + p.top ** 2)
    return {'volume': whole - pi / 3 * low ** 2 * high, 'faces': 5, 'bodies': 1, 'cavities': 1}


CONE_SCAD = 'k = (r - top) / h; low = r - inside * sqrt(1 + k * k) - k * inside;\n' \
            'difference() { cylinder(r1 = r, r2 = top, h = h); translate([0, 0, inside]) cylinder(r1 = low, r2 = 0, ' \
            'h = low / k); }'


def rod(p):
    body = cylinder(p.r, p.h)
    body = chamfer(body, p.bevel, edges(body, lambda x, y, z: near(z, 0) or near(z, p.h)))
    return cut(body, cylinder(p.r - p.inside, p.h - 2 * p.inside, (0, 0, p.inside)))


def rod_formula(p):
    r, b = p.r, p.bevel
    low = pi * b / 3 * ((r - b) ** 2 + (r - b) * r + r ** 2)
    whole = pi * r * r * (p.h - 2 * b) + 2 * low
    return {'volume': whole - pi * (r - p.inside) ** 2 * (p.h - 2 * p.inside), 'faces': 8, 'bodies': 1, 'cavities': 1}


ROD_SCAD = 'difference() { rotate_extrude() polygon([[0, 0], [r - bevel, 0], [r, bevel], [r, h - bevel], ' \
           '[r - bevel, h], [0, h]]); translate([0, 0, inside]) cylinder(r = r - inside, h = h - 2 * inside); }'


def plate(p):
    x, y, z = p.plate
    return box(p.plate, (-x / 2, -y / 2, 0))


def plate_room(p, deep=1.0):
    x, y, z = p.plate
    t = p.inside
    return box([x - 2 * t, y - 2 * t, z - t + deep], (t - x / 2, t - y / 2, -deep))


def ribbed(p):
    """The rib stands on the plate. Its room is there only when the rib is thicker than two walls."""
    (w, length, high), z, t = p.rib, p.plate[2], p.inside
    body = join(plate(p), box(p.rib, (-w / 2, -length / 2, z)))
    hollow = plate_room(p)
    if w > 2 * t:
        hollow = join(hollow, box([w - 2 * t, length - 2 * t, high], (t - w / 2, t - length / 2, z - t)))
    return cut(body, hollow)


def ribbed_formula(p):
    (x, y, z), (w, length, high), t = p.plate, p.rib, p.inside
    rib_room = (w - 2 * t) * (length - 2 * t) * high if w > 2 * t else 0
    return {'volume': x * y * z + w * length * high - (x - 2 * t) * (y - 2 * t) * (z - t) - rib_room, 'bodies': 1,
            'cavities': 0}


RIB_SCAD = '''difference() { union() { translate([-plate[0] / 2, -plate[1] / 2, 0]) cube(plate);
  translate([-rib[0] / 2, -rib[1] / 2, plate[2] - 1]) cube([rib[0], rib[1], rib[2] + 1]); }
  union() { translate([inside - plate[0] / 2, inside - plate[1] / 2, -1])
    cube([plate[0] - 2 * inside, plate[1] - 2 * inside, plate[2] - inside + 1]);
  if (rib[0] > 2 * inside) translate([inside - rib[0] / 2, inside - rib[1] / 2, plate[2] - inside - 1])
    cube([rib[0] - 2 * inside, rib[1] - 2 * inside, rib[2] + 1]); } }'''


def pin(p):
    x, y, r, high = p.pin
    return cut(join(plate(p), cylinder(r, high, (x, y, p.plate[2]))), plate_room(p))


def pin_formula(p):
    (x, y, z), t = p.plate, p.inside
    return {'volume': x * y * z + pi * p.pin[2] ** 2 * p.pin[3] - (x - 2 * t) * (y - 2 * t) * (z - t), 'faces': 13,
            'bodies': 1, 'cavities': 0}


PIN_SCAD = '''difference() { union() { translate([-plate[0] / 2, -plate[1] / 2, 0]) cube(plate);
  translate([pin[0], pin[1], plate[2] - 1]) cylinder(r = pin[2], h = pin[3] + 1); }
  translate([inside - plate[0] / 2, inside - plate[1] / 2, -1])
    cube([plate[0] - 2 * inside, plate[1] - 2 * inside, plate[2] - inside + 1]); }'''


# Refused

def pushed_in(p):
    """OpenCascade's own walls, for what has to be refused."""
    body = box(p.size, (-p.size[0] / 2, -p.size[1] / 2, 0))
    away = TopTools_ListOfShape()
    for f in faces(body, lambda x, y, z: any(near(x, q[0]) and near(y, q[1]) and near(z, q[2]) for q in p.open)):
        away.Append(f)
    maker = BRepOffsetAPI_MakeThickSolid()
    try:
        maker.MakeThickSolidByJoin(body, away, -float(p.inside), 1e-7, BRepOffset_Skin, False, False,
                                   GeomAbs_Intersection)
        maker.Build()
    except Exception as error:
        raise Refused('shell: %s' % error) from None
    if not maker.IsDone():
        raise Refused('shell: OpenCascade does not finish')
    return maker.Shape()


BEVELLED, BEVEL_SIDES = all_bevelled(40, 30, 20, 2)
CUT_CORNER = [[0, 0, 0], [30, 0, 0], [30, 30, 0], [0, 30, 0], [0, 0, 20], [30, 0, 20], [30, 26, 20], [26, 30, 20],
              [0, 30, 20], [30, 30, 16]]
CUT_SIDES = [[0, 3, 2, 1], [0, 1, 5, 4], [1, 2, 9, 6, 5], [2, 3, 8, 7, 9], [3, 0, 4, 8], [4, 5, 6, 7, 8], [6, 9, 7]]
ROOF = [[-20, -12, 0], [20, -12, 0], [20, 12, 0], [-20, 12, 0], [-20, -12, 10], [20, -12, 10], [20, 12, 10],
        [-20, 12, 10], [-6, 0, 22], [9, 0, 22]]
ROOF_SIDES = [[0, 3, 2, 1], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7], [4, 5, 9, 8], [5, 6, 9],
              [6, 7, 8, 9], [7, 4, 8]]
PYR = pyramid(40, 24, 15)
FAR = (1000.0, -2000.0, 500.0)

CASES = [
    bevels('upright_bevels_thin', 'A block with bevelled upright edges, walls a little thinner than the limit.', 5.0),
    bevels('upright_bevels_below', 'The bevels inside are 0.008 mm wide: a face that is almost gone.', LIMIT - 0.01),
    bevels('upright_bevels_beyond', 'The bevels are just gone: the room is that of a plain block.', LIMIT + 0.01),
    bevels('upright_bevels_thick', 'A wall well beyond the limit: no bevel inside.', 6.0),
    flat_case('all_bevels_thin', 'All edges bevelled: every face, also the small triangles, stays inside.', BEVELLED,
              BEVEL_SIDES, 1),
    flat_case('all_bevels_thick', 'All edges bevelled by 2 and a wall of 4: bevels and corner triangles vanish.',
              BEVELLED, BEVEL_SIDES, 4),
    flat_case('ridge', 'A pyramid over a rectangle: its tip of four faces becomes a ridge inside.', PYR,
              PYRAMID_SIDES, 2),
    flat_case('ridge_outwards', 'Walls outwards: the tip of four faces becomes a ridge outside, the base stays open.',
              PYR, PYRAMID_SIDES, 0, 2, [[0, 0, 0]]),
    flat_case('own_side', 'A square pyramid where one face has its own wall: four faces no longer meet in a corner.',
              pyramid(20, 20, 15), PYRAMID_SIDES, 1, scad=OWN, own_at=[[0, -5, 7.5]], own_wall=1.5),
    flat_case('frustum_ridge', 'A frustum with a narrow top: inside the top vanishes and leaves a ridge.',
              frustum(40, 30, 12, 2, 10), BOX_SIDES, 4),
    flat_case('cut_corner', 'A block with a small cut-off corner: the triangle vanishes behind the wall.', CUT_CORNER,
              CUT_SIDES, 4),
    flat_case('hip_roof', 'A house with a hip roof of two slopes: the corners at the ridge stay or fall apart.', ROOF,
              ROOF_SIDES, 5),
    flat_case('ridge_far', 'The pyramid far from the origin: a ridge where the numbers are large.',
              pyramid(40, 24, 15, FAR), PYRAMID_SIDES, 2),
    flat_case('ridge_tiny', 'The pyramid a hundred times smaller.', pyramid(0.4, 0.24, 0.15), PYRAMID_SIDES, 0.02),
    Case('cone_tip', 'A cone with a small top: inside the top vanishes and the room ends in a tip.',
         dict(kind='cone', r=12, top=1, h=22, inside=2, outside=0, open=[]), occt=small_top, scad=CONE_SCAD,
         formula=small_top_formula),
    Case('rod_bevels', 'A rod with bevelled rims and a wall beyond the limit: the ring faces of the bevels vanish.',
         dict(kind='bevelled_rod', r=15, h=30, bevel=2, inside=5, outside=0, open=[]), occt=rod, scad=ROD_SCAD,
         formula=rod_formula),
    Case('rib_thin', 'A rib thinner than two walls across the whole plate: the room is a plain block.',
         dict(kind='ribbed', plate=[60, 40, 10], rib=[3, 40, 6], inside=2, outside=0, open=[[0, 0, 0]]), occt=ribbed,
         scad=RIB_SCAD, formula=ribbed_formula),
    Case('rib_thin_short', 'A thin rib that ends inside the plate: the faces around it vanish.',
         dict(kind='ribbed', plate=[60, 40, 10], rib=[3, 20, 6], inside=2, outside=0, open=[[0, 0, 0]]), occt=ribbed,
         scad=RIB_SCAD, formula=ribbed_formula),
    Case('rib_thick', 'A rib of 6 mm: the room goes up into it, 2 mm wide.',
         dict(kind='ribbed', plate=[60, 40, 10], rib=[6, 20, 6], inside=2, outside=0, open=[[0, 0, 0]]), occt=ribbed,
         scad=RIB_SCAD, formula=ribbed_formula),
    Case('thin_pin', 'A pin thinner than two walls: nothing of it is hollow.',
         dict(kind='pin', plate=[60, 40, 10], pin=[10, 5, 1.5, 8], inside=2, outside=0, open=[[0, 0, 0]]), occt=pin,
         scad=PIN_SCAD, formula=pin_formula),
    Case('small_step', 'A step of 1 mm behind a wall of 2 mm: it stays, moved, and nothing crosses.',
         dict(kind='prism', outline=STEP, h=30, inside=2, outside=0, open=[]), occt=step, scad=STEP_SCAD,
         formula=step_formula),
    Case('wall_thicker_than_block', 'A wall thicker than half the block: no room is left.',
         dict(kind='box', size=[40, 30, 20], inside=16, outside=0, open=[]), occt=pushed_in, refused=True),
    Case('wall_thicker_open', 'A wall of 16 mm in a block 30 mm wide, open at one end: no room is left.',
         dict(kind='box', size=[40, 30, 20], inside=16, outside=0, open=[[20, 0, 10]]), occt=pushed_in, refused=True),
]
