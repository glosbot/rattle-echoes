# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Project to surface: each place of a curve goes to the nearest place of a body or of one of its faces."""
import os
import sys
from math import pi, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from judge import Case
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepTopAdaptor import BRepTopAdaptor_FClass2d
from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve, GeomAPI_ProjectPointOnSurf
from OCP.TopAbs import TopAbs_FACE, TopAbs_OUT, TopAbs_VERTEX
from OCP.gp import gp_Pnt2d
from sections_parts import body, chains, curve, lines

X, Z = [1, 0, 0], [0, 0, 1]
LOOKS = 97


class Target:
    """The faces, edges and corners. The search of OpenCascade for whole shapes takes an edge for the nearest one as soon
    as it is 1e-7 mm from that, which moves a place by up to 0.001 mm; so each is asked alone, and the numbers compared."""

    def __init__(self, shape):
        faces = occt.parts(shape, TopAbs_FACE)
        self.faces = [(BRep_Tool.Surface_s(f), BRepTopAdaptor_FClass2d(f, 1e-9)) for f in faces]
        self.edges = [BRep_Tool.Curve_s(e, 0.0, 1.0) for e in real(shape, faces)]
        self.ends = [ends(e) for e in real(shape, faces)]
        corners = [BRep_Tool.Pnt_s(v) for v in occt.parts(shape, TopAbs_VERTEX)]
        self.corners = [c for c in corners if sum(near_end(c, e) for e in real(shape, faces)) > 1]

    def nearest(self, q):
        found = []
        for i, c in enumerate(self.corners):
            found.append((q.Distance(c), 0, i, c))
        for i, (curve_, (low, high)) in enumerate(zip(self.edges, self.ends)):
            search = GeomAPI_ProjectPointOnCurve(q, curve_, low, high)
            found += [(search.Distance(k), 1, i, search.Point(k)) for k in range(1, search.NbPoints() + 1)]
        for i, (surface, test) in enumerate(self.faces):
            search = GeomAPI_ProjectPointOnSurf(q, surface, 1e-12)
            for k in range(1, search.NbPoints() + 1):
                if test.Perform(gp_Pnt2d(*search.Parameters(k))) != TopAbs_OUT:
                    found.append((search.Distance(k), 2, i, search.Point(k)))
        least = min(f[0] for f in found)
        _, kind, i, at = max((f for f in found if f[0] <= least + 1e-11), key=lambda f: -f[1])
        return np.array([at.X(), at.Y(), at.Z()]), (kind, i)


def near_end(corner, e):
    run = BRepAdaptor_Curve(e)
    closed = run.Value(run.FirstParameter()).Distance(run.Value(run.LastParameter())) < 1e-7
    return not closed and min(run.Value(t).Distance(corner) for t in (run.FirstParameter(), run.LastParameter())) < 1e-7


def ends(e):
    run = BRepAdaptor_Curve(e)
    return run.FirstParameter(), run.LastParameter()


def real(shape, faces):
    """The edges without the seams of round faces."""
    return [e for e in lines(shape) if not any(BRep_Tool.IsClosed_s(e, f) for f in faces)]


def nearest(p):
    """OpenCascade gives the nearest place for one point. Between the places where it goes over to another face, edge or
    corner, the length comes from 64, 128 and 256 of them, and from what each doubling changes."""
    whole = body(p.parts)
    faces = [f for f in occt.parts(whole, TopAbs_FACE) if not any(p.side) or on_side(f, p.side)]
    target = Target(occt.compound(faces))
    found, ends = [], []
    for row in p.curves:
        run = BRepAdaptor_Curve(curve(row))
        low, high = run.FirstParameter(), run.LastParameter()

        def at(t):
            q = run.Value(float(t))
            return target.nearest(q)
        stops, before = [low], at(low + (high - low) * 1e-9)[1]
        for i in range(1, LOOKS + 1):
            a, b = low + (high - low) * (i - 1) / LOOKS, low + (high - low) * i / LOOKS
            while True:
                there = at(b if i < LOOKS else b - (high - low) * 1e-9)[1]
                if there == before or b - a < 1e-12:
                    break
                c, d, after = a, b, there
                for _ in range(48):
                    half = (c + d) / 2
                    own = at(half)[1]
                    if own == before:
                        c = half
                    else:
                        d, after = half, own
                stops.append(d)
                a, before = d, after
        stops.append(high)
        for a, b in zip(stops, stops[1:]):
            room = (b - a) * 1e-9
            found.append(piece(lambda t: at(t)[0], a + room, b - room))
    kept = [f for f in found if f[0] > 1e-7]
    length, box = sum(f[0] for f in kept), np.array([f[2] for f in kept])
    return {'length': length, 'centre': (sum(f[1] for f in kept) / length).tolist(),
            'box': [*box[:, :3].min(axis=0), *box[:, 3:].max(axis=0)], 'chains': chains([f[3] for f in kept], 1e-4)}


