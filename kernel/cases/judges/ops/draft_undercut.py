# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Undercuts: what keeps a part in a mould of two halves that open along `pull` and against it.

`gap` is the largest free way along the pull between two faces of the body, `pairs` the number of pairs of faces with such a gap.
The body comes from the lists of `draft_shrink.py`. OpenCascade measures the gaps with straight lines through the body, many of
them and then ever closer ones around the widest. OpenSCAD cannot measure.
"""
import math

import numpy as np

from judge import Case
from ops.draft_shrink import solid


def widest(shape, pull, look=()):
    """The largest gap along a direction, and the number of pairs of faces with a gap. `look` are places to look at, too."""
    from OCP.Bnd import Bnd_Box
    from OCP.BRepBndLib import BRepBndLib
    from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
    from OCP.gp import gp_Ax2, gp_Dir, gp_Lin, gp_Pnt
    way = np.array(pull, float) / np.linalg.norm(pull)
    axes = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(*map(float, way)))
    x, y = (np.array([d.X(), d.Y(), d.Z()]) for d in (axes.XDirection(), axes.YDirection()))
    from occt import faces, merged
    shape = merged(shape)
    names = faces(shape)
    seen = set()
    room = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, room)
    low, high = room.CornerMin(), room.CornerMax()
    low, high = np.array([low.X(), low.Y(), low.Z()]), np.array([high.X(), high.Y(), high.Z()])
    middle, size = (low + high) / 2, float(np.linalg.norm(high - low))
    finder = IntCurvesFace_ShapeIntersector()
    finder.Load(shape, 1e-9)

    def gap(a, b):
        start = middle + x * a + y * b - way * size
        finder.Perform(gp_Lin(gp_Pnt(*map(float, start)), gp_Dir(*map(float, way))), 0, 2 * size)
        places = sorted((finder.WParameter(i), i) for i in range(1, finder.NbPnt() + 1))
        kept = [t for i, t in enumerate(places) if i == 0 or t[0] - places[i - 1][0] > 1e-7]
        if len(kept) % 2:
            return 0.0      # the line runs through an edge
        most = 0.0
        for (a, i), (b, k) in zip(kept[1::2], kept[2::2]):
            most = max(most, b - a)
            seen.add(tuple(next(n for n, f in enumerate(names) if f.IsSame(finder.Face(q))) for q in (i, k)))
        return most

    n = 60
    # Not in the middle of anything, so that no line runs through an edge
    grid = [((i + 0.4137) / n - 0.5, (j + 0.5861) / n - 0.5) for i in range(n) for j in range(n)]
    found = sorted(((gap(a * size, b * size), a * size, b * size) for a, b in grid), reverse=True)[:3]
    found += [(gap(*q), *q) for q in (((np.array(p) - middle) @ x, (np.array(p) - middle) @ y) for p in look)]
    best = found[0]
    for start in found:
        step = size / n
        while start[0] > 0 and step > 1e-13 * size:
            near = [(gap(start[1] + a * step, start[2] + b * step), start[1] + a * step, start[2] + b * step)
                    for a, b in ((1, 0.013), (-1, 0.017), (0.011, 1), (0.019, -1), (.7, .7), (-.7, .7), (.7, -.7), (-.7, -.7))]
            top = max(near)
            if top[0] > start[0]:
                start = top
            else:
                step /= 2
        best = max(best, start)
    return {'gap': best[0], 'pairs': len(seen)}


def case(name, why, given, gap, pairs, **more):
    return Case(name, why, given, occt=lambda p: widest(solid(p), p.pull, getattr(p, 'look', ())), scad=None, no_scad='OpenSCAD measures no gaps',
                formula=lambda p: {'gap': gap, 'pairs': pairs}, **more)


UP, BLOCK = [0, 0, 1], [[0, 0, 0, 40, 30, 20]]
SPOOL = dict(cones=[[0, 0, 0, 0, 0, 1, 10, 10, 3], [0, 0, 3, 0, 0, 1, 5, 5, 10], [0, 0, 13, 0, 0, 1, 10, 10, 3]])
CASES = [
    case('block', 'Upright walls hold nothing.', dict(boxes=BLOCK, pull=UP), 0, 0),
    case('slot_in_a_wall', 'A groove in the side.', dict(boxes=BLOCK, no_boxes=[[30, -1, 8, 20, 40, 5]], pull=UP), 5, 1),
    case('hole_across', 'A round hole across the pull: one face lies above itself.',
         dict(boxes=BLOCK, no_cones=[[20, -1, 10, 0, 1, 0, 6, 6, 40]], pull=UP), 12, 1),
    case('hole_along', 'The same hole along the pull holds nothing.',
         dict(boxes=BLOCK, no_cones=[[20, -1, 10, 0, 1, 0, 6, 6, 40]], pull=[0, 1, 0]), 0, 0),
    case('spool', 'The groove between two discs.', dict(SPOOL, pull=UP), 10, 1),
    case('spool_from_the_side', 'From the side it comes out.', dict(SPOOL, pull=[1, 0, 0]), 0, 0),
    case('conical_hole', 'A hole that gets wider below comes out downwards.',
         dict(boxes=BLOCK, no_cones=[[20, 15, -0.5, 0, 0, 1, 9, 5, 21]], pull=UP), 0, 0),
    case('dovetail', 'A groove that gets wider inside holds with both walls.',
         dict(outline=[[0, 0], [40, 0], [40, 20], [25, 20], [30, 12], [10, 12], [15, 20], [0, 20]], height=30, pull=[0, 1, 0]), 8, 2),
    case('cavity', 'A hollow ball inside a block.', dict(boxes=BLOCK, no_balls=[[20, 15, 10, 7]], pull=UP), 14, 1),
    case('aslant', 'A step that only a pull at an angle makes an undercut: the wall leans over the floor.',
         dict(outline=[[0, 0], [40, 0], [40, 10], [20, 10], [20, 30], [0, 30]], height=30, pull=[-1, 2, 0]), 10 * math.sqrt(5), 1),
    case('floor_under_a_wall', 'A pocket does not open at an angle.',
         dict(boxes=BLOCK, no_boxes=[[10, 10, 5, 10, 10, 20]], pull=[1, 0, 2]), 7.5 * math.sqrt(5), 1),
    case('stepped_grooves', 'Three grooves of which the widest counts.',
         dict(boxes=[[0, 0, 0, 40, 30, 40]], no_boxes=[[30, -1, 5, 20, 40, 3], [25, -1, 12, 20, 40, 7], [35, -1, 25, 20, 40, 4]], pull=UP), 7, 3),
    case('fine_slot_in_a_large_body', 'A slot of 0.05 mm in a metre.',
         dict(boxes=[[0, 0, 0, 1000, 800, 50]], no_boxes=[[999, -1, 20, 5, 900, 0.05]], pull=UP, look=[[999.5, 300, 0]]), 0.05, 1),
    case('ring_a_little_aslant', 'Close to its outline the triangles on both sides reach over each other, which is no undercut.',
         dict(rings=[[0, 0, 0, 0, 0, 1, 20, 5]], pull=[1, 0, 10]), 0, 0),
    # In the plane y = 0 two circles of radius 5 lie 40 mm apart, and the widest line touches one of them. s is its distance
    # from the middle, 20 sin the shift of a circle; the gap is the way between the middles less half of the other chord
    case('ring_aslant', 'Nearly from the side one half of the ring lies behind the other.',
         dict(rings=[[0, 0, 0, 0, 0, 1, 20, 5]], pull=[5, 0, 1]),
         200 / math.sqrt(26) - math.sqrt(25 - (40 / math.sqrt(26) - 5) ** 2), 1, wider={'gap': 0.001},
         wider_why='the widest line touches the ring, and OpenCascade finds no two hits there when they are nearly one; the formula is exact'),
    case('far_away', 'Ten metres from the origin.',
         dict(boxes=[[10000, 5000, 0, 4, 3, 2]], no_cones=[[10002, 4999, 1, 0, 1, 0, 0.6, 0.6, 40]], pull=UP), 1.2, 1),
]
