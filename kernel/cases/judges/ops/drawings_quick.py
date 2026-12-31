# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Hidden lines on triangles (`quick_lines`) against OpenCascade's HLRBRep_PolyAlgo, on flat bodies, where both are exact.

The body is a row of parts as in `sections_parts`, the view a direction to look in and one that goes up. Judged are the
sharp lines: the length of what is seen, the length of what is hidden and not under a seen line, and the box of each, as
`[low x, low y, high x, high y]` on the drawing (x to the right, y up, the origin of space at (0, 0)).

Both sides are cleaned in the same way before they are measured (`tidy` here and in `drawing/tests/judged_drawings_quick.rs`):
lines on one straight line are put together, and from the hidden ones is taken what lies under a seen one. So it does not
matter in how many pieces a program gives a line, nor whether it leaves out a hidden line that lies under a seen one.

OpenSCAD has no hidden lines.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import occt
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.HLRAlgo import HLRAlgo_Projector
from OCP.HLRBRep import HLRBRep_PolyAlgo, HLRBRep_PolyHLRToShape
from OCP.TopAbs import TopAbs_EDGE
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

from judge import Case
from sections_parts import body


def unit(v):
    size = math.sqrt(sum(a * a for a in v))
    return [a / size for a in v]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def seen_from(shape, direction, up):
    """The visible and the hidden sharp lines as segments on the drawing."""
    z = [-a for a in unit(direction)]
    x = unit(cross(up, z))
    BRepMesh_IncrementalMesh(shape, 0.01, False, 0.3, True)
    search = HLRBRep_PolyAlgo()
    search.Load(shape)
    search.Projector(HLRAlgo_Projector(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(*z), gp_Dir(*x))))
    search.Update()
    found = HLRBRep_PolyHLRToShape()
    found.Update(search)
    sides = []
    for some in (found.VCompound(), found.HCompound()):
        segments = []
        if some is not None and not some.IsNull():
            for e in occt.parts(some, TopAbs_EDGE):
                curve = BRepAdaptor_Curve(e)
                a, b = curve.Value(curve.FirstParameter()), curve.Value(curve.LastParameter())
                segments.append(((a.X(), a.Y()), (b.X(), b.Y())))
        sides.append(segments)
    return sides


def straight(segments):
    """The straight lines that the segments lie on, each with its direction, its distance from the origin and intervals."""
    lines = []
    for p, q in segments:
        dx, dy = q[0] - p[0], q[1] - p[1]
        size = math.hypot(dx, dy)
        if size < 1e-4:
            continue
        ux, uy = dx / size, dy / size
        if ux < -1e-6 or (abs(ux) <= 1e-6 and uy < 0):
            ux, uy = -ux, -uy
        for line in lines:
            (vx, vy), c = line[0], line[1]
            if abs(vx * uy - vy * ux) < 1e-5 and all(abs(vx * s[1] - vy * s[0] - c) < 1e-5 for s in (p, q)):
                break
        else:
            line = [(ux, uy), ux * p[1] - uy * p[0], []]
            lines.append(line)
        vx, vy = line[0]
        ends = sorted([vx * p[0] + vy * p[1], vx * q[0] + vy * q[1]])
        line[2].append((ends[0], ends[1]))
    return lines


def union(intervals):
    out = []
    for a, b in sorted(intervals):
        if out and a <= out[-1][1] + 1e-5:
            out[-1][1] = max(out[-1][1], b)
        else:
            out.append([a, b])
    return out


def without(intervals, cover):
    out = []
    for a, b in intervals:
        for c, d in cover:
            if d <= a or c >= b:
                continue
            if c > a:
                out.append((a, c))
            a = max(a, d)
        if b > a:
            out.append((a, b))
    return out


def measured(lines):
    """Length and box of intervals on straight lines."""
    length, points = 0.0, []
    for (ux, uy), c, intervals in lines:
        for a, b in intervals:
            if b - a < 1e-4:
                continue
            length += b - a
            points += [(ux * t - uy * c, uy * t + ux * c) for t in (a, b)]
    if not points:
        return length, [0.0, 0.0, 0.0, 0.0]
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    return length, [min(xs), min(ys), max(xs), max(ys)]


