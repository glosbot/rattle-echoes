# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Split body: solids and surface bodies divided by surfaces that end inside, alone or several together.

A knife is a list of rows `[id, kind, numbers...]`; rows with one id make one body. Kinds: 0 a line wall (x0 y0 x1 y1
z0 z1), 1 an arc wall (cx cy r from to z0 z1), 2 a flat four-sided piece (corner, u, v), 3 a solid block (corner, size),
4 a solid pin along z (foot, r, h), 5 a solid ball (centre, r), 6 a piece of a cone (r0 r1 h, window corner, window
size), 7 a piece of a ball (centre r, window), 8 a piece of a torus (centre R r, window), 9 a flat plate with a square
hole (z, half, half of the hole), 10 a wall on a cubic spline (four points of x y, z0 z1), 11 an endless plane (point,
normal). OpenCascade gets the same surfaces with wider limits.
"""
from math import cos, pi, radians, sin

import numpy as np

from judge import Case
import occt
from occt import (Refused, box, compound, cone, cylinder, extrude, faces, moved, polygon, sphere, torus)

from OCP.BRep import BRep_Builder, BRep_Tool
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Splitter
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeVertex
from OCP.BRepGProp import BRepGProp
from OCP.BRepPrimAPI import BRepPrimAPI_MakeSphere
from OCP.Geom import Geom_BezierCurve
from OCP.GProp import GProp_GProps
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_FORWARD, TopAbs_INTERNAL, TopAbs_EXTERNAL
from OCP.TopoDS import TopoDS, TopoDS_Iterator, TopoDS_Shell, TopoDS_Solid, TopoDS_Wire
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt

FAR = 60.0          # how much longer OpenCascade's knives are made
SLOT = 32.0         # OpenSCAD sets the parts this far apart along x


def chains(rows):
    found = {}
    for row in rows:
        found.setdefault(int(row[0]), []).append([int(row[1]), *row[2:]])
    return [found[k] for k in sorted(found)]


def arc_edge(cx, cy, r, a0, a1, z):
    circle = gp_Circ(gp_Ax2(gp_Pnt(cx, cy, z), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), r)
    return BRepBuilderAPI_MakeEdge(circle, radians(a0), radians(a1)).Edge()


def spline_edge(points, z, a, b):
    """A cubic Bezier curve from parameter a to b: new corners by the polar form, the same polynomials."""
    p = [np.array([*q, z], dtype=float) for q in points]

    def polar(us):
        d = p
        for u in us:
            d = [(1 - u) * d[i] + u * d[i + 1] for i in range(len(d) - 1)]
        return d[0]
    corners = TColgp_Array1OfPnt(1, 4)
    for i, us in enumerate(([a, a, a], [a, a, b], [a, b, b], [b, b, b])):
        corners.SetValue(i + 1, gp_Pnt(*map(float, polar(us))))
    return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(corners)).Edge()


def knife(rows, long):
    """One tool from its rows, as long as given or made longer."""
    kind = rows[0][0]
    if kind in (0, 1):
        walls = []
        for i, (k, *n) in enumerate(rows):
            free = [i == 0 and long, i == len(rows) - 1 and long]
            z0, z1 = n[-2:]
            z, h = (z0 - FAR, z1 - z0 + 2 * FAR) if long else (z0, z1 - z0)
            if k == 0:
                a, b = np.array(n[0:2], float), np.array(n[2:4], float)
                way = (b - a) / np.linalg.norm(b - a)
                a, b = a - FAR * way * free[0], b + FAR * way * free[1]
                edge = occt.line([*a, z], [*b, z])
            else:
                cx, cy, r, a0, a1 = n[:5]
                if any(free):
                    a0, a1 = 0, 360
                edge = arc_edge(cx, cy, r, min(a0, a1), max(a0, a1), z)
            walls.append(extrude(edge, (0, 0, h)))
        return walls
    k, *n = rows[0]
    if kind == 2:
        o, u, v = (np.array(n[i:i + 3], float) for i in (0, 3, 6))
        if long:
            lu, lv = np.linalg.norm(u), np.linalg.norm(v)
            o = o - FAR * u / lu - FAR * v / lv
            u, v = u * (1 + 2 * FAR / lu), v * (1 + 2 * FAR / lv)
        return [polygon([o, o + u, o + u + v, o + v])]
    if kind == 3:
        return [box(n[3:6], n[0:3])]
    if kind == 4:
        return [cylinder(n[3], n[4], n[0:3])]
    if kind == 5:
        return [sphere(n[3], n[0:3])]
    if kind in (6, 7, 8):
        if kind == 6:
            r0, r1, h = n[0:3]
            slope = (r1 - r0) / h
            whole = cone(r0 - 2 * slope, r1 + 2 * slope, h + 4, (0, 0, -2))
            window = n[3:9]
        elif kind == 7:
            whole, window = sphere(n[3], n[0:3]), n[4:10]
        else:
            whole, window = torus(n[3], n[4], n[0:3]), n[5:11]
        side = [f for f in faces(whole) if occt.BRepAdaptor_Surface(f).GetType() != occt.GeomAbs_Plane]
        if long:
            return side
        work = BRepAlgoAPI_Common(compound(side), box(window[3:6], window[0:3]))
        return faces(occt.done(work, 'window'))
    if kind == 9:
        z, half, hole = n[0:3]
        if long:
            half = FAR
        flat = polygon([[-half, -half, z], [half, -half, z], [half, half, z], [-half, half, z]])
        if long:
            return [flat]
        work = BRepAlgoAPI_Cut(flat, box([2 * hole, 2 * hole, 2], [-hole, -hole, z - 1]))
        return faces(occt.done(work, 'hole'))
    if kind == 10:
        points, z0, z1 = [n[0:2], n[2:4], n[4:6], n[6:8]], n[8], n[9]
        z, h = (z0 - FAR, z1 - z0 + 2 * FAR) if long else (z0, z1 - z0)
        edge = spline_edge(points, z, *((-1.5, 2.5) if long else (0, 1)))
        return [extrude(edge, (0, 0, h))]
    if kind == 11:
        p, d = np.array(n[0:3], float), np.array(n[3:6], float)
        d /= np.linalg.norm(d)
        x = np.cross(d, [1, 0, 0] if abs(d[0]) < 0.9 else [0, 1, 0])
        x /= np.linalg.norm(x)
        y = np.cross(d, x)
        return [polygon([p + FAR * (a * x + b * y) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])]
    raise ValueError('no knife of kind %d' % kind)


def split(objects, tools):
    work, one, two = BRepAlgoAPI_Splitter(), TopTools_ListOfShape(), TopTools_ListOfShape()
    for s in objects:
        one.Append(s)
    for s in tools:
        two.Append(s)
    work.SetArguments(one)
    work.SetTools(two)
    return occt.done(work, 'split')


def clean_face(face):
    """A face without the edges that only hang into it."""
    builder = BRep_Builder()
    new = TopoDS.Face_s(face.EmptyCopied())
    new.Orientation(TopAbs_FORWARD)
    wires = TopoDS_Iterator(face.Oriented(TopAbs_FORWARD), False)
    while wires.More():
        wire, count = TopoDS_Wire(), 0
        builder.MakeWire(wire)
        edges = TopoDS_Iterator(wires.Value(), False)
        while edges.More():
            if edges.Value().Orientation() not in (TopAbs_INTERNAL, TopAbs_EXTERNAL):
                builder.Add(wire, edges.Value())
                count += 1
            edges.Next()
        if count and wires.Value().Orientation() not in (TopAbs_INTERNAL, TopAbs_EXTERNAL):
            wire.Orientation(wires.Value().Orientation())
            wire.Closed(True)
            builder.Add(new, wire)
        wires.Next()
    new.Orientation(face.Orientation())
    return new


def clean(solid):
    """A solid without the faces and edges that only hang into it."""
    builder, made = BRep_Builder(), TopoDS_Solid()
    builder.MakeSolid(made)
    shells = TopoDS_Iterator(solid)
    while shells.More():
        shell, new, count = TopoDS_Iterator(shells.Value()), TopoDS_Shell(), 0
        builder.MakeShell(new)
        while shell.More():
            if shell.Value().Orientation() not in (TopAbs_INTERNAL, TopAbs_EXTERNAL):
                builder.Add(new, clean_face(TopoDS.Face_s(shell.Value())))
                count += 1
            shell.Next()
        if count and shells.Value().Orientation() not in (TopAbs_INTERNAL, TopAbs_EXTERNAL):
            new.Closed(True)
            new.Orientation(shells.Value().Orientation())
            builder.Add(made, new)
        shells.Next()
    return made


def target(p):
    at = getattr(p, 'at', None)
    size = getattr(p, 'size', None)
    return box(size, at) if size else None


def solid_parts(p):
    body = target(p)
    if body is None:
        raise Refused('split: there is no body')
    long = bool(getattr(p, 'extend', 0))
    tools = [f for rows in chains(p.tools) for f in knife(rows, long)]
    pieces = occt.solids(split([body], tools))
    found = [clean(s) for s in pieces]
    if getattr(p, 'must_split', 0) and len(found) < 2:
        raise Refused('split: the knife ends inside and nothing is divided')
    return found


def sheet_parts(p):
    if not getattr(p, 'sheet', None):
        raise Refused('split: there is no body')
    body = [f for rows in chains(p.sheet) for f in knife(rows, False)]
    long = bool(getattr(p, 'extend', 0))
    tools = [f for rows in chains(p.tools) for f in knife(rows, long and rows[0][0] not in (3, 4, 5))]
    made = split(body, tools)
    found = faces(made)
    cutting = compound([f for t in tools for f in occt.parts(t, TopAbs_FACE)])
    group = list(range(len(found)))

    def top(i):
        while group[i] != i:
            i = group[i]
        return i
    owner = []
    for i, face in enumerate(found):
        for edge in occt.parts(face, TopAbs_EDGE):
            if BRep_Tool.Degenerated_s(edge):
                continue
            curve = occt.BRepAdaptor_Curve(edge)
            a, b = curve.FirstParameter(), curve.LastParameter()
            spots = [curve.Value(a + (b - a) * t) for t in (0.21, 0.5, 0.83)]
            if all(occt.distance(BRepBuilderAPI_MakeVertex(q).Vertex(), cutting) < 1e-6 for q in spots):
                continue
            for other, seen in owner:
                if seen.IsSame(edge):
                    group[top(i)] = top(other)
                    break
            else:
                owner.append((i, edge))
    lumps = {}
    for i, face in enumerate(found):
        lumps.setdefault(top(i), []).append(face)
    if not long and getattr(p, 'must_split', 0) and len(lumps) < 2:
        raise Refused('split: the knife ends inside and nothing is divided')
    return [compound(f) for f in lumps.values()]


def key(size, centre):
    return (-round(size, 3), *(round(x, 3) for x in centre))


def still_apart(shape):
    """How many pairs of flat neighbours in one plane OpenCascade has left. It does not join two that meet in the line in
    which a round face touches both; by the README they are one face, and the smooth line between them is no edge."""
    flat, pairs = [], 0
    for face in faces(shape):
        surface = occt.BRepAdaptor_Surface(face)
        if surface.GetType() == occt.GeomAbs_Plane:
            place = surface.Plane()
            axis, foot = place.Axis().Direction(), place.Location()
            n = np.array([axis.X(), axis.Y(), axis.Z()])
            flat.append((n, n @ [foot.X(), foot.Y(), foot.Z()], occt.parts(face, TopAbs_EDGE)))
    for i, (n, d, edges) in enumerate(flat):
        for m, e, others in flat[:i]:
            same = abs(abs(n @ m) - 1) < 1e-12 and abs(d - e * np.sign(n @ m)) < 1e-9
            pairs += bool(same and any(a.IsSame(b) for a in edges for b in others))
    return pairs


def numbers(p, found, solid):
    """The number of parts and, for each in the same order as on our side, size, centre, faces and edges."""
    each = [occt.measure(s) for s in found]
    if any(int(row[1]) == 10 for row in p.tools):
        # OpenCascade's adaptive integration of the area of a spline wall is wrong by 6e-5 (OpenSCAD and the length of
        # the curve agree on that); its other method, without a tolerance, is right to 4e-6.
        for m, s in zip(each, found):
            props = GProp_GProps()
            BRepGProp.SurfaceProperties_s(s, props, False, False)
            m['area'] = props.Mass()
    if solid:
        for m, s in zip(each, found):
            again = still_apart(occt.merged(s))
            m['faces'], m['edges'] = m['faces'] - again, m['edges'] - again
    size = 'volume' if solid else 'area'
    each.sort(key=lambda m: key(m[size], m['centre']))
    out = {'parts': len(each)}
    for i, m in enumerate(each, 1):
        out.update({'x%d' % i: m['centre'][0], 'y%d' % i: m['centre'][1], 'z%d' % i: m['centre'][2],
                    'area%d' % i: m['area'], 'f%d' % i: m['faces'], 'e%d' % i: m['edges']})
        if solid:
            out.update({'volume%d' % i: m['volume'], 'c%d' % i: m['cavities']})
    return out


def two_balls(p):
    """Booleans one by one, with the axes of the balls along the line between them: with axes along z, OpenCascade leaves
    out the circle in which these two balls cross."""
    body = target(p)
    one, two = (BRepPrimAPI_MakeSphere(occt.frame(row[2:5], (1, 0, 0)), float(row[5])).Shape() for row in p.tools)
    found = [occt.common(body, one, two), occt.cut(occt.common(body, one), two), occt.cut(occt.common(body, two), one),
             occt.cut(body, one, two)]
    return numbers(p, found, True)


def one_part(p, found):
    each = [(occt.measure(s), s) for s in found]
    each.sort(key=lambda m: key(m[0]['volume'], m[0]['centre']))
    return each[int(p.part) - 1][1]


def measure_slots(shift, flat):
    """What OpenSCAD's answer, with the parts set apart along x, says about each of them."""
    def means(m):
        slots = {}
        for loops in m.mesh.faces:
            number = int(np.floor((np.mean(loops[0][:, 0]) + SLOT / 2) / SLOT))
            slots.setdefault(number, []).append(loops)
        each = []
        for number, own in slots.items():
            corners = np.concatenate([l for f in own for l in f])
            middle = (corners.min(axis=0) + corners.max(axis=0)) / 2
            six, first, area = 0.0, np.zeros(3), 0.0
            for loops in own:
                turn = np.zeros(3)
                for loop in loops:
                    a, b, c = loop[0] - middle, loop[1:-1] - middle, loop[2:] - middle
                    d = np.cross(b, c) @ a
                    six += d.sum()
                    first += (d[:, None] * (a + b + c)).sum(axis=0)
                    turn += np.cross(b - a, c - a).sum(axis=0)
                area += np.linalg.norm(turn) / 2
            centre = first / (4 * six) + middle - [number * SLOT, 0, 0] + shift
            each.append((six / 6, area, centre))
        each.sort(key=lambda e: key(e[0], e[2]))
        out = {'parts': m.bodies}
        for i, (volume, area, centre) in enumerate(each, 1):
            out.update({'volume%d' % i: volume, 'area%d' % i: area})
            if flat:
                out.update({'x%d' % i: centre[0], 'y%d' % i: centre[1], 'z%d' % i: centre[2]})
        return out
    return means


