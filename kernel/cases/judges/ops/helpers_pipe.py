# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Helping lines: the middle line of a body that looks like a pipe.

OpenCascade builds each pipe from the known path (BRepOffsetAPI_MakePipeShell, a mitred corner with RightCorner) and then
looks for the middle line itself with BRepOffsetAPI_MiddlePath. Where that gives nothing usable (`how` says so in `why`),
the length is the volume of OpenCascade's body divided by the area of its section (Pappus) and the middle place is that
of the path. The ends are the centres of the two end faces of OpenCascade's body. The formula is computed here from the
path alone: lengths of lines and arcs, Gauss quadrature on a Bezier curve. The middle place at half the length is called
`centre`, because it is a place and compared as one.

A path is `start` and rows: [1, x, y, z, 0, 0, 0, 0] is a line to a point, [2, cx, cy, cz, ax, ay, az, angle] an arc from
where the path is, around the axis through (cx, cy, cz). A Bezier curve is `bezier`, its control points.
"""
from math import cos, pi, radians, sin, sqrt

import numpy as np

import occt
from judge import Case
from OCP.BRepAdaptor import BRepAdaptor_CompCurve
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_MakeWire, BRepBuilderAPI_RightCorner)
from OCP.BRepGProp import BRepGProp
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell, BRepOffsetAPI_MiddlePath
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.Geom import Geom_BezierCurve
from OCP.gp import gp_Ax1, gp_Ax2, gp_Circ, gp_Dir, gp_Pnt
from OCP.GProp import GProp_GProps
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

NO_SCAD = 'OpenSCAD has no curves and finds no middle line'


def v(p):
    return np.array(p, dtype=float)


def pnt(p):
    return gp_Pnt(*map(float, p))


def unit(a):
    return a / np.linalg.norm(a)


# The path

def turned(q, axis, angle):
    """`q` around the unit vector `axis`, by Rodrigues."""
    return q * cos(angle) + np.cross(axis, q) * sin(angle) + axis * np.dot(axis, q) * (1 - cos(angle))


def bezier_point(c, t):
    q = [v(x) for x in c]
    while len(q) > 1:
        q = [a + (b - a) * t for a, b in zip(q, q[1:])]
    return q[0]


def bezier_speed(c, t):
    n = len(c) - 1
    return n * np.linalg.norm(bezier_point([v(b) - v(a) for a, b in zip(c, c[1:])], t))


def bezier_length(c, to=1.0):
    nodes, weights = np.polynomial.legendre.leggauss(40)
    total = 0.0
    for k in range(20):
        a, b = to * k / 20, to * (k + 1) / 20
        total += sum(w * bezier_speed(c, a + (b - a) * (x + 1) / 2) for x, w in zip(nodes, weights)) * (b - a) / 2
    return total


def pieces(p):
    """Each piece as (length, start, end, place(s)) with s from 0 to the length."""
    if hasattr(p, 'bezier'):
        c, whole = p.bezier, bezier_length(p.bezier)

        def place(s):
            low, high = 0.0, 1.0
            for _ in range(60):
                mid = (low + high) / 2
                low, high = (mid, high) if bezier_length(c, mid) < s else (low, mid)
            return bezier_point(c, low)
        return [(whole, v(c[0]), v(c[-1]), place)]
    at, found = v(p.start), []
    for row in p.path:
        if row[0] == 1:
            to = v(row[1:4])
            size = np.linalg.norm(to - at)
            found.append((size, at, to, lambda s, a=at, b=to, n=size: a + (b - a) * s / n))
        else:
            centre, axis, angle = v(row[1:4]), unit(v(row[4:7])), radians(row[7])
            q = at - centre
            radius = np.linalg.norm(q)
            to = centre + turned(q, axis, angle)
            found.append((radius * angle, at, to, lambda s, c=centre, x=axis, q=q, r=radius: c + turned(q, x, s / r)))
        at = found[-1][2]
    return found


def along(found, s):
    for size, _a, _b, place in found:
        if s <= size + 1e-9:
            return place(s)
        s -= size
    return found[-1][2]


def ordered(ends):
    """Both ends in one order: by x, then y, then z, to 1e-6 mm."""
    return sorted(ends, key=lambda p: tuple(np.round(p, 6)))


def result(length, ends, middle, count):
    a, b = ordered(ends)
    return {'length': float(length), 'x1': a[0], 'y1': a[1], 'z1': a[2], 'x2': b[0], 'y2': b[1], 'z2': b[2],
            'centre': [float(x) for x in middle], 'pieces': float(count)}


def formula(p):
    found = pieces(p)
    length = sum(f[0] for f in found)
    return result(length, [found[0][1], found[-1][2]], along(found, length / 2), len(found))


# The body of OpenCascade

def spine(p):
    """The path as a wire of OpenCascade."""
    wire = BRepBuilderAPI_MakeWire()
    if hasattr(p, 'bezier'):
        poles = TColgp_Array1OfPnt(1, len(p.bezier))
        for i, q in enumerate(p.bezier):
            poles.SetValue(i + 1, pnt(q))
        wire.Add(BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge())
        return wire.Wire()
    for row, (_size, a, b, _place) in zip(p.path, pieces(p)):
        if row[0] == 1:
            wire.Add(BRepBuilderAPI_MakeEdge(pnt(a), pnt(b)).Edge())
        else:
            centre, axis = v(row[1:4]), unit(v(row[4:7]))
            circle = gp_Circ(gp_Ax2(pnt(centre), gp_Dir(*axis), gp_Dir(*(a - centre))), float(np.linalg.norm(a - centre)))
            wire.Add(BRepBuilderAPI_MakeEdge(circle, 0.0, radians(row[7])).Edge())
    return wire.Wire()


def start_way(p):
    if hasattr(p, 'bezier'):
        return unit(v(p.bezier[1]) - v(p.bezier[0]))
    row = p.path[0]
    if row[0] == 1:
        return unit(v(row[1:4]) - v(p.start))
    return unit(np.cross(unit(v(row[4:7])), v(p.start) - v(row[1:4])))


def outline(p, size):
    """The border of the section of the width `size` at the start of the path: round, or square with its sides along
    x = Z × t and y = t × x."""
    start = v(p.bezier[0] if hasattr(p, 'bezier') else p.start)
    way = start_way(p)
    if p.section == 'round':
        circle = gp_Circ(gp_Ax2(pnt(start), gp_Dir(*way)), size / 2)
        return BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(circle).Edge()).Wire()
    x = np.cross([0, 0, 1], way)
    x = unit(x if np.linalg.norm(x) > 1e-6 else np.cross([1, 0, 0], way))
    y = np.cross(way, x)
    corners = BRepBuilderAPI_MakePolygon()
    for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        corners.Add(pnt(start + (x * i + y * j) * size / 2))
    corners.Close()
    return corners.Wire()


def swept(p, size):
    maker = BRepOffsetAPI_MakePipeShell(spine(p))
    maker.SetTransitionMode(BRepBuilderAPI_RightCorner)
    maker.Add(outline(p, size))
    maker.Build()
    if not maker.IsDone() or not maker.MakeSolid():
        raise occt.Refused('OpenCascade cannot sweep this')
    return maker.Shape()


def area(section, size):
    return pi * size * size / 4 if section == 'round' else size * size


def body(p):
    shape = swept(p, p.size)
    if p.wall > 0:
        shape = occt.cut(shape, swept(p, p.size - 2 * p.wall))
    occt.check(shape, deep=True)
    return shape


# Its ends and its middle line

def each(shape, kind, cast):
    found, explorer = [], TopExp_Explorer(shape, kind)
    while explorer.More():
        found.append(cast(explorer.Current()))
        explorer.Next()
    return found


def centre_of(face):
    props = GProp_GProps()
    BRepGProp.SurfaceProperties_s(face, props)
    c = props.CentreOfMass()
    return v([c.X(), c.Y(), c.Z()])


def end_faces(shape, near):
    """The faces whose centres are nearest to two places."""
    faces = each(shape, TopAbs_FACE, TopoDS.Face_s)
    return [min(faces, key=lambda f: np.linalg.norm(centre_of(f) - q)) for q in near]


def middle_path(shape, faces):
    """Its length, the place at half of it and the number of its edges; or nothing."""
    search = BRepOffsetAPI_MiddlePath(shape, faces[0], faces[1])
    search.Build()
    if not search.IsDone():
        return None
    wire = TopoDS.Wire_s(search.Shape())
    curve = BRepAdaptor_CompCurve(wire)
    length = GCPnts_AbscissaPoint.Length_s(curve)
    half = curve.Value(GCPnts_AbscissaPoint(curve, length / 2, curve.FirstParameter()).Parameter())
    return length, v([half.X(), half.Y(), half.Z()]), len(each(wire, TopAbs_EDGE, TopoDS.Edge_s))


def measured(p, shape, ends, how):
    """`how`: 'path' for OpenCascade's own middle line, 'pappus' for its volume by the area of its section."""
    faces = end_faces(shape, ends)
    spots = [centre_of(f) for f in faces]
    if how == 'path':
        found = middle_path(shape, faces)
        if found is None:
            raise occt.Refused('OpenCascade finds no middle path')
        length, middle, count = found
    else:
        volume = occt.measure(shape)['volume']
        length = volume / (area(p.section, p.size) - (area(p.section, p.size - 2 * p.wall) if p.wall > 0 else 0))
        path = BRepAdaptor_CompCurve(spine(p))
        half = path.Value(GCPnts_AbscissaPoint(path, length / 2, path.FirstParameter()).Parameter())
        middle, count = v([half.X(), half.Y(), half.Z()]), len(each(spine(p), TopAbs_EDGE, TopoDS.Edge_s))
    return result(length, spots, middle, count)


