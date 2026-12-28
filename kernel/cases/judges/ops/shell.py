# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shell: a solid becomes walls, open where faces are taken away.

`kind` names the solid, `open` holds a place on each face that is taken away, and the walls reach `inside` into the solid
and `outside` out of it.
"""
from math import pi

import numpy as np

from judge import Case
from occt import box, common, cone, cut, cylinder, distance, edges, extrude, faces, fillet, join, moved, near, sphere, spot, \
    torus, Refused
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeVertex, \
    BRepBuilderAPI_MakeWire
from OCP.BRepOffset import BRepOffset_Skin
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeThickSolid
from OCP.Geom import Geom_BezierCurve, Geom_OffsetCurve
from OCP.GeomAbs import GeomAbs_Intersection
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Dir

NO_ROUNDINGS = 'OpenSCAD has no roundings of single edges'


def bow(points, beside=0.0):
    """The curve that hangs between corners, the first and the last of them on it, or the one `beside` it on the left."""
    poles = TColgp_Array1OfPnt(1, len(points))
    for i, p in enumerate(points):
        poles.SetValue(i + 1, spot(p))
    curve = Geom_BezierCurve(poles)
    return BRepBuilderAPI_MakeEdge(Geom_OffsetCurve(curve, -beside, gp_Dir(0, 0, 1)) if beside else curve).Edge()


def area(sides):
    """The flat face within some edges."""
    wire = BRepBuilderAPI_MakeWire()
    for side in sides:
        wire.Add(side)
    return BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()


def line(a, b):
    return BRepBuilderAPI_MakeEdge(spot(a), spot(b)).Edge()


def solid(p):
    """The solid as it was, standing on z = 0 with its middle on the z axis."""
    if p.kind in ('box', 'soft_box', 'all_soft_box'):
        x, y, z = p.size
        body = box(p.size, (-x / 2, -y / 2, 0))
        if p.kind == 'box':
            return body
        upright = lambda a, b, c: near(abs(a), x / 2) and near(abs(b), y / 2)
        return fillet(body, p.r, edges(body, upright if p.kind == 'soft_box' else None))
    if p.kind == 'cylinder':
        return cylinder(p.r, p.h)
    if p.kind == 'cone':
        return cone(p.r, p.top, p.h)
    if p.kind == 'bowl':
        return common(sphere(p.r), box([4 * p.r, 4 * p.r, 2 * p.r], (-2 * p.r, -2 * p.r, -2 * p.r)))
    if p.kind == 'bend':
        return common(torus(p.ring, p.r), box([4 * p.ring, 2 * p.ring, 4 * p.r], (-2 * p.ring, 0, -2 * p.r)))
    if p.kind == 'wave':
        first, last = p.bow[0], p.bow[-1]
        corners = [last, [last[0], 0], [first[0], 0], first]
        sides = [bow(p.bow)] + [line(a, b) for a, b in zip(corners, corners[1:])]
        return extrude(area(sides), p.h)
    raise ValueError(p.kind)


def at(shape, places):
    """The faces of a shape on which places lie."""
    found = []
    for place in places:
        vertex = BRepBuilderAPI_MakeVertex(spot(place)).Vertex()
        on = [face for face in faces(shape) if distance(vertex, face) < 1e-6]
        if len(on) != 1:
            raise ValueError('%d faces at %s' % (len(on), place))
        found += on
    return found


def pushed(body, faces_away, by):
    """OpenCascade's own walls: the solid without some faces, and its other ones moved outwards by `by`."""
    away = TopTools_ListOfShape()
    for face in faces_away:
        away.Append(face)
    maker = BRepOffsetAPI_MakeThickSolid()
    try:
        maker.MakeThickSolidByJoin(body, away, float(by), 1e-7, BRepOffset_Skin, False, False, GeomAbs_Intersection)
        maker.Build()
    except Exception as error:
        raise Refused('shell: %s' % error) from None
    if not maker.IsDone():
        raise Refused('shell: OpenCascade does not finish')
    return maker.Shape()