def scad_parts(regions):
    """The body is `b()`; every region is a text that makes one part of it."""
    return ''.join('translate([%g, 0, 0]) %s\n' % (i * SLOT, r) for i, r in enumerate(regions))


def known(volumes):
    return lambda p: {'parts': len(volumes), **{'volume%d' % (i + 1): v for i, v in enumerate(sorted(volumes,
                                                                                                reverse=True))}}


# Shapes of the cases

BLOCK = dict(at=[-10, -10, 0], size=[20, 20, 10])
BODY = 'module b() { translate(at) cube(size); }\n'
ORIGIN_BODY = 'module b() { cube(size); }\n'


def longer(name, why, tools, regions, volumes, flat=True, shift=(0, 0, 0), body=BODY, **given):
    given = dict(BLOCK, tools=tools, extend=1) | given
    scad = None if regions is None else body + scad_parts(regions)
    return Case(name, why, given, occt=lambda p: numbers(p, solid_parts(p), True), scad=scad,
                no_scad=None if regions is not None else 'OpenSCAD cannot say which of two parts is meant',
                scad_is=None if regions is None else measure_slots(np.array(shift, float), flat),
                formula=None if volumes is None else known(volumes))


def shaped(name, why, tools, part, region, **given):
    given = dict(BLOCK, tools=tools, extend=1, part=part) | given
    return Case(name, why, given, occt=lambda p: one_part(p, solid_parts(p)), scad=BODY + region)


