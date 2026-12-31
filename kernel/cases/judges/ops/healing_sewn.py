# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repair: faces that are loose, beside their places, there twice, missing or in pieces are sewn into one body.

`damage` none: every face has edges of its own. shift: every outline, and not its surface, is moved by `k` times
(cos 2.4i, sin 2.4i, sin 4.08i) for face i. shift_one: face, x, y, z. double: these faces are there twice. lose: these
faces are gone, `fill` puts flat ones back. pieces: face, loop, side and two places (0 to 1): that side is three edges.
surface: face and distance, the surface itself is moved out, outlines stay. kink: the walls at the largest x and y of
a box are one surface of degree 1 with a kink. noborder: face and loop, that loop is gone. See ops/healing_outlines.py
for how faces are counted; shape tube and cone have bottom, top, outer and inner wall, radii `r` at both ends.

OpenCascade repairs itself what only needs sewing (loose faces, a side in pieces) and what needs a flat face filled in.
It has no exact repair of outlines beside their surfaces, of a surface out of place, of a kinked surface and of doubled
faces (its sewing keeps them), so these are built."""
from math import atan, pi, sqrt

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_Sewing
from OCP.ShapeAnalysis import ShapeAnalysis_FreeBounds
from OCP.ShapeFix import ShapeFix_Face, ShapeFix_Shape, ShapeFix_Solid
from OCP.TopAbs import TopAbs_SHELL, TopAbs_WIRE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

from judge import Case
import occt as o
from ops.healing_outlines import (BOX, ELL, HEX, HOLES, MEASURES, PRISM, broken, flat_faces, occt_face, prism_numbers,
                                  prism_occt, sewn)
from ops.healing_turned import tube_numbers


def closed(faces):
    """Faces that are sewn, their holes closed by flat faces, as a solid."""
    sewing = BRepBuilderAPI_Sewing(0.01)
    for face in faces:
        sewing.Add(face)
    sewing.Perform()
    bounds = ShapeAnalysis_FreeBounds(sewing.SewedShape(), 1e-6)
    wires, explore = [], TopExp_Explorer(bounds.GetClosedWires(), TopAbs_WIRE)
    while explore.More():
        wires.append(TopoDS.Wire_s(explore.Current()))
        explore.Next()
    if wires:
        sewing = BRepBuilderAPI_Sewing(0.01)
        for face in faces:
            sewing.Add(face)
        first = BRepBuilderAPI_MakeFace(wires[0], True)
        for wire in wires[1:]:
            first.Add(TopoDS.Wire_s(wire.Reversed()))
        fix = ShapeFix_Face(first.Face())
        fix.FixOrientation()
        sewing.Add(fix.Face())
        sewing.Perform()
    shells = o.parts(sewing.SewedShape(), TopAbs_SHELL)
    if len(shells) != 1:
        raise o.Refused('OpenCascade sews %d shells' % len(shells))
    fix = ShapeFix_Shape(ShapeFix_Solid().SolidFromShell(shells[0]))
    fix.Perform()
    return fix.Shape()


def case(name, why, way, height, damage, k, reach=0.05, holes=(), at=(0, 0, 0), occt=None, fill=0, raised=None,
         facets=None):
    """A prism. `raised`: the good body is this other prism, where a surface itself was moved."""
    way = [list(map(float, q)) for q in way]
    holes = [list(map(float, h)) for h in holes]
    at = list(map(float, at))
    good_way, good_height = raised or (way, height)
    scad = PRISM.replace('height + 2)', 'height + 2, $fn = %d)' % facets) if facets else PRISM
    if raised:
        scad = scad.replace('linear_extrude(height) polygon(way)',
                            'linear_extrude(%r) polygon(%r)' % (good_height, [list(map(float, q)) for q in good_way]))
        scad = scad.replace('h = height + 2', 'h = %r' % (good_height + 2))
    return Case(name, why, dict(shape='prism', way=way, height=float(height), holes=holes, at=at, damage=damage, k=k,
                                reach=float(reach), fill=fill),
                occt=occt or (lambda p: prism_occt(good_way, holes, good_height, at)), scad=scad,
                formula=lambda p: prism_numbers(good_way, holes, good_height, at), scad_is=MEASURES if facets else None)


def sewing_of(way, height):
    return lambda p: sewn(broken(flat_faces(way, [], height, p.at), p.damage, p.k), p.reach, True)


def filling(way, height, lost):
    def occt(p):
        faces = flat_faces(way, [], height, p.at)
        return closed([occt_face(*f) for i, f in enumerate(faces) if i not in lost])
    return occt


def filling_body(solid, z):
    """The faces of a body without the flat one at the height z, filled again."""
    def occt(p):
        keep = o.faces(solid(), lambda x, y, zz: not o.near(zz, z))
        return closed(keep)
    return occt


def round_body(name, why, r, inner, height, damage, k, reach=0.05, fill=0, occt=None):
    """A tube (both radii `r` the same) or a cone."""
    low, high = r
    shape = 'tube' if low == high else 'cone'

    def body():
        whole = o.cylinder(low, height) if low == high else o.cone(low, high, height)
        return o.cut(whole, o.cylinder(inner, height + 2, (0, 0, -1))) if inner else whole

    hole = 'translate([0, 0, -1]) cylinder(r = inner, h = height + 2);' if inner else ''
    scad = 'difference() { cylinder(r1 = r[0], r2 = r[1], h = height); %s }' % hole
    if inner:
        numbers = tube_numbers(low, inner, height)
    else:
        volume = pi * height / 3 * (low * low + low * high + high * high)
        slant = sqrt((high - low) ** 2 + height ** 2)
        numbers = {'volume': volume, 'area': pi * (low * low + high * high + (low + high) * slant), 'bodies': 1,
                   'cavities': 0, 'faces': 3, 'edges': 2, 'box': [-max(r), -max(r), 0, max(r), max(r), height],
                   'centre': [0, 0, height / 4 * (low * low + 2 * low * high + 3 * high * high)
                              / (low * low + low * high + high * high)]}
    given = dict(shape=shape, r=[float(low), float(high)], inner=float(inner), height=float(height), at=[0.0, 0.0, 0.0],
                 damage=damage, k=k, reach=float(reach), fill=fill)
    return Case(name, why, given, occt=occt or (lambda p: body()), scad=scad, formula=lambda p: numbers)


def refused_round(name, why, damage, k):
    given = dict(shape='tube', r=[10.0, 10.0], inner=0.0, height=20.0, at=[0.0, 0.0, 0.0], damage=damage, k=k,
                 reach=0.05, fill=0)

    def occt(p):
        # The wall of the cylinder as a face with fewer borders than it needs
        from OCP import gp
        from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
        surface = gp.gp_Cylinder(gp.gp_Ax3(gp.gp_Pnt(0, 0, 0), gp.gp_Dir(0, 0, 1)), 10)
        if damage == 'noborder':
            circle = gp.gp_Circ(gp.gp_Ax2(gp.gp_Pnt(0, 0, 0), gp.gp_Dir(0, 0, 1)), 10)
            wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(circle).Edge()).Wire()
            maker = BRepBuilderAPI_MakeFace(surface, wire, True)
        else:
            maker = BRepBuilderAPI_MakeFace(surface)
        if not maker.IsDone():
            raise o.Refused('OpenCascade makes no face')
        return maker.Face()

    return Case(name, why, given, occt=occt, refused=True)


BIG = [[0, 0], [500, 0], [500, 300], [0, 300]]

CASES = [
    case('loose_faces', 'The faces of a box share no edges and no corners.', BOX, 10, 'none', [0], occt=sewing_of(BOX, 10)),
    # The reach covers the widest gap between two neighbours, which are moved to different sides.
    case('shifted_prism', 'Every outline of an L prism lies 0.04 mm beside its place.', ELL, 10, 'shift', [0.03],
         reach=0.1),
    case('shifted_plate', 'A plate with two holes, the outlines up to 0.03 mm beside their places.', BOX, 8, 'shift',
         [0.02], reach=0.1, holes=HOLES),
    round_body('shifted_tube', 'The outlines of a tube beside its round walls.', [10, 10], 6, 20, 'shift', [0.02], reach=0.1),
    round_body('shifted_cone', 'The outlines of a cone beside its wall.', [10, 4], 0, 12, 'shift', [0.02], reach=0.1),
    case('shifted_far_away', 'Ten metres away, the outlines beside their places.', HEX, 12, 'shift', [0.015],
         reach=0.1, at=(7000, -6000, 4000)),
    case('shifted_tiny_on_huge', 'A hole of 0.4 mm in a plate of half a metre, outlines beside their places.', BIG, 10,
         'shift', [0.003], reach=0.03, holes=[[300, 200, 0.2]], facets=720),
    case('just_under_reach', 'One lid stands off by 0.049 mm with a reach of 0.05 mm.', BOX, 10, 'shift_one',
         [1, 0.0, 0.0, 0.049]),
    case('doubled_face', 'The top of a box is there twice.', BOX, 10, 'double', [[1]]),
    case('doubled_hole_wall', 'The round wall of a hole is there twice.', BOX, 8, 'double', [[6]], holes=HOLES),
    round_body('doubled_round_wall', 'The outer wall of a tube is there twice.', [10, 10], 6, 20, 'double', [[2]]),
    case('missing_top', 'The top of a box is missing and a flat face fills it.', BOX, 10, 'lose', [[1]], fill=1,
         occt=filling(BOX, 10, [1])),
    case('missing_wall', 'A wall of a hexagon prism is missing.', HEX, 12, 'lose', [[4]], fill=1,
         occt=filling(HEX, 12, [4])),
    case('missing_lid_with_holes', 'The top of a plate with two holes is missing.', BOX, 8, 'lose', [[1]], fill=1,
         holes=HOLES, occt=filling_body(lambda: prism_occt(BOX, HOLES, 8), 8)),
    round_body('missing_ring_lid', 'The ring at the top of a tube is missing.', [10, 10], 6, 20, 'lose', [[1]], fill=1,
               occt=filling_body(lambda: o.cut(o.cylinder(10, 20), o.cylinder(6, 22, (0, 0, -1))), 20)),
    case('side_in_pieces', 'One side of the top is three edges, its neighbour has one.', BOX, 10, 'pieces',
         [1, 0, 0, 0.25, 0.6], occt=sewing_of(BOX, 10)),
    case('top_surface_raised', 'The surface of the top lies 0.03 mm too high: the walls go on to it.', BOX, 10,
         'surface', [1, 0.03], raised=(BOX, 10.03)),
    case('wall_surface_out', 'The surface of one wall lies 0.03125 mm too far out.', BOX, 10, 'surface', [3, 0.03125],
         raised=([[0, 0], [40.03125, 0], [40.03125, 30], [0, 30]], 10)),
    case('kinked_surface', 'Two walls are one surface of degree 1 with a kink of 90 degrees.', BOX, 10, 'kink', [0]),
    refused_round('round_wall_one_border', 'A round wall with a circle at one end only.', 'noborder', [2, 1]),
    refused_round('round_wall_no_border', 'A round wall without any outline: nobody knows its length.', 'noborder',
                  [2, 1, 2, 0]),
]
