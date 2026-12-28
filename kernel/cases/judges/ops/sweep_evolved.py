# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Frames: a cross-section carried around a flat outline, as BRepOffsetAPI_MakeEvolved.

A case gives the `outline` as `ops/sweeps/parts.py` writes a path, in the plane `place` (origin, normal, x axis), the
`section` as rings (u away from the outline to its outside, or to the right of the way of an open one; v along the
normal) and `corners` (cut or round). OpenCascade builds rounded frames on the floor with BRepOffsetAPI_MakeEvolved
itself; its joint type "intersection" for cut corners gives no result, so those are swept with MakePipeShell. It cuts
the walls along splines into several faces, so the oval of splines rests on OpenSCAD and a formula.
"""
from math import pi, sqrt

import numpy as np

from judge import Case
from occt import common, cut, join
from ops.sweeps.parts import (CUT, FLOOR, ROUND, around, axes, carried_on, pipe, run, scad, spine, start_of, three)
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakeEvolved
from OCP.GeomAbs import GeomAbs_JoinType
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt


def placed(outline, place):
    """The pieces of the outline in space."""
    o, x, y, z = axes(place)

    def at(p):
        return [float(c) for c in o + x * p[0] + y * p[1] + z * p[2]]
    return [[piece[0], *[c for p in three(piece[1:]) for c in at(p)]] for piece in outline]


def backwards(piece):
    return [piece[0], *[c for p in reversed(three(piece[1:])) for c in p]]


def closed_(path):
    return bool(np.linalg.norm(np.array(path[0][1:4]) - path[-1][-3:]) < 1e-6)


def samples(piece):
    a = np.array(piece[1:4], dtype=float)
    if piece[0] == 2:
        middle, k, angle = around(piece)
        f = a - middle
        return [middle + f * np.cos(t) + np.cross(k, f) * np.sin(t) for t in np.radians(np.linspace(0, angle, 16))[:-1]]
    return [a]


def walked(p):
    """The outline in space, counter-clockwise when it is closed, and the place of the section at its start."""
    path = placed(p.outline, p.place)
    n = axes(p.place)[3]
    if closed_(path):
        points = [q for piece in path for q in samples(piece)]
        turns = sum(np.cross(a - points[0], b - points[0]) for a, b in zip(points, points[1:] + points[:1]))
        if turns @ n < 0:
            path = [backwards(piece) for piece in reversed(path)]
    first = path[0]
    way = np.array(first[4:7], dtype=float) - first[1:4] if first[0] == 3 else start_of(first)
    way = way / np.linalg.norm(way)
    out = np.cross(way, n)
    return path, [float(c) for c in (*first[1:4], *np.cross(out, n), *out)]


def evolved_of_occt(path, ring):
    """BRepOffsetAPI_MakeEvolved with rounded joints; its profile (u, v) stands at (0, -u, v)."""
    wire = BRepBuilderAPI_MakeWire()
    kind, rest = ring[0], ring[1:]
    if kind == 1:
        circle = gp_Circ(gp_Ax2(gp_Pnt(0, -rest[1], rest[2]), gp_Dir(1, 0, 0)), float(rest[0]))
        wire.Add(BRepBuilderAPI_MakeEdge(circle).Edge())
    else:
        points = [gp_Pnt(0, -rest[i], rest[i + 1]) for i in range(0, len(rest), 2)]
        for a, b in zip(points, points[1:] + points[:1]):
            wire.Add(BRepBuilderAPI_MakeEdge(a, b).Edge())
    maker = BRepOffsetAPI_MakeEvolved(spine(path), wire.Wire(), GeomAbs_JoinType.GeomAbs_Arc, True, True, False, 1e-7)
    maker.Build()
    return maker.Shape()


def oval_volume(p):
    """Steiner: a convex outline of length L gains w L + pi w^2 of area by a rounded offset of w. The curve's length by
    Simpson's rule."""
    a, b, c, d = np.array([[20, 0], [30, 0], [30, 16], [20, 16]], dtype=float)

    def speed(t):
        return np.linalg.norm(3 * ((b - a) * (1 - t) ** 2 + 2 * (c - b) * (1 - t) * t + (d - c) * t * t))
    n = 2000
    long = sum(speed(i / n) + 4 * speed((i + 0.5) / n) + speed((i + 1) / n) for i in range(n)) / 6 / n
    return {'volume': 2 * (40 + 2 * long) + 4 * pi, 'faces': 10}