def shell(p):
    """OpenCascade makes a wall on one side only: one on both sides is joined from two."""
    body, walls = solid(p), []
    for by in (-p.inside, p.outside):
        if by:
            walls.append(pushed(body, at(body, p.open), by))
    return walls[0] if len(walls) == 1 else join(*walls)


def closed(p):
    """Without an opening: the solid minus the smaller one with all faces moved, a block of its own here."""
    t, (x, y, z) = p.inside, p.size
    return cut(solid(p), box([x - 2 * t, y - 2 * t, z - 2 * t], (t - x / 2, t - y / 2, t)))


def bowed_room(p):
    """OpenCascade's own walls miss 0.2 of 6363.1 mm3 here, as OpenSCAD and the sum over the curve say. Its curve beside
    the bow is exact, so the room inside is made from that."""
    t, first, last = p.inside, p.bow[0], p.bow[-1]
    side = bow(p.bow, -t)
    a, b = ends(side)
    under = area([side, line(b, [b[0], t]), line([b[0], t], [a[0], t]), line([a[0], t], a)])
    room = common(moved(extrude(under, p.h), (0, 0, t)), box([last[0] - first[0] - 2 * t, 1000, p.h], (first[0] + t, 0, t)))
    return cut(solid(p), room)


def ends(edge):
    curve = BRepAdaptor_Curve(edge)
    return [[q.X(), q.Y()] for q in map(curve.Value, (curve.FirstParameter(), curve.LastParameter()))]


def bow_beside(bow, t):
    """Places on the curve beside a bow, and on the bow."""
    s = np.linspace(0, 1, 400001)[:, None]
    p = np.array(bow, float)
    c = (1 - s) ** 3 * p[0] + 3 * (1 - s) ** 2 * s * p[1] + 3 * (1 - s) * s * s * p[2] + s ** 3 * p[3]
    d = (1 - s) ** 2 * (p[1] - p[0]) + 2 * (1 - s) * s * (p[2] - p[1]) + s * s * (p[3] - p[2])
    left = np.stack([-d[:, 1], d[:, 0]], 1) / np.linalg.norm(d, axis=1)[:, None]
    return c + t * left


def under(places, low, high, floor):
    x = np.linspace(low, high, 400001)
    y = np.interp(x, places[:, 0], places[:, 1]) - floor
    return float(((y[1:] + y[:-1]) / 2 * np.diff(x)).sum())


def own_wall(p):
    """The wall at x = +size / 2 is `other` thick."""
    t, (x, y, z) = p.inside, p.size
    return cut(solid(p), box([x - t - p.other, y - 2 * t, z], (t - x / 2, t - y / 2, t)))


def sharp_inside(p):
    """The roundings are not larger than the wall, so the room inside is a block."""
    t, (x, y, z) = p.inside, p.size
    return cut(solid(p), box([x - 2 * t, y - 2 * t, z], (t - x / 2, t - y / 2, t)))


def narrow_opening(p):
    """All edges are round. The walls end square to themselves where the flat top ended."""
    t, r, (x, y, z) = p.inside, p.r, p.size
    room = box([x - 2 * t, y - 2 * t, z - 2 * t], (t - x / 2, t - y / 2, t))
    door = box([x - 2 * r, y - 2 * r, t + 1], (r - x / 2, r - y / 2, z - t))
    return cut(solid(p), room, door)


BOX = 'module solid(d, low, high) translate([d - size[0] / 2, d - size[1] / 2, low]) ' \
      'cube([size[0] - 2 * d, size[1] - 2 * d, high - low]);\n'
HOLLOW = BOX + 'difference() { solid(-outside, -outside, size[2]); solid(inside, inside, size[2] + 1); }'
ROUND = 'module flat(d) translate([d - size[0] / 2, d - size[1] / 2]) union() { rd = max(r - d, 0); ' \
        'x = size[0] - 2 * d; y = size[1] - 2 * d; ' \
        'if (rd > 0) hull() for (a = [rd, x - rd], b = [rd, y - rd]) translate([a, b]) circle(rd); ' \
        'else square([x, y]); }\n' \
        'difference() { linear_extrude(size[2]) flat(0); ' \
        'translate([0, 0, inside]) linear_extrude(size[2]) flat(inside); }'