def tidy(visible, hidden):
    seen = [[u, c, union(i)] for u, c, i in straight(visible)]
    behind = []
    for u, c, intervals in straight(hidden):
        cover = []
        for (vx, vy), d, over in seen:
            if abs(vx * u[1] - vy * u[0]) < 1e-5 and abs(d - c) < 1e-5:
                cover += over
        behind.append([u, c, without(union(intervals), union(cover))])
    (a, box_a), (b, box_b) = measured(seen), measured(behind)
    return {'visible': a, 'hidden': b, 'visible_box': box_a, 'hidden_box': box_b}


def judged(p):
    # Faces in one plane that a join leaves beside each other become one, as in our kernel
    return tidy(*seen_from(occt.merged(body(p.body)), p.view[0], p.view[1]))


FRONT = [[0, 1, 0], [0, 0, 1]]
TOP = [[0, 0, -1], [0, 1, 0]]
LEFT = [[1, 0, 0], [0, 0, 1]]
ISO = [[-1, 1, -1], [0, 0, 1]]
SKEW = [[2, 3, -1], [0, 0, 1]]


def box(size, at, kind=1):
    return [kind, *size, *at]


def case(name, why, rows, view, formula=None):
    return Case(name, why, dict(body=rows, view=view), occt=judged, no_scad='OpenSCAD has no hidden lines',
                formula=formula)


ELL = [box((40, 5, 30), (0, 0, 0)), box((31, 7, 21), (10, -1, 10), -1)]
SQUARE_HOLE = [box((40, 30, 10), (0, 0, 0)), box((12, 8, 14), (6, 9, -2), -1)]

CASES = [
    case('box_front', 'The back edges lie under the front ones.', [box((30, 20, 10), (0, 0, 0))], FRONT,
         lambda p: {'visible': 80, 'hidden': 0}),
    case('box_isometric', 'Nine edges seen and three hidden, all shortened alike.', [box((30, 20, 10), (0, 0, 0))], ISO,
         lambda p: {'visible': 180 * math.sqrt(2 / 3), 'hidden': 60 * math.sqrt(2 / 3)}),
    case('box_skew', 'A view along no axis and no diagonal.', [box((30, 20, 10), (-15, -10, -5))], SKEW),
    case('angle_left', 'A step that lies behind an upright.', ELL, LEFT),
    case('angle_isometric', 'An angle that hides a part of its own edges.', ELL, ISO),
    case('angle_top', 'Edges under each other at two heights.', ELL, TOP),
    case('hole_isometric', 'A square hole: edges seen through it.', SQUARE_HOLE, ISO),
    case('hole_front', 'The hole is only dashed lines from the front.', SQUARE_HOLE, FRONT,
         lambda p: {'visible': 100, 'hidden': 20}),
    case('in_front', 'One box hides a quarter of another behind it.',
         [box((10, 2, 10), (0, 0, 0)), box((10, 2, 10), (5, 10, 5))], FRONT, lambda p: {'visible': 70, 'hidden': 10}),
    case('in_front_skew', 'Two boxes apart, one partly before the other, seen obliquely.',
         [box((14, 3, 14), (0, 0, 0)), box((20, 3, 6), (5, 12, 4))], SKEW),
    case('notched', 'A block with a notch in a corner.',
         [box((20, 20, 20), (0, 0, 0)), box((11, 11, 11), (10, -1, 10), -1)], ISO),
    case('wedge', 'A three sided prism with slanted faces.', [[6, 12, 0, 0, 0, 30, 0, 5, 18]], ISO),
    case('wedge_top', 'Its slanted faces seen from above, the edges below under them.', [[6, 12, 0, 0, 0, 30, 0, 5, 18]], TOP),
    case('star', 'A star with deep corners, whose arms hide each other.',
         [[6, 8, 0, 0, -20, 4, -4, 20, 0, 4, 4, 0, 20, -4, 4, -20, 0, -4, -4]], SKEW),
    case('steps', 'Three boxes joined to stairs.',
         [box((30, 20, 5), (0, 0, 0)), box((20, 20, 5), (10, 0, 5)), box((10, 20, 5), (20, 0, 10))], ISO),
    case('tiny_on_huge', 'A small block on a large plate, both seen.',
         [box((1000, 800, 10), (0, 0, 0)), box((2, 3, 1), (500, 400, 10))], ISO),
    case('far_away', 'Far from the origin, the drawing moved with it.', [box((30, 20, 10), (1000, -2000, 3000))], ISO,
         lambda p: {'visible': 180 * math.sqrt(2 / 3), 'hidden': 60 * math.sqrt(2 / 3)}),
]