def by_hand(path, rings, place, reach=20):
    """Cut corners between lines and arcs, also the one that closes the outline: every run, and in each corner what the
    straight continuations of both have in common."""
    def one(ring):
        start, at, parts_, ends, begins = place, place, [], [], []
        for piece in path:
            way = start_of(piece)
            if ends:
                at, corner = turned(ends[-1], way, piece[1:4], ring)
                parts_.append(corner)
            begins.append((at, way))
            parts_.append(run(piece, [ring], at))
            moved_, end_way = carried_on(piece, at)
            ends.append((moved_, end_way))
        if closed_(path):
            parts_.append(turned(ends[-1], begins[0][1], path[0][1:4], ring)[1])
        return join(parts_[0], *[q for q in parts_[1:] if q is not None])

    def turned(end, here, point, ring):
        at, old = end
        corner = np.array(point, dtype=float)
        o, z, x = (np.array(v, dtype=float) for v in three(at))
        k = np.cross(old, here)
        size = np.linalg.norm(k)
        if size < 1e-9:
            return at, None
        k, t = k / size, np.arctan2(size, old @ here)

        def spun(v):
            return v * np.cos(t) + np.cross(k, v) * np.sin(t) + k * (k @ v) * (1 - np.cos(t))
        new = [float(c) for c in (*(corner + spun(o - corner)), *spun(z), *spun(x))]
        both = [run([1, *corner, *(corner + s * d * reach)], [ring], q)
                for s, d, q in ((1, old, at), (-1, here, new))]
        return new, common(*both)
    bodies = [one(r) for r in rings]
    return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]


def rounded(points, wide, high):
    """A rounded frame of a rectangular section outwards, by OpenSCAD's own offset: it rounds what turns out."""
    return 'linear_extrude(%s) difference() { offset(r = %s) polygon(%s); polygon(%s); }' % (high, wide, points, points)


def case(name, why, outline, section, *, place=FLOOR, corners='cut', mode=None, hand=False, evolved=False, refused=False,
         reach=20, **rest):
    given = dict(outline=outline, section=section, place=list(place), corners=corners)

    def built(p):
        path, at = walked(p)
        if evolved:
            bodies = [evolved_of_occt(path, r) for r in p.section]
            return cut(bodies[0], *bodies[1:]) if len(bodies) > 1 else bodies[0]
        if hand:
            return by_hand(path, p.section, at)
        return pipe(path, p.section, at, ROUND if p.corners == 'round' else CUT)
    if not refused and 'scad' not in rest and 'no_scad' not in rest:
        path, at = walked(type('p', (), given))
        rest['scad'] = scad(path, section, at, mode=mode, tip=2 if corners == 'round' else 1, closed=closed_(path),
                            reach=reach)
    return Case(name, why, given, occt=None if 'no_occt' in rest else built, refused=refused, **rest)


def lines(points, closed=True):
    ends = points[1:] + points[:1] if closed else points[1:]
    return [[1, *a, 0, *b, 0] for a, b in zip(points, ends)]


def rect(u0, u1, v0, v1):
    return [0, u0, v0, u1, v0, u1, v1, u0, v1]


def circle(r, x=0, y=0):
    c = r * sqrt(0.5)
    q = [(x + r, y), (x + c, y + c), (x, y + r), (x - c, y + c), (x - r, y), (x - c, y - c), (x, y - r), (x + c, y - c)]
    return [[2, *q[i], 0, *q[i + 1], 0, *q[(i + 2) % 8], 0] for i in (0, 2, 4, 6)]


def volume(v):
    return lambda p: {'volume': v}


C = 10 * sqrt(0.5)
RECT = lines([(0, 0), (30, 0), (30, 20), (0, 20)])
ELL = lines([(0, 0), (30, 0), (30, 15), (15, 15), (15, 30), (0, 30)])
TRIANGLE = lines([(0, 0), (40, 0), (0, 30)])
OUT = [rect(0, 3, 0, 2)]
IN = [rect(-3, 0, 0, 2)]
STEPS = [[0, 0, 0, 4, 0, 4, 1, 2.5, 1, 1, 3, 0, 3]]
SLOT = [[1, 0, 0, 0, 30, 0, 0], [2, 30, 0, 0, 36, 6, 0, 30, 12, 0], [1, 30, 12, 0, 0, 12, 0],
        [2, 0, 12, 0, -6, 6, 0, 0, 0, 0]]
