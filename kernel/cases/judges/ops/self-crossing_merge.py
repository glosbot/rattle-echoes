# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Merged faces: several faces that hang together become one free surface.

Cases `exact_*`: one spline surface was cut into several faces, and merging gives it back. The judges build the shape
with the one whole surface (the same control points and knots), so everything is compared as for any body. The
parameters are `net` (points, row after row along u, v runs fastest, 5 by 4), the knots `0 0 0 0 0.5 1 1 1 1` along u
and `0 0 0 0 1 1 1 1` along v, the places `cuts_u` and `cuts_v` where it was cut, and `solid`: the surface is the top
of a block that stands on z = 0. x = 40 u and y = 30 v exactly, so the volume below the surface is 1200 times its mean
height. `weights` other than 0 make it another surface: a quarter cylinder about z as a net of 3 by 2 with the knots
`0 0 0 1 1 1` along u and `0 0 1 1` along v.

The edges around the merged face stay the edges that they were: a border line that the cut divided stays divided. So
OpenCascade's one surface gets vertices in its border where the pieces ended, and what it then counts is OpenCascade's
own: along a free border every piece is an edge, and two pieces of one line between the same two faces count once.

Cases `free_*`: the merged surface is free, so the judges measure the body as it was before: its volume, the area of
the faces that become one, and how many faces and edges it has. Our test compares these with its own body, and then
checks that the merged one keeps the volume within distance times area and that its faces and edges are fewer by the
right number.

