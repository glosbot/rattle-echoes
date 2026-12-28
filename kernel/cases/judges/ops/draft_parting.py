# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The lines along which a mould is divided, on the part: between the faces that the front half forms and those of the back half.

`line` is the length of all of them, `front` and `back` are the areas of both groups of faces. The part comes from the lists of `draft_shrink.py`, `behind` puts walls along the
pull into the back half where either could form them.

OpenCascade divides the faces with the plane through the origin of `cut` across its direction where a silhouette lies in it, and
asks for every upright face with a straight line from it along the pull whether something is in the way. OpenSCAD measures the
way around the shadow, which is the line where that is level and the only one.
"""
import math

import numpy as np

from judge import Case
from ops.draft_shrink import LISTS, solid, text
from ops.draft_silhouette import SHADOW
from ops.draft_undercut import widest
from occt import Refused, edges, faces, frame, length_of, merged, normal_at, surface_of


def split_at(shape, planes):
    """The shape with all faces divided at planes; a plane of 400 mm around each place."""
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Splitter
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
    from OCP.TopTools import TopTools_ListOfShape
    from OCP.gp import gp_Pln
    from occt import done
    maker, bodies, tools = BRepAlgoAPI_Splitter(), TopTools_ListOfShape(), TopTools_ListOfShape()
    for face in faces(shape):
        bodies.Append(face)
    for x, y, z, a, b, c in planes:
        tools.Append(BRepBuilderAPI_MakeFace(gp_Pln(frame((x, y, z), (a, b, c)).Location(), frame((0, 0, 0), (a, b, c)).Direction()),
                                             -200, 200, -200, 200).Face())
    maker.SetArguments(bodies)
    maker.SetTools(tools)
    return done(maker, 'splitter')


def line_of(p):
    from OCP.BRepTools import BRepTools
    from OCP.BRepTopAdaptor import BRepTopAdaptor_FClass2d
    from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
    from OCP.TopAbs import TopAbs_IN
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Dir, gp_Lin, gp_Pnt, gp_Pnt2d
    part = merged(solid(p))
    if widest(part, p.pull)['gap'] > 1e-3:
        raise Refused('the part has an undercut')
    way = np.array(p.pull, float) / np.linalg.norm(p.pull)
    finder = IntCurvesFace_ShapeIntersector()
    finder.Load(part, 1e-9)

    def free(q, n, side):
        start = q + n * 1e-3
        finder.Perform(gp_Lin(gp_Pnt(*map(float, start)), gp_Dir(*map(float, way * side))), 0, 1e5)
        return finder.NbPnt() == 0

    whole, sides = split_at(part, p.cut) if 'cut' in vars(p) else part, []
    for face in faces(whole):
        face = TopoDS.Face_s(face)
        u0, u1, v0, v1 = BRepTools.UVBounds_s(face)
        known = BRepTopAdaptor_FClass2d(face, 1e-9)
        places = [(u0 + (u1 - u0) * (i + .37) / 14, v0 + (v1 - v0) * (j + .41) / 14) for i in range(14) for j in range(14)]
        seen = [normal_at(face, uv) for uv in places if known.Perform(gp_Pnt2d(*uv)) == TopAbs_IN]
        seen = [(np.array(q), np.array(n)) for q, n in seen]
        slope = max((float(n @ way) for _, n in seen), key=abs)
        if abs(slope) > 1e-7:
            sides.append((face, slope > 0))
            continue
        up, down = (all(free(q, n, s) for q, n in seen) for s in (1, -1))
        if 'cut' in vars(p):
            middle = sum(q for q, _ in seen) / len(seen)
            x, y, z, *_ = p.cut[0]
            sides.append((face, float((middle - [x, y, z]) @ way) > 0))
        else:
            sides.append((face, up and not (down and 'behind' in vars(p))))
    total, area = 0.0, {True: 0.0, False: 0.0}
    for face, front in sides:
        area[front] += surface_of(face).Mass()
    for edge in edges(whole):
        touching = {front for face, front in sides if any(edge.IsSame(e) for e in edges(face))}
        total += length_of(edge).Mass() if len(touching) == 2 else 0
    return {'line': total, 'front': area[True], 'back': area[False]}


def case(name, why, given, line, front, back, **more):
    scad = SHADOW + LISTS + text('part', '', given) + 'shadow() part();'
    more.setdefault('scad', None if 'no_scad' in more else scad)
    if more['scad']:
        # A plate of 1 mm: its area is twice the shadow and once the way around it
        more['scad_is'] = lambda m: {'line': m.area - 2 * m.volume}
    return Case(name, why, given, occt=line_of, formula=lambda p: {'line': line, 'front': front, 'back': back}, **more)


pi, UP = math.pi, [0, 0, 1]
PLATE = dict(boxes=[[0, 0, 0, 40, 30, 10]], pull=UP)
HOLE = [[20, 15, -1, 0, 0, 1, 6, 6, 12]]
LEVEL = 'the line is not level, or a part of it lies in the shadow'
SLOPE = math.hypot(5, 8)
CASES = [
    case('plate', 'Around the lower edges, with all upright walls in front.', PLATE, 140, 1200 + 1400, 1200),
    case('plate_behind', 'Around the upper edges.', dict(PLATE, behind=1), 140, 1200, 1200 + 1400),
    case('plate_with_a_hole', 'A second line around the hole.', dict(PLATE, no_cones=HOLE), 140 + 12 * pi,
         1200 - 36 * pi + 1400 + 120 * pi, 1200 - 36 * pi),
    case('ball', 'One circle on a face that had no edge.', dict(balls=[[0, 0, 0, 10]], pull=[1, 2, 2], cut=[[0, 0, 0, 1, 2, 2]]),
         20 * pi, 200 * pi, 200 * pi, fn=(96, 192, 384)),
    case('ring', 'Outside and inside.', dict(rings=[[0, 0, 0, 0, 0, 1, 20, 5]], pull=UP, cut=[[0, 0, 0, 0, 0, 1]]), 80 * pi,
         200 * pi ** 2, 200 * pi ** 2),
    case('lying_bar', 'Along a round wall and straight across its two flat ends.',
         dict(cones=[[0, 0, 0, 1, 0, 0, 8, 8, 40]], pull=UP, cut=[[0, 0, 0, 0, 0, 1]]), 80 + 32, 320 * pi + 64 * pi, 320 * pi + 64 * pi),
    case('lying_cone', 'The lines on a cone are not parallel.',
         dict(cones=[[0, 0, 0, 1, 0, 0, 8, 5, 40]], pull=UP, cut=[[0, 0, 0, 0, 0, 1]]), 26 + 2 * math.hypot(40, 3),
         pi * 13 * math.hypot(40, 3) / 2 + 89 * pi / 2, pi * 13 * math.hypot(40, 3) / 2 + 89 * pi / 2),
    case('cap_and_stem', 'The wall of the stem lies below a ledge.',
         dict(cones=[[0, 0, 0, 0, 0, 1, 5, 5, 12], [0, 0, 12, 0, 0, 1, 14, 11, 10]], pull=UP), 28 * pi,
         121 * pi + 25 * pi * math.hypot(10, 3), 25 * pi + 120 * pi + (196 - 25) * pi),
    case('cup', 'Walls inside that only the back can form, and walls outside that go to the front.',
         dict(boxes=[[0, 0, 0, 40, 30, 30]], no_boxes=[[3, 3, -1, 34, 24, 28]], pull=UP), 140, 1200 + 4200,
         1200 + 2 * 58 * 27),
    case('stepped_line', 'A lower side with a slope in it.',
         dict(outline=[[0, 0], [20, 0], [25, 8], [40, 8], [40, 20], [0, 20]], height=30, pull=[0, 1, 0]),
         2 * (35 + SLOPE) + 60, 1200 + 30 * 32 + 2 * 660, 30 * (35 + SLOPE), no_scad=LEVEL),
    case('slot_below', 'The line goes up and down along the walls of a slot.',
         dict(outline=[[0, 0], [15, 0], [15, 6], [25, 6], [25, 0], [40, 0], [40, 20], [0, 20]], height=30, pull=[0, 1, 0]),
         2 * (40 + 12) + 60, 1200 + 1200 + 2 * 740, 30 * 52, no_scad=LEVEL),
    case('tiny_on_huge', 'A pin of 0.2 mm on a plate of nearly a metre.',
         dict(boxes=[[0, 0, 0, 900, 800, 5]], cones=[[20, 20, 5, 0, 0, 1, 0.1, 0.1, 1]], pull=UP), 3400, 720000 + 17000 + 0.2 * pi, 720000),
    case('far_away', 'Ten metres from the origin.', dict(boxes=[[10000, 5000, 0, 4, 3, 1]], pull=UP), 14, 26, 12),
    Case('undercut', 'A groove in the side.', dict(PLATE, no_boxes=[[30, -1, 3, 20, 40, 4]]), occt=line_of, refused=True),
]
