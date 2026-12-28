# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Untrim: holes and outer borders of a trimmed face are taken away again."""
from math import cos, degrees, pi, radians, sqrt

from OCP.Bnd import Bnd_Box
from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepTools import BRepTools
from OCP.GeomAbs import GeomAbs_Cone, GeomAbs_Cylinder, GeomAbs_Plane

import occt
from judge import Case
from occt import faces
from ops.sheets_help import scad_like, sheet, trimmed


def untrimmed(p):
    whole = sheet(p.sheet, p.s)
    for i in range(0, len(p.t), 8):
        whole = trimmed(type(p)(sheet=None, s=None, tool=p.tool, t=p.t[i:i + 8], keep=p.keep, whole=whole))
    face, = faces(occt.merged(whole))
    surface = BRep_Tool.Surface_s(face)
    if p.what == 'holes':
        return BRepBuilderAPI_MakeFace(surface, BRepTools.OuterWire_s(face), True).Face()
    a, b, c, d = BRepTools.UVBounds_s(face)
    more = [float(p.beyond)] * 2
    kind = BRepAdaptor_Surface(face).GetType()
    if kind in (GeomAbs_Cylinder, GeomAbs_Cone):
        # UVBounds takes the poles of the curves along, which reach further. All axes of these cases are the z axis, and
        # v runs along the wall
        limits = Bnd_Box()
        BRepBndLib.AddOptimal_s(face, limits, False, False)
        limits.SetGap(0.0)
        _, _, c, _, _, d = limits.Get()
        if kind == GeomAbs_Cone:
            slope = cos(BRepAdaptor_Surface(face).Cone().SemiAngle())
            c, d = c / slope, d / slope
        more[0] = p.beyond / p.s[0]
        if b - a + 2 * more[0] >= 2 * pi:
            a, b, more[0] = 0, 2 * pi, 0
    elif kind != GeomAbs_Plane:
        return BRepBuilderAPI_MakeFace(surface, 1e-7).Face()
    return BRepBuilderAPI_MakeFace(surface, a - more[0], b + more[0], c - more[1], d + more[1], 1e-7).Face()


def case(name, why, sheet, s, tool, t, keep, what, like, area, beyond=0):
    given = dict(sheet=sheet, s=s, tool=tool, t=t, keep=keep, what=what, beyond=beyond)
    scad, means = scad_like(like)
    return Case(name, why, given, occt=untrimmed, scad=scad, scad_is=means, formula=lambda p: {'area': area})


PLATE = 'plate', [-10, -8, 10, 8]
# A strip of a tube with x above 2.5: a third of a turn
STRIP = [2.5, 0, 0, 1, 0, 0]

CASES = [
    case('one_hole', 'A hole goes, the outline stays.', *PLATE, 'drill', [1, 2, -3, 0, 0, 1, 4, 6], 'outside', 'holes',
         ('plate', [-10, -8, 10, 8]), 320),
    case('three_holes', 'All holes go at once.', *PLATE, 'drill',
         [1, 2, -3, 0, 0, 1, 4, 6, -7, -5, -3, 0, 0, 1, 2, 6, 8, -6, -3, 0, 0, 1, 1, 6], 'outside', 'holes',
         ('plate', [-10, -8, 10, 8]), 320),
    case('bite_stays', 'A bite in the outline is no hole: it stays when the hole beside it goes.', *PLATE, 'drill',
         [10, 0, -3, 0, 0, 1, 4, 6, -4, 0, -3, 0, 0, 1, 3, 6], 'outside', 'holes', ('bitten', [20, 16, 4]), 320 - 8 * pi),
    case('disc_to_square', 'A disc loses its circle: the square around it is left.', *PLATE, 'drill',
         [1, 2, -3, 0, 0, 1, 4, 6], 'inside', 'all', ('plate', [-3, -2, 5, 6]), 64),
    case('disc_and_more', 'The same, with 3 mm more on each side.', *PLATE, 'drill',
         [1, 2, -3, 0, 0, 1, 4, 6], 'inside', 'all', ('plate', [-6, -5, 8, 9]), 196, 3),
    case('holes_and_outline', 'All borders of a plate with a hole.', *PLATE, 'drill', [1, 2, -3, 0, 0, 1, 4, 6],
         'outside', 'all', ('plate', [-10, -8, 10, 8]), 320),
    case('ellipse', 'An ellipse: the rectangle touches it at its four ends.', *PLATE,
         'drill', [-6, 0, -6, 1, 0, 1, 2, 20], 'inside', 'all', ('plate', [0, 0, 4 * sqrt(2), 4]), 16 * sqrt(2)),
    case('tube_cut_aslant', 'A tube with an ellipse at its end: it reaches as high as the highest place of it.', 'tube',
         [5, 20], 'plane', [0, 0, 8, 3, 0, 5], 'back', 'all', ('tube', [5, 11]), 110 * pi),
    case('tube_and_more', 'A tube made longer at both ends.', 'tube', [5, 20], 'plane', [0, 0, 8, 0, 0, 1], 'back', 'all',
         ('tube', [5, 12]), 120 * pi, 2),
    case('strip_of_a_tube', 'A strip of a tube stays a strip.', 'tube', [5, 20], 'plane', STRIP, 'front', 'all',
         ('tube_part', [5, 20, 120]), 200 / 3 * pi),
    case('strip_and_more', 'Two of its sides move along the wall, two along the axis.', 'tube', [5, 20], 'plane', STRIP,
         'front', 'all', ('tube_part', [5, 22, 120 + degrees(2 / 5)]), 22 * 5 * (radians(120) + 2 / 5), 1),
    case('ball_cap', 'The cap of a ball: the whole ball comes back.', 'ball', [5], 'plane', [1, 1, 1, 1, 1, 1], 'front',
         'all', ('ball', [5]), 100 * pi),
    case('half_a_ring', 'Half a ring: the whole ring comes back.', 'ring', [8, 2], 'plane', [0, 0, 0, -1, 0, 0], 'front',
         'all', ('ring', [8, 2]), 64 * pi ** 2),
    case('cone_aslant', 'The foot of a cone, cut aslant.', 'cone', [6, 3, 6], 'plane', [0, 0, 2, 1, 0, 3.5], 'back',
         'all', ('cone', [6, 4.375, 3.25]), pi * 10.375 * sqrt(1.625 ** 2 + 3.25 ** 2)),
]
