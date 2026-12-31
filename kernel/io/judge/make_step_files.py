# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes the STEP files in io/tests/step with OpenCascade, for the cases `step_shapes` and `step_curves`.

    ~/judges/bin/python make_step_files.py [NAME ...]

Without names every file is written. The files that this program writes come from OpenCascade alone; those whose name
begins with `hand_` are written or edited by hand and are kept as they are.
"""
import math
import pathlib
import sys

from OCP.BRep import BRep_Builder
from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon,
                                BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire, BRepBuilderAPI_NurbsConvert,
                                BRepBuilderAPI_Sewing, BRepBuilderAPI_Transform)
from OCP.BRepLib import BRepLib
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakePrism,
                             BRepPrimAPI_MakeRevol, BRepPrimAPI_MakeSphere, BRepPrimAPI_MakeTorus)
from OCP.GC import GC_MakeArcOfCircle
from OCP.GCE2d import GCE2d_MakeSegment
from OCP.Geom import (Geom_BezierCurve, Geom_BezierSurface, Geom_CylindricalSurface, Geom_Hyperbola,
                      Geom_OffsetCurve, Geom_OffsetSurface, Geom_Parabola, Geom_RectangularTrimmedSurface,
                      Geom_SurfaceOfLinearExtrusion, Geom_SurfaceOfRevolution, Geom_TrimmedCurve)
from OCP.GeomAPI import GeomAPI_PointsToBSpline
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.STEPCAFControl import STEPCAFControl_Writer
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Controller, STEPControl_Writer
from OCP.TCollection import TCollection_ExtendedString
from OCP.TColgp import TColgp_Array1OfPnt, TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfReal, TColStd_Array2OfReal
from OCP.TDataStd import TDataStd_Name
from OCP.TDocStd import TDocStd_Document
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SHELL, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS, TopoDS_Compound, TopoDS_Shell
from OCP.XCAFDoc import XCAFDoc_DocumentTool
from OCP.gp import (gp_Ax1, gp_Ax2, gp_Ax3, gp_Circ, gp_Dir, gp_Elips, gp_Hypr, gp_Parab, gp_Pln, gp_Pnt, gp_Pnt2d,
                    gp_Trsf, gp_Vec)

OUT = pathlib.Path(__file__).resolve().parent.parent / 'tests' / 'step'
Z = gp_Dir(0, 0, 1)
FILES = {}


# OpenCascade writes the numbers of a shape as they are and declares the unit beside them: sizes are in the file's unit.
def file(name, schema='AP214IS', unit='MM', mode=0, assembly=False):
    """Notes a file: its function returns a shape, or with `assembly` fills an XCAF document."""
    def note(build):
        FILES[name] = (build, schema, unit, mode, assembly)
        return build
    return note


def p(x, y, z):
    return gp_Pnt(x, y, z)


def axes(origin=(0, 0, 0), up=(0, 0, 1), along=None):
    if along is None:
        return gp_Ax2(p(*origin), gp_Dir(*up))
    return gp_Ax2(p(*origin), gp_Dir(*up), gp_Dir(*along))


def compound(shapes):
    result, builder = TopoDS_Compound(), BRep_Builder()
    builder.MakeCompound(result)
    for shape in shapes:
        builder.Add(result, shape)
    return result


def pieces(shape, kind):
    cast = {TopAbs_EDGE: TopoDS.Edge_s, TopAbs_FACE: TopoDS.Face_s, TopAbs_SOLID: TopoDS.Solid_s,
            TopAbs_SHELL: TopoDS.Shell_s}[kind]
    explorer = TopExp_Explorer(shape, kind)
    while explorer.More():
        yield cast(explorer.Current())
        explorer.Next()


def done(maker):
    maker.Build()
    assert maker.IsDone()
    return maker.Shape()


def move(shape, x=0, y=0, z=0):
    change = gp_Trsf()
    change.SetTranslation(gp_Vec(x, y, z))
    return BRepBuilderAPI_Transform(shape, change, True).Shape()


def turn(shape, angle, axis=(0, 0, 1)):
    change = gp_Trsf()
    change.SetRotation(gp_Ax1(p(0, 0, 0), gp_Dir(*axis)), math.radians(angle))
    return BRepBuilderAPI_Transform(shape, change, True).Shape()


def mirror(shape, origin=(0, 0, 0), normal=(1, 0, 0)):
    change = gp_Trsf()
    change.SetMirror(gp_Ax2(p(*origin), gp_Dir(*normal)))
    return BRepBuilderAPI_Transform(shape, change, True).Shape()


def scaled(shape, factor, origin=(0, 0, 0)):
    change = gp_Trsf()
    change.SetScale(p(*origin), factor)
    return BRepBuilderAPI_Transform(shape, change, True).Shape()


def edge(*given):
    maker = BRepBuilderAPI_MakeEdge(*given)
    assert maker.IsDone()
    return maker.Edge()


def segment(a, b):
    return edge(p(*a), p(*b))


def wire(*edges):
    maker = BRepBuilderAPI_MakeWire()
    for one in edges:
        maker.Add(one)
    assert maker.IsDone()
    return maker.Wire()


def face(w, plane=True):
    return BRepBuilderAPI_MakeFace(w, plane).Face()


def surface_face(surface, u, v):
    maker = BRepBuilderAPI_MakeFace(surface, u[0], u[1], v[0], v[1], 1e-7)
    assert maker.IsDone()
    result = maker.Face()
    BRepLib.BuildCurves3d_s(result)
    return result


def prism(shape, x=0, y=0, z=0):
    return done(BRepPrimAPI_MakePrism(shape, gp_Vec(x, y, z)))


def revol(shape, angle=360, origin=(0, 0, 0), axis=(0, 0, 1)):
    around = gp_Ax1(p(*origin), gp_Dir(*axis))
    if angle >= 360:
        return done(BRepPrimAPI_MakeRevol(shape, around))
    return done(BRepPrimAPI_MakeRevol(shape, around, math.radians(angle)))


def points(values):
    result = TColgp_Array1OfPnt(1, len(values))
    for i, value in enumerate(values):
        result.SetValue(i + 1, p(*value))
    return result


def spline(values):
    return GeomAPI_PointsToBSpline(points(values)).Curve()


def bezier(values, weights=None):
    if weights is None:
        return Geom_BezierCurve(points(values))
    array = TColStd_Array1OfReal(1, len(weights))
    for i, value in enumerate(weights):
        array.SetValue(i + 1, value)
    return Geom_BezierCurve(points(values), array)


def box(x=10, y=8, z=6, at=(0, 0, 0)):
    return BRepPrimAPI_MakeBox(p(*at), x, y, z).Shape()


def cylinder(r=4, h=10, origin=(0, 0, 0), up=(0, 0, 1), angle=None):
    place = axes(origin, up)
    if angle is None:
        return BRepPrimAPI_MakeCylinder(place, r, h).Shape()
    return BRepPrimAPI_MakeCylinder(place, r, h, math.radians(angle)).Shape()


def sphere(r=5, origin=(0, 0, 0)):
    return BRepPrimAPI_MakeSphere(p(*origin), r).Shape()


def torus(major=8, minor=2, origin=(0, 0, 0)):
    return BRepPrimAPI_MakeTorus(axes(origin), major, minor).Shape()


def cone(a=5, b=2, h=8, origin=(0, 0, 0)):
    return BRepPrimAPI_MakeCone(axes(origin), a, b, h).Shape()


# The profile of most prisms and turned bodies: a curve from (4, 0) to (4, 10) in the plane y = 0, closed by lines
PROFILE = [(4, 0, 0), (6, 0, 2), (5, 0, 5), (7, 0, 8), (4, 0, 10)]


# A flatter curve: OpenCascade's sizes of faces swept along PROFILE are off by up to 1.6 % of a face, see the README
GENTLE = [(4, 0, 0), (5, 0, 2), (5.4, 0, 5), (5, 0, 8), (4, 0, 10)]


def closed(curve_edge, a, b, inner=2.0):
    """A face between a curve in the plane y = 0 from a to b and the line x = inner."""
    return face(wire(curve_edge, segment(b, (inner, 0, b[2])), segment((inner, 0, b[2]), (inner, 0, a[2])),
                     segment((inner, 0, a[2]), a)))


def conic_profiles():
    """Faces in the plane y = 0 with a side that is an ellipse, a hyperbola or a parabola."""
    ellipse = gp_Elips(axes((5, 0, 0), (0, -1, 0), (1, 0, 0)), 4, 2)
    hyper = gp_Hypr(axes((2, 0, 0), (0, -1, 0), (1, 0, 0)), 3, 2)
    para = gp_Parab(axes((8, 0, 0), (0, -1, 0), (-1, 0, 0)), 2)
    result = []
    for curve, a, b in [(ellipse, -1.2, 1.2), (hyper, -1.1, 1.1), (para, -5.0, 5.0)]:
        side = edge(curve, a, b)
        ends = [curve_point(side, at) for at in (0, 1)]
        low, high = sorted(ends, key=lambda q: q[2])
        result.append(closed(side, low, high, inner=1.0))
    return result


def curve_point(one, at):
    from OCP.BRep import BRep_Tool
    from OCP.TopExp import TopExp
    vertex = TopExp.LastVertex_s(one) if at else TopExp.FirstVertex_s(one)
    q = BRep_Tool.Pnt_s(vertex)
    return (q.X(), q.Y(), q.Z())


# Elementary surfaces

@file('boxes_ap203', schema='AP203')
def _():
    return compound([box(), turn(box(3, 4, 5, (20, 0, 0)), 30, (1, 1, 0))])


@file('box_ap242_inch', schema='AP242DIS', unit='INCH')
def _():
    return box(1, 2, 0.5)


@file('box_m', unit='M')
def _():
    return box(0.12, 0.08, 0.06)


@file('cylinder_cm', unit='CM')
def _():
    return cylinder(1.2, 3)


@file('cone_ft', unit='FT')
def _():
    return compound([cone(0.1, 0.03, 0.15), cone(0.06, 0, 0.1, (0.25, 0, 0))])


@file('balls_inch', unit='INCH')
def _():
    return compound([sphere(0.4), sphere(0.25, (1.2, 0, 0))])


@file('rings_ap203', schema='AP203')
def _():
    return compound([torus(12, 3), torus(8, 2, (40, 0, 0))])


@file('parts_of_round')
def _():
    part = BRepPrimAPI_MakeSphere(axes(), 5, math.radians(-30), math.radians(50), math.radians(250)).Shape()
    ring = BRepPrimAPI_MakeTorus(axes((20, 0, 0)), 8, 2, math.radians(130)).Shape()
    tube = cylinder(3, 6, (40, 0, 0), angle=100)
    cup = BRepPrimAPI_MakeCone(axes((55, 0, 0)), 5, 2, 7, math.radians(200)).Shape()
    return compound([part, ring, tube, cup])


@file('cut_cylinder')
def _():
    # A plane across a cylinder cuts an ellipse, a plane along it lines
    slant = turn(box(30, 30, 30, (-15, -15, 0)), 25, (0, 1, 0))
    return done(BRepAlgoAPI_Cut(cylinder(5, 20), move(slant, z=9)))


@file('cross_drilled')
def _():
    return done(BRepAlgoAPI_Cut(cylinder(6, 20), cylinder(2.5, 30, (-15, 0, 10), (1, 0, 0))))


@file('plate_with_holes')
def _():
    plate = box(40, 20, 4)
    for x in (5, 15, 25, 35):
        plate = done(BRepAlgoAPI_Cut(plate, cylinder(3, 4, (x, 10, 0))))
    return plate


# Swept and turned curves

@file('extrusion_spline')
def _():
    side = edge(spline(GENTLE))
    return prism(closed(side, GENTLE[0], GENTLE[-1]), y=7)


@file('extrusion_slanted', schema='AP242DIS')
def _():
    side = edge(spline(GENTLE))
    return prism(closed(side, GENTLE[0], GENTLE[-1]), x=2, y=7, z=1)


@file('extrusion_wavy')
def _():
    side = edge(spline(PROFILE))
    return prism(closed(side, PROFILE[0], PROFILE[-1]), y=7)


@file('extrusion_conics')
def _():
    return compound([move(prism(f, y=5), x=15 * i) for i, f in enumerate(conic_profiles())])


@file('extrusion_bezier')
def _():
    side = edge(bezier([(4, 0, 0), (7, 0, 3), (6, 0, 7), (4, 0, 10)]))
    return prism(closed(side, (4, 0, 0), (4, 0, 10)), y=6)


@file('extrusion_rational')
def _():
    side = edge(bezier([(4, 0, 0), (6, 0, 5), (4, 0, 10)], [1, 1.2, 1]))
    return prism(closed(side, (4, 0, 0), (4, 0, 10)), y=6)


@file('revolution_spline', unit='INCH')
def _():
    side = edge(spline(GENTLE))
    # Not a whole turn: the sizes that OpenCascade gives a wide one in inches are off, see the README
    return revol(closed(side, GENTLE[0], GENTLE[-1]), angle=110)


@file('revolution_part')
def _():
    side = edge(spline(PROFILE))
    return revol(closed(side, PROFILE[0], PROFILE[-1]), angle=140)


@file('revolution_conics')
def _():
    ellipse, _hyperbola, parabola = conic_profiles()
    return compound([revol(ellipse), move(revol(parabola), x=30)])


@file('revolution_conics_part', schema='AP203')
def _():
    ellipse, _hyperbola, parabola = conic_profiles()
    return compound([revol(ellipse, angle=100), move(revol(parabola, angle=100), x=30)])


@file('revolution_hyperbola')
def _():
    # On its own: OpenCascade reads this one as an invalid shape
    return revol(conic_profiles()[1])


@file('revolution_arc_beside_axis')
def _():
    # A circle whose centre lies beside the axis but not in a half plane with it gives no torus
    arc = GC_MakeArcOfCircle(p(4, 1, 0), p(6, 1, 4), p(4, 1, 8)).Value()
    return revol(wire(edge(arc)), angle=270)


@file('revolution_torus_and_sphere')
def _():
    arc = GC_MakeArcOfCircle(p(6, 0, 0), p(8, 0, 2), p(6, 0, 4)).Value()
    outer = revol(closed(edge(arc), (6, 0, 0), (6, 0, 4)))
    half = GC_MakeArcOfCircle(p(0, 0, -5), p(5, 0, 0), p(0, 0, 5)).Value()
    ball = revol(face(wire(edge(half), segment((0, 0, 5), (0, 0, -5)))))
    return compound([outer, move(ball, x=25)])


# Offsets, trimmed surfaces, splines

@file('offset_extrusion')
def _():
    basis = Geom_SurfaceOfLinearExtrusion(spline([(0, 0, 0), (5, 1, 0), (10, 1.4, 0), (15, 1, 0)]), gp_Dir(0, 0, 1))
    first, last = basis.Bounds()[0], basis.Bounds()[1]
    return surface_face(Geom_OffsetSurface(basis, 1.5), (first, last), (0, 8))


@file('offset_revolution')
def _():
    basis = Geom_SurfaceOfRevolution(spline(GENTLE), gp_Ax1(p(0, 0, 0), Z))
    bounds = basis.Bounds()
    return surface_face(Geom_OffsetSurface(basis, -0.5), (0.2, 4.0), (bounds[2], bounds[3]))


@file('trimmed_surfaces')
def _():
    tube = Geom_RectangularTrimmedSurface(Geom_CylindricalSurface(gp_Ax3(axes()), 5), 0.3, 2.8, -1, 6)
    return surface_face(tube, (0.3, 2.8), (-1, 6))


def bezier_surface(weights=None):
    grid = TColgp_Array2OfPnt(1, 3, 1, 4)
    for i in range(3):
        for j in range(4):
            grid.SetValue(i + 1, j + 1, p(5 * i, 4 * j, [0, 2, 1][i] * [1, 3, -1, 2][j]))
    if weights is None:
        return Geom_BezierSurface(grid)
    table = TColStd_Array2OfReal(1, 3, 1, 4)
    for i in range(3):
        for j in range(4):
            table.SetValue(i + 1, j + 1, weights[i] * weights[j])
    return Geom_BezierSurface(grid, table)


@file('bezier_surfaces')
def _():
    plain = surface_face(bezier_surface(), (0, 1), (0, 1))
    rational = surface_face(bezier_surface([1, 2, 1, 0.5]), (0.1, 0.9), (0, 1))
    return compound([plain, move(rational, x=20)])


@file('nurbs_bodies')
def _():
    shapes = [cylinder(4, 10), move(sphere(5), x=20), move(torus(8, 2), x=40), move(cone(4, 2, 6), x=60)]
    return compound([BRepBuilderAPI_NurbsConvert(s, True).Shape() for s in shapes])


# Copies, mirrored places, reversed

@file('mirrored_copies')
def _():
    part = done(BRepAlgoAPI_Cut(box(), cylinder(2, 4, (3, 3, 2))))
    side = edge(spline(PROFILE))
    turned = revol(closed(side, PROFILE[0], PROFILE[-1]), angle=140)
    return compound([part, mirror(part, (-20, 0, 0)), move(turned, y=30), mirror(move(turned, y=30), (-20, 0, 0))])


@file('scaled_copies')
def _():
    part = done(BRepAlgoAPI_Cut(box(), cylinder(2, 4, (3, 3, 2))))
    return compound([part, scaled(part, 2.5, (-10, 0, 0)), scaled(torus(8, 2, (30, 200, 0)), 0.5, (30, 30, 0))])


@file('mirrored_round')
def _():
    part = BRepPrimAPI_MakeTorus(axes((15, 0, 0)), 8, 2, math.radians(130)).Shape()
    ball = BRepPrimAPI_MakeSphere(axes((0, 20, 0)), 5, math.radians(-30), math.radians(50), math.radians(250)).Shape()
    tube = cylinder(3, 6, (40, 0, 0), angle=100)
    return compound([mirror(s, (0, 0, -20), (0, 0, 1)) for s in (part, ball, tube)])


@file('reversed_solid')
def _():
    return done(BRepAlgoAPI_Cut(box(), cylinder(2, 4, (3, 3, 2)))).Reversed()


@file('reversed_faces')
def _():
    return compound([move(f.Reversed(), x=20 * i) for i, f in enumerate(pieces(cylinder(4, 10), TopAbs_FACE))])


# Voids, shells, single faces

@file('voids')
def _():
    one = done(BRepAlgoAPI_Cut(box(30, 20, 20), sphere(5, (8, 10, 10))))
    return done(BRepAlgoAPI_Cut(one, cylinder(4, 8, (22, 10, 6))))


@file('open_shell')
def _():
    faces = list(pieces(box(), TopAbs_FACE))[:5]
    return sewn(faces)


def sewn(faces):
    work = BRepBuilderAPI_Sewing(1e-6)
    for one in faces:
        work.Add(one)
    work.Perform()
    return work.SewedShape()


@file('closed_shell', schema='AP242DIS')
def _():
    return next(pieces(done(BRepAlgoAPI_Cut(box(), cylinder(2, 6, (5, 4, 0)))), TopAbs_SHELL))


@file('single_faces')
def _():
    plane = gp_Pln(p(0, 0, 0), Z)
    outer = BRepBuilderAPI_MakeFace(plane, -10, 10, -6, 6).Face()
    hole = wire(edge(gp_Circ(axes((2, 1, 0), (0, 0, -1)), 3)))
    maker = BRepBuilderAPI_MakeFace(outer)
    maker.Add(hole)
    patch = BRepPrimAPI_MakeSphere(axes((30, 0, 0)), 6, math.radians(10), math.radians(60), math.radians(120)).Shape()
    tube = surface_face(Geom_CylindricalSurface(gp_Ax3(axes((50, 0, 0))), 4), (1.0, 4.0), (2, 9))
    return compound([maker.Face(), next(pieces(patch, TopAbs_FACE)), tube])


@file('whole_sphere_face')
def _():
    return next(pieces(sphere(5), TopAbs_FACE))


@file('whole_torus_face')
def _():
    return next(pieces(torus(8, 2), TopAbs_FACE))


@file('cone_tip_face')
def _():
    return next(pieces(cone(5, 0, 8), TopAbs_FACE))


@file('non_manifold')
def _():
    # Three squares that share an edge, as one shell
    builder, shell = BRep_Builder(), TopoDS_Shell()
    builder.MakeShell(shell)
    faces = []
    for angle in (0, 90, 200):
        a = math.radians(angle)
        q = BRepBuilderAPI_MakePolygon(p(0, 0, 0), p(0, 0, 10), p(8 * math.cos(a), 8 * math.sin(a), 10),
                                       p(8 * math.cos(a), 8 * math.sin(a), 0), True)
        faces.append(face(q.Wire()))
    return sewn_shared(faces)


def sewn_shared(faces):
    work = BRepBuilderAPI_Sewing(1e-6, True, True, True, True)
    for one in faces:
        work.Add(one)
    work.Perform()
    return work.SewedShape()


@file('mixed_compound')
def _():
    plane = BRepBuilderAPI_MakeFace(gp_Pln(p(0, 0, 0), Z), -3, 3, -2, 2).Face()
    w = wire(segment((20, 0, 0), (30, 0, 0)), segment((30, 0, 0), (30, 5, 0)))
    return compound([box(), move(plane, x=14), w, BRepBuilderAPI_MakeVertex(p(5, 5, 20)).Vertex()])


# Places

@file('far_away')
def _():
    part = done(BRepAlgoAPI_Cut(box(), cylinder(2, 6, (5, 4, 0))))
    return compound([move(part, 750, 0, 0), move(part, 1e6, -750, 20), turn(move(part, 1000, 1000, 1000), 33, (1, 2, 3))])


@file('very_small')
def _():
    return compound([box(0.01, 0.02, 0.03), cylinder(0.01, 0.04, (0.1, 0, 0)), sphere(0.01, (0.2, 0, 0))])


@file('small_far_inch', unit='INCH')
def _():
    return compound([box(0.05, 0.05, 0.05, (500, 500, 500)), cylinder(0.2, 0.5, (-750, 0, 0))])


# Assemblies

def nested(depth, k=1.0):
    """A tree `depth` deep: at each level the level below twice, turned and moved, and a part of its own."""
    def build(shapes):
        def name(label, text):
            TDataStd_Name.Set_s(label, TCollection_ExtendedString(text, True))

        def place(x, y, z, angle=0.0, axis=(0, 0, 1)):
            rotation, shift = gp_Trsf(), gp_Trsf()
            rotation.SetRotation(gp_Ax1(p(0, 0, 0), gp_Dir(*axis)), math.radians(angle))
            shift.SetTranslation(gp_Vec(k * x, k * y, k * z))
            return TopLoc_Location(shift.Multiplied(rotation))

        leaf = shapes.AddShape(box(2 * k, 3 * k, 4 * k), False)
        name(leaf, 'block')
        pin = shapes.AddShape(cylinder(k, 5 * k), False)
        name(pin, 'pin')
        below = leaf
        for level in range(1, depth + 1):
            here = shapes.NewShape()
            name(here, 'level %d' % level)
            shapes.AddComponent(here, below, place(0, 0, 0))
            shapes.AddComponent(here, below, place(30 * 2.5 ** level, 0, 0, 30 * level))
            shapes.AddComponent(here, pin, place(0, 0, 10 + 10 * level, 90, (1, 0, 0)))
            below = here
        shapes.UpdateAssemblies()
    return build


for _depth, _schema, _unit in [(1, 'AP203', 'MM'), (2, 'AP214IS', 'INCH'), (3, 'AP242DIS', 'M'), (6, 'AP214IS', 'MM')]:
    file('assembly_%d' % _depth, schema=_schema, unit=_unit, assembly=True)(
        nested(_depth, {'MM': 1.0, 'INCH': 1 / 25.4, 'M': 1e-3}[_unit]))


# Curves and points

@file('curve_lines_and_arcs')
def _():
    arc = GC_MakeArcOfCircle(p(10, 0, 0), p(15, 5, 0), p(10, 10, 0)).Value()
    return wire(segment((0, 0, 0), (10, 0, 0)), edge(arc), segment((10, 10, 0), (0, 10, 5)))


@file('curve_conics')
def _():
    return compound([edge(gp_Elips(axes((0, 0, 0)), 6, 3), 0.4, 2.9),
                     edge(gp_Hypr(axes((20, 0, 0), (0, 1, 1)), 3, 2), -1.0, 0.8),
                     edge(gp_Parab(axes((40, 0, 0), (1, 0, 1)), 2), -3.0, 5.0)])


@file('curve_whole', schema='AP203')
def _():
    return compound([edge(gp_Circ(axes((0, 0, 0), (1, 1, 1)), 4)), edge(gp_Elips(axes((20, 0, 0)), 6, 3))])


@file('curve_splines', unit='INCH')
def _():
    return compound([edge(spline(PROFILE)), edge(bezier([(10, 0, 0), (15, 9, 1), (20, -3, 4), (25, 2, 2)])),
                     edge(bezier([(30, 0, 0), (35, 8, 0), (40, 0, 0)], [1, 0.5, 1])),
                     edge(Geom_TrimmedCurve(spline(PROFILE), 0.2, 0.7))])


@file('curve_far_and_small', unit='M')
def _():
    return compound([segment((0.75, 0, 0), (0.75, 2e-5, 0)), edge(gp_Circ(axes((0, 1, 0)), 1e-5), 0, 3)])


@file('point_cloud')
def _():
    values = [(0, 0, 0), (1, 2, 3), (-750, 10, 0.5), (1e6, -1, 2), (5, 5, 5)]
    return compound([BRepBuilderAPI_MakeVertex(p(*v)).Vertex() for v in values])


@file('point_inch', unit='INCH', schema='AP242DIS')
def _():
    values = [(25.4, 50.8, -12.7), (0, 0, 254)]
    return compound([BRepBuilderAPI_MakeVertex(p(*v)).Vertex() for v in values])


@file('trace_cylinder', mode=1)
def _():
    return cylinder(4, 10)


@file('trace_box', mode=1, schema='AP203')
def _():
    return box()


@file('trace_cut_cylinder', mode=1)
def _():
    slant = turn(box(30, 30, 30, (-15, -15, 0)), 25, (0, 1, 0))
    return done(BRepAlgoAPI_Cut(cylinder(5, 20), move(slant, z=9)))


@file('trace_round', mode=1, unit='INCH')
def _():
    # A whole sphere has no curves in the file, so a part of one
    part = BRepPrimAPI_MakeSphere(axes(), 5, math.radians(-30), math.radians(50), math.radians(250)).Shape()
    return compound([part, move(torus(8, 2), x=30), move(cone(5, 0, 8), x=60)])


@file('trace_swept', mode=1, schema='AP242DIS')
def _():
    side = edge(spline(PROFILE))
    profile = closed(side, PROFILE[0], PROFILE[-1])
    return compound([prism(profile, y=7), move(revol(profile, angle=140), x=20)])


@file('trace_holes', mode=1)
def _():
    return done(BRepAlgoAPI_Cut(cylinder(6, 20), cylinder(2.5, 30, (-15, 0, 10), (1, 0, 0))))


@file('trace_nurbs', mode=1)
def _():
    return BRepBuilderAPI_NurbsConvert(cylinder(4, 10), True).Shape()


def dated(path):
    """Not the time of today, so that the same program gives the same file."""
    text = path.read_text(encoding='utf-8')
    start = text.index('FILE_NAME(') + len('FILE_NAME(')
    parts = text[start:].split("'", 4)
    parts[1], parts[3] = 'Example', '2026-01-01T00:00:00'
    path.write_text(text[:start] + "'".join(parts), encoding='utf-8', newline='\n')


def write(name):
    build, schema, unit, mode, assembly = FILES[name]
    STEPControl_Controller.Init_s()
    for key, value in [('write.step.schema', schema), ('write.step.unit', unit)]:
        assert Interface_Static.SetCVal_s(key, value), (key, value)
    assert Interface_Static.SetIVal_s('write.surfacecurve.mode', mode)
    path = OUT / (name + '.step')
    if assembly:
        document = TDocStd_Document(TCollection_ExtendedString('example'))
        build(XCAFDoc_DocumentTool.ShapeTool_s(document.Main()))
        writer = STEPCAFControl_Writer()
        assert writer.Transfer(document, STEPControl_AsIs)
    else:
        writer = STEPControl_Writer()
        writer.Model(True)
        assert writer.Transfer(build(), STEPControl_AsIs) == IFSelect_RetDone, name
    assert writer.Write(str(path)) == IFSelect_RetDone, name
    dated(path)
    print('%-28s %6d bytes' % (name, path.stat().st_size))


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for one in sys.argv[1:] or list(FILES):
        write(one)
