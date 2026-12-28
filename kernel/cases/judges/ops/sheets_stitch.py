# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Stitch: faces and sheets sewn together to a skin, and a solid when it is closed."""
from math import pi

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepGProp import BRepGProp
from OCP.BRepLib import BRepLib
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE, TopAbs_SHELL

import occt
from judge import Case
from occt import compound, polygon
from ops.sheets_help import holed, ring_disc, round_disc, scad_like, side_of_tube

NONE = [[0]]


def sewn(p):
    maker = BRepBuilderAPI_Sewing(float(p.limit))
    for row in p.flats:
        if len(row) > 1:
            maker.Add(polygon([row[i:i + 3] for i in range(0, len(row), 3)]))
    for row in p.walls:
        if len(row) > 1:
            maker.Add(side_of_tube(*row))
    for row in p.discs:
        if len(row) > 1:
            maker.Add(round_disc(*row))
    for row in p.rings:
        if len(row) > 1:
            maker.Add(ring_disc(*row))
    for row in p.holed:
        if len(row) > 1:
            maker.Add(holed(*row))
    maker.Perform()
    return maker


def stitched(p):
    shape = sewn(p).SewedShape()
    if not p.solid:
        return shape
    result = []
    for shell in occt.parts(shape, TopAbs_SHELL):
        solid = BRepBuilderAPI_MakeSolid(shell).Solid()
        BRepLib.OrientClosedSolid_s(solid)
        result.append(solid)
    return compound(result)


def counted(p):
    """How many skins there are, and how long their free borders are."""
    maker = sewn(p)
    shape, long = maker.SewedShape(), 0.0
    for i in range(1, maker.NbFreeEdges() + 1):
        props = GProp_GProps()
        BRepGProp.LinearProperties_s(maker.FreeEdge(i), props)
        long += props.Mass()
    shells = len(occt.parts(shape, TopAbs_SHELL))
    # A face that is sewn to nothing is no shell of its own
    alone = len(occt.parts(shape, TopAbs_FACE)) - sum(len(occt.parts(s, TopAbs_FACE))
                                                      for s in occt.parts(shape, TopAbs_SHELL))
    return {'skins': shells + alone, 'free': long}


def case(name, why, scad, *, flats=None, walls=None, discs=None, rings=None, holed=None, limit=1e-4, solid=1, **more):
    given = dict(flats=flats or NONE, walls=walls or NONE, discs=discs or NONE, rings=rings or NONE,
                 holed=holed or NONE, limit=limit, solid=solid)
    more.setdefault('occt', stitched)
    if scad:
        more['scad'] = scad
    return Case(name, why, given, **more)


def block(a, b, c, at=(0, 0, 0)):
    """The six sides of a block, some of them looking inwards."""
    x, y, z = at
    p = [[x + a * (i & 1), y + b * (i >> 1 & 1), z + c * (i >> 2)] for i in range(8)]
    return [sum((p[i] for i in side), []) for side in
            ([0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3])]


def halves(r, z, h, start=20):
    return [[r, z, h, start, start + 180], [r, z, h, start + 180, start + 360]]


STEP = [
    # A step: the floor is one rectangle, its long sides lie beside two shorter ones each
    [0, 0, 0, 9, 0, 0, 9, 5, 0, 0, 5, 0],
    [0, 0, 0, 4, 0, 0, 4, 0, 6, 0, 0, 6], [4, 0, 0, 9, 0, 0, 9, 0, 2, 4, 0, 2],
    [0, 5, 0, 4, 5, 0, 4, 5, 6, 0, 5, 6], [4, 5, 0, 9, 5, 0, 9, 5, 2, 4, 5, 2],
    [0, 0, 0, 0, 5, 0, 0, 5, 6, 0, 0, 6], [9, 0, 0, 9, 5, 0, 9, 5, 2, 9, 0, 2],
    [4, 0, 2, 4, 5, 2, 4, 5, 6, 4, 0, 6], [0, 0, 6, 4, 0, 6, 4, 5, 6, 0, 5, 6], [4, 0, 2, 9, 0, 2, 9, 5, 2, 4, 5, 2]]
OPEN = 'OpenSCAD has no open skins and cannot count them'

CUP = scad_like(('tube', [5, 8]), ('disc', [5]))