def both(region):
    return ['intersection() { b(); %s }' % region, 'difference() { b(); %s }' % region]


def wall_rows(points, z0, z1, number=0):
    return [[number, 0, *a, *b, z0, z1] for a, b in zip(points, points[1:])]


def arc_row(cx, cy, r, a0, a1, z0, z1, number=0):
    return [number, 1, cx, cy, r, a0, a1, z0, z1]


def rect_row(corner, u, v, number=0):
    return [number, 2, *corner, *u, *v]


ANGLE = wall_rows([(-3, 2), (2, 2), (2, -3)], 3, 6)
U_WALL = wall_rows([(-3, 6), (-3, -2), (3, -2), (3, 6)], 3, 6)
SPLINE = [(-3, 0), (-1, 2), (1, -2), (3, 1)]
WINDOW = [1, 1, 3, 8, 8, 2]


def spline_volumes():
    """Under y(t) = 6t - 18t^2 + 13t^3 with x = -3 + 6t in the block from -10 to 10."""
    def root(y):
        r = np.roots([13, -18, 6, -y])
        return float(r[abs(r.imag) < 1e-9].real[0])
    a, b = root(-10), root(10)
    primitive = lambda t: 3 * t ** 2 - 6 * t ** 3 + 13 / 4 * t ** 4
    below = 6 * (primitive(b) - primitive(a) + 10 * (b - a)) + 20 * (10 - (-3 + 6 * b))
    return [10 * below, 10 * (400 - below)]




