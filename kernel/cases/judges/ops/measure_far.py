# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The largest distance between two things. OpenCascade has no function for it: it is taken as the largest distance of
points that OpenCascade itself puts on the two shapes (the corners of its own facets, and then ever finer steps of its
curves and faces around the farthest ones).

A thing is a part (see measure_clash.py) and what of it: 0 all of it, 1 the face, 2 the edge through a place x y z,
3 the point x y z alone."""
import importlib.util
import math
import os

import numpy as np

from judge import Case
from occt import Refused, distance, faces, edges, parts, compound

spec = importlib.util.spec_from_file_location('clash', os.path.join(os.path.dirname(__file__), 'measure_clash.py'))
clash = importlib.util.module_from_spec(spec)
spec.loader.exec_module(clash)
part, row, box_, rod, ball, ring = clash.part, clash.row, clash.box_, clash.rod, clash.ball, clash.ring


def picked(made, how):
    """The shape of a thing: all, or the face or edge nearest to a place, or a point."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.gp import gp_Pnt
    code, x, y, z = how
    if code == 3:
        return BRepBuilderAPI_MakeVertex(gp_Pnt(x, y, z)).Vertex()
    if code == 0:
        return made
    seed = BRepBuilderAPI_MakeVertex(gp_Pnt(x, y, z)).Vertex()
    found = faces(made) if code == 1 else edges(made)
    return min(found, key=lambda s: distance(s, seed))


class Surfaces:
    """The points of a shape, and finer ones around a given one."""

    def __init__(self, shape):
        from OCP.BRep import BRep_Tool
        from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
        from OCP.BRepTools import BRepTools
        from OCP.BRepMesh import BRepMesh_IncrementalMesh
        from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_VERTEX
        from OCP.TopLoc import TopLoc_Location
        from OCP.GeomAbs import GeomAbs_Plane, GeomAbs_Cylinder, GeomAbs_Cone
        BRepMesh_IncrementalMesh(shape, 0.01, False, 0.05, False)
        self.fixed, self.curves, self.sheets = [], [], []
        for v in parts(shape, TopAbs_VERTEX):
            p = BRep_Tool.Pnt_s(v)
            self.fixed.append((p.X(), p.Y(), p.Z()))
        for edge in parts(shape, TopAbs_EDGE):
            if not BRep_Tool.Degenerated_s(edge):
                self.curves.append(BRepAdaptor_Curve(edge))
        for face in parts(shape, TopAbs_FACE):
            surface = BRepAdaptor_Surface(face)
            if surface.GetType() not in (GeomAbs_Plane, GeomAbs_Cylinder, GeomAbs_Cone):
                self.sheets.append((surface, BRepTools.UVBounds_s(face)))

    @staticmethod
    def at(curve, t):
        p = curve.Value(float(t))
        return p.X(), p.Y(), p.Z()

    def farthest(self, to):
        """The point farthest from `to`."""
        best = [(-1.0, None)]

        def offer(p):
            d = math.dist(p, to)
            if d > best[0][0]:
                best[0] = d, p

        for p in self.fixed:
            offer(p)
        for curve in self.curves:
            low, high = curve.FirstParameter(), curve.LastParameter()
            for _round in range(6):
                steps = np.linspace(low, high, 101)
                values = [math.dist(self.at(curve, t), to) for t in steps]
                i = int(np.argmax(values))
                offer(self.at(curve, steps[i]))
                low, high = steps[max(i - 1, 0)], steps[min(i + 1, 100)]
        for surface, (u0, u1, v0, v1) in self.sheets:
            u, v = (u0, u1), (v0, v1)
            for _round in range(7):
                us, vs = np.linspace(*u, 41), np.linspace(*v, 41)
                found = max((math.dist(self.at2(surface, s, t), to), i, j)
                            for i, s in enumerate(us) for j, t in enumerate(vs))
                _, i, j = found
                offer(self.at2(surface, us[i], vs[j]))
                u = us[max(i - 1, 0)], us[min(i + 1, 40)]
                v = vs[max(j - 1, 0)], vs[min(j + 1, 40)]
        return best[0][1]

    @staticmethod
    def at2(surface, u, v):
        p = surface.Value(float(u), float(v))
        return p.X(), p.Y(), p.Z()


