# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""All points where two curves, or a curve and a surface meet, and the pieces in which they lie on each other."""
import math

from judge import Case
from occt import Refused
from ops.curves_near import (CURVES, SEARCH, TURN, circle, cone, cylinder, ellipse, line, occ, patch, plane, read_bars, solid,
                             sphere, spline, torus)

try:
    from OCP.BRep import BRep_Tool
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.Geom import Geom_TrimmedCurve
    from OCP.GeomAPI import GeomAPI_IntCS, GeomAPI_ProjectPointOnCurve
    from OCP.IntTools import IntTools_EdgeEdge
    from OCP.TopAbs import TopAbs_VERTEX
    from OCP.TopExp import TopExp
    from OCP.TopoDS import TopoDS
except ImportError:
    pass        # occt.py says that OpenCascade is missing

ROOT = math.sqrt


def told(found, pieces):
    """Each place once, in the order of the first curve: `found` are pairs of its parameter and the point."""
    out = []
    for t, q in sorted(found, key=lambda f: f[0]):
        if all(math.dist(q, o) > 1e-4 for o in out):
            out.append(q)
    return {'n': len(out), 'along': pieces, **{'%s%d' % (c, i): q[k] for i, q in enumerate(out)
                                                for k, c in enumerate('xyz')}}


def meet(a, b):
    """Two curves with IntTools_EdgeEdge, a curve and a surface with GeomAPI_IntCS."""
    (one, u), (two, v) = occ(a), occ(b)
    ends = [TopoDS.Edge_s(solid(c)) for c in (a, b) if c[0] in CURVES]
    found, pieces = [], 0.0

    def point(t):
        q = one.Value(t)
        return [q.X(), q.Y(), q.Z()]
    if b[0] in CURVES:
        search = IntTools_EdgeEdge(*ends)
        search.Perform()
        if not search.IsDone():
            raise Refused('OpenCascade finds no answer')
        parts = search.CommonParts()
        for i in range(1, parts.Length() + 1):
            part = parts.Value(i)
            if part.Type() == TopAbs_VERTEX:
                t = part.VertexParameter1()
                found.append((t if t >= u[0] - 1e-9 else t + TURN, point(t)))
            else:
                first, last = part.Range1()
                pieces += last - first
        # It leaves out where an end lies on the other curve, which OpenCascade asks for each end
        for i in (0, 1):
            for vertex in (TopExp.FirstVertex_s(ends[i]), TopExp.LastVertex_s(ends[i])):
                q = BRep_Tool.Pnt_s(vertex)
                if pieces == 0 and BRepExtrema_DistShapeShape(vertex, ends[1 - i]).Value() < 1e-7:
                    t = GeomAPI_ProjectPointOnCurve(q, one, *u).LowerDistanceParameter() if i else u[0]
                    found.append((t, [q.X(), q.Y(), q.Z()]))
        return told(found, pieces)
    search = GeomAPI_IntCS(Geom_TrimmedCurve(one, *u), two)
    if not search.IsDone():
        raise Refused('OpenCascade finds no answer')
    for i in range(1, search.NbPoints() + 1):
        q = search.Point(i)
        t = search.Parameters(i)[2]
        found.append((t, [q.X(), q.Y(), q.Z()]))
    return told(found, pieces)


# In OpenSCAD the search of `curves_near.py` for all places where the way between both is square to both: where it has
# the length 0 they meet. A touching place is found to some thousandths only.
MEET = SEARCH + '''
function walked_(t) = box[0][2] == 1 ? t - 2 * PI_ * floor((t - box[0][0]) / 2 / PI_ + 1e-9) : t;
hits = sorted_([for (p = places_()) if (p[0] < 1e-5) [walked_(p[1][0]), one_(p[1])]]);
bars_(concat([len(hits)], [for (h = hits) each h[1]]));
'''


def names(n):
    return ['n'] + [c + str(i) for i in range(n) for c in 'xyz']


def case(name, why, a, b, n, no_scad=None, touches=False, **more):
    # Of a touching place OpenSCAD only says that there is one
    read = read_bars(names(0 if touches else n))
    scad = dict(no_scad=no_scad) if no_scad else dict(scad=MEET, scad_is=read)
    return Case(name, why, dict(a_kind=a[0], a=a[1], b_kind=b[0], b=b[1]), occt=lambda p: meet(a, b), **scad, **more)


def at(*points, along=0):
    """The places by hand, in the order of the first curve."""
    return lambda p: {'n': len(points), 'along': along, **{'%s%d' % (c, i): q[k] for i, q in enumerate(points)
                                                            for k, c in enumerate('xyz')}}