# A half disc on its diameter: two corners of a quarter turn between a line and an arc
DEE = [[1, -10, 0, 0, 10, 0, 0], [2, 10, 0, 0, 0, 10, 0, -10, 0, 0]]
SOFT = [[1, 4, 0, 0, 26, 0, 0], [2, 26, 0, 0, 26 + 4 * sqrt(0.5), 4 - 4 * sqrt(0.5), 0, 30, 4, 0],
        [1, 30, 4, 0, 30, 16, 0], [2, 30, 16, 0, 26 + 4 * sqrt(0.5), 16 + 4 * sqrt(0.5), 0, 26, 20, 0],
        [1, 26, 20, 0, 4, 20, 0], [2, 4, 20, 0, 4 - 4 * sqrt(0.5), 16 + 4 * sqrt(0.5), 0, 0, 16, 0],
        [1, 0, 16, 0, 0, 4, 0], [2, 0, 4, 0, 4 - 4 * sqrt(0.5), 4 - 4 * sqrt(0.5), 0, 4, 0, 0]]
CORNER = lines([(0, 0), (20, 0), (20, 15)], closed=False)
NECK = lines([(0, 0), (20, 0), (20, 8), (30, 8), (30, 0), (50, 0), (50, 20), (30, 20), (30, 12), (20, 12), (20, 20),
              (0, 20)])
NOTCH = lines([(0, 0), (40, 0), (40, 30), (22, 30), (22, 10), (18, 10), (18, 30), (0, 30)])
SLANTED = [100, -50, 20, 1 / 3, 2 / 3, 2 / 3, 2 / 3, -2 / 3, 1 / 3]

