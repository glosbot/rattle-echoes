# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Tessellation: how many steps a circle needs within a distance, an angle and a longest side."""
import math

import numpy as np

from judge import Case
from occt import Refused, cylinder, distance, disc

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeVertex
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.GeomAbs import GeomAbs_Cylinder
from OCP.TopAbs import TopAbs_FACE
from OCP.TopLoc import TopLoc_Location
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt

from occt import parts


def circle(p):
    return BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(gp_Pnt(*map(float, p.at)), gp_Dir(0, 0, 1)), float(p.r))).Edge()


def vertex(p, angle, out=1.0):
    x, y, z = p.at
    return BRepBuilderAPI_MakeVertex(gp_Pnt(x + out * p.r * math.cos(angle), y + out * p.r * math.sin(angle), z)).Vertex()


def sag(p, edge, n):
    """From the middle of the first of n chords to the circle, as OpenCascade measures it."""
    return distance(vertex(p, math.pi / n, math.cos(math.pi / n)), edge)


def chord(p, n):
    return distance(vertex(p, 0), vertex(p, 2 * math.pi / n))


def meshed(p, shape, d, a):
    """The largest distance of the middle of a side of OpenCascade's own triangles from the round wall of a cylinder."""
    mesher = BRepMesh_IncrementalMesh(shape, float(d), False, float(a))
    worst, count = 0.0, 0
    walls = [f for f in parts(shape, TopAbs_FACE) if BRepAdaptor_Surface(f).GetType() == GeomAbs_Cylinder]
    for face in walls:
        place = TopLoc_Location()
        net = BRep_Tool.Triangulation_s(face, place)
        if net is None:
            raise Refused('OpenCascade makes no triangles')
        move = place.Transformation()
        for i in range(1, net.NbTriangles() + 1):
            corners = [net.Node(k).Transformed(move) for k in net.Triangle(i).Get()]
            count += 1
            for u, v in zip(corners, corners[1:] + corners[:1]):
                radii = [math.hypot(q.X() - p.at[0], q.Y() - p.at[1]) for q in (u, v)]
                if all(abs(r - p.r) < 1e-6 for r in radii):
                    off = p.r - math.hypot((u.X() + v.X()) / 2 - p.at[0], (u.Y() + v.Y()) / 2 - p.at[1])
                    worst = max(worst, off)
    if not count:
        raise Refused('OpenCascade makes no triangles')
    return worst


def needed(p):
    """The fewest steps that hold both limits, found by trying one after another and measuring each."""
    edge, a = circle(p), math.radians(p.angle)
    n = 3
    while sag(p, edge, n) > p.d * (1 + 1e-9) or 2 * math.pi / n > a * (1 + 1e-9):
        n += 1
    wall = cylinder(p.r, p.r, p.at)
    off = meshed(p, wall, p.d, a)
    return {'steps': n, 'sag': sag(p, edge, n), 'chord': chord(p, n), 'holds': float(off <= p.d * 1.001 + 1e-9)}


def formula(p):
    a = math.radians(p.angle)
    turn = min(2 * math.acos(max(-1.0, 1 - p.d / p.r)), a)
    n = max(3, math.ceil(2 * math.pi / turn - 1e-6))
    return {'steps': n, 'sag': p.r * (1 - math.cos(math.pi / n)), 'chord': 2 * p.r * math.sin(math.pi / n),
            'holds': 1}


def steps(name, why, r, d, angle=180, at=(0, 0, 0)):
    return Case(name, why, dict(r=r, d=d, angle=angle, at=list(at)), occt=needed,
                no_scad='OpenSCAD takes no distance and measures nothing', formula=formula)


def longest(name, why, r, d, l):
    def both(p):
        edge = circle(p)
        n = 3
        while chord(p, n) > p.longest * (1 + 1e-9) or sag(p, edge, n) > p.d:
            n += 1
        return {'holds': float(chord(p, n) <= p.longest * (1 + 1e-9) and sag(p, edge, n) <= p.d)}
    return Case(name, why, dict(r=r, d=d, longest=l, at=[0, 0, 0]), occt=both,
                no_scad='OpenSCAD takes no distance and measures nothing', formula=lambda p: {'holds': 1})


def refusal(name, why, d, angle=20):
    def mesh(p):
        try:
            meshed(p, cylinder(p.r, p.r, p.at), p.d, math.radians(p.angle))
        except Exception as error:      # its mesher raises an error that `judge.py` does not take for a refusal by itself
            raise Refused('BRepMesh: %s' % error) from None
    return Case(name, why, dict(r=5, d=d, angle=angle, at=[0, 0, 0]), occt=mesh, refused=True)


CASES = [
    steps('usual', 'A circle of 10 mm within 0.1 mm.', 10, 0.1),
    steps('angle_decides', 'Within 0.1 mm a small circle would do with few steps, but no step turns more than 10 degrees.',
          1, 0.1, 10),
    steps('fine', 'A circle of 50 mm within the 0.002 mm of the kernel.', 50, 0.002),
    steps('exactly_on', 'The distance is exactly that of 18 steps: one more step would be too many.', 10,
          10 * (1 - math.cos(math.pi / 18))),
    steps('just_under', 'A little less than the distance of 18 steps: now 19 are needed.', 10,
          10 * (1 - math.cos(math.pi / 18)) * 0.999),
    steps('angle_exactly', 'Steps of exactly 15 degrees: 24 of them.', 10, 5, 15),
    steps('far_away', 'A circle 37 m from the origin.', 4, 0.01, at=(10000, -20000, 30000)),
    steps('tiny', 'A circle of 0.1 mm within 0.001 mm.', 0.05, 0.001),
    steps('huge', 'A circle of 5 m within 0.01 mm.', 5000, 0.01),
    steps('coarse', 'Within 2 mm a circle of 10 mm would do with five steps, but no step turns more than 60 degrees.',
          10, 2, 60),
    longest('longest_side', 'No side is longer than 3 mm.', 10, 1, 3),
    longest('longest_and_distance', 'The longest side and the distance both count.', 10, 0.005, 5),
    refusal('no_distance', 'A distance of nothing cannot be held.', 0),
    refusal('negative_distance', 'A negative distance means nothing.', -0.1),
    refusal('no_angle', 'An angle of nothing cannot be held.', 0.1, 0),
]
