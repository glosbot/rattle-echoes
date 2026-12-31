# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the plane of a sketch cuts out of solids, surface bodies and faces, and where edges go through it."""
import importlib
import os
import sys
from math import acos, asin, degrees, pi, radians, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from judge import Case
from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
from OCP.TopAbs import TopAbs_VERTEX
from OCP.gp import gp_Ax3, gp_Pln
from sections_parts import SCAD

help_ = importlib.import_module('sketch-project_help')
X, Y, Z = help_.X, help_.Y, help_.Z


def cut(p):
    if p.curves:
        shape = occt.compound(help_.curves(p.curves))
    else:
        shape = help_.open_body(p.parts) if p.open else help_.body(p.parts)
        if p.faces:
            shape = occt.compound(help_.chosen(shape, p.faces))
    plane = gp_Pln(gp_Ax3(occt.frame(p.origin, p.up, p.along)))
    if p.curves:
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
        search = BRepAlgoAPI_Section(shape, BRepBuilderAPI_MakeFace(plane, -1e4, 1e4, -1e4, 1e4).Face(), False)
    else:
        search = BRepAlgoAPI_Section(shape, plane, False)
    search.Approximation(True)
    search.Build()
    found = occt.done(search, 'section')
    edges = help_.lines(found)
    points = []
    from OCP.BRep import BRep_Tool
    from OCP.TopoDS import TopoDS
    for v in occt.parts(found, TopAbs_VERTEX):
        q = BRep_Tool.Pnt_s(TopoDS.Vertex_s(v))
        points.append(np.array([q.X(), q.Y(), q.Z()]))
    # Corners of the curves are no points of their own
    answer = help_.answer(edges, points, p)
    if not edges and p.curves:
        local = [np.array([(q - help_.axes(p)[0]) @ a for a in help_.axes(p)[1:]]) for q in points]
        answer.update(middle=np.mean(local, axis=0).tolist(), spread=float(sum(q @ q for q in local)))
    return answer


def case(name, why, parts=(), up=Z, along=X, origin=(0, 0, 0), faces=(), open_=False, curves=(), **more):
    given = dict(parts=[list(r) for r in parts], curves=[list(r) for r in curves], faces=[list(f) for f in faces],
                 origin=list(origin), up=up, along=along, open=int(open_), look=[0, 0, 0], from_point=0)
    if 'no_scad' not in more:
        more.setdefault('scad', SCAD + '''linear_extrude(1) projection(cut = true) into(origin, up, along) made(parts);''')
        more['scad_is'] = lambda m: {'length': m.area - 2 * m.volume}
    return Case(name, why, given, occt=cut, **more)