def spline_region():
    """The side below the curve, with corners exactly where the curve leaves the block, so that the facets converge."""
    ends = [-1, *(float(r.real) for y in (-10, 10) for r in np.roots([13, -18, 6, -y]) if abs(r.imag) < 1e-9), 2]
    pieces = ', '.join('[for (i = [0 : $fn - 1]) %r + i * %r / $fn]' % (a, b - a) for a, b in zip(ends, ends[1:]))
    return ('translate([0, 0, -1]) linear_extrude(12) polygon(concat([for (t = concat(%s, [2])) '
            '[-3 + 6 * t, 13 * t * t * t - 18 * t * t + 6 * t]], [[30, 200], [30, -200]]));' % pieces)


SPLINE_REGION = spline_region()


def spline_areas():
    """Both parts are prisms 10 mm high: two times the cross section and 10 times its outline."""
    def root(y):
        r = np.roots([13, -18, 6, -y])
        return float(r[abs(r.imag) < 1e-9].real[0])
    a, b = root(-10), root(10)
    nodes, weights = np.polynomial.legendre.leggauss(60)
    t = (a + b) / 2 + (b - a) / 2 * nodes
    length = float((b - a) / 2 * (weights * np.hypot(6, 39 * t * t - 36 * t + 6)).sum())
    low, high = -3 + 6 * a, -3 + 6 * b
    below, above = spline_volumes()
    return [below / 5 + 10 * (length + (10 - low) + 20 + (10 - high)),
            above / 5 + 10 * (length + (low + 10) + 20 + (high + 10))]