def piece(at, a, b):
    places = np.array([at(t) for t in np.linspace(a, b, 257)])
    levels = []
    for step in (4, 2, 1):
        own = places[::step]
        size = np.linalg.norm(np.diff(own, axis=0), axis=1)
        middle = (own[1:] + own[:-1]) / 2
        levels.append(np.array([size.sum(), *(middle * size[:, None]).sum(axis=0)]))
    one, two, four = levels
    best = (16 * (4 * four - two) / 3 - (4 * two - one) / 3) / 15
    return best[0], best[1:], reach(places), [places[0], places[-1]]


def reach(places):
    """The box, with the top of the parabola through the three outermost places."""
    result = []
    for sign in (-1, 1):
        for k in range(3):
            x = sign * places[:, k]
            i = int(x.argmax())
            top = x[i]
            if 0 < i < len(x) - 1:
                bend = x[i - 1] - 2 * x[i] + x[i + 1]
                if bend < -1e-12:
                    by = (x[i - 1] - x[i + 1]) / (2 * bend)
                    top = x[i] - bend * by * by / 2
            result.append(sign * top)
    return result


def on_side(face, side):
    centre = np.array(occt.centre_of(occt.surface_of(face)))
    return np.linalg.norm(centre - side) < 1e-3


def case(name, why, parts, curves, side=(0, 0, 0), **more):
    """`side` is the centre of the one face that counts; zeros stand for all faces."""
    return Case(name, why, dict(parts=parts, curves=curves, side=list(side)), occt=nearest,
                no_scad='OpenSCAD has no curves on a body', **more)


BLOCK = [1, 40, 32, 20, -20, -16, 0]
CASES = [
    case('circle_above_block', 'A circle above a block: only its top is nearest.', [BLOCK],
         [[2, 6, 1, 2, 40, *Z, *X, 0, 360]], formula=lambda p: {'length': 12 * pi, 'centre': [1, 2, 20], 'chains': 1}),
    case('circle_over_the_edge', 'A circle that reaches beyond the block: there it runs along the edge.', [BLOCK],
         [[2, 6, 17, 0, 40, *Z, *X, 0, 360]], formula=lambda p: {'length': 12 * pi * 2 / 3 + 6 * sqrt(3)}),
    case('line_over_the_corner', 'A line past a corner: two edges and the top, and the corner itself for a while.', [BLOCK],
         [[1, 10, 0, 30, 35, 30, 34]]),
    case('line_through_the_block', 'A line that sinks through a block: from its top the answer jumps to a side.', [BLOCK],
         [[1, 0, 1, 26, 30, 3, 5]]),
    case('circle_around_block', 'A wide circle around a block: a rectangle around its sides.', [BLOCK],
         [[2, 60, 0, 0, 10, *Z, *X, 0, 360]], formula=lambda p: {'length': 144, 'centre': [0, 0, 10], 'chains': 1}),
    case('line_on_cylinder', 'A slanted line beside a cylinder.', [[2, 10, 10, 40, 0, 0, 0, *Z]],
         [[1, 20, -6, 8, 14, 9, 30]]),
    case('line_over_cylinder_end', 'A line that goes from the side of a cylinder over its rim to its top.',
         [[2, 10, 10, 40, 0, 0, 0, *Z]], [[1, 20, -6, 30, 2, 5, 50]]),
    case('line_on_ball', 'A line beside a ball: a piece of a great circle.', [[3, 10, 0, 0, 0]],
         [[1, -5, -6, 20, 8, 7, 15]]),
    case('circle_on_cone', 'A circle beside a cone.', [[2, 12, 4, 30, 0, 0, 0, *Z]],
         [[2, 5, 20, 0, 18, *X, 0, 1, 0, 0, 360]]),
    case('line_on_ring', 'A line above a ring, across its hole: the answer jumps from one side to the other.',
         [[4, 20, 5, 0, 0, 0, *Z]], [[1, 24, 3, 12, 14, -4, 9]]),
    case('free_curve_on_free_profile', 'A free curve beside a free face.',
         [[7, 40, -20, 12, -3, 16, 18, -8, 22, -12, 0]], [[3, 20, 16, -8, 12, 26, 0, 2, 22, 2, -8, 30, 10]]),
    case('one_face', 'Only the top of the block counts, although a side is nearer.', [BLOCK],
         [[1, 10, 2, 30, 30, 5, 10]], side=(0, 0, 20)),
    case('one_side', 'Only a side of the block counts: above it everything comes together on its edge.', [BLOCK],
         [[1, 30, -6, 5, 18, 7, 40]], side=(20, 0, 10)),
    case('far_away', 'Ten metres from the origin.', [[2, 10, 10, 40, 10000, 10000, 0, *Z]],
         [[2, 25, 10000, 10000, 15, *Z, *X, 0, 360]],
         formula=lambda p: {'length': 20 * pi, 'centre': [10000, 10000, 15], 'chains': 1}),
]