NOTHING = 'its projection(cut = true) ends in an error or gives nothing where a plane only touches'
NO_SHEET = 'it has no surfaces without a thickness'
NO_CURVE = 'it has no curves'
DRILLED = [[1, 40, 30, 20, 0, 0, 0], [-2, 6, 6, 30, 20, 15, -5, *Z]]
RING_AND_BALL = [[4, 18, 5, 0, 0, 0, *Z], [3, 8, 18, 0, 3]]
CASES = [
    case('block', 'A plane through a block.', [[1, 40, 30, 20, 0, 0, 0]], origin=[0, 0, 7],
         formula=lambda p: {'length': 140, 'centre': [20, 15, 0], 'single': 0}),
    case('drilled', 'Through a drilled block: an outline and a circle.', DRILLED, origin=[0, 0, 7],
         formula=lambda p: {'length': 140 + 12 * pi}),
    case('drilled_aslant', 'The same with a plane that leans.', DRILLED, [0, 1, 3], X, [20, 15, 10]),
    case('cylinder_aslant', 'A cylinder: an ellipse.', [[2, 5, 5, 40, 0, 0, -20, *Z]], [3, 0, 4], Y),
    case('cone_parabola', 'A cone cut beside one of its lines: a parabola and a line.', [[2, 10, 0, 10, 0, 0, 0, *Z]],
         [1, 0, 1], Y, [3, 0, 0]),
    case('ball_far', 'A ball two metres away, near its top.', [[3, 10, 2000, 1000, 500]], origin=[2000, 1000, 508],
         formula=lambda p: {'length': 12 * pi, 'centre': [0, 0, 0]},
         no_scad='so near to the top the plane meets the facets of a ball at places that change in jumps'),
    case('ring_two_ovals', 'A ring beside its axis: two ovals.', [[4, 20, 5, 0, 0, 0, *Z]], X, Y, [8, 0, 0],
         no_scad='a plane along the axis meets the facets at other places for each number of them'),
    case('ring_and_ball', 'A ball on a ring, cut where the curve begins on an edge between them.', RING_AND_BALL,
         [-0.46, 0.7, 0.54], X, [3.9, -5.95, -4.58],
         no_scad='it is 0.0011 mm off and expects 0.0002; a sum over 4 million places agrees with OpenCascade'),
    case('ring_and_ball_flat', 'The same almost level: both borders of the ring and the ball.', RING_AND_BALL,
         [-0.117, 0.025, 0.993], X, [0.147, -0.031, -1.247]),
    case('vase', 'A body turned from a free curve, aslant.', [[8, 3, 10, 0, 22, 8, 4, 16, 9, 30]], [0, 1, 2], X, [0, 0, 12]),
    case('two_blocks', 'A block with a post on it, cut through both sides of a step.',
         [[1, 30, 30, 10, 0, 0, 0], [1, 8, 8, 20, 11, 11, 5]], X, Y, [15, 0, 0],
         formula=lambda p: {'length': 2 * (30 + 25)}),
    case('stands_on_it', 'A drilled block stands on the plane: its foot.', DRILLED, no_scad=NOTHING,
         formula=lambda p: {'length': 140 + 12 * pi, 'single': 0}),
    case('step_in_it', 'The plane holds the lower tread of a step: the foot of the upper block comes along.',
         [[1, 40, 30, 10, 0, 0, 0], [1, 20, 30, 10, 0, 0, 10]], origin=[0, 0, 10], no_scad=NOTHING,
         formula=lambda p: {'length': 140 + 30, 'single': 0}),
    case('touches_ball', 'A ball lies on the plane: a point.', [[3, 10, 4, 5, 10]], no_scad=NOTHING,
         formula=lambda p: {'single': 1}),
    case('touches_cylinder', 'A cylinder lies on the plane: a line.', [[2, 5, 5, 20, 0, 0, 5, *X]], no_scad=NOTHING,
         formula=lambda p: {'length': 20, 'centre': [10, 0, 0], 'single': 0}),
    case('touches_edge', 'A block stands on an edge.', [[1, 10, 20, 10, 0, 0, 0]], [1, 0, 1], Y, no_scad=NOTHING,
         formula=lambda p: {'length': 20, 'single': 0}),
    case('touches_corner', 'A block stands on a corner.', [[1, 10, 20, 10, 0, 0, 0]], [1, 1, 1], [1, -1, 0],
         no_scad=NOTHING, formula=lambda p: {'single': 1}),
    case('touches_rim', 'A cylinder stands on its rim: one point.', [[2, 5, 5, 20, 0, 0, 0, *Z]], [0, 1, 3], X, [0, -5, 0],
         no_scad=NOTHING, formula=lambda p: {'single': 1}),
    case('misses', 'The plane misses the body.', [[3, 10, 0, 0, 0]], origin=[0, 0, 10.001], no_scad=NOTHING,
         formula=lambda p: {'single': 0}),
    case('grazes', 'A plane 0.01 mm below the top of a ball: a circle of 0.89 mm.', [[3, 10, 0, 0, 0]], origin=[0, 0, 9.99],
         formula=lambda p: {'length': 2 * pi * sqrt(100 - 9.99 ** 2)}, no_scad='its facets do not reach that far'),
    case('wall', 'A wall over a free curve: the curve itself.', [[30, 3, -20, 0, 0, -6, 22, 0, 6, 22, 0, 20, 0, 0]],
         origin=[0, 0, 12], open_=True, no_scad=NO_SHEET),
    case('wall_aslant', 'The same wall aslant.', [[30, 3, -20, 0, 0, -6, 22, 0, 6, 22, 0, 20, 0, 0]], [0, 1, 3], X,
         [0, 0, 12], open_=True, no_scad=NO_SHEET),
    case('half_tube', 'Half a tube along its axis: two lines.', [[15, 2, 8, 0, 0, 0, *Z, *X, 0, 180]], X, Y, [2, 0, 0],
         open_=True, no_scad=NO_SHEET, formula=lambda p: {'length': 15}),
    case('faces', 'Two faces of a block alone.', DRILLED, origin=[0, 0, 7], faces=[[40, 15, 10], [20, 15, 10]],
         no_scad='it has no faces of a body', formula=lambda p: {'length': 30 + 12 * pi, 'single': 0}),
    case('edges_through', 'Lines, a circle and a spline through the plane: points.', up=[0, 0, 1], origin=[0, 0, 4],
         curves=[[1, 1, 2, 0, 5, 10, 8], [2, 5, 20, 0, 4, *Y, *X, 0, 360], [3, 0, 0, 0, 10, 0, 12, 20, 25, -6, 35, 5, 9]],
         no_scad=NO_CURVE),
    case('edges_ends', 'A line that ends on the plane, one through it, and one beside it.', origin=[0, 0, 4],
         curves=[[1, 0, 0, 0, 3, 0, 4], [1, 10, 0, 0, 10, 0, 8], [1, 0, 5, 6, 9, 5, 6]], no_scad=NO_CURVE,
         formula=lambda p: {'single': 2, 'middle': [6.5, 0, 0], 'spread': 109}),
    case('edges_in_it', 'A line and an arc in the plane, and a circle through it.', up=[0, 1, 1], origin=[0, 0, 0],
         curves=[[1, 0, 0, 0, 0, 20, -20], [2, 6, 30, 0, 0, 0, 1, 1, *X, 0, 180], [2, 5, -20, 0, 0, *X, *Y, 0, 360]],
         no_scad=NO_CURVE, formula=lambda p: {'length': 20 * sqrt(2) + 6 * pi, 'single': 2}),
    case('edges_touch', 'A circle that stands on the plane: one point.', curves=[[2, 5, 3, 1, 5, *Y, *X, 0, 360]],
         no_scad=NO_CURVE, formula=lambda p: {'single': 1, 'middle': [3, 1, 0], 'spread': 10}),
]