SIDE = 'along each other: its search knows only single places'
C = 40 / ROOT(116)
H = ROOT(0.5)
WAVE = spline(3, [0, -6, 0], [6, 14, 0], [12, -16, 0], [18, 15, 0], [24, -5, 0])
SHEET = patch(2, 2, [[[0, 0, 0], [0, 6, 3], [0, 12, 0]], [[6, 0, 3], [6, 6, 8], [6, 12, 3]],
                     [[12, 0, 0], [12, 6, 3], [12, 12, 0]]])

CASES = [
    case('line_and_circle', 'Through a circle.', line([3, -20, 0], [3, 20, 0]), circle(5), 2,
         formula=at([3, -4, 0], [3, 4, 0])),
    case('line_touches_circle', 'A tangent.', line([5, -20, 0], [5, 20, 0]), circle(5), 1, touches=True,
         formula=at([5, 0, 0])),
    case('line_beside_circle', 'Past it by 0.001 mm.', line([5.001, -20, 0], [5.001, 20, 0]), circle(5), 0,
         formula=at()),
    case('crossed_ellipses', 'Two ellipses at a right angle meet four times.', ellipse(10, 4),
         ellipse(10, 4, x=(0, 1, 0)), 4, formula=at([C, C, 0], [-C, C, 0], [-C, -C, 0], [C, -C, 0])),
    case('circles_in_space', 'Two circles of one ball in tilted planes meet twice.', circle(5),
         circle(5, z=(1, 1, 0), x=(0, 0, 1)), 2, formula=at([-5 * H, 5 * H, 0], [5 * H, -5 * H, 0])),
    case('skew_lines', 'Lines that pass each other 0.01 mm apart.', line([-5, 0, 0], [5, 0, 0]),
         line([0, -5, 0.01], [0, 5, 0.01]), 0, formula=at()),
    case('end_to_end', 'Two lines with one end in common.', line([0, 0, 0], [6, 0, 0]), line([6, 0, 0], [6, 7, 2]), 1,
         formula=at([6, 0, 0])),
    case('arcs_that_miss', 'The circles cross, the arcs end before.', circle(5, first=80, last=280),
         circle(3, c=(6, 0, 0)), 0, formula=at()),
    case('two_splines', 'A wave and an arch.', WAVE,
         spline(3, [0, -3, 0], [8, 6, 0], [16, 6, 0], [24, -4, 0]), 4),
    case('wave_and_line', 'A wave crosses its middle line in space.', WAVE, line([-1, 0, 0], [25, 1, 0]), 4),
    case('small_on_large', 'A line of 200 mm through a circle of 0.02 mm.', line([-100, 0.005, 0], [100, 0.005, 0]),
         circle(0.01), 2, formula=at([-0.01 * ROOT(0.75), 0.005, 0], [0.01 * ROOT(0.75), 0.005, 0])),
    case('lines_on_each_other', 'Two lines with a common piece of 4 mm.', line([0, 0, 0], [9, 0, 0]),
         line([5, 0, 0], [20, 0, 0]), 0, no_scad=SIDE, formula=at(along=4)),
    case('line_and_ball', 'Through a ball.', line([-20, 3, 0], [20, 3, 0]), sphere(5), 2,
         formula=at([-4, 3, 0], [4, 3, 0])),
    case('line_touches_ball', 'A tangent.', line([-20, 3, 4], [20, 3, 4]), sphere(5), 1, touches=True,
         formula=at([0, 3, 4])),
    case('line_and_ring', 'Along a chord through both sides of a ring.', line([-20, 1, 0.5], [20, 1, 0.5]),
         torus(8, 2), 4,
         formula=at(*([s * ROOT((8 + t * ROOT(3.75)) ** 2 - 1), 1, 0.5] for s, t in ((-1, 1), (-1, -1), (1, -1),
                                                                                 (1, 1))))),
    case('circle_and_plane', 'A circle through a tilted plane.', circle(5, first=-90, last=270),
         plane(z=(1, 0, 1), x=(0, 1, 0)), 2, formula=at([0, -5, 0], [0, 5, 0])),
    case('ellipse_and_cylinder', 'An ellipse around a thinner cylinder.', ellipse(10, 4), cylinder(6, (-9, 9)), 4,
         formula=at(*([s * ROOT(20 / 0.84), r * ROOT(36 - 20 / 0.84), 0] for s, r in ((1, 1), (-1, 1), (-1, -1),
                                                                                  (1, -1))))),
    case('line_and_cone', 'Through the wall of a cone twice.', line([-20, 0, 2], [20, 0, 2]),
         cone(3, 45, (0, 9)), 2, formula=at([-5, 0, 2], [5, 0, 2])),
    case('wave_and_plane', 'A spline through a plane.', WAVE, plane(z=(0, 1, 0), x=(1, 0, 0)), 4),
    case('line_and_sheet', 'In and out of a bent sheet.', line([-3, 5, 2.5], [15, 6, 3.5]), SHEET, 2),
    case('line_above_sheet', 'Over the sheet.', line([-3, 6, 9], [15, 6, 9]), SHEET, 0, formula=at()),
]