CASES = [
    case('block', 'Six rectangles that look to different sides: all have to look outwards in the end.', 'cube([7, 5, 3]);',
         flats=block(7, 5, 3), formula=lambda p: {'volume': 105, 'area': 142, 'faces': 6, 'edges': 12}),
    case('can', 'The circle of a lid beside the two halves of one on the wall.', 'cylinder(r = 5, h = 8);',
         walls=halves(5, 0, 8), discs=[[5, 0, 1], [5, 8, 1]],
         formula=lambda p: {'volume': 200 * pi, 'area': 130 * pi, 'faces': 3}),
    case('can_of_three', 'The wall in three parts of different width.', 'cylinder(r = 5, h = 8);',
         walls=[[5, 0, 8, 0, 90], [5, 0, 8, 90, 250], [5, 0, 8, 250, 360]], discs=[[5, 0, 1], [5, 8, 1]],
         formula=lambda p: {'volume': 200 * pi, 'area': 130 * pi, 'faces': 3}),
    case('two_storeys', 'Two walls above each other, divided at different angles.', 'cylinder(r = 5, h = 8);',
         walls=halves(5, 0, 3) + halves(5, 3, 5, 77), discs=[[5, 0, 1], [5, 8, 1]],
         formula=lambda p: {'volume': 200 * pi, 'area': 130 * pi, 'faces': 3}),
    case('cup', 'A can without its lid stays a surface body.', CUP[0], walls=halves(5, 0, 8), discs=[[5, 0, 1]], solid=0,
         scad_is=CUP[1], formula=lambda p: {'area': 105 * pi, 'faces': 2}),
    case('step', 'One long side beside two short ones, four times.',
         'cube([4, 5, 6]); cube([9, 5, 2]);', flats=STEP,
         formula=lambda p: {'volume': 170, 'faces': 8}),
    case('pipe', 'Two walls between two rings: the inner one looks to the axis.',
         'difference() { cylinder(r = 6, h = 9); translate([0, 0, -1]) cylinder(r = 4, h = 11); }',
         walls=halves(6, 0, 9) + halves(4, 0, 9, 100), rings=[[6, 4, 0], [6, 4, 9]],
         formula=lambda p: {'volume': 180 * pi, 'faces': 4}),
    case('drilled_block', 'A hole through a block, its wall in two halves.',
         'difference() { translate([-6, -5, 0]) cube([12, 10, 4]); translate([0, 0, -1]) cylinder(r = 3, h = 6); }',
         flats=[row for k, row in enumerate(block(12, 10, 4, (-6, -5, 0))) if k > 1], walls=halves(3, 0, 4),
         holed=[[-6, -5, 6, 5, 0, 0, 3, 0], [-6, -5, 6, 5, 0, 0, 3, 4]],
         formula=lambda p: {'volume': 480 - 36 * pi, 'faces': 7}),
    case('tetrahedron', 'Four triangles with no right angle.',
         'polyhedron([[0, 0, 0], [6, 1, 0], [2, 7, 0], [3, 2, 5]], [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0]]);',
         flats=[[0, 0, 0, 6, 1, 0, 2, 7, 0], [0, 0, 0, 6, 1, 0, 3, 2, 5], [6, 1, 0, 2, 7, 0, 3, 2, 5],
                [2, 7, 0, 0, 0, 0, 3, 2, 5]], formula=lambda p: {'volume': 40 * 5 / 6, 'faces': 4}),
    case('two_blocks', 'The sides of two blocks in one heap: two solids.',
         'cube([2, 3, 4]); translate([5, 0, 0]) cube([1, 6, 2]);', flats=block(2, 3, 4) + block(1, 6, 2, (5, 0, 0)),
         formula=lambda p: {'volume': 36, 'bodies': 2, 'faces': 12}),
    case('tiny_and_far', 'A block of a hundredth of a millimetre, a metre away.',
         None, no_scad='its smallest step is too coarse for the moments of so small a body',
         flats=block(0.0078125, 0.015625, 0.03125, (1000, -500, 250)), limit=1e-6,
         formula=lambda p: {'volume': 2 ** -18, 'faces': 6}),
    case('huge', 'A block of twenty metres with a small step in it.', 'cube([20000, 10000, 5000]);',
         flats=block(20000, 10000, 5000), formula=lambda p: {'volume': 1e12}),
    case('gap_within', 'Two sheets 0.02 mm apart, and 0.05 mm are allowed: one skin.', None, no_scad=OPEN, occt=counted,
         flats=[[0, 0, 0, 10, 0, 0, 10, 6, 0, 0, 6, 0], [10.02, 0, 0, 15, 0, 0, 15, 6, 0, 10.02, 6, 0]], limit=0.05,
         solid=0, formula=lambda p: {'skins': 1, 'free': 41.96}),
    case('gap_too_wide', 'The same sheets, and only 0.01 mm are allowed: they stay apart.', None, no_scad=OPEN,
         occt=counted, flats=[[0, 0, 0, 10, 0, 0, 10, 6, 0, 0, 6, 0], [10.02, 0, 0, 15, 0, 0, 15, 6, 0, 10.02, 6, 0]],
         limit=0.01, solid=0, formula=lambda p: {'skins': 2, 'free': 53.96}),
    case('touching_corner', 'Two sheets that share only a corner are not sewn together.', None, no_scad=OPEN,
         occt=counted, flats=[[0, 0, 0, 3, 0, 0, 3, 3, 0, 0, 3, 0], [3, 3, 0, 6, 3, 0, 6, 6, 0, 3, 6, 0]], solid=0,
         formula=lambda p: {'skins': 2, 'free': 24}),
]