def spline_formula(p):
    pairs = sorted(zip(spline_volumes(), spline_areas()), reverse=True)
    return {'parts': 2, **{'volume%d' % (i + 1): v for i, (v, _a) in enumerate(pairs)},
            **{'area%d' % (i + 1): a for i, (_v, a) in enumerate(pairs)}}
CONE_REGION = 'cylinder(r1 = 2, r2 = 7, h = 10);'
CONE_VOLUME = pi * 10 / 3 * (4 + 14 + 49)
BALL_REGION = 'translate([0, 0, 5]) sphere(4);'
BALL_VOLUME = 4 / 3 * pi * 64
TORUS_REGION = 'translate([0, 0, 5]) rotate_extrude() translate([5, 0]) circle(2);'
TORUS_VOLUME = 2 * pi ** 2 * 5 * 4
LINE_ARC = [[0, 0, -3, -4, 0, -4, 3, 6], arc_row(0, 0, 4, -90, 0, 3, 6), [0, 0, 4, 0, 4, 3, 3, 6]]
LINE_ARC_REGION = ('translate([0, 0, -1]) linear_extrude(12) union() { translate([-20, -4]) square([20, 30]); '
                   'translate([0, 0]) square([4, 30]); intersection() { circle(4); translate([0, -4]) square(4); } }')
LINE_ARC_VOLUME = 10 * (180 + 4 * pi)

CASES = [
    # A knife that ends inside and is made longer: feature::split
    longer('longer_small_plane', 'A small flat piece in a block is made longer on all four sides.',
           [rect_row([4, 3, 2], [0, 3, 0], [0, 0, 3])], both('translate([-20, -20, -20]) cube([24, 40, 40]);'),
           [400, 600], at=[0, 0, 0], size=[10, 10, 10]),
    longer('longer_slanted_piece', 'A small flat piece aslant: its plane x + z = 4 cuts a corner off.',
           [rect_row([1, 4, 3], [1, 0, -1], [0, 2, 0])],
           both('rotate([90, 0, 0]) translate([0, 0, -30]) linear_extrude(60) polygon([[-1, -1], [5, -1], [-1, 5]]);'),
           [80, 920], at=[0, 0, 0], size=[10, 10, 10]),
    longer('longer_angle', 'Two walls in an angle: each goes on past its free end, not past the corner.',
           ANGLE, both('translate([-30, -30, -20]) cube([32, 32, 60]);'), [1440, 2560]),
    longer('longer_three_walls', 'Three walls in a U: the middle one is held between its neighbours.',
           U_WALL, both('translate([-3, -2, -20]) cube([6, 40, 60]);'), [720, 3280]),
    longer('longer_part_of_tube', 'A part of a tube goes on around its axis.',
           [arc_row(0, 0, 5, 17, 110, 3, 6)], both('translate([0, 0, -5]) cylinder(r = 5, h = 20);'),
           [250 * pi, 4000 - 250 * pi], flat=False),
    longer('longer_part_of_cone', 'A piece of a cone goes on to both ends of the block.',
           [[0, 6, 2, 7, 10, *WINDOW]], both(CONE_REGION), [CONE_VOLUME, 4000 - CONE_VOLUME], flat=False),
    longer('longer_part_of_ball', 'A piece of a ball becomes the whole ball: a part and a cavity.',
           [[0, 7, 0, 0, 5, 4, *WINDOW]], both(BALL_REGION), [BALL_VOLUME, 4000 - BALL_VOLUME], flat=False),
    longer('longer_part_of_torus', 'A piece of a torus becomes the whole ring inside the block.',
           [[0, 8, 0, 0, 5, 5, 2, *WINDOW]], both(TORUS_REGION), [TORUS_VOLUME, 4000 - TORUS_VOLUME], flat=False),
    longer('longer_holed_knife', 'A plate with a hole goes on outwards and into its hole.',
           [[0, 9, 4, 5, 1]], both('translate([-30, -30, -20]) cube([60, 60, 24]);'), [1600, 2400]),
    longer('longer_large_enough', 'A knife that already sticks out on all sides needs nothing.',
           [rect_row([4, -20, -5], [0, 40, 0], [0, 0, 20])], both('translate([-30, -30, -20]) cube([34, 60, 60]);'),
           [2800, 1200]),
    longer('longer_outside_passes', 'A knife wholly beside the block whose longer form passes through it.',
           [rect_row([4, 30, 20], [0, 5, 0], [0, 0, 5])], both('translate([-30, -30, -20]) cube([34, 60, 60]);'),
           [2800, 1200]),
    longer('longer_outside_misses', 'A knife beside the block whose longer form misses it: the block alone.',
           [rect_row([30, 30, 20], [0, 5, 0], [0, 0, 5])], ['b();'], [4000]),
    longer('longer_line_arc_line', 'A line that passes smoothly into an arc and on into a line.',
           LINE_ARC, both(LINE_ARC_REGION), [LINE_ARC_VOLUME, 4000 - LINE_ARC_VOLUME], flat=False),
    longer('longer_line_into_arc', 'A line passes smoothly into an arc that ends inside: the arc goes all round.',
           [[0, 0, -3, -4, 0, -4, 3, 6], arc_row(0, 0, 4, -90, 0, 3, 6)],
           both('translate([0, 0, -5]) cylinder(r = 4, h = 20);'), [160 * pi, 4000 - 160 * pi], flat=False),
    longer('longer_spline_wall', 'A wall on a spline goes on with the same polynomials.',
           [[0, 10, *[x for q in SPLINE for x in q], 3, 6]], both(SPLINE_REGION), None, flat=False),
    longer('longer_far_away', 'The angle of two walls about 5000 mm from the origin.',
           wall_rows([(4997, 5002), (5002, 5002), (5002, 4997)], 5003, 5006),
           both('translate([-30, -30, -20]) cube([32, 32, 60]);'), [1440, 2560], at=[4990, 4990, 5000],
           shift=(5000, 5000, 5000), body='module b() { translate([-10, -10, 0]) cube(size); }\n'),
    longer('longer_tiny_piece', 'A piece of 0.015625 mm in a block of 20 mm is still made longer.',
           [rect_row([1, 3, 2], [0, 0.015625, 0], [0, 0, 0.015625])],
           both('translate([-30, -30, -20]) cube([31, 60, 60]);'), [2200, 1800]),
    Case('longer_without_extend', 'The same small piece without `extend` is refused.',
         dict(BLOCK, tools=[rect_row([4, 3, 2], [0, 3, 0], [0, 0, 3])], extend=0, must_split=1),
         occt=lambda p: compound(solid_parts(p)), refused=True),
    Case('longer_empty_body', 'A body that is empty is refused.',
         dict(tools=[rect_row([4, 3, 2], [0, 3, 0], [0, 0, 3])], extend=1),
         occt=lambda p: compound(solid_parts(p)), refused=True),
    shaped('longer_shape_of_cone', 'The part of the block outside the cone, with all its faces.',
           [[0, 6, 2, 7, 10, *WINDOW]], 1, 'difference() { b(); %s }' % CONE_REGION),
    shaped('longer_shape_of_torus', 'The ring that the longer torus cuts out of the block.',
           [[0, 8, 0, 0, 5, 5, 2, *WINDOW]], 2, 'intersection() { b(); %s }' % TORUS_REGION),
    shaped('longer_shape_of_line_arc', 'One side of the line, arc and line wall, with all its faces.',
           LINE_ARC, 1, 'difference() { b(); %s }' % LINE_ARC_REGION),
    shaped('longer_shape_of_spline', 'One side of the longer spline wall, with its spline face.',
           [[0, 10, *[x for q in SPLINE for x in q], 3, 6]], 1, 'intersection() { b(); %s }' % SPLINE_REGION),
]
# The area of this wall: see `numbers`. The judge measures a shape with the method that is off.
CASES[-1].formula = lambda p: {'volume': max(spline_volumes()), 'area': max(spline_areas())}
CASES[-1].wider = {'area': 1e-4}
CASES[-1].wider_why = ('OpenCascade integrates the area of the spline wall adaptively and is off by 6e-5; the length of '
                       'the curve (formula) and OpenSCAD agree')
