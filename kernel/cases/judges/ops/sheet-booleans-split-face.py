# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Split face: faces of a body divided by curves on them, or by a plane, a body or a sketch thrown onto them.

Compared are the number of faces, their areas with the centres (the largest first), the length of all edges without
seams, and the volume. `body` is one of: 1 a block (corner, size), 2 a pin along z (r, h), 3 a ball (r), 4 a cone
(bottom radius, top radius, h), 5 a ring around z (R, r); each about the origin, moved by `at`.

The knife is one of: `curves` (rows: 0 a line from point to point; 1 an arc: centre, axis, direction of 0, r, from, to),
`plane` (point, normal), `tool` (rows of one body: 0 a line wall x0 y0 x1 y1 z0 z1, 3 a block corner size, 4 a pin
foot r h) or `sketch` with `place` (origin, x, z) and rows (number of the outline, 0 line x0 y0 x1 y1 or 1 arc cx cy r
from to). `chosen` names faces by points at their centres; without it all are divided. `plane2` divides a second time.
"""
from math import asin, cos, pi, radians, sin, sqrt

import numpy as np

from judge import Case
import occt
from occt import (Refused, box, compound, cone, cylinder, extrude, faces, moved, polygon, sphere, torus)

from OCP.BRep import BRep_Tool
from OCP.BRepGProp import BRepGProp
from OCP.BRepAlgoAPI import BRepAlgoAPI_Section, BRepAlgoAPI_Splitter
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeVertex
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_INTERNAL, TopAbs_EXTERNAL
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.GProp import GProp_GProps
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt

FAR = 200.0


def body(p):
    kind, n, at = int(p.body[0]), p.body[1:], getattr(p, 'at', [0, 0, 0])
    if kind == 1:
        return box(n[3:6], np.add(n[0:3], at))
    if kind == 2:
        return cylinder(n[0], n[1], at)
    if kind == 3:
        return sphere(n[0], at)
    if kind == 4:
        return cone(n[0], n[1], n[2], at)
    return torus(n[0], n[1], at)


def arc_edge(centre, axis, along, r, a0, a1):
    place = gp_Ax2(gp_Pnt(*map(float, centre)), gp_Dir(*map(float, axis)), gp_Dir(*map(float, along)))
    return BRepBuilderAPI_MakeEdge(gp_Circ(place, float(r)), radians(a0), radians(a1)).Edge()


def curve_edges(rows):
    found = []
    for k, *n in rows:
        if k == 0:
            found.append(occt.line(n[0:3], n[3:6]))
        else:
            found.append(arc_edge(n[0:3], n[3:6], n[6:9], n[9], n[10], n[11]))
    return found


def plane_face(point, normal):
    p, d = np.array(point, float), np.array(normal, float)
    d /= np.linalg.norm(d)
    x = np.cross(d, [1, 0, 0] if abs(d[0]) < 0.9 else [0, 1, 0])
    x /= np.linalg.norm(x)
    y = np.cross(d, x)
    return polygon([p + FAR * (a * x + b * y) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))])


def tool(rows):
    k, *n = rows[0]
    if k == 3:
        return box(n[3:6], n[0:3])
    if k == 4:
        return cylinder(n[3], n[4], n[0:3])
    walls = []
    for _k, x0, y0, x1, y1, z0, z1 in rows:
        walls.append(extrude(occt.line([x0, y0, z0], [x1, y1, z0]), (0, 0, z1 - z0)))
    return compound(walls)


def sketch(place, rows):
    o, x, z = (np.array(place[i:i + 3], float) for i in (0, 3, 6))
    y = np.cross(z, x)
    walls = []
    for _outline, k, *n in rows:
        foot = o - FAR / 2 * z
        if k == 0:
            edge = occt.line(foot + n[0] * x + n[1] * y, foot + n[2] * x + n[3] * y)
        else:
            edge = arc_edge(foot + n[0] * x + n[1] * y, z, x, n[2], n[3], n[4])
        walls.append(extrude(edge, tuple(FAR * z)))
    return compound(walls)


def chosen_faces(shape, near):
    all_ = faces(shape)
    if near is None:
        return all_
    centres = [np.array(occt.centre_of(occt.surface_of(f))) for f in all_]
    rows = near if isinstance(near[0], (list, tuple)) else [near]
    return [all_[int(np.argmin([np.linalg.norm(c - q) for c in centres]))] for q in rows]


def edges_of(shape):
    found = []
    search = TopExp_Explorer(shape, TopAbs_EDGE)
    while search.More():
        found.append(TopoDS.Edge_s(search.Current()))
        search.Next()
    return found


def divide(shape, edges):
    """The solid with its faces divided along edges that lie on them."""
    work, one, two = BRepAlgoAPI_Splitter(), TopTools_ListOfShape(), TopTools_ListOfShape()
    one.Append(shape)
    for e in edges:
        two.Append(e)
    work.SetArguments(one)
    work.SetTools(two)
    made = occt.done(work, 'split faces')
    occt.check(made)
    if len(occt.parts(made, TopAbs_FACE)) <= len(occt.parts(shape, TopAbs_FACE)):
        raise Refused('split faces: nothing goes all the way through a face')
    return made


def section(targets, knife):
    work = BRepAlgoAPI_Section(compound(targets), knife)
    return edges_of(occt.done(work, 'section'))


def result(p):
    shape = body(p)
    near = getattr(p, 'chosen', None)
    if p.knife == 'sketch':
        knife = sketch(p.place, p.sketch)
        edges = section(chosen_faces(shape, near), knife)
    elif p.knife == 'curves':
        edges = curve_edges(p.curves)
    elif p.knife == 'plane':
        edges = section(chosen_faces(shape, near), plane_face(p.plane[0:3], p.plane[3:6]))
    else:
        edges = section(chosen_faces(shape, near), tool(p.tool))
    if not edges:
        raise Refused('split faces: the knife meets no face')
    seams = [e for f in faces(shape) for e in edges_of(f) if BRep_Tool.IsClosed_s(e, f)]
    shape = divide(shape, edges)
    if getattr(p, 'plane2', None) is not None:
        more = section(faces(shape), plane_face(p.plane2[0:3], p.plane2[3:6]))
        shape, edges = divide(shape, more), edges + more
    return shape, seams, edges


def on(edge, others):
    """Whether an edge lies along one of the others."""
    curve = occt.BRepAdaptor_Curve(edge)
    a, b = curve.FirstParameter(), curve.LastParameter()
    spots = [BRepBuilderAPI_MakeVertex(curve.Value(a + (b - a) * t)).Vertex() for t in (0.19, 0.5, 0.81)]
    return bool(others) and all(occt.distance(q, compound(others)) < 1e-6 for q in spots)


def pieces(shape, seams, knives):
    """The faces as areas with centres, and the length of all edges once, without seams and tips.

    OpenCascade cuts a round face along its seam too. Two faces that meet in a piece of a seam that no knife runs along
    are one face here, and that piece is no edge.
    """
    all_ = faces(shape)
    group, hidden, length = list(range(len(all_))), [], 0.0

    def top(i):
        while group[i] != i:
            i = group[i]
        return i
    for edge in occt.parts(shape, TopAbs_EDGE):
        if BRep_Tool.Degenerated_s(edge) or edge.Orientation() in (TopAbs_INTERNAL, TopAbs_EXTERNAL):
            continue
        if on(edge, seams) and not on(edge, knives):
            beside = [i for i, f in enumerate(all_) if any(e.IsSame(edge) for e in edges_of(f))]
            for i in beside[1:]:
                group[top(i)] = top(beside[0])
            continue
        if any(o.Orientation() in (TopAbs_INTERNAL, TopAbs_EXTERNAL) and o.IsSame(edge)
               for f in all_ for o in edges_of(f)):
            continue
        # LinearProperties is off by 0.0064 mm on an ellipse of 38 mm; the length of the curve itself is right.
        length += GCPnts_AbscissaPoint.Length_s(occt.BRepAdaptor_Curve(edge), 1e-10)
    lumps = {}
    for i, face in enumerate(all_):
        props = occt.surface_of(face)
        area, first = lumps.get(top(i), (0.0, np.zeros(3)))
        lumps[top(i)] = area + props.Mass(), first + props.Mass() * np.array(occt.centre_of(props))
    return [(area, list(first / area)) for area, first in lumps.values()], length


def key(area, centre):
    return (-round(area, 3), *(round(x, 3) for x in centre))


def numbers(p):
    shape, seams, knives = result(p)
    found, length = pieces(shape, seams, knives)
    found.sort(key=lambda f: key(*f))
    out = {'count': len(found), 'length': length, 'total': sum(f[0] for f in found)}
    for i, (area, c) in enumerate(found, 1):
        out.update({'area%d' % i: area, 'x%d' % i: c[0], 'y%d' % i: c[1], 'z%d' % i: c[2]})
    solid = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, solid, 1e-9, False, False)
    out['volume'] = solid.Mass()
    if getattr(p, 'pick', None) is not None:
        out['piece'] = min(found, key=lambda f: np.linalg.norm(np.subtract(f[1], p.pick)))[0]
    return out


def off_on_pin(found):
    """OpenCascade approximates the curves where the round walls cross the pin: the area of one piece of the slot is
    2e-5 too small, and its centre up to 5e-5 mm off, against the integral over the outline and the symmetry."""
    plain = found.formula

    def formula(p):
        out = dict(plain(p), x1=0.0, y1=0.0, z1=10.0)
        for i, forward in ((4, -SLOT_FORWARD), (5, SLOT_FORWARD)):
            out.update({'x%d' % i: 0.0, 'y%d' % i: forward, 'z%d' % i: 10.0})
        return out
    found.formula = formula
    found.wider = {'%s%d' % (n, i): 6e-4 if n == 'area' else 1e-4 for n in ('area', 'x', 'y', 'z') for i in (4, 5)}
    found.wider['x1'] = 1e-5
    found.wider_why = ('OpenCascade approximates the curves of two crossing round faces; the integral over the slot and '
                       'the symmetry give the area and centre of its two pieces')


# What OpenSCAD can say: the volume and the whole area stay those of the body. Where the divided face is flat, a plate of
# 1 mm under one of its pieces has the area of that piece as its volume.
WHOLE = {
    1: 'translate([body[1], body[2], body[3]]) cube([body[4], body[5], body[6]]);',
    2: 'cylinder(r = body[1], h = body[2]);',
    3: 'sphere(body[1]);',
    4: 'cylinder(r1 = body[1], r2 = body[2], h = body[3]);',
    5: 'rotate_extrude() translate([body[1], 0]) circle(body[2]);',
}


def whole_means(m):
    return {'volume': m.volume, 'total': m.area}


def formula_of(areas, length=None, volume=None):
    def make(p):
        out = {}
        if areas is not None:
            out.update({'count': len(areas), 'total': sum(areas),
                        **{'area%d' % (i + 1): a for i, a in enumerate(sorted(areas, reverse=True))}})
        if length is not None:
            out['length'] = length
        if volume is not None:
            out['volume'] = volume
        return out
    return make


def told(given):
    """With the kind of the knife, and for whoever builds the case which of at, chosen, plane2 and pick there are."""
    knife = next(k for k in ('sketch', 'curves', 'plane', 'tool') if k in given)
    return dict(given, knife=knife, extra=[int(k in given) for k in ('at', 'chosen', 'plane2', 'pick')])


def case(name, why, given, areas=None, length=None, volume=None, plate=None):
    kind = int(given['body'][0])
    scad, means, no_scad = None, None, 'OpenSCAD has no faces, and moving this body would only repeat its own text'
    if plate is not None:
        scad, means, no_scad = plate, lambda m: {'piece': m.volume}, None
        formula = formula_of(areas, length, volume)
    else:
        formula = formula_of(areas, length, volume)
        if 'at' not in given:
            scad, means, no_scad = WHOLE[kind], whole_means, None
    empty = areas is None and length is None and volume is None
    return Case(name, why, told(given), occt=numbers, scad=scad, scad_is=means, no_scad=no_scad,
                formula=None if empty else formula)


def refused(name, why, given):
    return Case(name, why, told(given), occt=lambda p: result(p)[0], refused=True)


# Curves

SLAB = [1, -10, -10, 0, 20, 20, 5]
PIN = [2, 5, 20]
SIDES = [100] * 4
EDGES = 4 * 20 + 4 * 20 + 4 * 5


def up(x, y):
    return [x, y, 5]


def on_top(x, y, r, a0=0, a1=360, z=5):
    return [1, x, y, z, 0, 0, 1, 1, 0, 0, r, a0, a1]


def seg(a, b):
    return [0, *a, *b]


def ring(z, r, a0=0, a1=360, at=(0, 0)):
    return [1, at[0], at[1], z, 0, 0, 1, 1, 0, 0, r, a0, a1]


def upright(deg, z0=0, z1=20, r=5):
    x, y = r * cos(radians(deg)), r * sin(radians(deg))
    return [0, x, y, z0, x, y, z1]


def meridian(deg, big=8, small=3):
    c, s = cos(radians(deg)), sin(radians(deg))
    return [1, big * c, big * s, 0, s, -c, 0, c, s, 0, small, 0, 360]


PLATE = 'intersection() { translate([-10, -10, 4]) cube([20, 20, 1]); %s }'


def cone_area(a, b):
    """The side of the cone from radius 5 at 0 to 2 at 8 between two heights."""
    r = lambda z: 5 - 3 * z / 8
    return pi * (r(a) + r(b)) * (b - a) * sqrt(73) / 8


RING_AREA = 4 * pi ** 2 * 8 * 3
BALL = [3, 5]
TOP = [0, 0, 5]

CASES = [
    case('curve_circle_on_top', 'A circle on the top of a block.',
         dict(body=SLAB, curves=[on_top(2, 1, 4)], pick=[2, 1, 5]),
         [16 * pi, 400 - 16 * pi, 400, *SIDES], EDGES + 8 * pi, 2000, plate=PLATE % 'translate([2, 1, 0]) cylinder(r = 4, h = 10);'),
    case('curve_lines_to_edges', 'Two lines from edge to edge that meet in a corner.',
         dict(body=SLAB, curves=[seg(up(-10, 0), up(0, 0)), seg(up(0, 0), up(0, 10))], pick=[-5, 5, 5]),
         [100, 300, 400, *SIDES], EDGES + 20, 2000, plate=PLATE % 'translate([-10, 0, 0]) cube([10, 10, 10]);'),
    case('curve_crossing_lines', 'Two lines that cross: four pieces.',
         dict(body=SLAB, curves=[seg(up(-10, -2), up(10, -2)), seg(up(3, -10), up(3, 10))], pick=[6.5, -6, 5]),
         [104, 56, 156, 84, 400, *SIDES], EDGES + 40, 2000, plate=PLATE % 'translate([3, -10, 0]) cube([7, 8, 10]);'),
    case('curve_crossing_circles', 'Two circles that cross: two crescents, their lens and the rest.',
         dict(body=SLAB, curves=[on_top(-2, 0, 4), on_top(2, 0, 4)]),
         [2 * 16 * pi / 3 - 8 * sqrt(3), *[16 * pi - (2 * 16 * pi / 3 - 8 * sqrt(3))] * 2,
          400 - 32 * pi + 2 * 16 * pi / 3 - 8 * sqrt(3), 400, *SIDES], EDGES + 16 * pi, 2000),
    case('curve_arc_to_edge', 'Half a circle that ends on an edge of the face.',
         dict(body=SLAB, curves=[on_top(10, 0, 4, 90, 270)]),
         [8 * pi, 400 - 8 * pi, 400, *SIDES], EDGES + 4 * pi, 2000),
    case('curve_circle_touches_edge', 'A circle that touches an edge of the face in one point.',
         dict(body=SLAB, curves=[on_top(6, 0, 4)]), [16 * pi, 400 - 16 * pi, 400, *SIDES], EDGES + 8 * pi, 2000),
    case('curve_tiny_circle', 'A circle of radius 0.01 mm on a face of 20 mm.',
         dict(body=SLAB, curves=[on_top(3, 2, 0.01)]), [pi * 1e-4, 400 - pi * 1e-4, 400, *SIDES],
         EDGES + 0.02 * pi, 2000),
    case('curve_ring_on_pin', 'A circle around the side of a pin.',
         dict(body=PIN, curves=[ring(6, 5)]), [25 * pi, 25 * pi, 60 * pi, 140 * pi], 30 * pi, 500 * pi),
    case('curve_lines_on_pin', 'Two lines along the side of a pin.',
         dict(body=PIN, curves=[upright(90), upright(200)]),
         [25 * pi, 25 * pi, 100 * 110 * pi / 180, 100 * 250 * pi / 180], 20 * pi + 40, 500 * pi),
    case('curve_window_on_pin', 'Two lines and two arcs make a window in the side of a pin.',
         dict(body=PIN, curves=[upright(60, 5, 15), upright(120, 5, 15), ring(5, 5, 60, 120), ring(15, 5, 60, 120)]),
         [25 * pi, 25 * pi, 50 * pi / 3, 200 * pi - 50 * pi / 3], 20 * pi + 20 + 10 * pi / 3, 500 * pi),
    case('curve_circle_on_ball', 'A circle on a ball cuts off a cap.',
         dict(body=BALL, curves=[[1, 0, 4, 0, 0, 1, 0, 1, 0, 0, 3, 0, 360]]), [10 * pi, 90 * pi], 6 * pi,
         500 * pi / 3),
    case('curve_circle_on_cone', 'A circle around the side of a cone.',
         dict(body=[4, 5, 2, 8], curves=[ring(4, 3.5)]), [25 * pi, 4 * pi, cone_area(0, 4), cone_area(4, 8)],
         21 * pi, pi * 8 * 39 / 3),
    case('curve_meridians_on_ring', 'Two circles around the tube of a ring.',
         dict(body=[5, 8, 3], curves=[meridian(90), meridian(200)]),
         [RING_AREA * 110 / 360, RING_AREA * 250 / 360], 12 * pi, 144 * pi ** 2),
    case('curve_circles_along_ring', 'Two circles around the axis of a ring, on top and below.',
         dict(body=[5, 8, 3], curves=[ring(3, 8), ring(-3, 8)]),
         [6 * pi * (8 * pi + 6), 6 * pi * (8 * pi - 6)], 32 * pi, 144 * pi ** 2),
    case('curve_far_away', 'A circle on the top of a block 5000 mm from the origin.',
         dict(body=SLAB, at=[5000, 5000, 5000], curves=[[1, 5000, 5000, 5005, 0, 0, 1, 1, 0, 0, 4, 0, 360]]),
         [16 * pi, 400 - 16 * pi, 400, *SIDES], EDGES + 8 * pi, 2000),
    refused('curve_ends_inside', 'A line that ends inside the face divides nothing.',
            dict(body=SLAB, curves=[seg(up(-10, 0), up(0, 0))])),
    refused('curve_beside_face', 'A circle 0.1 mm over the face.', dict(body=SLAB, curves=[on_top(0, 0, 4, z=5.1)])),
]


def ellipse_length(a, b):
    """Around a whole ellipse, by the trapezoidal rule, which is exact to the last digit for such a smooth loop."""
    return 2 * pi * float(np.mean([np.hypot(a * sin(t), b * cos(t)) for t in np.linspace(0, 2 * pi, 256, False)]))


def slot_on_pin(half, r, big):
    """One piece of a slot thrown onto a pin from the front: its area, and how far its centre of area lies forward."""
    nodes, weights = np.polynomial.legendre.leggauss(80)
    area = 2 * 2 * r * big * asin(half / big)                  # between the straight sides
    for side in (1, -1):                                        # and both round ends, with x = half + r sin t
        t = pi / 4 + pi / 4 * nodes
        x = half + r * np.sin(t)
        area += pi / 4 * float((weights * 2 * r * np.cos(t) * big / np.sqrt(big ** 2 - x ** 2) * r * np.cos(t)).sum())
    return area, big * (4 * half * r + pi * r * r) / area


SLOT_PIECE, SLOT_FORWARD = slot_on_pin(1.5, 2, 5)


# Thrown onto the faces: planes, sketches, surface bodies and solids

def slot(x=0.0, y=0.0, half=8, r=5):
    return [[0, 0, x - half, y - r, x + half, y - r], [0, 1, x + half, y, r, -90, 90],
            [0, 0, x + half, y + r, x - half, y + r], [0, 1, x - half, y, r, 90, 270]]


def circle(r, x=0, y=0):
    return [[0, 1, x, y, r, 0, 360]]


def rectangle(a, b):
    corners = [(-a, -b), (a, -b), (a, b), (-a, b)]
    return [[0, 0, *p, *q] for p, q in zip(corners, corners[1:] + corners[:1])]


FLAT_PLACE = [0, 0, 0, 1, 0, 0, 0, 0, 1]
FRONT = [0, 0, 10, 1, 0, 0, 0, -1, 0]
BIG = [1, -20, -20, 0, 40, 40, 5]
BLOCK = [1, 0, 0, 0, 10, 6, 4]
SLOT_AREA = 160 + 25 * pi

CASES += [
    case('thrown_plane_on_block', 'A plane through all faces of a block.',
         dict(body=BLOCK, plane=[3, 0, 0, 1, 0, 0]), [12, 12, 18, 18, 24, 24, 28, 28, 42, 42],
         4 * (10 + 6 + 4) + 2 * (6 + 4), 240),
    case('thrown_plane_one_face', 'A plane divides only the face that is chosen.',
         dict(body=BLOCK, plane=[3, 0, 0, 1, 0, 0], chosen=[5, 3, 4], pick=[1.5, 3, 4]),
         [18, 42, 60, 24, 24, 40, 40], 4 * (10 + 6 + 4) + 6, 240,
         plate='intersection() { translate([0, 0, 3]) cube([10, 6, 1]); cube([3, 20, 20]); }'),
    refused('thrown_plane_beside', 'A plane beside the body divides nothing.',
            dict(body=BLOCK, plane=[30, 0, 0, 1, 0, 0])),
    case('thrown_plane_aslant_pin', 'A plane aslant through a pin: the edge is an ellipse.',
         dict(body=PIN, plane=[0, 0, 8, 1, 0, 1]), [25 * pi, 25 * pi, 80 * pi, 120 * pi], 20 * pi + ellipse_length(5 * sqrt(2), 5), 500 * pi),
    case('thrown_plane_ball', 'A plane through a ball, off its middle.',
         dict(body=BALL, plane=[2, 0, 0, 1, 0, 0]), [30 * pi, 70 * pi], 2 * pi * sqrt(21), 500 * pi / 3),
    case('thrown_plane_cone', 'A plane aslant through the side of a cone.',
         dict(body=[4, 5, 2, 8], plane=[0, 0, 4, 1, 0, 4])),
    case('thrown_plane_ring', 'A plane square to the axis of a ring cuts two circles.',
         dict(body=[5, 8, 3], plane=[0, 0, 1.5, 0, 0, 1]), None, 2 * pi * 16, 144 * pi ** 2),
    case('thrown_slot_on_flat', 'A sketch of a slot, thrown through a plate: on top and below.',
         dict(body=BIG, place=FLAT_PLACE, sketch=slot(2, 1), pick=[2, 1, 5]),
         [200] * 4 + [SLOT_AREA] * 2 + [1600 - SLOT_AREA] * 2, 4 * 40 * 2 + 4 * 5 + 2 * (32 + 10 * pi), 8000,
         plate='translate([2, 1, 4]) linear_extrude(1) hull() { translate([-8, 0]) circle(5); '
               'translate([8, 0]) circle(5); }'),
    case('thrown_rectangle_on_round', 'A rectangle thrown onto the side of a pin from the front.',
         dict(body=PIN, place=FRONT, sketch=rectangle(3, 4)),
         [25 * pi, 25 * pi, *[80 * asin(0.6)] * 2, 200 * pi - 160 * asin(0.6)],
         20 * pi + 4 * 8 + 4 * 10 * asin(0.6), 500 * pi),
    case('thrown_slot_on_round', 'A slot thrown onto the side of a pin: round walls cross a round face.',
         dict(body=PIN, place=FRONT, sketch=slot(half=1.5, r=2)),
         [25 * pi, 25 * pi, SLOT_PIECE, SLOT_PIECE, 200 * pi - 2 * SLOT_PIECE], None, 500 * pi),
    case('thrown_circle_on_ball', 'A circle thrown through a ball: a cap on each side.',
         dict(body=BALL, place=[0, 0, 0, 0, 1, 0, 1, 0, 0], sketch=circle(3)), [10 * pi, 10 * pi, 80 * pi], 12 * pi,
         500 * pi / 3),
    case('thrown_wall', 'A surface body of two walls through a block.',
         dict(body=SLAB, tool=[[0, -11, 2, 4, 2, -1, 6], [0, 4, 2, 4, 11, -1, 6]])),
    case('thrown_wall_ends_inside', 'A wall that ends inside the top divides only the side that it goes through.',
         dict(body=SLAB, tool=[[0, 4, -11, 4, 0, -1, 6]]), [30, 70, 400, 400, 100, 100, 100], EDGES + 5, 2000),
    case('thrown_solid', 'A block over a corner divides the faces where its skin meets them.',
         dict(body=SLAB, tool=[[3, 4, 2, 3, 20, 20, 20]], pick=[7, 6, 5]),
         None, None, 2000, plate=PLATE % 'translate([4, 2, 0]) cube([20, 20, 20]);'),
    case('thrown_solid_pin', 'A round pin through a plate marks a circle on top and below.',
         dict(body=SLAB, tool=[[4, 1, 2, -3, 3, 20]]), [9 * pi, 9 * pi, 400 - 9 * pi, 400 - 9 * pi, *SIDES],
         EDGES + 12 * pi, 2000),
    case('thrown_twice', 'A circle from a sketch, then a plane across it.',
         dict(body=SLAB, place=FLAT_PLACE, sketch=circle(4), plane2=[0, 0, 0, 1, 0, 0]),
         [8 * pi] * 4 + [50] * 4 + [100] * 2 + [200 - 8 * pi] * 4, None, 2000),
    case('thrown_far_away', 'A plane through a block 5000 mm from the origin.',
         dict(body=BLOCK, at=[5000, 5000, 5000], plane=[5003, 5000, 5000, 1, 0, 0]),
         [12, 12, 18, 18, 24, 24, 28, 28, 42, 42], 100, 240),
    case('thrown_plane_thin_slice', 'A plane 0.01 mm inside an end of a block: a face very narrow.',
         dict(body=BLOCK, plane=[0.015625, 0, 0, 1, 0, 0]),
         [0.0625, 39.9375, 0.0625, 39.9375, 0.09375, 59.90625, 0.09375, 59.90625, 24, 24], 100, 240),
]
off_on_pin(next(c for c in CASES if c.name == 'thrown_slot_on_round'))
