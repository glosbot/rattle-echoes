# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Small faces, short edges, open borders: the numbers by which a body is checked against limits."""
import math

from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.ShapeAnalysis import ShapeAnalysis_FreeBounds
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_WIRE
from OCP.TopExp import TopExp, TopExp_Explorer
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_IndexedMapOfShape
from OCP.TopoDS import TopoDS

from judge import Case
from occt import box, compound, cone, cut, cylinder, extrude, faces, moved, polygon, sphere, torus

NO_SCAD = 'OpenSCAD has no faces and no edges to measure'


def size_of(kind, shape):
    props = GProp_GProps()
    kind(shape, props)
    return abs(props.Mass())


def measured(shape):
    """Faces, edges between or beside them without seams, the smallest of each, and the free borders."""
    every = TopTools_IndexedMapOfShape()
    TopExp.MapShapes_s(shape, TopAbs_FACE, every)
    uses = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, uses)
    edges, lengths = [], {}
    for n in range(1, uses.Extent() + 1):
        edge = TopoDS.Edge_s(uses.FindKey(n))
        beside = [TopoDS.Face_s(f) for f in uses.FindFromIndex(n)]
        if BRep_Tool.Degenerated_s(edge) or any(BRep_Tool.IsClosed_s(edge, f) for f in beside):
            continue
        edges.append(edge)
        lengths[n] = size_of(BRepGProp.LinearProperties_s, edge)
    areas, widths = [], []
    for i in range(1, every.Extent() + 1):
        face = TopoDS.Face_s(every.FindKey(i))
        area = size_of(BRepGProp.SurfaceProperties_s, face)
        areas.append(area)
        border = sum(length for n, length in lengths.items()
                     if any(f.IsSame(face) for f in uses.FindFromIndex(n)))
        if border > 0:
            widths.append(2 * area / border)
    bounds = ShapeAnalysis_FreeBounds(shape, 1e-6)
    loops, free = 0, 0.0
    explorer = TopExp_Explorer(bounds.GetClosedWires(), TopAbs_WIRE)
    while explorer.More():
        loops += 1
        free += size_of(BRepGProp.LinearProperties_s, explorer.Current())
        explorer.Next()
    return {'face_count': every.Extent(), 'edge_count': len(edges), 'shortest': min(lengths.values(), default=0.0),
            'smallest_area': min(areas), 'narrowest': min(widths, default=0.0), 'free_loops': loops,
            'free_length': free}


def prism(p):
    return extrude(polygon([(x, y, 0) for x, y in zip(p.xs, p.ys)]), (0, 0, p.height))


def sheet(pieces):
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for piece in pieces:
        sewing.Add(piece)
    sewing.Perform()
    return sewing.SewedShape()


def open_box(p):
    """A box without its top."""
    return sheet(faces(box(p.size), lambda x, y, z: abs(z - p.size[2]) > 1e-9))


def tube(p):
    """The round side of a cylinder, in a compound: the judge looks for free borders in shells."""
    return compound(faces(cylinder(p.r, p.height), lambda x, y, z: 1e-9 < z < p.height - 1e-9))


def case(name, why, given, occt, **more):
    return Case(name, why, given, occt=lambda p: measured(occt(p)), no_scad=NO_SCAD, **more)


def drilled(p):
    return cut(box(p.size), cylinder(p.r, p.size[2] + 2, (p.at[0], p.at[1], -1)))


CASES = [
    case('cube', 'A sound cube: twelve edges of one length and six faces of one size.',
         dict(size=[10, 10, 10]), lambda p: box(p.size),
         formula=lambda p: {'face_count': 6, 'edge_count': 12, 'shortest': 10, 'smallest_area': 100, 'narrowest': 5,
                            'free_loops': 0, 'free_length': 0}),
    case('plate_with_thin_step', 'A step of 0.009 mm along a whole edge leaves a face that narrow.',
         dict(size=[10, 10, 10], cut=[12, 1, 6], at=[-1, 9.991, 5]),
         lambda p: cut(box(p.size), moved(box(p.cut), p.at))),
    case('corner_notch', 'A notch of 0.009 mm in a corner leaves nine short edges.',
         dict(size=[10, 10, 10], cut=[1, 1, 1], at=[9.991, 9.991, 9.991]),
         lambda p: cut(box(p.size), moved(box(p.cut), p.at))),
    case('drilled', 'A hole through a plate: two round edges and no seam counted.',
         dict(size=[40, 30, 10], r=5, at=[20, 15]), drilled,
         formula=lambda p: {'face_count': 7, 'edge_count': 14, 'shortest': 10, 'free_loops': 0}),
    case('hole_near_the_side', 'A hole that reaches within 0.009 mm of the side.',
         dict(size=[20, 20, 5], r=3, at=[10, 3.009]), drilled),
    case('wedge', 'A wedge of 1.9 degrees, a knife edge.',
         dict(xs=[0, 10, 9.99450], ys=[0, 0, 0.33155], height=5), prism),
    case('sliver_bar', 'A bar of 100 by 0.05 by 5: faces a thousand times as long as wide.',
         dict(xs=[0, 100, 100, 0], ys=[0, 0, 0.05, 0.05], height=5), prism,
         formula=lambda p: {'face_count': 6, 'edge_count': 12, 'shortest': 0.05, 'smallest_area': 0.25}),
    case('corner_shape', 'An L shape with a hollow edge.',
         dict(xs=[0, 10, 10, 4, 4, 0], ys=[0, 0, 4, 4, 10, 10], height=3), prism),
    case('torus', 'A ring has one face, no edge and nothing that is narrow.',
         dict(ring=10, tube=3), lambda p: torus(p.ring, p.tube),
         formula=lambda p: {'face_count': 1, 'edge_count': 0, 'smallest_area': 4 * math.pi ** 2 * p.ring * p.tube}),
    case('frustum', 'A cut cone: two round edges of different length.',
         dict(r=5, top=2, height=8), lambda p: cone(p.r, p.top, p.height),
         formula=lambda p: {'face_count': 3, 'edge_count': 2, 'shortest': 4 * math.pi}),
    case('open_box', 'A box without its top has one free border of four edges.',
         dict(size=[30, 20, 10]), open_box,
         formula=lambda p: {'face_count': 5, 'edge_count': 12, 'free_loops': 1, 'free_length': 100}),
    case('open_tube', 'The side of a cylinder has two free circles.',
         dict(r=4, height=9), tube,
         formula=lambda p: {'face_count': 1, 'edge_count': 2, 'free_loops': 2, 'free_length': 16 * math.pi}),
    case('far_and_small', 'A cube of 0.02 mm far from the origin.',
         dict(size=[0.02, 0.02, 0.02], at=[1000, -2000, 3000]), lambda p: moved(box(p.size), p.at),
         formula=lambda p: {'face_count': 6, 'edge_count': 12, 'shortest': 0.02, 'narrowest': 0.01}),
]
