# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Tessellation: triangles of whole bodies are closed, keep the topology and tend to the exact volume and area."""
import math

import numpy as np

from judge import Case
from occt import box, common, cone, cut, cylinder, extrude, fillet, edges, join, merged, moved, parts, sphere, torus

from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire)
from OCP.BRepGProp import BRepGProp
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.GProp import GProp_GProps
from OCP.Geom import Geom_BezierCurve
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
from OCP.TopLoc import TopLoc_Location
from OCP.gp import gp_Pnt


def bezier_bar(p):
    poles = TColgp_Array1OfPnt(1, 4)
    for i, (x, y) in enumerate(zip(p.x, p.y)):
        poles.SetValue(i + 1, gp_Pnt(x, y, 0))
    curve = BRepBuilderAPI_MakeEdge(Geom_BezierCurve(poles)).Edge()
    back = BRepBuilderAPI_MakeEdge(gp_Pnt(p.x[3], p.y[3], 0), gp_Pnt(p.x[0], p.y[0], 0)).Edge()
    return extrude(BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(curve, back).Wire(), True).Face(), p.h)


def plate(p, at=(0, 0, 0)):
    """A plate around `at` with bores along z."""
    shape = box(p.size, [a - s / 2 for a, s in zip(at, p.size)])
    for x, y, r in zip(p.x, p.y, p.radii):
        shape = cut(shape, cylinder(r, p.size[2] + 2, (at[0] + x, at[1] + y, at[2] - p.size[2] / 2 - 1)))
    return shape


def bezier_sizes(p):
    """Volume and area of the bar from the curve alone: its length and the area inside it, by a sum over 1000 places of
    Gauss and Legendre."""
    nodes, weights = np.polynomial.legendre.leggauss(1000)
    t, w = (nodes + 1) / 2, weights / 2

    def at(c):
        return (c[0] * (1 - t) ** 3 + 3 * c[1] * t * (1 - t) ** 2 + 3 * c[2] * t * t * (1 - t) + c[3] * t ** 3,
                3 * ((c[1] - c[0]) * (1 - t) ** 2 + 2 * (c[2] - c[1]) * t * (1 - t) + (c[3] - c[2]) * t * t))
    (x, dx), (y, dy) = at(p.x), at(p.y)
    length = np.sum(w * np.hypot(dx, dy)) + math.hypot(p.x[3] - p.x[0], p.y[3] - p.y[0])
    # Along the curve and back along the straight side
    inside = (np.sum(w * (x * dy - y * dx)) + p.x[3] * p.y[0] - p.x[0] * p.y[3]) / 2
    return {'volume': float(abs(inside) * p.h), 'area': float(2 * abs(inside) + length * p.h)}


# OpenCascade measures the area of the free wall 0.03 mm2 too large. The sum over the curve and OpenSCAD agree
BEZIER = dict(wider={'area': 1e-4}, wider_why='OpenCascade measures this free wall 0.03 mm2 too large: a sum of Gauss '
              'and Legendre over the curve and OpenSCAD agree on 452.268462')


def shape_of(p):
    """The body of a case, with the exact surfaces."""
    kind = p.body
    if kind == 'plate':
        return plate(p, p.at)
    if kind == 'crossing':
        block = box((p.size,) * 3, (-p.size / 2,) * 3)
        along_z = cylinder(p.r, p.size + 2, (0, 0, -p.size / 2 - 1))
        along_x = cylinder(p.other, p.size + 2, (-p.size / 2 - 1, 0, 0), (1, 0, 0))
        return cut(block, along_z, along_x)
    if kind == 'ball':
        return sphere(p.r, p.at)
    if kind == 'ring':
        return torus(p.major, p.minor)
    if kind == 'cone':
        return cone(p.r, 0, p.h)
    if kind == 'rounded':
        block = box(p.size, [-s / 2 for s in p.size])
        return fillet(block, p.r, edges(block))
    if kind == 'bezier':
        return bezier_bar(p)
    if kind == 'half_ball':
        return cut(sphere(p.r), box((3 * p.r,) * 3, (-1.5 * p.r, -1.5 * p.r, -3 * p.r)))
    if kind == 'tube':
        return cut(cylinder(p.r, p.h), cylinder(p.inner, p.h + 2, (0, 0, -1)))
    if kind == 'cavity':
        return cut(box((p.size,) * 3, (-p.size / 2,) * 3), sphere(p.r))
    if kind == 'two':
        return join(cylinder(p.r, p.h), cylinder(p.r, p.h, (p.apart, 0, 0)))
    raise ValueError(kind)


