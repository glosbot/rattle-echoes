# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Section views: the cut faces of whole, half, stepped, turned and broken-out sections, seen along the view.

A case is a body (rows of `sections_parts`), the place of the view (`origin`, `up` towards the viewer, `along` to the
right), and the numbers of the cut in the coordinates of that view. The cut faces are the areas in which the planes of the
cut meet the body, each kept to the part of the view where its plane is, all drawn together on the view. A turned section
turns the body about an axis along y of the view before the second half plane is cut.
"""
import os
import sys
from math import cos, pi, radians, sin, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.gp import gp_Ax1, gp_Circ, gp_Dir, gp_Pln, gp_Pnt, gp_Trsf
from OCP.TopAbs import TopAbs_FACE
from sections_parts import SCAD, body, faceted, flat, plate, sheets

FAR = 3000.0
X, Y, Z = [1, 0, 0], [0, 1, 0], [0, 0, 1]
EMPTY = 'its projection() ends in an error where nothing is cut'


def pieces(p):
    """(x0, y0, x1, y1, disc or None, depth, angle in degrees, x of the axis) of every plane of the cut."""
    every = [-FAR, -FAR, FAR, FAR]
    mode = p.mode
    if mode == 'whole':
        return [(*every, None, p.depth, 0, 0)]
    if mode == 'half':
        k, m, d, upper = p.half
        box = list(every)
        box[int(k) if upper else int(k) + 2] = m
        return [(*box, None, d, 0, 0)]
    if mode == 'stepped':
        k = int(p.along_y)
        edges = [-FAR, *p.jogs, FAR]
        out = []
        for a, b, d in zip(edges, edges[1:], p.depths):
            box = list(every)
            box[k], box[k + 2] = a, b
            out.append((*box, None, d, 0, 0))
        return out
    if mode == 'turned':
        axis, depth, angle = p.turn
        return [(-FAR, -FAR, axis, FAR, None, depth, 0, axis), (axis, -FAR, FAR, FAR, None, depth, angle, axis)]
    x, y, r, depth = p.disc
    return [(*every, (x, y, r), depth, 0, 0)]


def cut(p):
    out = []
    for x0, y0, x1, y1, disc, depth, angle, axis in pieces(p):
        whole = flat(body(p.parts), p.origin, p.up, p.along)          # into the coordinates of the view
        if angle:
            turn = gp_Trsf()
            turn.SetRotation(gp_Ax1(gp_Pnt(axis, 0, depth), gp_Dir(0, 1, 0)), radians(angle))
            whole = BRepBuilderAPI_Transform(whole, turn, True).Shape()
        plane = gp_Pln(gp_Pnt(0, 0, depth), gp_Dir(0, 0, 1))
        sheet = BRepBuilderAPI_MakeFace(plane, -FAR, FAR, -FAR, FAR).Face()
        found = occt.moved(occt.common(sheet, whole), (0, 0, -depth))
        if disc:
            x, y, r = disc
            circle = gp_Circ(occt.frame((x, y, 0), (0, 0, 1)), r)
            edge = BRepBuilderAPI_MakeEdge(circle).Edge()
            keep = BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire()).Face()
        else:
            keep = occt.polygon([(x0, y0, 0), (x1, y0, 0), (x1, y1, 0), (x0, y1, 0)])
        if occt.parts(found, TopAbs_FACE):
            out.append(occt.common(found, keep))
    if not out:
        return sheets(occt.compound([]))
    return sheets(out[0] if len(out) == 1 else occt.join(out[0], *out[1:]))


def scad(p):
    text = []
    for x0, y0, x1, y1, disc, depth, angle, axis in pieces(p):
        keep = (f'translate([{disc[0]}, {disc[1]}]) circle(r = {disc[2]});' if disc else
                f'translate([{x0}, {y0}]) square([{x1 - x0}, {y1 - y0}]);')
        shape = 'into(origin, up, along) made(parts);'
        if angle:
            shape = (f'translate([{axis}, 0, {depth}]) rotate([0, {angle}, 0]) translate([{-axis}, 0, {-depth}]) '
                     + shape)
        text.append(f'intersection() {{ {keep} projection(cut = true) translate([0, 0, {-depth}]) {shape} }}')
    return SCAD + 'linear_extrude(1) union() { ' + ' '.join(text) + ' }'


def case(name, why, parts, mode, origin=(0, 0, 0), up=Z, along=X, depth=0, half=(0, 0, 0, 0), along_y=0, jogs=(0,),
         depths=(0, 0), turn=(0, 0, 0), disc=(0, 0, 0, 0), means=None, no_scad=None, **more):
    p = dict(parts=parts, mode=mode, origin=list(origin), up=list(up), along=list(along), depth=depth,
             half=list(half), along_y=along_y, jogs=list(jogs), depths=list(depths), turn=list(turn), disc=list(disc))
    means = means or (plate if all(abs(part[0]) in (1, 6) for part in parts) and not mode == 'broken' else faceted)
    if no_scad:
        return Case(name, why, p, occt=cut, scad=None, no_scad=no_scad, **more)
    import types
    text = scad(types.SimpleNamespace(**p))
    return Case(name, why, p, occt=cut, scad=text, scad_is=means, **more)


BLOCK = [[1, 40, 30, 20, 0, 0, 0]]
DRILLED = BLOCK + [[-2, 5, 5, 30, 20, 15, -5, *Z]]
TWO_HOLES = [[1, 80, 30, 20, 0, 0, 0], [-2, 5, 5, 30, 20, 15, -5, *Z], [-2, 4, 4, 30, 60, 15, -5, *Z],
             [-1, 10, 40, 8, 35, -5, 12]]
HOUSING = [[1, 60, 40, 30, -30, -20, 0], [-1, 52, 32, 26, -26, -16, 4], [2, 9, 9, 30, 0, 0, 4, *Z],
           [-2, 5, 5, 40, 0, 0, -2, *Z], [-2, 4, 4, 80, -40, 0, 20, *X]]
FLANGE = [[2, 40, 40, 10, 0, 0, 0, *Z], [2, 22, 22, 20, 0, 0, 10, *Z], [-2, 12, 12, 50, 0, 0, -10, *Z],
          [-2, 4, 4, 30, 31, 0, -10, *Z], [-2, 4, 4, 30, -31, 0, -10, *Z], [-2, 4, 4, 30, 0, 31, -10, *Z]]
A = radians(40)
# A shaft along y with a cross hole that leans 40 degrees out of the plane of the view
SHAFT = [[2, 15, 15, 60, 0, -30, 0, *Y], [-2, 3, 3, 40, 0, 5, 0, cos(A), 0, sin(A)], [-1, 3, 12, 6, -1.5, -20, 10]]
ARM = [[1, 60, 40, 40, -30, -20, -20], [-2, 3, 3, 60, 15 * cos(pi / 4), -30, 15 * sin(pi / 4), *Y]]

CASES = [
    case('whole_drilled', 'A block with a hole cut level: a rectangle with a round hole.', DRILLED, 'whole', depth=12,
         formula=lambda p: {'area': 1200 - 25 * pi, 'border': 140 + 10 * pi, 'holes': 1}),
    case('whole_front', 'The same seen from the front, cut through the axis of the hole: two areas.', DRILLED, 'whole',
         up=[0, -1, 0], depth=-15, formula=lambda p: {'area': 600, 'areas': 2}),
    case('whole_aslant', 'A cylinder cut aslant: an ellipse.', [[2, 10, 10, 60, 0, 0, -30, *Z]], 'whole',
         origin=[0, 0, 3], up=[0, 1, 2], formula=lambda p: {'area': pi * 100 * sqrt(5) / 2}),
    case('whole_flange', 'A flange with a hub and holes cut along its axis.', FLANGE, 'whole', up=[0, -1, 0],
         fn=(96, 192, 384)),
    case('half_drilled', 'Half of the cut face of the drilled block.', DRILLED, 'half', half=[0, 20, 12, 1],
         formula=lambda p: {'area': (1200 - 25 * pi) / 2}),
    case('half_flange', 'A half section of the flange along its axis, the lower half along x.', FLANGE, 'half',
         up=[0, -1, 0], half=[0, 0, 0, 0], fn=(96, 192, 384)),
    case('half_along_y', 'A half section whose middle is a line of one y.', HOUSING, 'half', half=[1, 2, 21, 1],
         fn=(96, 192, 384)),
    case('stepped_two_holes', 'Three planes that go through both holes and the slot, at different heights.',
         TWO_HOLES, 'stepped', jogs=[30, 50], depths=[5, 10, 15], fn=(96, 192, 384)),
    case('stepped_along_y', 'Jogs along y of the view.', TWO_HOLES, 'stepped', along_y=1, jogs=[15], depths=[5, 16]),
    case('stepped_housing', 'A stepped section through the post and a wall of a housing.', HOUSING, 'stepped',
         up=[0, -1, 0], jogs=[10], depths=[0, -18], fn=(96, 192, 384)),
    case('turned_shaft', 'An aligned section: the cross hole is turned into the view.', SHAFT, 'turned',
         turn=[0, 0, 40], fn=(96, 192, 384)),
    case('turned_block', 'A half plane through a hole, turned into the view: longer than its own projection.', ARM,
         'turned', turn=[0, 0, 45], fn=(96, 192, 384)),
    case('turned_down', 'A half plane that leans away from the viewer.', ARM, 'turned', turn=[0, 5, -35],
         fn=(96, 192, 384)),
    case('turned_flange', 'A thick ring with three holes, turned by a small angle.',
         [[2, 30, 30, 30, 0, 0, -15, *Y], [-2, 8, 8, 40, 0, -5, 0, *Y], [-2, 4, 4, 40, 19, -5, 7, *Y]], 'turned',
         turn=[0, 0, 20], fn=(96, 192, 384)),
    case('broken_out_block', 'A round broken-out place over the hole.', DRILLED, 'broken', disc=[18, 12, 9, 10],
         fn=(96, 192, 384)),
    case('broken_out_flange', 'A broken-out place over one hole of the flange, seen from the front.', FLANGE, 'broken',
         up=[0, -1, 0], disc=[31, 5, 8, 0], fn=(96, 192, 384)),
    case('broken_out_corner', 'An outline that goes past the body.', BLOCK, 'broken', disc=[0, 0, 10, 15],
         formula=lambda p: {'area': pi * 25}),
    case('above', 'A plane above the body cuts nothing.', BLOCK, 'whole', depth=25, no_scad=EMPTY),
    case('far_away', 'Ten metres from the origin.',
         [[1, 40, 30, 20, 10000, -10000, 5000], [-2, 6, 6, 30, 10020, -9985, 4995, *Z]], 'stepped',
         origin=[10000, -10000, 5000], jogs=[20], depths=[5, 15], fn=(96, 192, 384)),
    case('thin_wall', 'A tube with a wall of 0.2 mm, cut along its axis.',
         [[2, 10, 10, 30, 0, 0, 0, *Z], [-2, 9.8, 9.8, 40, 0, 0, -5, *Z]], 'whole', up=[0, -1, 0],
         no_scad='a wall of 0.2 mm cut through its axis needs more facets than it can take',
         formula=lambda p: {'area': 12, 'areas': 2}),
]