next(c for c in CASES if c.name == 'longer_spline_wall').formula = spline_formula


# Several surfaces that divide only together: body::partition::split_solid

def together(name, why, tools, regions, volumes, flat=True, shift=(0, 0, 0), body=BODY, **given):
    return longer(name, why, tools, regions, volumes, flat, shift, body, extend=0, **given)


def many(rows_by_wall):
    return [[i, *row[1:]] for i, rows in enumerate(rows_by_wall) for row in rows]


def slab(x0, y0, x1, y1):
    return 'translate([%g, %g, -20]) cube([%g, %g, 60]);' % (x0, y0, x1 - x0, y1 - y0)


L_WALLS = many([wall_rows([(4, -11), (4, 6)], -1, 11), wall_rows([(-11, 6), (4, 6)], -1, 11)])
HASH = many([wall_rows([(-3, -6), (-3, 6)], -1, 11), wall_rows([(3, -6), (3, 6)], -1, 11),
             wall_rows([(-6, -2), (6, -2)], -1, 11), wall_rows([(-6, 2), (6, 2)], -1, 11)])
CROSS = many([wall_rows([(2, -11), (2, 11)], -1, 11), wall_rows([(-11, -4), (11, -4)], -1, 11)])
CASES += [
    together('together_angle', 'Two walls that each end inside divide the block only together.',
             L_WALLS, both(slab(-30, -30, 4, 6)), [2240, 1760]),
    together('together_one_alone', 'One wall of them alone ends inside and divides nothing.',
             wall_rows([(4, -11), (4, 6)], -1, 11), ['b();'], [4000]),
    together('together_four_walls', 'Four walls that stick out beyond each other enclose a chimney.',
             HASH, both(slab(-3, -2, 3, 2)), [240, 3760]),
    together('together_crossing', 'Two walls right through that cross: four parts.',
             CROSS, ['intersection() { b(); %s }' % slab(*s) for s in
                     ((-30, -30, 2, -4), (2, -30, 30, -4), (-30, -4, 2, 30), (2, -4, 30, 30))],
             [720, 480, 1680, 1120]),
    together('together_touching_ends', 'Walls that end exactly on each other, in a T.',
             many([wall_rows([(2, -11), (2, 11)], -1, 11), wall_rows([(2, 3), (11, 3)], -1, 11)]),
             ['intersection() { b(); %s }' % slab(*s) for s in
              ((-30, -30, 2, 30), (2, -30, 30, 3), (2, 3, 30, 30))], [2400, 1040, 560]),
    together('together_narrow_gap', 'Two walls that miss each other by 0.015625 mm leave one part.',
             many([wall_rows([(4, -11), (4, 5.984375)], -1, 11), wall_rows([(-11, 6), (4, 6)], -1, 11)]),
             ['b();'], [4000]),
    together('together_two_halves_of_a_tube', 'Two half tubes make a full one.',
             many([[arc_row(0, 0, 5, 0, 180, -1, 11)], [arc_row(0, 0, 5, 180, 360, -1, 11)]]),
             both('translate([0, 0, -5]) cylinder(r = 5, h = 20);'), [250 * pi, 4000 - 250 * pi], flat=False),
    together('together_tube_and_wall', 'A tube and a wall through its axis: two half pins and two halves of the rest.',
             many([[arc_row(0, 0, 5, 0, 360, -1, 11)], wall_rows([(-11, 0), (11, 0)], -1, 11)]),
             ['%s() { intersection() { b(); %s } translate([0, 0, -5]) cylinder(r = 5, h = 20); }' % (op, slab(*s))
              for op in ('intersection', 'difference') for s in ((-30, -30, 30, 0), (-30, 0, 30, 30))],
             [125 * pi, 125 * pi, 2000 - 125 * pi, 2000 - 125 * pi], flat=False),
    together('together_tangent_wall', 'A wall that touches a tube along a line.',
             many([[arc_row(0, 0, 5, 0, 360, -1, 11)], wall_rows([(5, -11), (5, 11)], -1, 11)]),
             ['intersection() { b(); translate([0, 0, -5]) rotate([0, 0, 1]) cylinder(r = 5, h = 20); }',
              'difference() { intersection() { b(); %s } translate([0, 0, -5]) rotate([0, 0, 1]) '
              'cylinder(r = 5, h = 20); }'
              % slab(-30, -30, 5, 30), 'intersection() { b(); %s }' % slab(5, -30, 30, 30)],
             [250 * pi, 3000 - 250 * pi, 1000], flat=False),
    together('together_solid_and_wall', 'A round pin as a tool beside a wall that ends in it.',
             many([[[0, 4, 0, 0, -1, 4, 12]], wall_rows([(0, 0), (11, 0)], -1, 11)]),
             ['intersection() { b(); translate([0, 0, -1]) cylinder(r = 4, h = 12); }',
              'difference() { b(); translate([0, 0, -1]) cylinder(r = 4, h = 12); }'],
             [160 * pi, 4000 - 160 * pi], flat=False),
    together('together_two_balls', 'Two balls that cross, as tools: round on round.',
             [[0, 5, -2, 0, 5, 4], [1, 5, 2, 0, 5, 4]],
             ['%s() { intersection() { b(); translate([-2, 0, 5]) sphere(4); } translate([2, 0, 5]) sphere(4); }' % op
              for op in ('intersection', 'difference')] +
             ['difference() { intersection() { b(); translate([2, 0, 5]) sphere(4); } translate([-2, 0, 5]) '
              'sphere(4); }', 'difference() { b(); translate([-2, 0, 5]) sphere(4); translate([2, 0, 5]) sphere(4); }'],
             [80 * pi / 3, 176 * pi / 3, 176 * pi / 3, 4000 - 144 * pi], flat=False),
    together('together_far_away', 'The two walls in an angle about 5000 mm from the origin.',
             many([wall_rows([(5004, 4989), (5004, 5006)], 4999, 5011),
                   wall_rows([(4989, 5006), (5004, 5006)], 4999, 5011)]),
             both(slab(-30, -30, 4, 6)), [2240, 1760], at=[4990, 4990, 5000], shift=(5000, 5000, 5000),
             body='module b() { translate([-10, -10, 0]) cube(size); }\n'),
    Case('together_empty_body', 'A body that is empty is refused.',
         dict(tools=wall_rows([(4, -11), (4, 6)], -1, 11)), occt=lambda p: compound(solid_parts(p)), refused=True),
    shaped('together_shape_of_rest', 'The block around the four walls, with all its faces.',
           HASH, 1, 'difference() { b(); %s }' % slab(-3, -2, 3, 2), extend=0),
]


