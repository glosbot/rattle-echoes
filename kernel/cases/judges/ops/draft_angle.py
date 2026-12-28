# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The slope of a face: the smallest and the largest angle between it and the pull, in degrees; 0 stands along the pull, 90 lies
across it and looks along it, below 0 it looks against it.

The body comes from the lists of `draft_shrink.py`, with its `shares` where a case has them. `on` is a point on the face.
OpenCascade has no such function; its normals are read at many places of the face and its edges, and the best places are made
better in ever smaller steps. OpenSCAD knows no faces.
"""
import math

import numpy as np

from judge import Case
from ops.draft_shrink import grown, solid
from occt import distance, faces, merged


def angles(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt
    body = merged(grown(p) if 'shares' in vars(p) else solid(p))
    spot = BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, p.on))).Vertex()
    nearest = min(distance(spot, f) for f in faces(body))
    # Where OpenCascade has two faces because its surface has a seam, both count
    parts = [slope(TopoDS.Face_s(f), p.pull) for f in faces(body) if distance(spot, f) < nearest + 1e-7]
    return {'most': max(q['most'] for q in parts), 'least': min(q['least'] for q in parts)}


def slope(face, pull):
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve2d
    from OCP.BRepTools import BRepTools
    from OCP.BRepTopAdaptor import BRepTopAdaptor_FClass2d
    from OCP.GeomLProp import GeomLProp_SLProps
    from OCP.TopAbs import TopAbs_IN, TopAbs_ON, TopAbs_REVERSED
    from occt import edges
    from OCP.gp import gp_Pnt2d
    surface, side = BRep_Tool.Surface_s(face), -1 if face.Orientation() == TopAbs_REVERSED else 1
    way = np.array(pull, float) / np.linalg.norm(pull)
    known = BRepTopAdaptor_FClass2d(face, 1e-9)

    def sine(u, v):
        props = GeomLProp_SLProps(surface, u, v, 1, 1e-9)
        # In the tip of a surface it gives some direction or other
        if not props.IsNormalDefined() or min(props.D1U().Magnitude(), props.D1V().Magnitude()) < 1e-9:
            return None
        n = props.Normal()
        return side * float(np.dot([n.X(), n.Y(), n.Z()], way))

    def within(u, v):
        return known.Perform(gp_Pnt2d(u, v)) in (TopAbs_IN, TopAbs_ON)

    u0, u1, v0, v1 = BRepTools.UVBounds_s(face)
    found = []
    for sign in (1, -1):
        def value(u, v):
            s = sine(u, v) if within(u, v) else None
            return -9 if s is None else sign * s
        places = [(u0 + (u1 - u0) * i / 60, v0 + (v1 - v0) * j / 60) for i in range(61) for j in range(61)]
        best = max((value(u, v), u, v) for u, v in places)
        step = 1 / 60
        while step > 1e-10:
            near = [(value(best[1] + a * step * (u1 - u0), best[2] + b * step * (v1 - v0)), best[1] + a * step * (u1 - u0),
                     best[2] + b * step * (v1 - v0)) for a in (-1, -.5, 0, .5, 1) for b in (-1, -.5, 0, .5, 1)]
            top = max(near)
            if top[0] > best[0]:
                best = top
            else:
                step /= 2
        most = best[0]
        for edge in edges(face):
            curve = BRepAdaptor_Curve2d(edge, face)
            a, b = curve.FirstParameter(), curve.LastParameter()
            on = lambda t: -9 if (s := sine(*(lambda q: (q.X(), q.Y()))(curve.Value(t)))) is None else sign * s
            t, step = max((a + (b - a) * i / 200 for i in range(201)), key=on), (b - a) / 200
            while step > 1e-11 * (b - a):
                other = max((max(a, t - step), min(b, t + step)), key=on)
                if on(other) > on(t):
                    t = other
                else:
                    step /= 2
            most = max(most, on(t))
        found.append(sign * most)
    degrees = lambda s: math.degrees(math.asin(max(-1, min(1, s))))
    return {'most': degrees(found[0]), 'least': degrees(found[1])}


def case(name, why, given, least, most, **more):
    return Case(name, why, given, occt=angles, scad=None, no_scad='OpenSCAD knows no faces',
                formula=lambda p: {'least': least, 'most': most}, **more)


A = lambda t: math.degrees(math.atan(t))
UP, ASLANT = [0, 0, 1], [1, 2, 2]
BALL = dict(balls=[[0, 0, 0, 10]])
RING = dict(rings=[[0, 0, 0, 0, 0, 1, 20, 5]])
CONE = dict(cones=[[0, 0, 0, 0, 0, 1, 10, 6, 20]])
OVAL = dict(balls=[[0, 0, 0, 10]], no_boxes=[[-20, -20, -20, 40, 40, 25]], shares=[0.2, 0.2, 0.0])
CASES = [
    case('top', 'A flat face across the pull.', dict(boxes=[[0, 0, 0, 40, 30, 10]], pull=UP, on=[20, 15, 10]), 90, 90),
    case('wall', 'A wall along the pull has the angle 0.', dict(boxes=[[0, 0, 0, 40, 30, 10]], pull=UP, on=[40, 15, 5]), 0, 0),
    case('flat_face_aslant', 'A pull in any direction, of any length.', dict(boxes=[[0, 0, 0, 40, 30, 10]], pull=ASLANT, on=[0, 15, 5]),
         -math.degrees(math.asin(1 / 3)), -math.degrees(math.asin(1 / 3))),
    case('cone', 'The same angle all around.', dict(CONE, pull=UP, on=[8, 0, 10]), A(0.2), A(0.2)),
    case('cone_aslant', 'Both extremes lie on the borders.', dict(CONE, pull=[3, 0, 4], on=[8, 0, 10]),
         math.degrees(math.asin((0.2 * 0.8 - 0.6) / math.sqrt(1.04))), math.degrees(math.asin((0.2 * 0.8 + 0.6) / math.sqrt(1.04)))),
    case('bore', 'Inside a hole the outside is the other side.',
         dict(boxes=[[-20, -20, 0, 40, 40, 10]], no_cones=[[0, 0, -1, 0, 0, 1, 6, 9, 12]], pull=UP, on=[7.5, 0, 5]), A(0.25), A(0.25)),
    case('whole_ball', 'A face without any border.', dict(BALL, pull=ASLANT, on=[10, 0, 0]), -90, 90),
    case('cap_of_a_ball', 'The highest place lies inside, the lowest on the border.',
         dict(BALL, no_boxes=[[-20, -20, -20, 40, 40, 25]], pull=UP, on=[0, 0, 10]), 30, 90),
    case('cap_aslant', 'The border itself has a highest and a lowest place.',
         dict(BALL, no_boxes=[[-20, -20, -20, 40, 40, 25]], pull=[0, 3, 4], on=[0, 0, 10]),
         30 - math.degrees(math.asin(0.6)), 90),
    case('zone_of_a_ball', 'Neither extreme direction is on the face.',
         dict(BALL, no_boxes=[[-20, -20, -20, 40, 40, 15], [-20, -20, 6, 40, 40, 20]], pull=UP, on=[10, 0, 0]),
         -30, math.degrees(math.asin(0.6))),
    case('whole_ring', 'Highest and lowest place are circles.', dict(RING, pull=UP, on=[25, 0, 0]), -90, 90),
    case('ring_aslant', 'The same with single places.', dict(RING, pull=ASLANT, on=[25, 0, 0]), -90, 90),
    case('outer_part_of_a_ring', 'The upper circle lies on what is cut away.',
         dict(RING, no_cones=[[0, 0, -9, 0, 0, 1, 22, 22, 18]], pull=UP, on=[25, 0, 0]),
         -math.degrees(math.acos(0.4)), math.degrees(math.acos(0.4))),
    case('bent_wall', 'A cylinder across the pull, of which a part is left.',
         dict(cones=[[0, 0, 0, 0, 1, 0, 10, 10, 30]], no_boxes=[[-20, -1, -20, 40, 40, 14]], pull=UP, on=[0, 15, 10]),
         -math.degrees(math.asin(0.6)), 90),
    case('stretched_ball', 'A spline surface with the highest place inside.', dict(OVAL, pull=[0, 3, 4], on=[0, 0, 10]),
         *(lambda slope, turn: (90 - slope - turn, 90))(
             math.degrees(math.atan2(12.5 * math.sqrt(0.75) / 12.5 ** 2, 5 / 100)), math.degrees(math.asin(0.6)))),
    case('far_away_and_tiny', 'A cap of 0.1 mm, ten metres away.',
         dict(balls=[[10000, 5000, 0, 0.1]], no_boxes=[[9999, 4999, -1, 2, 2, 1.05]], pull=UP, on=[10000, 5000, 0.1]), 30, 90),
]
