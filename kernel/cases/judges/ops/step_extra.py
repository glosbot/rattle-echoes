# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""STEP beside its bodies: layers, hidden things, materials, checking values, other files, single curves and points.

OpenCascade reads each file and says what it found. The files `theirs_*.step` are written by OpenCascade itself
(`step_extra_help/make.py`), the files `ours_*.step` by this kernel: its test `judged_step_extra` checks that it still
writes them byte for byte. OpenSCAD knows no STEP.
"""
import math
import os

from judge import Case

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'io', 'tests', 'step')
NO_SCAD = 'OpenSCAD knows no STEP'


def measure(p):
    """What OpenCascade's reader finds in a file, as numbers."""
    from OCP.BRepGProp import BRepGProp
    from OCP.BRep import BRep_Tool
    from OCP.GProp import GProp_GProps
    from OCP.Interface import Interface_Static
    from OCP.Quantity import Quantity_Color
    from OCP.STEPCAFControl import STEPCAFControl_Reader
    from OCP.TCollection import TCollection_ExtendedString
    from OCP.TDataStd import TDataStd_Name
    from OCP.TDF import TDF_Label, TDF_LabelSequence
    from OCP.TDocStd import TDocStd_Document
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_VERTEX, TopAbs_WIRE
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.XCAFDoc import (XCAFDoc_Area, XCAFDoc_Centroid, XCAFDoc_ColorType, XCAFDoc_DocumentTool,
                             XCAFDoc_LayerTool, XCAFDoc_Volume)

    reader = STEPCAFControl_Reader()
    Interface_Static.SetIVal_s('read.stepcaf.subshapes.name', 1)
    for mode in (reader.SetColorMode, reader.SetNameMode, reader.SetLayerMode, reader.SetMatMode, reader.SetPropsMode):
        mode(True)
    doc = TDocStd_Document(TCollection_ExtendedString('d'))
    path = os.path.join(FOLDER, p.file + '.step')
    from OCP.IFSelect import IFSelect_ReturnStatus
    if reader.ReadFile(path) != IFSelect_ReturnStatus.IFSelect_RetDone or not reader.Transfer(doc):
        raise ValueError('OpenCascade cannot read %s' % path)
    main = doc.Main()
    shapes = XCAFDoc_DocumentTool.ShapeTool_s(main)
    colors = XCAFDoc_DocumentTool.ColorTool_s(main)
    layers = XCAFDoc_DocumentTool.LayerTool_s(main)
    materials = XCAFDoc_DocumentTool.MaterialTool_s(main)

    def name(label):
        if not label.IsAttribute(TDataStd_Name.GetID_s()):
            return ''
        found = TDataStd_Name()
        label.FindAttribute(TDataStd_Name.GetID_s(), found)
        return found.Get().ToExtString()

    def attribute(label, kind):
        if not label.IsAttribute(kind.GetID_s()):
            return None
        found = kind()
        label.FindAttribute(kind.GetID_s(), found)
        return found.Get()

    def each(sequence):
        return [sequence.Value(i) for i in range(1, sequence.Length() + 1)]

    def walk(shape, kind):
        explorer = TopExp_Explorer(shape, kind)
        while explorer.More():
            yield explorer.Current()
            explorer.Next()

    found = dict(layers=0, on_layers=0, hidden=0, materials=0, density=0.0, volumes=0.0, areas=0.0, centres=0.0,
                 length=0.0, points=0, point_sum=0.0, colored=0.0, names=0)
    letters = []
    sequence = TDF_LabelSequence()
    shapes.GetShapes(sequence)
    labels = []
    for label in each(sequence):
        labels.append(label)
        # A part with solids and curves becomes an assembly of pieces that are named after their shapes
        word = name(label)
        if word not in ('SOLID', 'COMPOUND'):
            letters.append(word)
        inner = TDF_LabelSequence()
        shapes.GetSubShapes_s(label, inner)
        for one in each(inner):
            labels.append(one)
            if shapes.GetShape_s(one).ShapeType() == TopAbs_FACE:
                letters.append(name(one))
        parts = TDF_LabelSequence()
        shapes.GetComponents_s(label, parts)
        # A use without a name has its number there, which is none
        letters += [name(part) for part in each(parts)
                    if not (name(part).isdigit() or name(part).startswith('=>'))]
    for label in labels:
        # What has faces and is hidden itself, not through the pieces that it consists of
        if (not colors.IsVisible_s(label) and not shapes.IsAssembly_s(label)
                and next(walk(shapes.GetShape_s(label), TopAbs_FACE), None) is not None):
            found['hidden'] += 1
        for key, kind in (('volumes', XCAFDoc_Volume), ('areas', XCAFDoc_Area)):
            value = attribute(label, kind)
            found[key] += value or 0.0
        centre = attribute(label, XCAFDoc_Centroid)
        if centre is not None:
            found['centres'] += centre.X() + 10 * centre.Y() + 100 * centre.Z()
    marked = TDF_LabelSequence()
    layers.GetLayerLabels(marked)
    for layer in each(marked):
        on = TDF_LabelSequence()
        XCAFDoc_LayerTool.GetShapesOfLayer_s(layer, on)
        if on.Length():
            found['layers'] += 1
            # Curves are one shape or many there, as the file has them: only what has faces is counted
            found['on_layers'] += sum(next(walk(shapes.GetShape_s(one), TopAbs_FACE), None) is not None
                                      for one in each(on))
            letters.append(name(layer))
    for label in labels:
        # OpenCascade keeps densities in grams per cubic millimetre
        stuff = 1000 * materials.GetDensityForShape_s(label)
        if stuff > 0:
            found['materials'] += 1
            found['density'] += stuff

    for label in each(sequence):
        if shapes.IsAssembly_s(label):
            continue
        shape = shapes.GetShape_s(label)
        if next(walk(shape, TopAbs_FACE), None) is not None:
            continue
        color = Quantity_Color()
        chains = list(walk(shape, TopAbs_WIRE))
        for edge in walk(shape, TopAbs_EDGE):
            props = GProp_GProps()
            BRepGProp.LinearProperties_s(edge, props)
            found['length'] += props.Mass()
            of_chain = [wire for wire in chains if any(one.IsSame(edge) for one in walk(wire, TopAbs_EDGE))]
            for of in (edge, *of_chain, shape):
                if colors.GetColor(of, XCAFDoc_ColorType.XCAFDoc_ColorCurv, color):
                    found['colored'] += props.Mass() * (color.Red() + 2 * color.Green() + 4 * color.Blue())
                    break
        explorer = TopExp_Explorer(shape, TopAbs_VERTEX, TopAbs_EDGE)
        while explorer.More():
            at = BRep_Tool.Pnt_s(TopoDS.Vertex_s(explorer.Current()))
            found['points'] += 1
            found['point_sum'] += at.X() + 10 * at.Y() + 100 * at.Z()
            explorer.Next()
    found['names'] = sum(ord(c) for word in letters for c in word)
    return found