def pipe_case(name, why, how, section, size, wall=0.0, **path):
    given = dict(what='curve' if 'bezier' in path else 'pipe', section=section, size=size, wall=wall, **path)

    def occ(p):
        found = pieces(p)
        return measured(p, body(p), [found[0][1], found[-1][2]], how)
    return Case(name, why + (' The middle line is that of OpenCascade.' if how == 'path' else
                             ' The length is the volume of OpenCascade by the area of the section.'),
                given, occt=occ, no_scad=NO_SCAD, formula=formula)


# A cone and a block are pipes too, of a section that changes or is another one

def solid_case(name, why, given, make, ends, size_of):
    def occ(p):
        shape = make(p)
        faces = end_faces(shape, [v(q) for q in ends(p)])
        spots = [centre_of(f) for f in faces]
        found = middle_path(shape, faces)
        if found is None:
            volume = occt.measure(shape)['volume']
            length, middle, count = volume / size_of(p), (spots[0] + spots[1]) / 2, 1
        else:
            length, middle, count = found
        return result(length, spots, middle, count)

    def hand(p):
        a, b = [v(q) for q in ends(p)]
        return result(np.linalg.norm(b - a), [a, b], (a + b) / 2, 1)
    return Case(name, why, given, occt=occ, no_scad=NO_SCAD, formula=hand)


