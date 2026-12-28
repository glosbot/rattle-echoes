# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the invented STEP files in io/tests/data with OpenCascade.

    python -I make_examples.py FOLDER

parts.step     an assembly in an assembly, one part used twice, colors on bodies and on a face, a hollow
shapes.step    the kinds of surfaces and curves that CAD programs write, a torus with mirrored axes
surface.step   two surface bodies, in inches
"""
import math
import pathlib
import sys

from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire, BRepBuilderAPI_NurbsConvert,
                                BRepBuilderAPI_Transform)
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakePrism,
                             BRepPrimAPI_MakeRevol, BRepPrimAPI_MakeSphere, BRepPrimAPI_MakeTorus)
from OCP.GeomAPI import GeomAPI_PointsToBSpline
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.Quantity import Quantity_Color, Quantity_TOC_sRGB
from OCP.STEPCAFControl import STEPCAFControl_Writer
from OCP.STEPControl import STEPControl_AsIs
from OCP.TCollection import TCollection_ExtendedString, TCollection_HAsciiString
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TDataStd import TDataStd_Name
from OCP.TDocStd import TDocStd_Document
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SHELL, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS, TopoDS_Compound
from OCP.BRep import BRep_Builder
from OCP.XCAFDoc import XCAFDoc_ColorType, XCAFDoc_DocumentTool
from OCP.gp import gp_Ax1, gp_Ax2, gp_Dir, gp_Elips, gp_Pnt, gp_Trsf, gp_Vec


def name(label, text):
    TDataStd_Name.Set_s(label, TCollection_ExtendedString(text, True))


def color(red, green, blue):
    return Quantity_Color(red, green, blue, Quantity_TOC_sRGB)


def place(x, y, z, turn=0.0, axis=gp_Dir(0, 0, 1)):
    move, rotation = gp_Trsf(), gp_Trsf()
    rotation.SetRotation(gp_Ax1(gp_Pnt(0, 0, 0), axis), math.radians(turn))
    move.SetTranslation(gp_Vec(x, y, z))
    return TopLoc_Location(move.Multiplied(rotation))


def pieces(shape, kind, cast):
    explorer = TopExp_Explorer(shape, kind)
    while explorer.More():
        yield cast(explorer.Current())
        explorer.Next()


def compound(shapes):
    result, builder = TopoDS_Compound(), BRep_Builder()
    builder.MakeCompound(result)
    for shape in shapes:
        builder.Add(result, shape)
    return result


def write(path, build, unit='MM'):
    document = TDocStd_Document(TCollection_ExtendedString('example'))
    build(XCAFDoc_DocumentTool.ShapeTool_s(document.Main()), XCAFDoc_DocumentTool.ColorTool_s(document.Main()))
    Interface_Static.SetCVal_s('write.step.unit', unit)
    writer = STEPCAFControl_Writer()
    writer.SetColorMode(True)
    writer.SetNameMode(True)
    assert writer.Transfer(document, STEPControl_AsIs)
    assert writer.Write(str(path)) == IFSelect_RetDone
    lines = path.read_text(encoding='utf-8').split('\n')
    # Not the time of today, so that the same program gives the same file
    text = '\n'.join(lines)
    start = text.index("FILE_NAME(") + len('FILE_NAME(')
    parts = text[start:].split("'", 4)
    parts[1], parts[3] = 'Example', '2026-01-01T00:00:00'
    path.write_text(text[:start] + "'".join(parts), encoding='utf-8', newline='\n')


def parts(shapes, colors):
    foot = shapes.AddShape(BRepPrimAPI_MakeCylinder(3, 10).Shape(), False)
    name(foot, 'Foot')
    colors.SetColor(foot, color(0.2, 0.4, 0.6), XCAFDoc_ColorType.XCAFDoc_ColorGen)
    hull = BRepAlgoAPI_Cut(BRepPrimAPI_MakeBox(gp_Pnt(-20, -10, 0), 40, 20, 12).Shape(),
                           BRepPrimAPI_MakeSphere(gp_Pnt(0, 0, 6), 4).Shape()).Shape()
    solid = next(pieces(hull, TopAbs_SOLID, TopoDS.Solid_s))
    body = shapes.AddShape(solid, False)
    name(body, 'Gehäuse Ω')
    colors.SetColor(body, color(1, 0.5, 0), XCAFDoc_ColorType.XCAFDoc_ColorGen)
    face = next(pieces(solid, TopAbs_FACE, TopoDS.Face_s))
    label = shapes.AddSubShape(body, face)
    colors.SetColor(label, color(0, 1, 0), XCAFDoc_ColorType.XCAFDoc_ColorSurf)
    feet = shapes.NewShape()
    name(feet, 'Feet')
    name(shapes.AddComponent(feet, foot, place(15, 0, 0)), 'right')
    name(shapes.AddComponent(feet, foot, place(-15, 0, 0, 30, gp_Dir(1, 0, 0))), 'left')
    lamp = shapes.NewShape()
    name(lamp, 'Lamp')
    name(shapes.AddComponent(lamp, body, place(0, 0, 10)), 'body')
    name(shapes.AddComponent(lamp, feet, place(0, 5, 0, 90)), 'feet')
    shapes.UpdateAssemblies()


def revolved():
    points = TColgp_Array1OfPnt(1, 5)
    for i, (x, z) in enumerate([(4, 0), (6, 2), (5, 5), (7, 8), (4, 10)]):
        points.SetValue(i + 1, gp_Pnt(x, 0, z))
    curve = GeomAPI_PointsToBSpline(points).Curve()
    edges = [BRepBuilderAPI_MakeEdge(curve).Edge()]
    for a, b in [((4, 10), (2, 10)), ((2, 10), (2, 0)), ((2, 0), (4, 0))]:
        edges.append(BRepBuilderAPI_MakeEdge(gp_Pnt(a[0], 0, a[1]), gp_Pnt(b[0], 0, b[1])).Edge())
    wire = BRepBuilderAPI_MakeWire(*edges).Wire()
    return BRepPrimAPI_MakeRevol(BRepBuilderAPI_MakeFace(wire).Face(), gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))).Shape()


def prism(edge):
    wire = BRepBuilderAPI_MakeWire(edge).Wire()
    return BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(wire).Face(), gp_Vec(0, 1, 6)).Shape()


def shapes(tool, colors):
    axes = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))
    box = BRepPrimAPI_MakeBox(10, 8, 6).Shape()
    fillet = BRepFilletAPI_MakeFillet(box)
    for edge in pieces(box, TopAbs_EDGE, TopoDS.Edge_s):
        fillet.Add(1.5, edge)
    ellipse = BRepBuilderAPI_MakeEdge(gp_Elips(axes, 5, 3)).Edge()
    # A plane beside the axis cuts a cone along a hyperbola
    cut_cone = BRepAlgoAPI_Cut(BRepPrimAPI_MakeCone(4, 1, 7).Shape(), BRepPrimAPI_MakeBox(gp_Pnt(1.5, -9, -1), 9, 18, 9).Shape()).Shape()
    mirror = gp_Trsf()
    mirror.SetMirror(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(1, 0, 0)))
    # A quarter of a tube around a disc, then mirrored: OpenCascade writes the borders of its torus the wrong way round
    disc = BRepPrimAPI_MakeCylinder(6, 4).Shape()
    round_disc = BRepFilletAPI_MakeFillet(disc)
    for edge in list(pieces(disc, TopAbs_EDGE, TopoDS.Edge_s))[:1]:
        round_disc.Add(1, edge)
    nurbs = BRepBuilderAPI_NurbsConvert(BRepPrimAPI_MakeCylinder(3, 5).Shape(), True).Shape()
    bodies = [
        ('box with fillets', fillet.Shape()),
        ('cone', BRepPrimAPI_MakeCone(4, 0, 7).Shape()),
        ('half cone', BRepPrimAPI_MakeCone(4, 2, 7, math.pi).Shape()),
        ('sphere', BRepPrimAPI_MakeSphere(5).Shape()),
        ('torus', BRepPrimAPI_MakeTorus(6, 2).Shape()),
        ('ellipse', prism(ellipse)),
        ('cut cone', cut_cone),
        ('turned spline', revolved()),
        ('cylinder as a spline with weights', nurbs),
        ('mirrored', BRepBuilderAPI_Transform(round_disc.Shape(), mirror, True).Shape()),
    ]
    for i, (text, shape) in enumerate(bodies):
        shape = next(pieces(shape, TopAbs_SOLID, TopoDS.Solid_s))
        name(tool.AddShape(BRepBuilderAPI_Transform(shape, place(20 * i, 0, 0).Transformation(), False).Shape(), False), text)


def surface(tool, colors):
    shell = next(pieces(BRepPrimAPI_MakeBox(1, 2, 0.5).Shape(), TopAbs_SHELL, TopoDS.Shell_s))
    faces = list(pieces(shell, TopAbs_FACE, TopoDS.Face_s))
    builder = BRep_Builder()
    from OCP.TopoDS import TopoDS_Shell
    cup = TopoDS_Shell()
    builder.MakeShell(cup)
    for face in faces[:5]:
        builder.Add(cup, face)
    label = tool.AddShape(cup, False)
    name(label, 'Cup')
    colors.SetColor(label, color(0.8, 0.8, 0.2), XCAFDoc_ColorType.XCAFDoc_ColorSurf)
    moved = shell.Moved(place(2, 0, 0))
    name(tool.AddShape(moved, False), 'Closed')


if __name__ == '__main__':
    folder = pathlib.Path(sys.argv[1])
    write(folder / 'parts.step', parts)
    write(folder / 'shapes.step', shapes)
    write(folder / 'surface.step', surface, 'INCH')