def net(shape, d, a):
    """OpenCascade's own triangles of a body: its points once each, and three numbers of them for each triangle."""
    BRepMesh_IncrementalMesh(shape, float(d), False, float(a))
    known, points, triangles = {}, [], []
    for face in parts(shape, TopAbs_FACE):
        place = TopLoc_Location()
        found = BRep_Tool.Triangulation_s(face, place)
        move = place.Transformation()
        own = []
        for i in range(1, found.NbNodes() + 1):
            q = found.Node(i).Transformed(move)
            key = tuple(round(c, 6) for c in (q.X(), q.Y(), q.Z()))
            if key not in known:
                known[key] = len(points)
                points.append(key)
            own.append(known[key])
        for i in range(1, found.NbTriangles() + 1):
            t = [own[k - 1] for k in found.Triangle(i).Get()]
            if face.Orientation() == TopAbs_REVERSED:
                t = t[::-1]
            if len(set(t)) == 3:
                triangles.append(t)
    return np.array(points, dtype=float), np.array(triangles)


def topology(points, triangles):
    """Sides without a partner, connected pieces and the Euler number."""
    group = list(range(len(points)))

    def top(i):
        while group[i] != i:
            group[i] = group[group[i]]
            i = group[i]
        return i
    ways = {}
    for t in triangles.tolist():
        for a, b in zip(t, t[1:] + t[:1]):
            ways.setdefault((min(a, b), max(a, b)), []).append(a < b)
            group[top(a)] = top(b)
    used = sorted(set(triangles.ravel().tolist()))
    loose = sum(1 for w in ways.values() if sorted(w) != [False, True])
    return loose, len({top(i) for i in used}), len(used) - len(ways) + len(triangles)


def size_of(points, triangles):
    a, b, c = np.moveaxis(points[triangles] - points.mean(axis=0), 1, 0)
    turn = np.cross(b - a, c - a)
    return math.fsum(np.einsum('ij,ij->i', a, np.cross(b, c))) / 6, math.fsum(np.linalg.norm(turn, axis=1)) / 2


def exact(shape):
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, volume, 1e-9, False, False)
    BRepGProp.SurfaceProperties_s(shape, area, 1e-9, False)
    return volume.Mass(), area.Mass()


def fits(p):
    shape = shape_of(p)
    volume, area = exact(shape)
    a = math.radians(p.angle)
    # A fresh copy each time: OpenCascade keeps the triangles that a shape has when they are fine enough
    coarse = size_of(*net(shape_of(p), p.d, a))
    points, triangles = net(shape_of(p), p.d / 4, a / 2)
    loose, pieces, euler = topology(points, triangles)
    fine = size_of(points, triangles)
    near = abs(coarse[0] - volume) <= area * p.d and abs(coarse[1] - area) <= area * p.d
    tends = abs(fine[0] - volume) <= 0.6 * abs(coarse[0] - volume) + 1e-9 * volume
    return {'volume': volume, 'area': area, 'faces': len(parts(merged(shape), TopAbs_FACE)), 'open': loose,
            'pieces': pieces, 'euler': euler, 'fits': float(near), 'tends': float(tends)}


def case(name, why, body, d=0.05, angle=20, *, more={}, **given):
    return Case(name, why, dict(body=body, d=d, angle=angle, **given), occt=fits,
                no_scad='OpenSCAD takes no distance, and its triangles tell no faces', **more)


CASES = [
    case('bored_plate', 'A plate with three bores.', 'plate', size=[40, 30, 10], x=[3, -15, 13], y=[2, 10, 2],
         radii=[5, 2, 4], at=[0, 0, 0]),
    case('crossing_bores', 'Two bores of different radii cross: their walls meet in a space curve.', 'crossing',
         size=20, r=5, other=3),
    case('ball', 'A ball has two poles and a seam.', 'ball', r=8, at=[1, 2, 3]),
    case('ring', 'A ring has one face and no edge.', 'ring', major=20, minor=4),
    case('cone', 'A cone has a tip.', 'cone', r=10, h=10),
    case('rounded_block', 'A block with all edges rounded: ball corners and cylinders meet smoothly.', 'rounded',
         size=[20, 12, 8], r=2),
    case('bezier_bar', 'A bar with a free curve: its wall is no surface of the simple kinds.', 'bezier',
         x=[0, 10, 20, 2], y=[0, -6, 14, 12], h=5, more=dict(formula=bezier_sizes, **BEZIER)),
    case('half_ball', 'A ball cut through its middle.', 'half_ball', r=10),
    case('thin_tube', 'A wall of 0.2 mm, thinner than the coarse triangles lie from it.', 'tube', d=0.3, r=10,
         inner=9.8, h=9),
    case('tiny_on_huge', 'Two bores below 1 mm in a plate of 300 mm.', 'plate', size=[300, 200, 20], x=[0, 120],
         y=[0, 30], radii=[0.2, 0.3], at=[0, 0, 0]),
    case('far_away', 'A bored plate 37 m from the origin.', 'plate', size=[20, 20, 4], x=[0], y=[0], radii=[3],
         at=[10000, -20000, 30000]),
    case('cavity', 'A ball-shaped hole inside a block: two skins.', 'cavity', size=20, r=5),
    case('two_bodies', 'Two pins side by side are two pieces.', 'two', r=3, h=8, apart=10),
]