def cone_body(p):
    a, b = v(p.low), v(p.high)
    return occt.cone(p.radii[0], p.radii[1], np.linalg.norm(b - a), a, unit(b - a))


def cone_case(name, why, low, high, radii):
    given = dict(what='cone', low=low, high=high, radii=radii)

    def size_of(p):
        r, s = p.radii
        return pi * (r * r + s * s + r * s) / 3
    return solid_case(name, why, given, cone_body, lambda p: [p.low, p.high], size_of)


def block_case(name, why, size, at):
    given = dict(what='block', size=size, at=at)

    def ends(p):
        x, y = p.at[0] + p.size[0] / 2, p.at[1] + p.size[1] / 2
        return [[x, y, p.at[2]], [x, y, p.at[2] + p.size[2]]]
    return solid_case(name, why, given, lambda p: occt.box(p.size, p.at), ends, lambda p: p.size[0] * p.size[1])


# What has no middle line

def refusal(name, why, given, make):
    def occ(p):
        try:
            return make(p)
        except occt.Refused:
            raise
        except Exception as error:      # OpenCascade has errors of several kinds
            raise occt.Refused('OpenCascade raises %s %s' % (type(error).__name__, error)) from None
    return Case(name, why, given, occt=occ, refused=True)


def as_a_pipe(shape, ends, section):
    """Refused unless the volume is that of a pipe of this section between the two ends."""
    faces = end_faces(shape, [v(q) for q in ends])
    spots = [centre_of(f) for f in faces]
    volume = occt.measure(shape)['volume']
    if abs(volume - section * np.linalg.norm(spots[1] - spots[0])) > 1e-3 * volume:
        raise occt.Refused('the volume of OpenCascade is not section times the way between the ends')
    return {}


def tee(p):
    run = occt.cylinder(p.radius, p.run, (0, 0, 0), (1, 0, 0))
    branch = occt.cylinder(p.branch, p.rise, (p.run / 2, 0, 0), (0, 1, 0))
    return occt.join(run, branch)


def slab(p):
    return occt.box(p.size)


R = 30.0
# Two bends: 90 degrees about z, then 60 degrees about x, which leaves the plane
BEND_TWO = [90.0, 70 + 25 * sin(radians(60)), 25 * (1 - cos(radians(60)))]
TWO = [[1, 60.0, 0.0, 0.0, 0, 0, 0, 0], [2, 60.0, R, 0.0, 0, 0, 1, 90.0], [1, 90.0, 70.0, 0.0, 0, 0, 0, 0],
       [2, 90.0, 70.0, 25.0, 1, 0, 0, 60.0],
       [1, BEND_TWO[0], BEND_TWO[1] + 50 * cos(radians(60)), BEND_TWO[2] + 50 * sin(radians(60)), 0, 0, 0, 0]]