Cases `refused_*`: what has to be refused. No judge has a function that refuses this, so the reason is the only proof.
"""
import math
import os
import sys

import numpy as np
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepAlgoAPI import BRepAlgoAPI_Splitter
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
from OCP.GeomAbs import GeomAbs_Cylinder, GeomAbs_Plane, GeomAbs_Torus
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_ListOfShape
from OCP.TopoDS import TopoDS

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from surfaces_ruled import area_of, face, spline_surface  # noqa: E402

from judge import Case  # noqa: E402
import occt  # noqa: E402

# The net of the exact cases: x and y at the places of Greville, so that they run evenly.
XS, YS = [0.0, 40 / 6, 20.0, 200 / 6, 40.0], [0.0, 10.0, 20.0, 30.0]
NET = [[round(x, 12), y, round(12 + 4 * math.sin(0.9 * i) * math.cos(0.7 * j) + j, 6)]
       for i, x in enumerate(XS) for j, y in enumerate(YS)]
KNOTS = [[(0, 4), (0.5, 1), (1, 4)], [(0, 4), (1, 4)]]
# The share of each point in the integral of the surface over u and over v.
SHARE_U, SHARE_V = [0.125, 0.25, 0.25, 0.25, 0.125], [0.25] * 4


def surface(p):
    if p.weights == [0]:
        return spline_surface(np.array(p.net, float).reshape(5, 4, 3), (3, 3), KNOTS)
    knots = [[(0, 3), (1, 3)], [(0, 2), (1, 2)]]
    return spline_surface(np.array(p.net, float).reshape(3, 2, 3), (2, 1), knots, np.array(p.weights).reshape(3, 2))


def divided(shape, p):
    """The same shape with a vertex wherever a cut ran into the border of the surface."""
    skin = surface(p)
    ends = [(u, v) for u in p.cuts_u if u > 0 for v in (0, 1)] + [(u, v) for v in p.cuts_v if v > 0 for u in (0, 1)]
    whole_, tools = TopTools_ListOfShape(), TopTools_ListOfShape()
    whole_.Append(shape)
    for u, v in ends:
        tools.Append(BRepBuilderAPI_MakeVertex(skin.Value(u, v)).Vertex())
    split = BRepAlgoAPI_Splitter()
    split.SetArguments(whole_)
    split.SetTools(tools)
    return occt.done(split, 'split')


def point(net, u, v):
    """By the sums of Cox and de Boor."""
    def shares(knots, t):
        flat = [k for k, n in knots for _ in range(n)]

        def one(i, n):
            if n == 0:
                return 1.0 if flat[i] <= t < flat[i + 1] or (t >= 1 and flat[i] < 1 == flat[i + 1]) else 0.0
            a = (t - flat[i]) / (flat[i + n] - flat[i]) * one(i, n - 1) if flat[i + n] > flat[i] else 0
            top = flat[i + n + 1]
            b = (top - t) / (top - flat[i + 1]) * one(i + 1, n - 1) if top > flat[i + 1] else 0
            return a + b
        return np.array([one(i, 3) for i in range(len(flat) - 4)])
    return np.outer(shares(KNOTS[0], u), shares(KNOTS[1], v)).ravel() @ np.array(net, float)


def mean_height(net):
    z = np.array(net, float)[:, 2].reshape(5, 4)
    return float(np.array(SHARE_U) @ z @ np.array(SHARE_V))


def whole(p):
    """The one surface, as a sheet or as the top of a block on z = 0."""
    sheet = face(surface(p))
    if not p.solid:
        return divided(sheet, p)
    under = occt.common(occt.extrude(sheet, (0, 0, -60)), occt.box((40, 30, 60)))
    if p.hole:
        x, y, r = p.hole
        under = occt.cut(under, occt.cylinder(r, 80, (x, y, -10)))
    return divided(under, p)


POLYHEDRON = '''
function basis(k, i, n, t) = n == 0 ? ((k[i] <= t && t < k[i + 1]) || (t >= 1 && k[i] < 1 && k[i + 1] == 1) ? 1 : 0)
    : (k[i + n] > k[i] ? (t - k[i]) / (k[i + n] - k[i]) * basis(k, i, n - 1, t) : 0)
    + (k[i + n + 1] > k[i + 1] ? (k[i + n + 1] - t) / (k[i + n + 1] - k[i + 1]) * basis(k, i + 1, n - 1, t) : 0);
function sum3(a, i = 0) = i == len(a) - 1 ? a[i] : a[i] + sum3(a, i + 1);
KU = [0, 0, 0, 0, 0.5, 1, 1, 1, 1]; KV = [0, 0, 0, 0, 1, 1, 1, 1];
function height(u, v) = sum3([for (i = [0 : 4]) for (j = [0 : 3])
    net[4 * i + j][2] * basis(KU, i, 3, u) * basis(KV, j, 3, v)]);
n = $fn;
function at(i, j) = i * (n + 1) + j;
m = (n + 1) * (n + 1);
top = [for (i = [0 : n]) for (j = [0 : n]) [40 * i / n, 30 * j / n, height(i / n, j / n)]];
floor = [for (p = top) [p[0], p[1], 0]];
rim = concat([for (i = [0 : n - 1]) at(i, 0)], [for (j = [0 : n - 1]) at(n, j)],
             [for (i = [n : -1 : 1]) at(i, n)], [for (j = [n : -1 : 1]) at(0, j)]);
sides = [for (k = [0 : len(rim) - 1]) let (a = rim[k], b = rim[(k + 1) % len(rim)])
         for (f = [[a, b, b + m], [a, b + m, a + m]]) f];
tops = [for (i = [0 : n - 1]) for (j = [0 : n - 1])
        for (f = [[at(i, j), at(i, j + 1), at(i + 1, j + 1)], [at(i, j), at(i + 1, j + 1), at(i + 1, j)]]) f];
under = [for (f = tops) [f[0] + m, f[2] + m, f[1] + m]];
module body() { polyhedron(concat(top, floor), concat(tops, under, sides)); }
'''


def exact(name, why, cuts_u, cuts_v, solid=False, hole=(), turn=0, net=NET, weights=(0,)):
    """`turn` = 1: the pieces are turned in their parameters,
    `turn` = 2: the first one is a part of the whole surface."""
    given = dict(net=net, weights=list(weights), cuts_u=cuts_u or [-1], cuts_v=cuts_v or [-1], solid=int(solid),
                 hole=list(hole) or [0], turn=turn)

    def adjusted(p):
        p.hole = [] if p.hole == [0] else p.hole
        return whole(p)
    formula = None
    if solid and not hole:
        def formula(p):
            return {'volume': 1200 * mean_height(p.net), 'faces': 6, 'edges': 12, 'bodies': 1, 'cavities': 0}
    elif not solid:
        def formula(p):
            if p.weights == [0]:
                area = area_of(lambda u, v: point(p.net, u, v), 24, 2)
            else:
                area = math.pi / 2 * math.hypot(*p.net[0][:2]) * (p.net[1][2] - p.net[0][2])
            # Each cut divides two of the four sides once.
            cuts = sum(1 for x in p.cuts_u + p.cuts_v if x > 0)
            return {'area': area, 'faces': 1, 'edges': 4 + 2 * cuts}
    if not solid:
        judge = dict(scad=None, no_scad='OpenSCAD has no sheets; the solids judge the same surface')
    else:
        text = 'body();' if not hole else (
            'difference() { body(); translate([hole[0], hole[1], -10]) cylinder(r = hole[2], h = 80); }')
        judge = dict(scad=POLYHEDRON + text, fn=(48, 96, 192) if hole else (24, 48, 96))
    return Case(name, why, given, occt=adjusted, formula=formula, **judge)


def turned_net():
    """The net turned by 37 degrees about the axis (1, 2, 3) and moved."""
    axis = np.array([1.0, 2.0, 3.0]) / math.sqrt(14)
    c, s = math.cos(math.radians(37)), math.sin(math.radians(37))
    return [[round(float(x), 12) for x in np.array(p) * c + np.cross(axis, p) * s + axis * (axis @ p) * (1 - c)
             + np.array([120.0, -75.0, 40.0])] for p in NET]


# A quarter of a cylinder of radius 20 and height 30, exact by its weights.
ARC = [[20.0, 0.0, 0.0], [20.0, 0.0, 30.0], [20.0, 20.0, 0.0], [20.0, 20.0, 30.0], [0.0, 20.0, 0.0], [0.0, 20.0, 30.0]]
ARC_WEIGHTS = [w for w in (1.0, math.sqrt(0.5), 1.0) for _ in range(2)]


# The free cases.

def inner_edges(shape, chosen):
    """How many edges a person counts in all, without seams and places of no length,
    and the area of the chosen faces."""
    shape = occt.merged(shape)
    owners = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndUniqueAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, owners)
    total = 0
    for i in range(1, owners.Extent() + 1):
        edge, sides = TopoDS.Edge_s(owners.FindKey(i)), [TopoDS.Face_s(f) for f in owners.FindFromIndex(i)]
        if not (BRep_Tool.Degenerated_s(edge) or (len(sides) == 1 and BRep_Tool.IsClosed_s(edge, sides[0]))):
            total += 1
    found = [f for f in occt.faces(shape) if chosen(f)]
    return {'faces_before': len(occt.parts(shape, TopAbs_FACE)), 'edges_before': total, 'merged': len(found),
            'area_merged': sum(occt.surface_of(f).Mass() for f in found), 'volume': occt.measure(shape)['volume']}


def centre(f):
    return occt.centre_of(occt.surface_of(f))


def kind(f):
    return BRepAdaptor_Surface(f).GetType()


def outline_of_bent():
    """A wall of 40 mm that goes on as a quarter of a circle of 15 mm, and the walls behind it."""
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire)
    from OCP.GC import GC_MakeArcOfCircle
    s = occt.spot
    mid = (40 + 15 * math.cos(math.pi / 4), 15 - 15 * math.sin(math.pi / 4))
    edges = [occt.line((0, 0), (40, 0)),
             BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(s((40, 0)), s(mid), s((55, 15))).Value()).Edge(),
             occt.line((55, 15), (55, 30)), occt.line((55, 30), (0, 30)), occt.line((0, 30), (0, 0))]
    wire = BRepBuilderAPI_MakeWire()
    for edge in edges:
        wire.Add(edge)
    return occt.extrude(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face(), 25)


def front(at):
    """The two faces of the front of the bent block, moved by `at`: the wall y = 0 and the quarter cylinder."""
    def chosen(f):
        if kind(f) == GeomAbs_Cylinder:
            return abs(BRepAdaptor_Surface(f).Cylinder().Radius() - 15) < 1e-9
        x, y, _ = (c - a for c, a in zip(centre(f), at))
        return y < 14 and x > 1
    return chosen


def bent(p):
    shape = outline_of_bent()
    if p.drill:
        x, z, r = p.drill
        shape = occt.cut(shape, occt.cylinder(r, 60, (x, -10, z), (0, 1, 0)))
    return occt.moved(shape, p.at)


def bent_volume(p):
    hole = math.pi * p.drill[2] ** 2 * 30 if p.drill else 0
    return 40 * 30 * 25 + 15 * 15 * 25 + math.pi * 15 * 15 / 4 * 25 - hole


def free(name, why, shape, given, occt_, scad, volume, area, faces, edges, merged, tolerance):
    """`volume` and `area` are formulas of the parameters; the counts are those before the merge."""
    given = dict(given, shape=shape, tolerance=tolerance)

    def formula(p):
        return {'volume': volume(p), 'area_merged': area(p), 'faces_before': faces, 'edges_before': edges,
                'merged': merged}
    return Case(name, why, given, occt=occt_, formula=formula, scad=scad, scad_is=lambda m: {'volume': m.volume})


def bent_case(name, why, at=(0, 0, 0), drill=(), tolerance=0.01):
    given = dict(at=list(at), drill=list(drill) or [0])

    def shape(p):
        p.drill = [] if p.drill == [0] else p.drill
        return inner_edges(bent(p), front(p.at))

    def volume(p):
        p.drill = [] if p.drill == [0] else p.drill
        return bent_volume(p)
    text = '''translate(at) difference() {
    linear_extrude(25) polygon(concat([[0, 0]], [for (i = [0 : $fn / 4]) let (a = -90 + i * 360 / $fn)
        [40 + 15 * cos(a), 15 + 15 * sin(a)]], [[55, 30], [0, 30]]));
    if (len(drill) > 1) translate([drill[0], -10, drill[1]]) rotate([-90, 0, 0]) cylinder(r = drill[2], h = 60);
}'''
    faces, edges = (8, 17) if drill else (7, 15)
    def area(p):
        hole = math.pi * p.drill[2] ** 2 if len(p.drill) > 1 else 0
        return 40 * 25 + 15 * math.pi / 2 * 25 - hole
    return free(name, why, 'bent', given, shape, text, volume, area, faces, edges, 2, tolerance)


def fan(p):
    """A prism over the middle and `count` flats around a quarter of a circle."""
    turns = [math.pi / 2 * k / p.count for k in range(p.count + 1)]
    corners = [(0, 0)] + [(p.radius * math.cos(t), p.radius * math.sin(t)) for t in turns]
    return occt.moved(occt.extrude(occt.polygon(corners), p.height), p.at)


def fan_case(name, why, radius, height, tolerance, at=(0, 0, 0)):
    n = 10
    half = math.pi / 4 / n

    def shape(p):
        def chosen(f):
            x, y, z = (c - a for c, a in zip(centre(f), p.at))
            return abs(z - p.height / 2) < 1e-6 and x > 1e-3 and y > 1e-3
        return inner_edges(fan(p), chosen)
    text = ('translate(at) linear_extrude(height) polygon(concat([[0, 0]], [for (k = [0 : count]) '
            '[radius * cos(90 * k / count), radius * sin(90 * k / count)]]));')
    return free(name, why, 'fan', dict(radius=radius, height=height, count=n, at=list(at)), shape, text,
                lambda p: n * p.radius ** 2 / 2 * math.sin(2 * half) * p.height,
                lambda p: n * 2 * p.radius * math.sin(half) * p.height, n + 4, 3 * (n + 2), n, tolerance)


def drum(p):
    corners = [(p.radius * math.cos(2 * math.pi * k / p.count), p.radius * math.sin(2 * math.pi * k / p.count))
               for k in range(p.count)]
    return occt.extrude(occt.polygon(corners), p.height)


def drum_case(name, why, tolerance):
    n = 24

    def shape(p):
        return inner_edges(drum(p), lambda f: abs(centre(f)[2] - p.height / 2) < 1e-6)
    text = ('linear_extrude(height) polygon([for (k = [0 : count - 1]) '
            '[radius * cos(360 * k / count), radius * sin(360 * k / count)]]);')
    return free(name, why, 'drum', dict(radius=20, height=30, count=n), shape, text,
                lambda p: n * p.radius ** 2 / 2 * math.sin(2 * math.pi / n) * p.height,
                lambda p: n * 2 * p.radius * math.sin(math.pi / n) * p.height, n + 2, 3 * n, n, tolerance)


def block_case(name, why, tolerance):
    def shape(p):
        return inner_edges(occt.box(p.size), lambda f: centre(f)[0] > 19 or centre(f)[1] > 15)
    return free(name, why, 'block', dict(size=[20, 16, 12]), shape, 'cube(size);', lambda p: math.prod(p.size),
                lambda p: (p.size[0] + p.size[1]) * p.size[2], 6, 12, 2, tolerance)


def two_cones(p):
    low = occt.cone(p.radii[0], p.radii[1], p.high)
    return occt.join(low, occt.cone(p.radii[1], p.radii[2], p.high, (0, 0, p.high)))


def cones_case(name, why, radii, high, tolerance):
    def shape(p):
        return inner_edges(two_cones(p), lambda f: kind(f) not in (GeomAbs_Plane,))

    def volume(p):
        a, b, c = p.radii
        return math.pi * p.high / 3 * (a * a + a * b + b * b + b * b + b * c + c * c)

    def area(p):
        a, b, c = p.radii
        return math.pi * ((a + b) * math.hypot(a - b, p.high) + (b + c) * math.hypot(b - c, p.high))
    text = 'rotate_extrude() polygon([[0, 0], [radii[0], 0], [radii[1], high], [radii[2], 2 * high], [0, 2 * high]]);'
    return free(name, why, 'cones', dict(radii=list(radii), high=high), shape, text, volume, area, 4, 3, 2, tolerance)


def knob(p):
    body = occt.cylinder(p.radius, p.high)
    top = occt.edges(body, lambda x, y, z: z > p.high - 1e-6)
    return occt.fillet(body, p.round, top)


KNOB = ('rotate_extrude() polygon(concat([[0, 0], [radius, 0]], [for (i = [0 : $fn / 4]) let (a = i * 360 / $fn) '
        '[radius - round + round * cos(a), high - round + round * sin(a)]], [[0, high]]));')


def knob_volume(p):
    inner = p.radius - p.round
    return math.pi * p.radius ** 2 * (p.high - p.round) + math.pi * (
        inner ** 2 * p.round + inner * math.pi * p.round ** 2 / 2 + 2 * p.round ** 3 / 3)


def knob_case(name, why, which, tolerance):
    given = dict(radius=15, high=20, round=6, which=which)
    side, ring = which == 'side', (GeomAbs_Torus,)

    def shape(p):
        kinds = ring + ((GeomAbs_Cylinder,) if p.which == 'side' else (GeomAbs_Plane,))
        return inner_edges(knob(p), lambda f: kind(f) in kinds and (kind(f) != GeomAbs_Plane or centre(f)[2] > 1))

    def area(p):
        inner = p.radius - p.round
        torus = 2 * math.pi * p.round * (inner * math.pi / 2 + p.round)
        other = 2 * math.pi * p.radius * (p.high - p.round) if p.which == 'side' else math.pi * inner ** 2
        return torus + other
    return free(name, why, 'knob', given, shape, KNOB, knob_volume, area, 4, 3, 2, tolerance)


# What has to be refused. OpenCascade has no operation that would say so.

def reasoned(p):
    raise occt.Refused('nothing settles the answer')


def refused(name, why, shape, faces, tolerance, **more):
    given = dict(shape=shape, faces=faces, tolerance=tolerance, **more)
    return Case(name, why, given, occt=reasoned, refused=True)


CASES = [
    # One surface, cut and put together again.
    exact('exact_halves_u', 'A sheet cut across u: the two halves are one surface again.', [0.3], []),
    exact('exact_halves_v', 'The same cut across v, where the inner knot is not.', [], [0.6]),
    exact('exact_quarters', 'A sheet cut into four: the corner in the middle goes away.', [0.3], [0.6]),
    exact('exact_thin_strip', 'A strip 0.02 mm wide between two large faces.', [0.45, 0.4505], []),
    exact('exact_turned', 'The two halves run in other directions of their parameters.', [0.3], [], turn=1),
    exact('exact_one_holds_all', 'One face lies on the whole surface, the other on a piece of it.', [0.4], [], turn=2),
    exact('exact_solid_halves', 'The top of a block in two halves: the walls stay as they are.', [0.3], [], solid=True),
    exact('exact_solid_quarters', 'The top of a block in four.', [0.3], [0.6], solid=True),
    exact('exact_solid_three', 'The top of a block in three strips.', [0.25, 0.75], [], solid=True),
    exact('exact_solid_hole', 'A round hole right through the cut: the merged face has a hole.', [0.5], [],
          solid=True, hole=[20, 14, 5]),
    exact('exact_six', 'Three strips each cut in two: the order in which they are joined matters.', [0.25, 0.7], [0.6]),
    exact('exact_weights', 'A quarter cylinder with weights, cut in halves.', [0.5], [], net=ARC, weights=ARC_WEIGHTS),
    exact('exact_quarters_turned', 'Four pieces in a turned place, where no number is round.', [0.3], [0.6],
          net=turned_net()),
    # Free surfaces.
    bent_case('free_bent', 'A flat wall and the quarter cylinder that goes on from it.'),
    bent_case('free_bent_far', 'The same far from the origin, where rounding has less room.', at=(8000, -6500, 3000)),
    bent_case('free_bent_hole', 'A hole through the flat part: it must stay where it is.', drill=(30, 12, 4),
              tolerance=0.02),
    fan_case('free_fan', 'Ten narrow flats around a quarter cylinder.', 20, 30, 0.1),
    fan_case('free_fan_tiny', 'The same two millimetres large.', 2, 3, 0.02),
    drum_case('free_drum', 'A prism of 24 flats: they become a ring.', 0.2),
    block_case('free_rounded_edge', 'Two faces of a block at a right angle: the edge is rounded off.', 1.0),
    cones_case('free_cones', 'Two cones one behind the other: a ring.', (20, 18, 14), 10, 0.1),
    knob_case('free_knob_side', 'The side of a knob and its rounded edge: a ring.', 'side', 0.02),
    knob_case('free_knob_cap', 'The top of a knob and its rounded edge: a round cap.', 'top', 0.05),
    # Refusals.
    refused('refused_tolerance', 'A tolerance that does not suffice: the error names the distance it takes.',
            'fan', [0, 0], 1e-5, radius=20, height=30, count=10, at=[0, 0, 0]),
    refused('refused_apart', 'Two faces that lie opposite each other do not hang together.', 'block', [-1, -1], 0.1,
            size=[20, 16, 12]),
    refused('refused_twice', 'One face named twice.', 'block', [0, 0], 0.1, size=[20, 16, 12]),
    refused('refused_no_face', 'A face number that is not there.', 'block', [0, 99], 0.1, size=[20, 16, 12]),
    refused('refused_one_face', 'One face alone.', 'block', [2], 0.1, size=[20, 16, 12]),
    refused('refused_zero', 'A tolerance of 0.', 'block', [0, 2], 0.0, size=[20, 16, 12]),
    refused('refused_negative', 'A negative tolerance.', 'block', [0, 2], -1.0, size=[20, 16, 12]),
    refused('refused_nan', 'A tolerance that is no number.', 'block', [0, 2], float('nan'), size=[20, 16, 12]),
    refused('refused_infinite', 'An endless tolerance.', 'block', [0, 2], float('inf'), size=[20, 16, 12]),
]