CAN = 'difference() { translate([0, 0, -outside]) cylinder(r = r + outside, h = h + outside); ' \
      'translate([0, 0, inside]) cylinder(r = r - inside, h = h); }'
FUNNEL = 'difference() { cylinder(r1 = r, r2 = top, h = h); s = (top - r) / h; w = inside * sqrt(1 + s * s); ' \
         'translate([0, 0, -1]) cylinder(r1 = r - w - s, r2 = top - w + s, h = h + 2); }'
BOWL = 'rotate_extrude() difference() { intersection() { circle(r); translate([0, -2 * r]) square([2 * r, 2 * r]); } ' \
       'circle(r - inside); }'
BEND = 'rotate_extrude(angle = 180) translate([ring, 0]) difference() { circle(r); circle(r - inside); }'
WAVE = '''function at(t) = (1-t)*(1-t)*(1-t) * bow[0] + 3*(1-t)*(1-t)*t * bow[1] + 3*(1-t)*t*t * bow[2] + t*t*t * bow[3];
module flat() polygon(concat([for (i = [0 : $fn]) at(i / $fn)], [[bow[3][0], 0], [bow[0][0], 0]]));
difference() { linear_extrude(h) flat(); translate([0, 0, inside]) linear_extrude(h) offset(delta = -inside) flat(); }'''


def ring(low, high):
    return pi * (high ** 2 - low ** 2)


def rounded(x, y, r):
    return x * y - (4 - pi) * r * r


TOP = [[0, 0, 20]]
SIZE = [40, 30, 20]

