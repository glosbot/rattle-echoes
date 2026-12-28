# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the cases of the sweeps share: paths and outlines written as numbers, for OpenCascade and for OpenSCAD.

A path is a list of pieces: [1, a, b] a line, [2, a, m, b] an arc from a through m to b, [3, a, b, c, d] a curve of
degree 3 with four control points, [4, r, pitch, turns] a right-handed screw around z that begins in (r, 0, 0). Points
are three numbers each. An outline is a list of rings, the outer one first: [0, x, y, x, y, ...] corners, [1, r, x, y] a
circle, [2, a, b, r] a rectangle around the origin with round corners. Open ones for surfaces are [3, x, y, x, y, ...]
lines and [4, r, a, b] an arc around the origin between two angles in degrees. A place is an origin, a normal and an x axis.
A guiding surface is [0, x, y, z] a plane with this normal, [1, r] a cylinder around z, [2, r] a ball around the origin
or [3, a, b] a ring around z.
"""
import math

import numpy as np

from judge import Case
from openscad import literal
from occt import (Refused, TopAbs_EDGE, TopAbs_SOLID, common, cut, done, extrude, join, parts, revolve, spot)
from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                BRepBuilderAPI_MakeWire, BRepBuilderAPI_TransitionMode)
from OCP.BRepFill import BRepFill_TypeOfContact
from OCP.BRepLib import BRepLib
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell, BRepOffsetAPI_ThruSections
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import (Geom_BezierCurve, Geom_CylindricalSurface, Geom_Plane, Geom_SphericalSurface,
                      Geom_ToroidalSurface)
from OCP.Geom2d import Geom2d_Line
from OCP.Law import Law_Linear
from OCP.ShapeFix import ShapeFix_Edge
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.gp import gp_Ax2, gp_Ax3, gp_Circ, gp_Dir, gp_Dir2d, gp_Pnt, gp_Pnt2d

FLOOR = [0, 0, 0, 0, 0, 1, 1, 0, 0]
CUT = BRepBuilderAPI_TransitionMode.BRepBuilderAPI_RightCorner
ROUND = BRepBuilderAPI_TransitionMode.BRepBuilderAPI_RoundCorner
AS_IT_IS = BRepBuilderAPI_TransitionMode.BRepBuilderAPI_Transformed
FREE, TOUCH, BORDER = (BRepFill_TypeOfContact.BRepFill_NoContact, BRepFill_TypeOfContact.BRepFill_Contact,
                       BRepFill_TypeOfContact.BRepFill_ContactOnBorder)


def three(numbers):
    return [numbers[i:i + 3] for i in range(0, len(numbers), 3)]


def edge(piece):
    kind, rest = piece[0], piece[1:]
    if kind == 1:
        return BRepBuilderAPI_MakeEdge(*map(spot, three(rest))).Edge()
    if kind == 2:
        return BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(*map(spot, three(rest))).Value()).Edge()
    if kind == 3:
        poles = TColgp_Array1OfPnt(1, 4)
        for i, p in enumerate(three(rest)):
            poles.SetValue(i + 1, spot(p))
        return BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge()
    r, pitch, turns = rest
    wall = Geom_CylindricalSurface(gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), float(r))
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(2 * math.pi, float(pitch)))
    made = BRepBuilderAPI_MakeEdge(line, wall, 0.0, turns * math.hypot(2 * math.pi, pitch)).Edge()
    BRepLib.BuildCurves3d_s(made)
    return made


def wire(edges):
    maker = BRepBuilderAPI_MakeWire()
    for e in edges:
        maker.Add(e)
    if not maker.IsDone():
        raise Refused('the wire does not hang together')
    return maker.Wire()


def spine(path):
    return wire([edge(piece) for piece in path])


def axes(place):
    o, z, x = (np.array(v, dtype=float) for v in three(place))
    z = z / np.linalg.norm(z)
    y = np.cross(z, x)
    y = y / np.linalg.norm(y)
    return o, np.cross(y, z), y, z


def ring(outline, place):
    """One ring of an outline as a wire in space."""
    o, x, y, z = axes(place)

    def at(u, v):
        return gp_Pnt(*map(float, o + x * u + y * v))

    def around(u, v, r):
        return gp_Circ(gp_Ax2(at(u, v), gp_Dir(*z), gp_Dir(*x)), float(r))
    kind, rest = outline[0], outline[1:]
    if kind == 1:
        return wire([BRepBuilderAPI_MakeEdge(around(rest[1], rest[2], rest[0])).Edge()])
    if kind == 0:
        corners = [at(*rest[i:i + 2]) for i in range(0, len(rest), 2)]
        return wire([BRepBuilderAPI_MakeEdge(a, b).Edge() for a, b in zip(corners, corners[1:] + corners[:1])])
    if kind == 3:
        corners = [at(*rest[i:i + 2]) for i in range(0, len(rest), 2)]
        return wire([BRepBuilderAPI_MakeEdge(a, b).Edge() for a, b in zip(corners, corners[1:])])
    if kind == 4:
        return wire([BRepBuilderAPI_MakeEdge(around(0, 0, rest[0]), *map(math.radians, rest[1:])).Edge()])
    a, b, r = rest[0] / 2, rest[1] / 2, rest[2]
    edges, q = [], math.pi / 2
    sides = [((-a + r, -b), (a - r, -b)), ((a, -b + r), (a, b - r)), ((a - r, b), (-a + r, b)), ((-a, b - r), (-a, -b + r))]
    middles = [(a - r, -b + r), (a - r, b - r), (-a + r, b - r), (-a + r, -b + r)]
    for i, (one, two) in enumerate(sides):
        edges.append(BRepBuilderAPI_MakeEdge(at(*one), at(*two)).Edge())
        edges.append(BRepBuilderAPI_MakeEdge(around(*middles[i], r), (i - 1) * q, i * q).Edge())
    return wire(edges)


def sheet(path, rings, place=FLOOR, corners=CUT, setup=None):
    """Open outlines carried along the path, or closed ones without what they enclose."""
    bodies = []
    for outline in rings:
        maker = BRepOffsetAPI_MakePipeShell(spine(path))
        if setup:
            setup(maker)
        maker.SetTransitionMode(corners)
        maker.Add(ring(outline, place), False, False)
        bodies.append(done(maker, 'sheet'))
    return bodies[0] if len(bodies) == 1 else join(*bodies)


def pipe(path, rings, place=FLOOR, corners=CUT, setup=None, law=None, on=None):
    """Every ring carried along the path; what the inner ones leave behind is cut out."""
    bodies = []
    for outline in rings:
        way, turned = on_face(path, on) if on else (spine(path), setup)
        maker = BRepOffsetAPI_MakePipeShell(way)
        if on:
            turned(maker)
        if setup:
            setup(maker)
        maker.SetTransitionMode(corners)
        own = ring(outline, place)
        if law:
            maker.SetLaw(own, law, False, False)
        else:
            maker.Add(own, False, False)
        done(maker, 'pipe')
        if not maker.MakeSolid():
            raise Refused('pipe: OpenCascade finds no solid')
        bodies.append(maker.Shape())
    return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]


def run(piece, rings, place):
    """A line or an arc with the outline at its start, exactly: a prism or a turned body."""
    faces_ = [face(r, place) for r in rings]
    a = np.array(piece[1:4], dtype=float)
    if piece[0] == 1:
        made = [extrude(f, list(np.array(piece[4:7]) - a)) for f in faces_]
    elif piece[0] == 3:
        made = [pipe([piece], [r], place) for r in rings]
    else:
        middle, axis, angle = around(piece)
        made = [revolve(f, angle, middle, axis) for f in faces_]
    return cut(made[0], *made[1:]) if len(made) > 1 else made[0]


def around(piece):
    """Middle, axis and angle (degrees) of an arc through three points."""
    a, m, b = (np.array(p, dtype=float) for p in three(piece[1:]))
    u, v = m - a, b - a
    w = np.cross(u, v)
    middle = a + (np.cross(w, u) * (v @ v) + np.cross(v, w) * (u @ u)) / (2 * w @ w)
    k = w / np.linalg.norm(w)
    f, e = a - middle, b - middle
    return middle, k, math.degrees(math.atan2(k @ np.cross(f, e), f @ e)) % 360


def carried_on(piece, place):
    """The place of the outline at the end of a line or an arc, and the direction there."""
    a = np.array(piece[1:4], dtype=float)
    o, z, x = (np.array(v, dtype=float) for v in three(place))
    if piece[0] == 1:
        by = np.array(piece[4:7]) - a
        return [*(o + by), *z, *x], by / np.linalg.norm(by)
    if piece[0] == 3:
        # In a plane: the outline turns as far as the direction does
        end = np.array(piece[10:13], dtype=float)
        one, two = start_of(piece), (end - piece[7:10]) / math.dist(piece[7:10], piece[10:13])
        k = np.cross(one, two)
        size = np.linalg.norm(k)
        k, middle, t = k / size, None, math.atan2(size, one @ two)
    else:
        middle, k, angle = around(piece)
        t = math.radians(angle)

    def spun(v):
        return v * math.cos(t) + np.cross(k, v) * math.sin(t) + k * (k @ v) * (1 - math.cos(t))
    if middle is None:
        return [*(end + spun(o - a)), *spun(z), *spun(x)], two
    return [*(middle + spun(o - middle)), *spun(z), *spun(x)], spun(np.cross(k, a - middle)) / np.linalg.norm(a - middle)


def start_of(piece):
    if piece[0] in (1, 3):
        way = np.array(piece[4:7], dtype=float) - piece[1:4]
    else:
        middle, k, _ = around(piece)
        way = np.cross(k, np.array(piece[1:4]) - middle)
    return way / np.linalg.norm(way)


def corners_by_hand(path, rings, place=FLOOR, reach=20):
    """What the inner outlines leave behind is cut out of what the outer one leaves behind."""
    bodies = [corners_of_one(path, [r], place, reach) for r in rings]
    return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]


def corners_of_one(path, rings, place, reach):
    """Lines and arcs with corners, for outlines around the path: every run, and in each corner what the straight
    continuations of both have in common. BRepOffsetAPI_MakePipeShell leads the walls on in the same way, but keeps a
    cylinder and the plane that goes on from it as one face; here every face is one plane or one cylinder."""
    whole = []
    for piece in path:
        if whole:
            old, here = way, start_of(piece)
            k = np.cross(old, here)
            size = np.linalg.norm(k)
            t, corner = math.atan2(size, old @ here), np.array(piece[1:4], dtype=float)
            o, z, x = (np.array(v, dtype=float) for v in three(place))
            if size > 1e-9:
                k = k / size

                def spun(v):
                    return v * math.cos(t) + np.cross(k, v) * math.sin(t) + k * (k @ v) * (1 - math.cos(t))
                new = [*(corner + spun(o - corner)), *spun(z), *spun(x)]
                ends = [run([1, *corner, *(corner + s * d * reach)], rings, p) for s, d, p in
                        ((1, old, place), (-1, here, new))]
                whole.append(common(*ends))
                place = new
        whole.append(run(piece, rings, place))
        place, way = carried_on(piece, place)
    return join(whole[0], *whole[1:])


def grown_by_hand(path, rings, scale, place=FLOOR, reach=20, rounded=False):
    """Lines with corners for an outline around the path that grows evenly with the length: skins straight between two
    sizes, and in each corner what the continuations of both, which go on growing, have in common."""
    whole = sum(math.dist(p[1:4], p[4:7]) for p in path)

    def one(outline):
        bodies, gone, here = [], 0.0, list(place)
        o, z, x = (np.array(v, dtype=float) for v in three(place))
        for k, piece in enumerate(path):
            a, b = np.array(piece[1:4], dtype=float), np.array(piece[4:7], dtype=float)
            way = (b - a) / np.linalg.norm(b - a)
            if k:
                axis = np.cross(old, way)
                size = np.linalg.norm(axis)
                t = math.atan2(size, old @ way)

                def spun(v, axis=axis / size, t=t):
                    return v * math.cos(t) + np.cross(axis, v) * math.sin(t) + axis * (axis @ v) * (1 - math.cos(t))
                o, z_, x_ = a + spun(o - a), spun(z), spun(x)
                tips = [between(outline, o_, z_1, x_1, a, w, gone, s, e) for o_, z_1, x_1, w, s, e in
                        ((o_old, z, x, old, 0, reach), (o, z_, x_, way, -reach, 0))]
                if rounded:
                    # A circle around the path: half of it turned around the corner
                    r, out = outline[1] * (1 + (scale - 1) * gone / whole), np.cross(old, axis)
                    half = extrude(face([0, 0, -2 * r, 2 * r, -2 * r, 2 * r, 2 * r, 0, 2 * r], [*a, *old, *out]), list(old))
                    disc_ = common(face([1, r, 0, 0], [*a, *old, *out]), half)
                    bodies.append(revolve(disc_, math.degrees(math.atan2(size, old @ way)), a, axis))
                else:
                    bodies.append(common(*tips))
                z, x = z_, x_
            long = np.linalg.norm(b - a)
            bodies.append(between(outline, o, z, x, a, way, gone, 0, long))
            o, o_old, old, gone = o + b - a, o + b - a, way, gone + long
        return join(bodies[0], *bodies[1:])

    def between(outline, o, z, x, a, way, gone, start, end):
        wires = []
        for s in (start, end):
            size = 1 + (scale - 1) * (gone + s) / whole
            wires.append(ring(scaled(outline, size), [*(a + way * s + (o - a) * size), *z, *x]))
        return through(wires)
    bodies = [one(r) for r in rings]
    return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]


def twisted_by_hand(path, rings, twist, reach=8):
    """Lines with corners for an outline that turns: every run goes on until it is cut half way. An outline turns evenly
    along a line when BRepOffsetAPI_MakePipeShell leads it along a screw around that line."""
    ends = [np.array(p[1:4], dtype=float) for p in path] + [np.array(path[-1][4:7], dtype=float)]
    ways = [(b - a) / np.linalg.norm(b - a) for a, b in zip(ends, ends[1:])]
    whole = sum(np.linalg.norm(b - a) for a, b in zip(ends, ends[1:]))

    def one(outline):
        bodies, gone, x = [], 0.0, np.array([1.0, 0, 0])
        for k, way in enumerate(ways):
            if k:
                axis = np.cross(ways[k - 1], way)
                size = np.linalg.norm(axis)
                t, axis = math.atan2(size, ways[k - 1] @ way), axis / size
                x = x * math.cos(t) + np.cross(axis, x) * math.sin(t) + axis * (axis @ x) * (1 - math.cos(t))
            long = np.linalg.norm(ends[k + 1] - ends[k])
            back, on = reach * (k > 0), reach * (k + 1 < len(ways))
            angle = math.radians(twist) * (gone - back) / whole
            turned_x = x * math.cos(angle) + np.cross(way, x) * math.sin(angle)
            start = ends[k] - way * back
            rate = twist / 360 / whole * (long + back + on)
            screw_ = placed_screw(start, way, turned_x, 5.0, (long + back + on), rate)
            body = pipe([[1, *start, *(ends[k + 1] + way * on)]], [outline], [*start, *way, *turned_x],
                        setup=lambda m, w=screw_: m.SetMode(w, False, FREE))
            if k:
                body = cut(body, block(ends[k], -(ways[k - 1] + way), reach * 1.5))
            if k + 1 < len(ways):
                body = cut(body, block(ends[k + 1], way + ways[k + 1], reach * 1.5))
            bodies.append(body)
            gone += long
        return join(bodies[0], *bodies[1:])
    bodies = [one(r) for r in rings]
    return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]


def block(corner, up, side):
    up = np.array(up) / np.linalg.norm(up)
    x = np.cross(up, [0.3, 0.5, 0.7])
    return extrude(face([0, -side, -side, side, -side, side, side, -side, side], [*corner, *up, *x]), list(up * side))


def placed_screw(start, way, x, r, height, turns):
    """A screw around a line: it begins in the direction x and makes so many turns, negative ones the other way."""
    wall = Geom_CylindricalSurface(gp_Ax3(spot(start), gp_Dir(*map(float, way)), gp_Dir(*map(float, x))), float(r))
    line = Geom2d_Line(gp_Pnt2d(0, 0), gp_Dir2d(2 * math.pi * turns, float(height)))
    made = BRepBuilderAPI_MakeEdge(line, wall, 0.0, math.hypot(2 * math.pi * turns, height)).Edge()
    BRepLib.BuildCurves3d_s(made)
    return wire([made])


def scaled(outline, size):
    return [outline[0]] + [v * size for v in outline[1:]]


def rail(guide, contact=FREE, even=False):
    """The setup for a pipe whose outline points to a second curve."""
    return lambda maker: maker.SetMode(spine(guide), even, contact)


def on_face(path, face):
    """The path with its curves drawn on the surface, and the setup that keeps the angle to it."""
    at = gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(0, 1, 0))
    if face[0] == 0:
        there = Geom_Plane(gp_Pnt(*map(float, path[0][1:4])), gp_Dir(*map(float, face[1:])))
        made = BRepBuilderAPI_MakeFace(there, -1e3, 1e3, -1e3, 1e3, 1e-6)
    elif face[0] == 1:
        made = BRepBuilderAPI_MakeFace(Geom_CylindricalSurface(at, float(face[1])), 0.0, 2 * math.pi, -1e3, 1e3, 1e-6)
    elif face[0] == 2:
        made = BRepBuilderAPI_MakeFace(Geom_SphericalSurface(at, float(face[1])), 1e-6)
    else:
        made = BRepBuilderAPI_MakeFace(Geom_ToroidalSurface(at, float(face[1]), float(face[2])), 1e-6)
    made = made.Face()
    edges = [edge(piece) for piece in path]
    for one in edges:
        ShapeFix_Edge().FixAddPCurve(one, made, False, 1e-7)
    return wire(edges), lambda maker: maker.SetMode(made)


def upright(way):
    return lambda maker: maker.SetMode(gp_Dir(*map(float, way)))


def growing(scale):
    """The law of an outline that grows evenly from 1."""
    law = Law_Linear()
    law.Set(0.0, 1.0, 1.0, float(scale))
    return law


def through(wires, ruled=True, solid=True):
    """A skin through wires, straight between them."""
    maker = BRepOffsetAPI_ThruSections(solid, ruled, 1e-7)
    for w in wires:
        maker.AddWire(w)
    return done(maker, 'loft')


def face(outline, place=FLOOR):
    return BRepBuilderAPI_MakeFace(ring(outline, place), True).Face()


# OpenSCAD

SCAD = '''
function unit(v) = v / norm(v);
function away(v, n) = v - n * (v * n);
// A vector turned around an axis of length 1
function spun(v, k, a) = v * cos(a) + cross(k, v) * sin(a) + k * (k * v) * (1 - cos(a));
function sum(l, i = 0, s = 0) = i == len(l) ? s : sum(l, i + 1, s + l[i]);
function three(l, i) = [l[i], l[i + 1], l[i + 2]];

// Corners of a ring in its plane, offset by `o`
function mitred(d, o) = [for (i = [0:len(d) - 1]) let (a = d[(i + len(d) - 1) % len(d)], b = d[i], c = d[(i + 1) % len(d)],
    m = [b[1] - a[1], a[0] - b[0]] / norm(b - a), n = [c[1] - b[1], b[0] - c[0]] / norm(c - b)) b + (m + n) * o / (1 + m * n)];
// The sides of a wall that is not flat are divided
function divided(d) = let (n = bent_ ? max(1, floor($fn / 24)) : 1) [for (i = [0:len(d) - 1]) for (k = [0:n - 1]) d[i] + (d[(i + 1) % len(d)] - d[i]) * k / n];
function dots(r, o = 0) =
    r[0] == 0 ? let (d = [for (i = [1:2:len(r) - 2]) [r[i], r[i + 1]]]) divided(o == 0 ? d : mitred(d, o))
    : r[0] == 1 ? [for (i = [0:$fn - 1]) [r[2], r[3]] + (r[1] + o) * [cos(360 * i / $fn), sin(360 * i / $fn)]]
    : let (a = r[1] / 2 - r[3], b = r[2] / 2 - r[3]) [for (q = [0:3]) for (i = [0:$fn / 4]) let (w = 90 * (q - 1) + 360 * i / $fn)
        [[a, a, -a, -a][q] + (r[3] + o) * cos(w), [-b, b, b, -b][q] + (r[3] + o) * sin(w)]];

// Pieces of a path: the place and the direction at a share of a piece
function around(p) = let (a = three(p, 1), u = three(p, 4) - a, v = three(p, 7) - a, w = cross(u, v),
    c = a + (cross(w, u) * (v * v) + cross(v, w) * (u * u)) / (2 * w * w), k = unit(w), e = three(p, 7) - c, f = a - c,
    g = atan2(k * cross(f, e), f * e)) [c, k, g > 0 ? g : g + 360];
function at(p, t) = p[0] == 1 ? three(p, 1) * (1 - t) + three(p, 4) * t
    : p[0] == 2 ? let (c = around(p)) c[0] + spun(three(p, 1) - c[0], c[1], c[2] * t)
    : p[0] == 3 ? let (s = 1 - t) three(p, 1) * s * s * s + 3 * three(p, 4) * s * s * t + 3 * three(p, 7) * s * t * t + three(p, 10) * t * t * t
    : [p[1] * cos(360 * p[3] * t), p[1] * sin(360 * p[3] * t), p[2] * p[3] * t];
function rate(p, t) = p[0] == 1 ? three(p, 4) - three(p, 1)
    : p[0] == 2 ? let (c = around(p)) cross(c[1], at(p, t) - c[0]) * c[2] * PI / 180
    : p[0] == 3 ? let (s = 1 - t) 3 * ((three(p, 4) - three(p, 1)) * s * s + 2 * (three(p, 7) - three(p, 4)) * s * t + (three(p, 10) - three(p, 7)) * t * t)
    : [-p[1] * sin(360 * p[3] * t) * 2 * PI, p[1] * cos(360 * p[3] * t) * 2 * PI, p[2]] * p[3];
function way(p, t) = unit(rate(p, t));
// Lengths up to every step, after Simpson; a straight piece needs no steps
function steps(p) = p[0] == 1 && plain ? 1 : p[0] == 2 ? max(2, ceil($fn * around(p)[2] / 360)) : p[0] == 4 ? ceil($fn * p[3]) : $fn;
function gaps(p, n) = [for (i = [0:n - 1]) (norm(rate(p, i / n)) + 4 * norm(rate(p, (i + 0.5) / n)) + norm(rate(p, (i + 1) / n))) / 6 / n];
function runs(l, from) = [for (i = 0, s = from; i <= len(l); s = s + (i < len(l) ? l[i] : 0), i = i + 1) s];

// How the outline stands: x beside the direction t. 0 turns as little as it can, 2 only around `toward`, 3 points to the
// guide at the same share of the length, 4 to the guide in the plane across the path, 5 keeps its angle to the surface `face_`, 6 lies along the bend,
// 7 lies between two guides. `fit_`: 1 the guide stretches the outline towards itself, 2 it grows evenly
function normal(o) = face_[0] == 0 ? three(face_, 1) : face_[0] == 1 ? [o[0], o[1], 0] : face_[0] == 2 ? o : o - unit([o[0], o[1], 0]) * face_[1];
function met(g, o, t, a = 0, b = 1, i = 0) = i == 50 ? at(g, (a + b) / 2) : let (m = (a + b) / 2)
    (at(g, m) - o) * t > 0 ? met(g, o, t, a, m, i + 1) : met(g, o, t, m, b, i + 1);
// Where a share of the length of the guide ends
guided_ = stand == 3 ? let (n = 4 * $fn, l = runs(gaps(guide[0], n), 0)) [for (i = [0:n]) [l[i] / l[n], i / n]] : [];
function share_(share) = lookup(share, guided_);
function gap_(p, s, t, share) = let (o = at(p, s)) stand == 3 ? away(at(guide[0], share_(share)) - o, t) : stand == 7 ? away(met(guide[1], o, t) - met(guide[0], o, t), t)
    : away(met(guide[0], o, t) - o, t);
function middle_(p, s, t) = stand == 7 ? (met(guide[0], at(p, s), t) + met(guide[1], at(p, s), t)) / 2 : at(p, s);
function stood(p, s, t, share) = let (o = at(p, s)) stand == 7 ? unit(gap_(p, s, t, share)) : stand == 2 ? unit(cross(toward, t)) : stand == 3 ? unit(away(at(guide[0], share_(share)) - o, t))
    : stand == 4 ? unit(away(met(guide[0], o, t) - o, t)) : stand == 5 ? unit(away(normal(o), t)) : unit(cross(t, cross(rate(p, s + 1e-4) - rate(p, s - 1e-4), t)));
// One step of the motion that turns least: two mirrors
function carry(o, t, x, q, u) = let (v = q - o, c = v * v, y = c == 0 ? x : x - v * (2 * (v * x) / c), z = c == 0 ? t : t - v * (2 * (v * t) / c),
    w = u - z, d = w * w) d < 1e-20 ? y : y - w * (2 * (w * y) / d);
function bent(x, t, u) = let (k = cross(t, u), s = norm(k)) s < 1e-9 ? x : spun(x, k / s, atan2(s, t * u));
// Rows of a piece: [place, x, direction, length so far]
function rows_(p, x, from) = let (n = steps(p), l = runs(gaps(p, n), from), o = [for (i = [0:n]) at(p, i / n)], t = [for (i = [0:n]) way(p, i / n)])
    [for (i = 0, y = x; i <= n; y = i < n ? carry(o[i], t[i], y, o[i + 1], t[i + 1]) : y, i = i + 1)
        [middle_(p, i / n, t[i]), stand == 0 || stand == 1 ? y : stood(p, i / n, t[i], l[i] / whole), stand == 2 ? unit(toward) : t[i], l[i], fit_ == 0 ? 1 : norm(gap_(p, i / n, t[i], l[i] / whole)) / norm(gap_(path_[0], 0, first_, 0))]];
function all(x, k = 0, from = 0) = k == len(path_) ? [] : let (r = rows_(path_[k], x, from), e = r[len(r) - 1])
    concat([r], all(k + 1 < len(path_) ? bent(e[1], e[2], way(path_[k + 1], 0)) : e[1], k + 1, e[3]));

whole = sum([for (p = path_) sum(gaps(p, steps(p)))]);
origin_ = three(place, 0);
z_ = unit(three(place, 3));
x_ = unit(away(three(place, 6), z_));
y_ = cross(z_, x_);
begin_ = at(path_[0], 0);
first_ = way(path_[0], 0);
ahead_ = let (a = away(x_, first_)) norm(a) > 0.1 ? unit(a) : unit(away(y_, first_));
frames_ = all(stand == 0 || stand == 1 ? ahead_ : stood(path_[0], 0, first_, 0));
// By how much a closed path brings the outline back turned
last_ = frames_[len(frames_) - 1][len(frames_[len(frames_) - 1]) - 1];
back_ = closed && stand == 0 && turn == 0 ? let (x = bent(last_[1], last_[2], first_)) -atan2(first_ * cross(frames_[0][0][1], x), frames_[0][0][1] * x) : 0;
// Points of a ring in the axes at the start of the path, and set down at a row
function own(d) = let (f = frames_[0][0], v = origin_ + x_ * d[0] + y_ * d[1] - (stand == 1 ? begin_ : f[0])) stand == 1 ? v : [v * f[1], v * cross(f[2], f[1]), v * f[2]];
function size(f) = 1 + (scale_ - 1) * f[3] / whole;
function set(f, v) = stand == 1 ? f[0] + v * size(f) : let (a = (turn + back_) * f[3] / whole, x = spun(f[1], f[2], a)) f[0] + (x * v[0] * (fit_ > 0 ? f[4] : 1) + (cross(f[2], x) * v[1] + f[2] * v[2]) * (fit_ == 2 ? f[4] : 1)) * size(f);
// Seen along the path the corners of every ring go the same way round, or else the walls would look into the body: OpenSCAD
// of 2021 turned such a body by itself, the one of 2025 takes away where it should add
function back_to_front(d) = z_ * first_ * sum([for (i = [0:len(d) - 1]) cross(d[i], d[(i + 1) % len(d)])]) < 0;
function right(d) = back_to_front(d) ? [for (i = [len(d) - 1:-1:0]) d[i]] : d;
function ring(f, r) = [for (d = right(dots(r, tan(taper) * f[3]))) set(f, own(d))];

// Rings of points with the same number of corners; `round` leads the last one back to the first, `by` corners further on. A wall that is not flat
// gets a point in the middle of each piece, so that its error falls with the square of the steps
module skin(rows, round = false, by = 0) {
    n = len(rows[0]); m = len(rows);
    polyhedron(points = concat([for (r = rows) for (p = r) p], !bent_ ? [] : [for (k = [0:m - (round ? 1 : 2)]) for (i = [0:n - 1])
        let (l = (k + 1) % m, e = l == 0 ? n * by : 0) (rows[k][i] + rows[k][(i + 1) % n] + rows[l][(i + e) % n] + rows[l][(i + 1 + e) % n]) / 4]), convexity = 10, faces = concat(
        round ? [] : [[for (i = [0:n - 1]) i], [for (i = [n - 1:-1:0]) (m - 1) * n + i]],
        [for (k = [0:m - (round ? 1 : 2)]) for (i = [0:n - 1]) let (j = (i + 1) % n, l = (k + 1) % m, c = m * n + k * n + i,
                e = l == 0 ? n * by : 0, a = l * n + (i + e) % n, b = l * n + (j + e) % n)
            each bent_ ? [[k * n + i, c, k * n + j], [k * n + j, c, b], [b, c, a], [a, c, k * n + i]]
                : [[k * n + i, b, k * n + j], [k * n + i, a, b]]]));
}
function without_last(l) = [for (i = [0:len(l) - 2]) l[i]];
// A hole goes on a little beyond both ends, so that no skin is left there
function longer(f, one, two) = concat(one && !closed ? [moved_(f[0], -0.5)] : [], f, (two == undef ? one : two) && !closed ? [moved_(f[len(f) - 1], 0.5)] : []);
// Everything as one skin, for a path without corners; also for corners when the outline only goes on
module smooth(r, hole) { f = [for (k = [0:len(frames_) - 1]) each k + 1 < len(frames_) || closed ? without_last(frames_[k]) : frames_[k]];
    skin([for (g = longer(f, hole)) ring(g, r)], closed, back_to_front(dots(r)) ? 1 - shift_ : shift_); }
// Lines only: the walls end in the planes half way between two directions
module mitres(r, hole) { d = right(dots(r)); n = len(path_);
    function edge_(f, v, k) = let (o = f[0][0], b = f[0][2], a = frames_[(k + n - 1) % n][0][2], p = set(f[0], own(v)), m = a + b) p - b * (((p - o) * m) / (b * m));
    first = moved_(frames_[0][0], hole ? -0.5 : 0); last = moved_(frames_[n - 1][1], hole ? 0.5 : 0);
    rows = [for (k = [0:n - 1]) [for (v = d) k == 0 && !closed ? set(first, own(v)) : edge_(frames_[k], v, k)]];
    skin(closed ? rows : concat(rows, [[for (v = d) set(last, own(v))]]), closed); }
// Runs, and in every corner what the walls of both runs enclose beyond their ends: `reach_` is how far they are led on
module runs_(r, hole) {
    n = len(frames_);
    for (k = [0:n - 1]) skin([for (g = longer(frames_[k], hole && !closed && k == 0, hole && !closed && k == n - 1)) ring(g, r)]);
    for (k = [closed ? 0 : 1:n - 1]) {
        a = frames_[(k + n - 1) % n]; b = frames_[k]; e = a[len(a) - 1]; s = b[0];
        if (tip == 1) intersection() { led(a, e, 1, r); led(b, s, -1, r); }
        else turned_(e, s, r);
    }
}
function moved_(f, l) = [f[0] + f[2] * l, f[1], f[2], f[3] + l, f[4]];
// Every run goes on until it is cut half way between the directions
module halves(r, hole) {
    n = len(frames_);
    for (k = [0:n - 1]) {
        starts = k > 0 || closed; ends = k < n - 1 || closed; f = frames_[k]; l = len(f) - 1;
        difference() {
            skin([for (g = concat(starts && tip == 3 ? [for (i = [$fn:-1:1]) moved_(f[0], -i * reach_ / $fn)] : hole && !starts ? [moved_(f[0], -0.5)] : [], f,
                ends && tip == 3 ? [for (i = [1:$fn]) moved_(f[l], i * reach_ / $fn)] : hole && !ends ? [moved_(f[l], 0.5)] : [])) ring(g, r)]);
            if (starts) beyond(f[0], -frames_[(k + n - 1) % n][len(frames_[(k + n - 1) % n]) - 1][2] - f[0][2]);
            if (ends) beyond(f[l], f[l][2] + frames_[(k + 1) % n][0][2]);
        }
        if (starts && tip == 4) turned_(frames_[(k + n - 1) % n][len(frames_[(k + n - 1) % n]) - 1], f[0], r);
    }
}
module beyond(f, up) { z = unit(up); x = unit(cross(z, [0.3, 0.5, 0.7])); y = cross(z, x); s = reach_ * 1.5;
    multmatrix([for (i = [0:2]) [x[i], y[i], z[i], f[0][i]]]) translate([-s, -s, 5e-5]) cube([2 * s, 2 * s, s]); }
// The row of the run beside its end comes first, so that both walls have the same corners there
module led(run, f, by, r) { g = concat([ring(by > 0 ? run[len(run) - 2] : run[1], r)], [for (i = plain ? [0, $fn] : [0:$fn]) ring(moved_(f, i * by * reach_ / $fn), r)]);
    skin(by > 0 ? g : [for (i = [len(g) - 1:-1:0]) g[i]]); }
// It goes a little too far on both sides, inside the runs. OpenSCAD of 2025 finds some turns not closed, such as 90.04 degrees
// with 48 facets; with a whole number of 1/32 degree it closed all 99 that were tried, except by 90.0625 degrees
module turned_(e, s, r) {
    k = unit(cross(e[2], s[2])); out = cross(e[2], k); p = ring(e, r); a = atan2(norm(cross(e[2], s[2])), e[2] * s[2]);
    m = [[out[0], e[2][0], k[0], e[0][0]], [out[1], e[2][1], k[1], e[0][1]], [out[2], e[2][2], k[2], e[0][2]]];
    multmatrix(m) rotate([0, 0, -1 / 64]) rotate_extrude(angle = ceil(a * 32 + 1 - 1e-6) / 32, $fn = $fn * 4) intersection() {
        polygon([for (q = p) [(q - e[0]) * out, (q - e[0]) * k]]);
        translate([0, -500]) square(1000);
    }
}
module one(r, hole) { if (mode == 0) smooth(r, hole); else if (mode == 1) mitres(r, hole); else if (mode == 3) halves(r, hole); else runs_(r, hole); }
difference() { one(rings[0], false); for (i = [1:1:len(rings) - 1]) one(rings[i], true); }
'''


def scad(path, rings, place=FLOOR, twist=0.0, scale=1.0, taper=0.0, mode=0, tip=1, stand=0, toward=(0, 0, 1), guide=(),
         closed=False, reach=20, settled=False, flat=False, shift=0, fit=0, face=(0, 0, 0, 1)):
    """The text for a sweep. A closed path brings corner i back to corner i + `shift` (a share of all corners). `mode`: 0 without corners, 1 lines with corners, 2 runs with tips, 3 runs cut half way;
    `tip`: 1 cut, 2 rounded, 3 cut half way, 4 rounded and cut half way."""
    plain = flat or twist == 0 and stand in (0, 1) and not settled and scale == 1 and taper == 0 and not closed or mode == 1
    given = dict(path_=path, rings=rings, place=list(place), turn=twist, scale_=scale, taper=taper, mode=mode, tip=tip,
                 stand=stand, toward=list(toward), guide=list(guide), closed=closed, reach_=reach, shift_=shift, fit_=fit, face_=list(face), plain=plain, bent_=not flat and (twist != 0 or stand not in (0, 1) or settled))
    return '\n'.join('%s = %s;' % (k, literal(v)) for k, v in given.items()) + SCAD


# The cases

CORNERS = {'cut': CUT, 'round': ROUND, 'carried': AS_IT_IS}
STANDS = {'across': 0, 'kept': 1, 'upright': 2, 'even': 3, 'guide': 4, 'face': 5, 'bent': 6, 'guides': 7}
FITS = {'turn': 0, 'stretch': 1, 'scale': 2}


def sweep_case(name, why, path, rings, *, place=FLOOR, twist=0.0, scale=1.0, taper=0.0, part=(1.0, 1.0), corners='cut',
               stand='across', toward=None, guide=None, fit='turn', used=None, begin=None, occt=None, scad_=None, mode=0,
               closed=False, reach=20, settled=False, flat=False, shift=0, face=None, no_occt=None, no_scad=None, setup=None, **rest):
    '''A case whose parameters our side reads in `judged_sweep.rs`. `used` and `begin` are the part of the path and the
    place at its start, for the judges, where the outline does not stand at the start of the whole path.'''
    if twist or stand not in ('across', 'kept') or settled:
        rest.setdefault('fn', (24, 48, 96))
    given = dict(path=path, rings=rings, place=list(place), twist=twist, scale=scale, taper=taper, part=list(part),
                 corners=corners, stand=stand, fit=fit)
    if toward:
        given['toward'] = list(toward)
    if guide:
        given['guide'] = guide
    if face:
        given['face'] = list(face)
    way, start = used or path, begin or place
    if occt is None and no_occt is None:
        def occt(p):
            return pipe(way, rings, start, CORNERS[corners], setup, on=face)
    if scad_ is None and no_scad is None and not rest.get('refused'):
        scad_ = scad(way, rings, start, twist, scale, taper, mode, (2 if mode == 2 else 4) if corners == 'round' else 1 if mode < 3 else 3, STANDS[stand],
                     toward or (0, 0, 1), guide or (), closed, reach, settled, flat, shift, FITS[fit], face or (0, 0, 0, 1))
    return Case(name, why, given, occt=occt, scad=scad_, no_occt=no_occt, no_scad=no_scad, **rest)