def read(name, why, file, **expected):
    """A case: the file, and what is known about it from what was put into it."""
    return Case(name, why, dict(file=file), occt=measure, no_scad=NO_SCAD, formula=lambda p: expected)


CASES = [
    read('layers', 'A layer with a body and one with two faces, names beyond ASCII.', 'theirs_layers',
         layers=2, on_layers=3, hidden=0, length=0, points=0),
    read('assembly', 'Layers on the parts of an assembly and the names of its instances.', 'theirs_assembly',
         layers=2, on_layers=2),
    read('material', 'Two materials with their densities, millimetres.', 'theirs_material', materials=2,
         density=7.85 + 2.7),
    read('material_inch', 'The same in a file of inches: the density has units of its own.', 'theirs_material_inch',
         materials=2, density=7.85 + 2.7),
    read('material_203', 'The same as AP203.', 'theirs_material_203', materials=2, density=7.85 + 2.7),
    read('material_242', 'The same as AP242 in metres.', 'theirs_material_242', materials=2, density=7.85 + 2.7),
    read('checked', 'Volume, area and centroid by which a file is checked.', 'theirs_checked', volumes=6000,
         areas=2200, centres=5 + 100 + 1500),
    read('checked_242', 'The same as AP242.', 'theirs_checked_242', volumes=6000, areas=2200, centres=1605),
    read('checked_inch', 'The centroid is in the units of the file, volume and area name their own.',
         'theirs_checked_inch', volumes=6000, areas=2200, centres=1605 * 25.4),
    read('wires', 'A polyline on a layer, a circle and an arc, with colors.', 'theirs_wires',
         length=70 + 10 * math.pi + 4 * math.pi, layers=1, colored=70 * 4 + 4 * math.pi),
    read('wires_inch', 'The same as AP203 in inches.', 'theirs_wires_inch',
         length=(70 + 14 * math.pi) * 25.4),
    read('wires_metre', 'The same as AP242 in metres.', 'theirs_wires_metre',
         length=(70 + 14 * math.pi) * 1000),
    read('points', 'Points alone and beside a line.', 'theirs_points', points=3, length=7,
         point_sum=(1 + 20 + 300) + (-4 + 55 + 600) + 999),
    read('hidden', 'A hidden part on a hidden layer.', 'theirs_hidden', hidden=1, layers=1, on_layers=1),
    read('hidden_242', 'The same as AP242.', 'theirs_hidden_242', hidden=1, layers=1, on_layers=1),
    read('external', 'A part whose shape lies in another file.', 'theirs_external', length=0, points=0),
    read('ours_layers', 'Our layers on bodies and faces, with names beyond ASCII.', 'ours_layers', layers=3,
         on_layers=4, hidden=0),
    read('ours_materials', 'Two materials that this kernel writes.', 'ours_materials', materials=2,
         density=7.85 + 2.7),
    read('ours_checked', 'Volume, area and centroid of a body.', 'ours_checked', volumes=6000, areas=2200,
         centres=1605),
    read('ours_checked_part', 'The same of a part and not of its body.', 'ours_checked_part', volumes=6000,
         areas=2200, centres=1605),
    read('ours_wires', 'A polyline, a circle, an ellipse walked backwards and a spline, with colors, on a layer.',
         'ours_wires', length=70 + 10 * math.pi + 4 * math.pi + 30, layers=1, colored=70 * 4 + 4 * math.pi),
    read('ours_points', 'Points alone.', 'ours_points', points=2, point_sum=(1 + 20 + 300) + (-4 + 55 + 600)),
    read('ours_hidden', 'A hidden body on a hidden layer.', 'ours_hidden', hidden=1, layers=1, on_layers=1),
    read('ours_all', 'Everything at once, in an assembly.', 'ours_all', materials=2, density=15.7, volumes=6000,
         hidden=2, points=2, length=70 + 14 * math.pi + 30),
]