CASES = [
    Case('open_box', 'A block without its top.', dict(kind='box', size=SIZE, open=TOP, inside=2, outside=0),
         occt=shell, scad=HOLLOW, formula=lambda p: {'volume': 40 * 30 * 20 - 36 * 26 * 18, 'faces': 11}),
    Case('two_openings', 'A block without its top and its front: the openings meet, and no wall is left between them.',
         dict(kind='box', size=SIZE, open=TOP + [[0, -15, 10]], inside=2, outside=0), occt=shell,
         scad=BOX + 'difference() { solid(0, 0, size[2]); translate([inside - size[0] / 2, -size[1] / 2 - 1, inside]) '
                    'cube([size[0] - 2 * inside, size[1] + 1 - inside, size[2]]); }',
         formula=lambda p: {'volume': 40 * 30 * 20 - 36 * 28 * 18, 'faces': 10}),
    Case('through', 'A block without its top and its bottom: a tube.',
         dict(kind='box', size=SIZE, open=TOP + [[0, 0, 0]], inside=3, outside=0), occt=shell,
         scad=BOX + 'difference() { solid(0, 0, size[2]); solid(inside, -1, size[2] + 1); }',
         formula=lambda p: {'volume': (40 * 30 - 34 * 24) * 20, 'faces': 10}),
    Case('outwards', 'The walls lie around the block, sharp at its edges, and end where the top was.',
         dict(kind='box', size=SIZE, open=TOP, inside=0, outside=2), occt=shell, scad=HOLLOW,
         formula=lambda p: {'volume': 44 * 34 * 22 - 40 * 30 * 20, 'faces': 11}),
    Case('both_sides', 'The walls reach into the block and out of it.',
         dict(kind='box', size=SIZE, open=TOP, inside=1, outside=2), occt=shell, scad=HOLLOW,
         formula=lambda p: {'volume': 44 * 34 * 22 - 38 * 28 * 19, 'faces': 11}),
    Case('own_thickness', 'One of the walls is thicker than the others.',
         dict(kind='box', size=SIZE, open=TOP, inside=2, outside=0, other=7), occt=own_wall,
         scad=BOX + 'difference() { solid(0, 0, size[2]); translate([inside - size[0] / 2, inside - size[1] / 2, inside]) '
                    'cube([size[0] - inside - other, size[1] - 2 * inside, size[2]]); }',
         formula=lambda p: {'volume': 40 * 30 * 20 - 31 * 26 * 18, 'faces': 11}),
    Case('closed_box', 'Without an opening the room inside is closed on all sides.',
         dict(kind='box', size=SIZE, open=[], inside=2, outside=0), occt=closed,
         scad=BOX + 'difference() { solid(0, 0, size[2]); solid(inside, inside, size[2] - inside); }',
         formula=lambda p: {'volume': 40 * 30 * 20 - 36 * 26 * 16, 'faces': 12, 'cavities': 1, 'bodies': 1}),
    Case('cup', 'A cylinder without its top, with walls on both sides.',
         dict(kind='cylinder', r=10, h=20, open=TOP, inside=1.5, outside=0.5), occt=shell, scad=CAN,
         formula=lambda p: {'volume': pi * (10.5 ** 2 * 20.5 - 8.5 ** 2 * 18.5), 'faces': 5, 'edges': 4}),
    Case('funnel', 'A cone open at both ends: the walls are cut off slantwise there.',
         dict(kind='cone', r=6, top=14, h=24, open=[[0, 0, 0], [0, 0, 24]], inside=2, outside=0), occt=shell,
         scad=FUNNEL, formula=lambda p: {'faces': 4, 'edges': 4}),
    Case('bowl', 'Half a ball without its flat side.',
         dict(kind='bowl', r=12, open=[[0, 0, 0]], inside=2, outside=0), occt=shell, scad=BOWL,
         formula=lambda p: {'volume': 2 / 3 * pi * (12 ** 3 - 10 ** 3), 'faces': 3, 'edges': 2}),
    Case('bend', 'Half a ring, open at both ends: a bent pipe.',
         dict(kind='bend', ring=20, r=6, open=[[20, 0, 0], [-20, 0, 0]], inside=1.5, outside=0), occt=shell,
         scad=BEND, formula=lambda p: {'volume': pi * 20 * ring(4.5, 6), 'faces': 4, 'edges': 4}),
    Case('wave', 'A block with a side that hangs in a bow: the skin inside is no spline any more, and it is approximated.',
         dict(kind='wave', bow=[[0, 24], [12, 29], [26, 21], [40, 26]], h=20, open=[[20, 1, 20]], inside=2, outside=0),
         occt=bowed_room, scad=WAVE, fn=(96, 192, 384),
         formula=lambda p: {'volume': under(bow_beside(p.bow, 0), 0, 40, 0) * 20 -
                            under(bow_beside(p.bow, -2), 2, 38, 2) * 18, 'faces': 11}),
    Case('larger_rounding', 'Round corners larger than the wall are round inside as well.',
         dict(kind='soft_box', size=SIZE, r=5, open=TOP, inside=2, outside=0), occt=shell, scad=ROUND,
         formula=lambda p: {'volume': rounded(40, 30, 5) * 20 - rounded(36, 26, 3) * 18}),
    Case('equal_rounding', 'Round corners as large as the wall leave a sharp corner inside.',
         dict(kind='soft_box', size=SIZE, r=2, open=TOP, inside=2, outside=0), occt=sharp_inside, scad=ROUND,
         formula=lambda p: {'volume': rounded(40, 30, 2) * 20 - 36 * 26 * 18, 'faces': 15}),
    Case('smaller_rounding', 'Round corners smaller than the wall leave a sharp corner inside.',
         dict(kind='soft_box', size=SIZE, r=2, open=TOP, inside=3, outside=0), occt=sharp_inside, scad=ROUND,
         formula=lambda p: {'volume': rounded(40, 30, 2) * 20 - 34 * 24 * 17, 'faces': 15}),
    Case('all_edges_round', 'All edges are round and smaller than the wall: the opening is as large as the flat top was.',
         dict(kind='all_soft_box', size=SIZE, r=2, open=TOP, inside=3, outside=0), occt=narrow_opening,
         scad='s = size / 2; difference() { hull() for (x = [r - s[0], s[0] - r], y = [r - s[1], s[1] - r], '
              'z = [r, size[2] - r]) translate([x, y, z]) sphere(r); '
              'translate([inside - s[0], inside - s[1], inside]) '
              'cube([size[0] - 2 * inside, size[1] - 2 * inside, size[2] - 2 * inside]); '
              'translate([r - s[0], r - s[1], size[2] - inside]) cube([size[0] - 2 * r, size[1] - 2 * r, inside + 1]); }'),
]