ONE = [[1, 60.0, 0.0, 0.0, 0, 0, 0, 0], [2, 60.0, R, 0.0, 0, 0, 1, 90.0], [1, 90.0, 70.0, 0.0, 0, 0, 0, 0]]
CORNER = [[1, 50.0, 0.0, 0.0, 0, 0, 0, 0], [1, 50.0, 60.0, 0.0, 0, 0, 0, 0]]
ASKEW = [[1, 50.0, 0.0, 0.0, 0, 0, 0, 0], [1, 80.0, 25.0, 35.0, 0, 0, 0, 0]]
ZERO = [0.0, 0.0, 0.0]
CURVE = [[0.0, 0.0, 0.0], [50.0, 0.0, 0.0], [90.0, 50.0, 20.0], [150.0, 40.0, 40.0]]

CASES = [
    pipe_case('straight', 'A straight round pipe aslant.', 'path', 'round', 12.0,
              start=[5.0, 5.0, 5.0], path=[[1, 40.0, 25.0, 90.0, 0, 0, 0, 0]]),
    pipe_case('straight_hollow', 'A straight thin tube.', 'path', 'round', 20.0, 1.0,
              start=ZERO, path=[[1, 0.0, 0.0, 75.0, 0, 0, 0, 0]]),
    pipe_case('one_bend', 'A pipe with one bend of 90 degrees.', 'path', 'round', 16.0, start=ZERO, path=ONE),
    pipe_case('two_bends', 'Two bends, the second one out of the plane of the first.', 'pappus', 'round', 16.0,
              start=ZERO, path=TWO),
    pipe_case('two_bends_hollow', 'The same with a bore.', 'pappus', 'round', 16.0, 2.0, start=ZERO, path=TWO),
    pipe_case('square_bends', 'A square hollow section along two bends.', 'pappus', 'square', 14.0, 1.5,
              start=ZERO, path=TWO),
    pipe_case('mitre_round', 'A sharp corner of 90 degrees, mitred.', 'pappus', 'round', 10.0, start=ZERO, path=CORNER),
    pipe_case('mitre_square', 'A square section with a mitred corner.', 'pappus', 'square', 10.0,
              start=ZERO, path=CORNER),
    pipe_case('mitre_askew', 'A square hollow section with a mitred corner out of the plane.', 'pappus', 'square', 10.0,
              1.0, start=ZERO, path=ASKEW),
    pipe_case('along_a_curve', 'A round pipe along a free curve.', 'pappus', 'round', 12.0, bezier=CURVE),
    pipe_case('tight_bend', 'A bend whose radius is little more than that of the pipe.', 'path', 'round', 12.0,
              start=ZERO, path=[[1, 25.0, 0.0, 0.0, 0, 0, 0, 0], [2, 25.0, 6.5, 0.0, 0, 0, 1, 180.0],
                               [1, 0.0, 13.0, 0.0, 0, 0, 0, 0]]),
    pipe_case('far_away_aslant', 'A pipe with one bend, aslant and 5 m away.', 'path', 'round', 18.0,
              start=[5000.0, 3000.0, 4000.0],
              path=[[1, 5040.0, 3024.0, 4018.0, 0, 0, 0, 0],
                    [2, 5022.0, 3043.2, 4032.4, 0, -0.6, 0.8, 90.0],
                    [1, 5016.0, 3089.6, 4067.2, 0, 0, 0, 0]]),
    cone_case('cone', 'A cone: the section shrinks on the way.', [1.0, 2.0, 3.0], [31.0, 42.0, 53.0], [9.0, 3.0]),
    block_case('block', 'A block, from its bottom to its top.', [10.0, 20.0, 50.0], [2.0, -5.0, 1.0]),
    refusal('a_tee', 'A pipe with a branch has no middle line from end to end.',
            dict(what='tee', radius=5.0, run=80.0, branch=4.0, rise=40.0),
            lambda p: as_a_pipe(tee(p), [(0, 0, 0), (p.run, 0, 0)], pi * p.radius ** 2)),
    refusal('bottom_to_side', 'From the bottom of a block to one of its sides there is no pipe.',
            dict(what='side', size=[10.0, 20.0, 50.0]),
            lambda p: as_a_pipe(slab(p), [(p.size[0] / 2, p.size[1] / 2, 0), (p.size[0] / 2, 0, p.size[2] / 2)],
                                p.size[0] * p.size[1])),
]