CASES = [
    case('rectangle', 'A frame around a rectangle, the walls meeting in the corners.', RECT, OUT, mode=1,
         formula=lambda p: {'volume': 2 * (36 * 26 - 600), 'faces': 10, 'box': [-3, -3, 0, 33, 23, 2]}),
    case('rectangle_inwards', 'The section reaches inwards.', RECT, IN, mode=1, formula=volume(2 * (600 - 24 * 14))),
    case('rectangle_astride', 'The section lies on both sides of the outline.', RECT, [rect(-1, 3, 0, 2)], mode=1,
         formula=volume(2 * (36 * 26 - 28 * 18))),
    case('rectangle_round', 'Rounded corners: quarter cylinders on the outer side.', RECT, OUT, corners='round', mode=2,
         evolved=True, formula=volume(2 * (6 * 50 + 9 * pi))),
    case('clockwise', 'The same outline given the other way round: the outside is the same.',
         lines([(0, 0), (0, 20), (30, 20), (30, 0)]), OUT, mode=1, formula=volume(2 * (36 * 26 - 600))),
    case('moulding', 'A stepped moulding.', RECT, STEPS, mode=1),
    case('moulding_round', 'The stepped moulding with rounded corners.', RECT, STEPS, corners='round', mode=2,
         evolved=True),
    case('ell', 'An outline with a corner that turns inwards.', ELL, [rect(0, 2, 0, 1)], mode=1,
         formula=volume(120 * 2 + 4 * 4)),
    case('ell_round', 'The same rounded: the inner corner stays sharp.', ELL, [rect(0, 2, 0, 1)], corners='round',
         mode=2, evolved=True, formula=volume(240 + 4 * (5 * pi / 4 - 1))),
    case('triangle', 'Sharp corners of 37 and 53 degrees.', TRIANGLE, [rect(0, 2, 0, 1)], mode=1),
    case('triangle_round', 'The same rounded.', TRIANGLE, [rect(0, 2, 0, 1)], corners='round', evolved=True,
         scad=rounded('[[0, 0], [40, 0], [0, 30]]', 2, 1), formula=volume(240 + 4 * pi)),
    case('circle', 'A triangular section around a circle.', circle(10), [[0, 0, 0, 3, 0, 0, 4]], mode=0,
         formula=volume(2 * pi * (10 + 1) * 6)),
    case('slot_bead', 'A round section that rides on a slot.', SLOT, [[1, 2, 0, 0]], mode=0,
         formula=volume(4 * pi * (60 + 12 * pi))),
    case('slot', 'Lines and half circles that go on smoothly.', SLOT, [rect(0, 2, 0, 1)], mode=0,
         formula=volume(2 * (60 + 12 * pi) + 4 * pi)),
    case('soft_rectangle', 'A rectangle with round corners, the section inwards.', SOFT, [rect(-2, 0, 0, 1)], mode=0,
         formula=volume(2 * (68 + 8 * pi) - 4 * pi)),
    case('dee_cut', 'Corners between a line and an arc, also the one that closes the outline.', DEE,
         [rect(0, 2, 0, 1)], mode=2, hand=True, exact=True),
    case('dee_round', 'The same rounded.', DEE, [rect(0, 2, 0, 1)], corners='round', evolved=True,
         scad=rounded('[for (i = [0:$fn / 2]) 10 * [cos(360 * i / $fn), sin(360 * i / $fn)]]', 2, 1)),
    case('dee_astride', 'A section on both sides of a line and an arc.', DEE, [rect(-1.5, 1.5, 0, 2)], mode=2,
         hand=True),
    case('open_corner', 'An open outline with flat ends.', CORNER, [rect(0, 2, 0, 1)], mode=1,
         formula=volume(2 * 35 + 4)),
    case('open_corner_round', 'The same with a rounded corner.', CORNER, [rect(0, 2, 0, 1)], corners='round', mode=2,
         formula=volume(2 * 35 + pi)),
    case('open_arcs', 'A section that rides on an open wave of two quarter circles.',
         [[2, 0, 0, 0, C, 10 - C, 0, 10, 10, 0], [2, 10, 10, 0, 20 - C, 10 + C, 0, 20, 20, 0]], [rect(-1, 1, 0, 1)],
         mode=0, formula=volume(2 * 10 * pi)),
    case('spline_oval', 'Two lines and two curves of degree 3 that go on smoothly.',
         [[1, 0, 0, 0, 20, 0, 0], [3, 20, 0, 0, 30, 0, 0, 30, 16, 0, 20, 16, 0], [1, 20, 16, 0, 0, 16, 0],
          [3, 0, 16, 0, -10, 16, 0, -10, 0, 0, 0, 0, 0]], [rect(0, 2, 0, 1)], mode=0, fn=(96, 192, 384), formula=oval_volume,
         no_occt='OpenCascade cuts the walls along a spline into several faces (MakeEvolved, MakeOffset), and its volume '
                 'between a spline and its exact offset curve is off by a part of 0.00002'),
    case('hollow_section', 'A section with a hole: a frame of square tube.', RECT,
         [rect(0, 4, 0, 4), rect(1, 3, 1, 3)], mode=1, formula=volume(12 * 116)),
    case('upright_far', 'The plane of the outline stands upright a metre away.', RECT, OUT,
         place=[1000, -500, 200, 0, -1, 0, 1, 0, 0], mode=1, formula=volume(672)),
    case('slanted_far', 'The plane of the outline is slanted and away from the origin.', RECT, OUT, place=SLANTED,
         no_scad='OpenSCAD moves every corner to a grid, so slanted walls fall into triangles and are counted as faces',
         formula=lambda p: {'volume': 672, 'faces': 10}),
    case('tiny', 'Everything a sixtieth of the size.',
         lines([(0, 0), (0.5, 0), (0.5, 0.25), (0, 0.25)]), [rect(0, 0.0625, 0, 0.03125)], mode=1, reach=1,
         formula=volume(0.03125 * (0.625 * 0.375 - 0.125))),
    case('huge', 'Sides of two metres and a section of a millimetre.',
         lines([(0, 0), (2000, 0), (2000, 1000), (0, 1000)]), [rect(0, 1, 0, 1)], mode=1, reach=10,
         formula=volume(6004)),
    case('too_deep', 'A rectangle 5 wide cannot take 3 inwards from both sides.',
         lines([(0, 0), (30, 0), (30, 5), (0, 5)]), IN, refused=True),
    case('neck', 'Two sides of a narrow place, far apart along the outline, would meet.', NECK, IN, refused=True),
    case('narrow_notch', 'A notch of 4 cannot take 3 from both sides.', NOTCH, OUT, refused=True),
    case('crossed', 'An outline that crosses itself.', lines([(0, 0), (20, 20), (20, 0), (0, 20)]), IN, refused=True),
    case('tight_circle', 'A circle of radius 2 cannot take 3 inwards.', circle(2), IN, refused=True),
]