def largest(p):
    one = picked(part(p.one_part), p.one)
    two = picked(part(p.two_part), p.two)
    distance(one, two)          # refuses empty shapes
    a, b = Surfaces(one), Surfaces(two)
    found = 0.0
    starts = a.fixed + [a.farthest((1e3, 7e2, 3e2)), a.farthest((-1e3, -5e2, -9e2)), a.farthest((0, 0, 0))]
    for q in starts[:12]:
        x, y = q, b.farthest(q)
        for _turn in range(30):
            x = a.farthest(y)
            y = b.farthest(x)
            if math.dist(x, y) <= found + 1e-9:
                break
        found = max(found, math.dist(x, y))
    return {'distance': found}


def far(name, why, one_part, one, two_part=None, two=None, formula=None):
    given = dict(one_part=one_part, one=one, two_part=two_part or one_part, two=two or one)
    return Case(name, why, given, occt=largest, no_scad='OpenSCAD measures nothing but volumes',
                formula=None if formula is None else lambda p: {'distance': formula})


ALL = [0, 0, 0, 0]


def point(x, y, z):
    return [3, x, y, z]


CASES = [
    far('block_across', 'The diameter of a block is its diagonal.', box_((3, 4, 12)), ALL, formula=13),
    far('two_blocks', 'Two blocks: the farthest corners.', box_((4, 5, 6)), ALL,
        box_((3, 3, 3), (7, 9, 18)), formula=math.dist((0, 0, 0), (10, 12, 21))),
    far('ball_across', 'The diameter of a ball lies on the round face, not between corners.', ball(7), ALL,
        formula=14),
    far('two_balls', 'Two balls: along the line of their centres.', ball(3), ALL, ball(5, (20, 5, -3)),
        formula=math.dist((0, 0, 0), (20, 5, -3)) + 8),
    far('cylinder_across', 'A rod: from one rim to the other.', rod(4.5, 12), ALL, formula=15),
    far('cone_across', 'A pointed cone: two ends of a diameter of its base.', row(5, 5, 0, 3), ALL, formula=10),
    far('ring_across', 'A ring: across its whole width.', ring(10, 2), ALL, formula=24),
    far('point_to_ring', 'A point beside a ring.', ring(10, 2), point(3, 4, 5), ring(10, 2), ALL,
        formula=math.hypot(15, 5) + 2),
    far('point_to_rod', 'A point beside a rod: the far rim.', rod(5, 10), point(12, -5, 2), rod(5, 10), ALL,
        formula=math.hypot(18, 8)),
    far('rim_to_ball', 'An edge of one body and a ball: along the line of the centres of circle and ball.',
        rod(4, 6), [2, 4, 0, 6], ball(2, (9, 0, 0)), ALL),
    far('face_to_face', 'The top of a block and the bottom of another one.', box_((10, 10, 2)), [1, 5, 5, 2],
        box_((10, 10, 2), (20, 0, 9)), [1, 25, 5, 9], formula=math.dist((0, 0, 2), (30, 10, 9))),
    far('tiny_on_huge', 'A ball of 0.1 mm and a plate of 5 m.', ball(0.05), ALL, box_((5000, 5000, 1)), ALL),
    far('far_from_origin', 'Balls far from the origin.', ball(2, (100000, -100000, 200000)), ALL,
        ball(1, (100010, -100000, 200000)), ALL, formula=13),
    far('turned_block_and_rod', 'A turned block and a rod.', box_((6, 2, 2), (0, 0, 0), turn=30), ALL,
        rod(1, 5, (-8, 2, 1), axis=1), ALL),
    Case('empty_part', 'Nothing is farthest from a shape without points.',
         dict(one_part=box_((1, 1, 1)), one=ALL, two_part=box_((1, 1, 1)), two=ALL),
         occt=lambda p: {'distance': distance(part(p.one_part), compound([]))}, refused=True),
]
