# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes the STEP files of OpenCascade that the cases of step_extra read, into io/tests/step/theirs_*.step.

    ~/judges/bin/python make.py

The files have no time of their own. OpenCascade is used as a finished program; it does not always write its records in
the same order, which changes nothing in what they say.
"""
import os
import re
import tempfile

from OCP.BRep import BRep_Builder
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeVertex, BRepBuilderAPI_MakeWire
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec
from OCP.Interface import Interface_Static
from OCP.Quantity import Quantity_Color, Quantity_TOC_RGB
from OCP.STEPCAFControl import STEPCAFControl_Writer
from OCP.STEPControl import STEPControl_AsIs
from OCP.TCollection import TCollection_ExtendedString, TCollection_HAsciiString
from OCP.TDataStd import TDataStd_Name
from OCP.TDocStd import TDocStd_Document
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS_Compound
from OCP.XCAFDoc import XCAFDoc_Area, XCAFDoc_Centroid, XCAFDoc_ColorType, XCAFDoc_DocumentTool, XCAFDoc_Volume

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', '..', 'io', 'tests', 'step')
TIME = '2026-01-01T00:00:00'


def text(word):
    return TCollection_ExtendedString(word, True)


class Doc:
    """A document of OpenCascade with its tools."""

    def __init__(self):
        self.doc = TDocStd_Document(text('d'))
        main = self.doc.Main()
        self.shapes = XCAFDoc_DocumentTool.ShapeTool_s(main)
        self.colors = XCAFDoc_DocumentTool.ColorTool_s(main)
        self.layers = XCAFDoc_DocumentTool.LayerTool_s(main)
        self.materials = XCAFDoc_DocumentTool.MaterialTool_s(main)

    def add(self, name, shape):
        label = self.shapes.AddShape(shape, False)
        TDataStd_Name.Set_s(label, text(name))
        return label

    def face(self, label, shape, number, name):
        found = TopExp_Explorer(shape, TopAbs_FACE)
        for _ in range(number):
            found.Next()
        face = self.shapes.AddSubShape(label, found.Current())
        TDataStd_Name.Set_s(face, text(name))
        return face

    def layer(self, label, name):
        self.layers.SetLayer(label, text(name))

    def color(self, label, rgb, curve=False):
        kind = XCAFDoc_ColorType.XCAFDoc_ColorCurv if curve else XCAFDoc_ColorType.XCAFDoc_ColorSurf
        self.colors.SetColor(label, Quantity_Color(*rgb, Quantity_TOC_RGB), kind)

    def material(self, label, name, about, density):
        self.materials.SetMaterial(label, TCollection_HAsciiString(name), TCollection_HAsciiString(about), density,
                                   TCollection_HAsciiString('DENSITY'), TCollection_HAsciiString('g/cm^3'))

    def checked(self, label, volume, area, centre):
        XCAFDoc_Volume.Set_s(label, volume)
        XCAFDoc_Area.Set_s(label, area)
        XCAFDoc_Centroid.Set_s(label, gp_Pnt(*centre))


def write(doc, name, schema='AP214IS', unit='MM', prefix=None):
    writer = STEPCAFControl_Writer()
    Interface_Static.SetCVal_s('write.step.schema', schema)
    Interface_Static.SetCVal_s('write.step.unit', unit)
    Interface_Static.SetIVal_s('write.surfacecurve.mode', 0)
    Interface_Static.SetIVal_s('write.stepcaf.subshapes.name', 1)
    writer.SetColorMode(True)
    writer.SetNameMode(True)
    writer.SetLayerMode(True)
    writer.SetMaterialMode(True)
    writer.SetPropsMode(True)
    with tempfile.TemporaryDirectory() as folder:
        here = os.getcwd()
        os.chdir(folder)
        try:
            if prefix:
                writer.Transfer(doc.doc, STEPControl_AsIs, prefix)
            else:
                writer.Transfer(doc.doc, STEPControl_AsIs)
            writer.Write('out.step')
            keep('out.step', os.path.join(OUT, 'theirs_%s.step' % name))
        finally:
            os.chdir(here)


def keep(source, target):
    with open(source, 'rb') as f:
        data = f.read()
    data = re.sub(rb"'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d'", b"'%s'" % TIME.encode(), data, count=1)
    # AP203 says the day and the time in records of their own
    data = re.sub(rb'CALENDAR_DATE\(\d+,\d+,\d+\)', b'CALENDAR_DATE(2026,1,1)', data)
    data = re.sub(rb'LOCAL_TIME\(\d+,\d+,', b'LOCAL_TIME(0,0,', data)
    with open(target, 'wb') as f:
        f.write(data)


def box(x, y, z):
    return BRepPrimAPI_MakeBox(x, y, z).Shape()


def moved(x, y, z):
    change = gp_Trsf()
    change.SetTranslation(gp_Vec(x, y, z))
    return TopLoc_Location(change)


def edge(a, b):
    return BRepBuilderAPI_MakeEdge(gp_Pnt(*a), gp_Pnt(*b)).Edge()


def wire(*points):
    made = BRepBuilderAPI_MakeWire()
    for a, b in zip(points, points[1:]):
        made.Add(edge(a, b))
    return made.Wire()


def circle(radius, turns):
    ring = gp_Circ(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), radius)
    return BRepBuilderAPI_MakeEdge(ring, 0.0, turns).Edge()


def layers():
    doc = Doc()
    shape = box(10, 20, 30)
    part = doc.add('Würfel Ω', shape)
    doc.layer(part, 'outer')
    top = doc.face(part, shape, 5, 'top face')
    doc.layer(top, 'marks')
    doc.layer(doc.face(part, shape, 0, 'side é'), 'marks')
    write(doc, 'layers')


def assembly():
    doc = Doc()
    block = doc.add('block', box(10, 10, 10))
    pin = doc.add('Stift', BRepPrimAPI_MakeCylinder(3, 12).Shape())
    top = doc.shapes.NewShape()
    TDataStd_Name.Set_s(top, text('Zusammenbau'))
    for part, at, name in ((block, (0, 0, 0), 'left'), (block, (20, 0, 0), 'rechts ß'), (pin, (40, 0, 0), 'pin')):
        TDataStd_Name.Set_s(doc.shapes.AddComponent(top, part, moved(*at)), text(name))
    doc.layer(block, 'blocks')
    doc.layer(pin, 'pins')
    doc.shapes.UpdateAssemblies()
    write(doc, 'assembly')


def material(name, schema, unit):
    doc = Doc()
    part = doc.add('bar', box(10, 20, 30))
    doc.material(part, 'Steel', 'S235', 7.85)
    other = doc.add('sheet', box(40, 30, 1))
    doc.material(other, 'Aluminium', 'EN AW-6060', 2.7)
    write(doc, name, schema, unit)


def checked(name, schema, unit):
    doc = Doc()
    part = doc.add('checked', box(10, 20, 30))
    doc.checked(part, 6000.0, 2200.0, (5.0, 10.0, 15.0))
    write(doc, name, schema, unit)


def wires(name, schema, unit):
    doc = Doc()
    path = doc.add('path', wire((0, 0, 0), (30, 0, 0), (30, 40, 0)))
    doc.layer(path, 'wires')
    doc.color(path, (0, 0, 1), curve=True)
    doc.add('ring', circle(5, 6.283185307179586))
    bow = doc.add('bow', circle(8, 1.5707963267948966))
    doc.color(bow, (1, 0, 0), curve=True)
    write(doc, name, schema, unit)


def points():
    doc = Doc()
    for name, at in (('one', (1, 2, 3)), ('two', (-4, 5.5, 6))):
        doc.add(name, BRepBuilderAPI_MakeVertex(gp_Pnt(*at)).Vertex())
    mixed = TopoDS_Compound()
    builder = BRep_Builder()
    builder.MakeCompound(mixed)
    builder.Add(mixed, edge((0, 0, 0), (0, 0, 7)))
    builder.Add(mixed, BRepBuilderAPI_MakeVertex(gp_Pnt(9, 9, 9)).Vertex())
    doc.add('mixed', mixed)
    write(doc, 'points')


def hidden(name, schema):
    doc = Doc()
    shown = doc.add('shown', box(10, 10, 10))
    doc.color(shown, (1, 0, 0))
    secret = doc.add('secret', box(2, 2, 2))
    doc.colors.SetVisibility(secret, False)
    doc.color(secret, (0, 1, 0))
    doc.layer(secret, 'spare')
    doc.layers.SetVisibility(doc.layers.FindLayer(text('spare')), False)
    write(doc, name, schema)


def external():
    doc = Doc()
    block = doc.add('block', box(10, 10, 10))
    top = doc.shapes.NewShape()
    TDataStd_Name.Set_s(top, text('main'))
    TDataStd_Name.Set_s(doc.shapes.AddComponent(top, block, moved(0, 0, 0)), text('use'))
    doc.shapes.UpdateAssemblies()
    write(doc, 'external', prefix='part_')


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    layers()
    assembly()
    material('material', 'AP214IS', 'MM')
    material('material_inch', 'AP214IS', 'INCH')
    material('material_203', 'AP203', 'MM')
    material('material_242', 'AP242DIS', 'M')
    checked('checked', 'AP214IS', 'MM')
    checked('checked_242', 'AP242DIS', 'MM')
    checked('checked_inch', 'AP214IS', 'INCH')
    wires('wires', 'AP214IS', 'MM')
    wires('wires_inch', 'AP203', 'INCH')
    wires('wires_metre', 'AP242DIS', 'M')
    points()
    hidden('hidden', 'AP214IS')
    hidden('hidden_242', 'AP242DIS')
    external()