# Surface bodies split: feature::split

def sheet(name, why, sheet_rows, tools, areas, extend=0, **given):
    return Case(name, why, dict(sheet=sheet_rows, tools=tools, extend=extend, **given),
                occt=lambda p: numbers(p, sheet_parts(p), False), no_scad='OpenSCAD has no surfaces',
                formula=None if areas is None else lambda p: {
                    'parts': len(areas), **{'area%d' % (i + 1): a for i, a in enumerate(sorted(areas, reverse=True))}})


FLAT = [rect_row([-10, -8, 2], [20, 0, 0], [0, 16, 0])]
TUBE = [arc_row(0, 0, 5, 0, 360, 0, 12)]


def plane_row(point, normal):
    return [0, 11, *point, *normal]


CASES += [
    sheet('sheet_flat_by_plane', 'A flat sheet by a plane.', FLAT, [plane_row([3, 0, 0], [1, 0, 0])], [208, 112]),
    sheet('sheet_flat_by_block', 'A solid block inside a flat sheet: the part in it and the frame around.',
          FLAT, [[0, 3, -2, -3, 0, 5, 7, 4]], [285, 35]),
    sheet('sheet_flat_by_pin', 'A round pin through a flat sheet: a disc and a plate with a hole.',
          FLAT, [[0, 4, 1, 1, 0, 3, 5]], [320 - 9 * pi, 9 * pi]),
    sheet('sheet_flat_by_ball', 'A ball through a flat sheet: the circle of radius 4 off its middle.',
          FLAT, [[0, 5, 0, 0, 5, 5]], [320 - 16 * pi, 16 * pi]),
    sheet('sheet_tube_by_plane', 'A tube by a plane square to it.', TUBE, [plane_row([0, 0, 4], [0, 0, 1])],
          [80 * pi, 40 * pi]),
    sheet('sheet_tube_aslant', 'A tube by a plane aslant: the edge is an ellipse.', TUBE,
          [plane_row([0, 0, 5], [1, 0, 2])], [70 * pi, 50 * pi]),
    sheet('sheet_angle_by_plane', 'Two walls in an angle by a plane that cuts one of them.',
          wall_rows([(0, 0), (8, 0), (8, 6)], 0, 5), [plane_row([3, 0, 0], [1, 0, 0])], [55, 15]),
    sheet('sheet_by_wall', 'A flat sheet by a wall that goes through it.', FLAT,
          wall_rows([(-4, -12), (-4, 12)], -1, 5), [96, 224]),
    sheet('sheet_by_angle', 'A flat sheet by an angle of two walls that reaches beyond it.', FLAT,
          wall_rows([(-12, 1), (2, 1), (2, 12)], -1, 5), [84, 236]),
    sheet('sheet_by_short_wall', 'A wall that ends inside the sheet goes on and divides it.', FLAT,
          wall_rows([(-4, -2), (-4, 2)], 1, 3), [96, 224], extend=1),
    sheet('sheet_by_short_angle', 'An angle that ends inside the sheet goes on past its free ends.', FLAT,
          wall_rows([(-3, 1), (2, 1), (2, 5)], 1, 3), [84, 236], extend=1),
    sheet('sheet_by_part_of_tube', 'A part of a tube that ends inside goes on around.', FLAT,
          [arc_row(0, 0, 4, 10, 100, 1, 3)], [320 - 16 * pi, 16 * pi], extend=1),
    sheet('sheet_missed', 'A plane beside the sheet: the sheet alone.', FLAT, [plane_row([30, 0, 0], [1, 0, 0])],
          [320]),
    sheet('sheet_at_its_edge', 'A plane along the edge of the sheet divides nothing.', FLAT,
          [plane_row([10, 0, 0], [1, 0, 0])], [320]),
    sheet('sheet_tiny_on_large', 'A pin of radius 0.01 mm through a sheet of 1000 mm.',
          [rect_row([-500, -500, 2], [1000, 0, 0], [0, 1000, 0])], [[0, 4, 1, 1, 0, 0.01, 5]],
          [1e6 - pi * 1e-4, pi * 1e-4]),
    sheet('sheet_far_away', 'A flat sheet by a plane, 5000 mm from the origin.',
          [rect_row([4990, 4992, 5002], [20, 0, 0], [0, 16, 0])], [plane_row([5003, 5000, 5002], [1, 0, 0])], [208, 112]),
    Case('sheet_short_wall_kept', 'A wall that ends inside the sheet, without `extend`, is refused.',
         dict(sheet=FLAT, tools=wall_rows([(-4, -12), (-4, 2)], 1, 3), extend=0, must_split=1),
         occt=lambda p: compound(sheet_parts(p)), refused=True),
    Case('sheet_empty_body', 'A body that is empty is refused.',
         dict(tools=[plane_row([3, 0, 0], [1, 0, 0])]), occt=lambda p: compound(sheet_parts(p)), refused=True),
]
next(c for c in CASES if c.name == 'together_two_balls').occt = two_balls
# OpenSCAD does not come within 1e-5 of the lens of two crossing balls: 1.2e-5 off with 128 facets a turn, and finer
# ones take longer than the judge waits. OpenCascade and the formula judge it.
two = next(c for c in CASES if c.name == 'together_two_balls')
two.scad, two.scad_is, two.no_scad = None, None, 'the facets of two crossing balls do not reach the limit in time'
