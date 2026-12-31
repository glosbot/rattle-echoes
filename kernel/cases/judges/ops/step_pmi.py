# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""STEP PMI: dimensions, tolerances and datums of AP242, in files that OpenCascade writes and reads.

Each case builds a box with dimensions, tolerances and datums in OpenCascade, writes it with STEPCAFControl_Writer into
`io/tests/step/pmi_CASE.step`, reads that file with STEPCAFControl_Reader and turns what it finds into numbers. Our test
reads the same file and has to find the same numbers. Kinds and modifiers are numbers: their places in the lists of
`io/src/step/pmi/kinds.rs`. A face is its area and the centre of it, without the `offset` of the case.

OpenCascade does not read back some of what it writes: the number of digits, a least or largest size and the largest
value of a tolerance. For these our test asks the parameters. In a file without a dimension it writes the values of
tolerances in metres, and reads them as that.

The other way round: `PMI_WRITTEN=folder cargo test -p io --test judged_step_pmi` writes what we have read into that
folder, and `PMI_WRITTEN=folder judge.py check step_pmi` lets OpenCascade read those files too.
"""
import math
import os
import re

from judge import Case
import occt as judges_occt

if not judges_occt.MISSING:
    from OCP.TDocStd import TDocStd_Document
    from OCP.TCollection import TCollection_ExtendedString, TCollection_HAsciiString
    from OCP.XCAFApp import XCAFApp_Application
    from OCP.XCAFDoc import (XCAFDoc_DocumentTool, XCAFDoc_Dimension, XCAFDoc_GeomTolerance, XCAFDoc_Datum,
                             XCAFDoc_DimTolTool, XCAFDoc_ShapeTool)
    import OCP.XCAFDimTolObjects as O
    from OCP.STEPCAFControl import STEPCAFControl_Controller, STEPCAFControl_Reader, STEPCAFControl_Writer
    from OCP.STEPControl import STEPControl_AsIs
    from OCP.Interface import Interface_Static
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.BRep import BRep_Builder
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopAbs import TopAbs_FACE, TopAbs_EDGE
    from OCP.TopoDS import TopoDS, TopoDS_Compound
    from OCP.TopLoc import TopLoc_Location
    from OCP.TDF import TDF_LabelSequence
    from OCP.GProp import GProp_GProps
    from OCP.BRepGProp import BRepGProp
    from OCP.gp import gp_Pnt, gp_Dir, gp_Ax2, gp_Trsf, gp_Vec
    from OCP.Message import Message, Message_Gravity
    Message.DefaultMessenger_s().Printers().First().SetTraceLevel(Message_Gravity.Message_Fail)

FILES = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'io', 'tests', 'step')

# The lists of `io/src/step/pmi/kinds.rs`, with OpenCascade's names in the same places.
DIMENSIONS = ['Size_Diameter', 'Size_Radius', 'Size_SphericalDiameter', 'Size_SphericalRadius', 'Size_Thickness',
              'Size_CurveLength', 'Size_ToroidalMinorDiameter', 'Size_ToroidalMajorDiameter', 'Size_ToroidalMinorRadius',
              'Size_ToroidalMajorRadius', 'Size_ToroidalHighMajorDiameter', 'Size_ToroidalLowMajorDiameter',
              'Size_ToroidalHighMajorRadius', 'Size_ToroidalLowMajorRadius', 'Size_Angular', 'Location_LinearDistance',
              'Location_LinearDistance_FromCenterToOuter', 'Location_LinearDistance_FromCenterToInner',
              'Location_LinearDistance_FromOuterToCenter', 'Location_LinearDistance_FromOuterToOuter',
              'Location_LinearDistance_FromOuterToInner', 'Location_LinearDistance_FromInnerToCenter',
              'Location_LinearDistance_FromInnerToOuter', 'Location_LinearDistance_FromInnerToInner',
              'Location_CurvedDistance', 'Location_Angular']
SIZE_MODIFIERS = ['ControlledRadius', 'Square', 'StatisticalTolerance', 'ContinuousFeature', 'TwoPointSize',
                  'LocalSizeDefinedBySphere', 'LeastSquaresAssociationCriterion', 'MaximumInscribedAssociation',
                  'MinimumCircumscribedAssociation', 'CircumferenceDiameter', 'AreaDiameter', 'VolumeDiameter',
                  'MaximumSize', 'MinimumSize', 'AverageSize', 'MedianSize', 'MidRangeSize', 'RangeOfSizes',
                  'AnyRestrictedPortionOfFeature', 'AnyCrossSection', 'SpecificFixedCrossSection', 'CommonTolerance',
                  None, None, 'FreeStateCondition']
TOLERANCES = ['Angularity', 'CircularRunout', 'CircularityOrRoundness', 'Coaxiality', 'Concentricity', 'Cylindricity',
              'Flatness', 'Parallelism', 'Perpendicularity', 'Position', 'ProfileOfLine', 'ProfileOfSurface',
              'Straightness', 'Symmetry', 'TotalRunout']
TOLERANCE_MODIFIERS = ['Maximum_Material_Requirement', 'Least_Material_Requirement', 'Reciprocity_Requirement',
                       'Any_Cross_Section', 'Common_Zone', 'Line_Element', 'Each_Radial_Element', 'Free_State',
                       'Major_Diameter', 'Minor_Diameter', 'Pitch_Diameter', 'Not_Convex', 'Separate_Requirement',
                       'Statistical_Tolerance', 'Tangent_Plane']
DATUM_MODIFIERS = ['AnyCrossSection', 'Any_LongitudinalSection', 'Basic', 'ContactingFeature',
                   'DegreeOfFreedomConstraintU', 'DegreeOfFreedomConstraintV', 'DegreeOfFreedomConstraintW',
                   'DegreeOfFreedomConstraintX', 'DegreeOfFreedomConstraintY', 'DegreeOfFreedomConstraintZ',
                   'DistanceVariable', 'FreeState', 'LeastMaterialRequirement', 'Line', 'MajorDiameter',
                   'MaximumMaterialRequirement', 'MinorDiameter', 'Orientation', 'PitchDiameter', 'Plane', 'Point',
                   'Translation']
ZONES = ['None', 'Diameter', 'SphericalDiameter']
TARGETS = ['Point', 'Line', 'Rectangle', 'Circle', 'Area']


def ev(cls, name):
    """A value of one of the lists of OpenCascade."""
    cls = 'XCAFDimTolObjects_' + cls
    return getattr(getattr(O, cls), cls + '_' + name)


def index(value, cls, names):
    """The place in our list of a value of OpenCascade's list."""
    return next(i for i, name in enumerate(names) if name and ev(cls, name) == value)


def sequence(labels):
    s = TDF_LabelSequence()
    for label in labels:
        s.Append(label)
    return s


def items(s):
    return [s.Value(i) for i in range(1, s.Length() + 1)]


class Model:
    """A document with a box, its faces and edges by their numbers, and what is put on them."""

    def __init__(self, size, offset=(0, 0, 0), uses=()):
        self.doc = TDocStd_Document(TCollection_ExtendedString('x'))
        XCAFApp_Application.GetApplication_s().InitDocument(self.doc)
        XCAFDoc_DocumentTool.SetLengthUnit_s(self.doc, 0.001)
        self.shapes = XCAFDoc_DocumentTool.ShapeTool_s(self.doc.Main())
        self.tool = XCAFDoc_DocumentTool.DimTolTool_s(self.doc.Main())
        box = BRepPrimAPI_MakeBox(gp_Pnt(*map(float, offset)), *map(float, size)).Shape()
        self.part = self.shapes.AddShape(box, False)
        self.faces, self.edges = [], []
        for kind, labels, cast in ((TopAbs_FACE, self.faces, TopoDS.Face_s), (TopAbs_EDGE, self.edges, TopoDS.Edge_s)):
            seen, walk = [], TopExp_Explorer(box, kind)
            while walk.More():
                shape = cast(walk.Current())
                if not any(shape.IsSame(x) for x in seen):
                    seen.append(shape)
                    labels.append(self.shapes.AddSubShape(self.part, shape))
                walk.Next()
        if uses:
            whole = self.shapes.NewShape()
            for x in uses:
                move = gp_Trsf()
                move.SetTranslation(gp_Vec(float(x), 0, 0))
                self.shapes.AddComponent(whole, self.part, TopLoc_Location(move))
            self.shapes.UpdateAssemblies()

    def dimension(self, kind, first, second=None, value=None, pm=None, limits=None, fit=None, modifiers=(),
                  qualifier=None, side=None, digits=None, presentation=None):
        label = self.tool.AddDimension()
        one = O.XCAFDimTolObjects_DimensionObject()
        one.SetType(ev('DimensionType', kind))
        if value is not None:
            one.SetValue(float(value))
        if pm:
            # OpenCascade takes the size of the deviation below and writes it with a minus
            one.SetUpperTolValue(float(pm[1]))
            one.SetLowerTolValue(float(pm[0]))
        if limits:
            one.SetLowerBound(float(limits[0]))
            one.SetUpperBound(float(limits[1]))
        if fit:
            hole, letters, grade = fit
            # OpenCascade writes the number behind the one of its own list: IT6 becomes grade 7 in the file
            one.SetClassOfTolerance(hole, ev('DimensionFormVariance', letters),
                                    ev('DimensionGrade', 'IT%d' % (grade - 2)))
        if modifiers:
            all_of = O.XCAFDimTolObjects_DimensionModifiersSequence()
            for m in modifiers:
                all_of.Append(ev('DimensionModif', m))
            one.SetModifiers(all_of)
        if qualifier:
            one.SetQualifier(ev('DimensionQualifier', qualifier))
        if side:
            one.SetAngularQualifier(ev('AngularQualifier', side))
        if digits:
            one.SetNbOfDecimalPlaces(*digits)
        if presentation:
            one.SetPresentation(presentation, TCollection_HAsciiString('size.1'))
            one.SetPlane(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)))
        XCAFDoc_Dimension.Set_s(label).SetObject(one)
        first = first if isinstance(first, list) else [first]
        if second is None:
            self.tool.SetDimension(sequence(first), TDF_LabelSequence(), label)
        else:
            second = second if isinstance(second, list) else [second]
            self.tool.SetDimension(sequence(first), sequence(second), label)

    def tolerance(self, kind, face, value, zone=None, material=None, modifiers=(), most=None, presentation=None):
        label = self.tool.AddGeomTolerance()
        one = O.XCAFDimTolObjects_GeomToleranceObject()
        one.SetType(ev('GeomToleranceType', kind))
        one.SetValue(float(value))
        if zone:
            one.SetTypeOfValue(ev('GeomToleranceTypeValue', zone))
        if material:
            one.SetMaterialRequirementModifier(ev('GeomToleranceMatReqModif', material))
        for m in modifiers:
            one.AddModifier(ev('GeomToleranceModif', m))
        if most is not None:
            one.SetMaxValueModifier(float(most))
        if presentation:
            one.SetPresentation(presentation, TCollection_HAsciiString('flat.1'))
            one.SetPlane(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)))
        XCAFDoc_GeomTolerance.Set_s(label).SetObject(one)
        self.tool.SetGeomTolerance(face, label)
        return label

    def datum(self, letter, face, tolerance, position=1, modifiers=(), target=None):
        label = self.tool.AddDatum()
        one = O.XCAFDimTolObjects_DatumObject()
        one.SetName(TCollection_HAsciiString(letter))
        one.SetPosition(position)
        if modifiers:
            all_of = O.XCAFDimTolObjects_DatumModifiersSequence()
            for m in modifiers:
                all_of.Append(ev('DatumSingleModif', m))
            one.SetModifiers(all_of)
        if target:
            kind, number, at, along, sizes = target
            one.IsDatumTarget(True)
            one.SetDatumTargetNumber(number)
            one.SetDatumTargetType(ev('DatumTargetType', kind))
            one.SetDatumTargetAxis(gp_Ax2(gp_Pnt(*map(float, at)), gp_Dir(0, 0, 1), gp_Dir(*map(float, along))))
            one.SetDatumTargetLength(float(sizes[0]))
            one.SetDatumTargetWidth(float(sizes[1]))
        XCAFDoc_Datum.Set_s(label).SetObject(one)
        self.tool.SetDatum(sequence([face]), label)
        self.tool.SetDatumToGeomTol(label, tolerance)
        return label


def written(name, model, unit):
    """Writes the file of a case. Its time is left out, so that the same case gives the same file."""
    os.makedirs(FILES, exist_ok=True)
    # A writer takes the schema that is set when it is made
    STEPCAFControl_Controller.Init_s()
    assert Interface_Static.SetCVal_s('write.step.schema', 'AP242DIS')
    assert Interface_Static.SetCVal_s('write.step.unit', unit)
    writer = STEPCAFControl_Writer()
    writer.SetDimTolMode(True)
    if not writer.Transfer(model.doc, STEPControl_AsIs):
        raise judges_occt.Refused('the model cannot be written')
    path = os.path.join(FILES, 'pmi_%s.step' % name)
    writer.Write(path + '.new')
    with open(path + '.new', encoding='latin-1') as f:
        text = re.sub(r"'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d'", "''", f.read())
    os.remove(path + '.new')
    with open(path, 'w', encoding='latin-1', newline='\n') as f:
        f.write(text)
    assert Interface_Static.SetCVal_s('write.step.unit', 'MM')
    return path


def faces_of(labels, offset, into, name):
    """Area and centre of what a side of a dimension or a tolerance belongs to."""
    area, centre = 0.0, [0.0, 0.0, 0.0]
    for label in labels:
        shape = XCAFDoc_ShapeTool.GetShape_s(label)
        props = GProp_GProps()
        if shape.ShapeType() == TopAbs_FACE:
            BRepGProp.SurfaceProperties_s(shape, props)
        elif shape.ShapeType() == TopAbs_EDGE:
            BRepGProp.LinearProperties_s(shape, props)
        else:
            continue
        mass, c = props.Mass(), props.CentreOfMass()
        area += mass
        for i, x in enumerate((c.X(), c.Y(), c.Z())):
            centre[i] += mass * (x - offset[i])
    if area:
        into[name + '_size'] = area
        for axis, x in zip('xyz', centre):
            into[name + '_' + axis] = x / area


def drawn(one, into):
    """The length of the lines that are drawn for a dimension or a tolerance."""
    shape = one.GetPresentation()
    if not shape.IsNull():
        props = GProp_GProps()
        BRepGProp.LinearProperties_s(shape, props)
        into['drawn'] = props.Mass()


def letters_code(letters):
    code = 0
    for letter in letters:
        code = code * 27 + ord(letter) - 64
    return code


def read(path, offset=(0, 0, 0)):
    """What OpenCascade finds in a file, as numbers."""
    doc = TDocStd_Document(TCollection_ExtendedString('y'))
    XCAFApp_Application.GetApplication_s().InitDocument(doc)
    reader = STEPCAFControl_Reader()
    reader.SetGDTMode(True)
    if reader.ReadFile(path) != 1 or not reader.Transfer(doc):
        raise judges_occt.Refused('the file cannot be read')
    tool = XCAFDoc_DocumentTool.DimTolTool_s(doc.Main())

    def labels(getter):
        s = TDF_LabelSequence()
        getter(s)
        return items(s)

    def sides(label):
        first, second = TDF_LabelSequence(), TDF_LabelSequence()
        XCAFDoc_DimTolTool.GetRefShapeLabel_s(label, first, second)
        return items(first), items(second)

    dimensions = []
    for label in labels(tool.GetDimensionLabels):
        one, found = XCAFDoc_Dimension.Set_s(label).GetObject(), {}
        kind = index(one.GetType(), 'DimensionType', DIMENSIONS)
        angle = DIMENSIONS[kind] in ('Size_Angular', 'Location_Angular')
        found['kind'] = kind
        found['value'] = one.GetValue()
        if one.IsDimWithPlusMinusTolerance():
            found['below'], found['above'] = -abs(one.GetLowerTolValue()), one.GetUpperTolValue()
        if one.IsDimWithRange():
            found['low'], found['high'] = one.GetLowerBound(), one.GetUpperBound()
        if one.IsDimWithClassOfTolerance():
            letters, grade = O.XCAFDimTolObjects_DimensionFormVariance(0), O.XCAFDimTolObjects_DimensionGrade(0)
            # The answer whether it is a hole cannot be had through Python
            one.GetClassOfTolerance(False, letters, grade)
            letters = str(letters).rsplit('_', 1)[1]
            found['letters'] = letters_code(letters)
            found['grade'] = int(str(grade).rsplit('_IT', 1)[1])
        modifiers = one.GetModifiers()
        for i in range(1, modifiers.Length() + 1):
            found['modifier%d' % index(modifiers.Value(i), 'DimensionModif', SIZE_MODIFIERS)] = 1
        if one.HasQualifier():
            found['meant'] = {ev('DimensionQualifier', 'Min'): 1, ev('DimensionQualifier', 'Max'): 2}[one.GetQualifier()]
        if one.HasAngularQualifier():
            found['side'] = {ev('AngularQualifier', 'Small'): 1, ev('AngularQualifier', 'Large'): 2,
                             ev('AngularQualifier', 'Equal'): 0}[one.GetAngularQualifier()]
        before, behind = one.GetNbOfDecimalPlaces()
        if before or behind:
            found['digits'] = 100 * before + behind
        first, second = sides(label)
        faces_of(first, offset, found, 'from')
        faces_of(second, offset, found, 'to')
        drawn(one, found)
        if angle:
            # OpenCascade gives an angle and its limits in degrees, its deviations in radians
            for name in ('value', 'low', 'high'):
                if name in found:
                    found[name] = math.radians(found[name])
        dimensions.append(found)

    tolerances = []
    for label in labels(tool.GetGeomToleranceLabels):
        one, found = XCAFDoc_GeomTolerance.Set_s(label).GetObject(), {}
        found['kind'] = index(one.GetType(), 'GeomToleranceType', TOLERANCES)
        found['value'] = one.GetValue()
        found['zone'] = index(one.GetTypeOfValue(), 'GeomToleranceTypeValue', ZONES)
        material = one.GetMaterialRequirementModifier()
        if material == ev('GeomToleranceMatReqModif', 'M'):
            found['modifier0'] = 1
        if material == ev('GeomToleranceMatReqModif', 'L'):
            found['modifier1'] = 1
        modifiers = one.GetModifiers()
        for i in range(1, modifiers.Length() + 1):
            found['modifier%d' % index(modifiers.Value(i), 'GeomToleranceModif', TOLERANCE_MODIFIERS)] = 1
        if one.GetMaxValueModifier():
            found['most'] = one.GetMaxValueModifier()
        refs = TDF_LabelSequence()
        XCAFDoc_DimTolTool.GetDatumWithObjectOfTolerLabels_s(label, refs)
        compartments = {}
        for ref in items(refs):
            datum = XCAFDoc_Datum.Set_s(ref).GetObject()
            compartment = compartments.setdefault(datum.GetPosition(), ({}, set()))
            compartment[0][datum.GetName().ToCString()] = 1
            modifiers = datum.GetModifiers()
            for i in range(1, modifiers.Length() + 1):
                compartment[1].add(index(modifiers.Value(i), 'DatumSingleModif', DATUM_MODIFIERS))
        found['datums'] = len(compartments)
        for place, (position, (names, modifiers)) in enumerate(sorted(compartments.items())):
            found['datum%d' % place] = letters_code(sorted(names))
            for m in modifiers:
                found['datum%d_modifier%d' % (place, m)] = 1
        faces_of(sides(label)[0], offset, found, 'on')
        drawn(one, found)
        tolerances.append(found)

    datums, targets = {}, []
    for label in labels(tool.GetDatumLabels):
        one = XCAFDoc_Datum.Set_s(label).GetObject()
        letter = one.GetName().ToCString()
        datum = datums.setdefault(letter, {'letter': letters_code(letter)})
        if one.IsDatumTarget():
            kind = index(one.GetDatumTargetType(), 'DatumTargetType', TARGETS)
            found = {'letter': letters_code(letter), 'shape': kind, 'number': one.GetDatumTargetNumber()}
            if TARGETS[kind] != 'Area':
                axis = one.GetDatumTargetAxis()
                for name, v in (('', axis.Location()), ('along_', axis.XDirection())):
                    for i, x in enumerate((v.X(), v.Y(), v.Z())):
                        found[name + 'xyz'[i]] = x - (offset[i] if not name else 0)
            if TARGETS[kind] in ('Line', 'Rectangle', 'Circle'):
                found['length'] = one.GetDatumTargetLength()
            if TARGETS[kind] == 'Rectangle':
                found['width'] = one.GetDatumTargetWidth()
            if found not in targets:
                targets.append(found)
        else:
            faces_of(sides(label)[0], offset, datum, 'on')

    result = {'dimensions': len(dimensions), 'tolerances': len(tolerances), 'datums': len(datums),
              'targets': len(targets)}
    for prefix, all_of in (('d', dimensions), ('t', tolerances), ('a', list(datums.values())), ('g', targets)):
        all_of.sort(key=order)
        for i, found in enumerate(all_of):
            for name, value in found.items():
                result['%s%d_%s' % (prefix, i, name)] = value
    return result


def order(found):
    """The same order on both sides, whatever the order in the file."""
    names = ('letter', 'number', 'kind', 'value', 'from_x', 'from_y', 'from_z', 'from_size', 'on_x', 'on_y', 'on_z',
             'to_x', 'to_y', 'to_z')
    return [round(float(found.get(name, 0)), 6) for name in names]


def same(key, theirs, ours):
    """Whether OpenCascade reads the same from both files."""
    a, b = theirs[key], ours[key]
    # It gives an angle in degrees. A deviation that it wrote itself, a number without the word for an angle, it gives in
    # radians; ours says that it is an angle and comes in degrees, as the value beside it
    angle = DIMENSIONS[int(theirs.get(key.split('_')[0] + '_kind', 0))] in ('Size_Angular', 'Location_Angular')
    if key.startswith('d') and key.endswith(('_above', '_below')) and angle:
        b = math.radians(b)
    return abs(a - b) <= 1e-7 * max(1.0, abs(a))


def case(name, why, given, build, formula, unit='MM'):
    def judged(p):
        model = Model(p.size, getattr(p, 'offset', (0, 0, 0)), getattr(p, 'uses', ()))
        build(model, p)
        offset = getattr(p, 'offset', (0, 0, 0))
        theirs = read(written(name, model, unit), offset)
        # The other way round: a file that we have written from theirs has to say the same to OpenCascade
        folder = os.environ.get('PMI_WRITTEN')
        if folder:
            ours = read(os.path.join(folder, name + '.step'), offset)
            apart = ['%s: theirs %s, ours %s' % (key, theirs.get(key), ours.get(key))
                     for key in sorted(set(theirs) | set(ours))
                     if key not in theirs or key not in ours or not same(key, theirs, ours)]
            if apart:
                raise judges_occt.Refused('it reads our file differently: ' + '; '.join(apart[:8]))
        return theirs
    return Case(name, why, given, occt=judged, no_scad='OpenSCAD has no tolerances', formula=formula)


def kind(name):
    return DIMENSIONS.index(name)


def tolerance(name):
    return TOLERANCES.index(name)


def distance_pm(m, p):
    m.dimension('Location_LinearDistance', m.faces[0], m.faces[1], value=p.value, pm=p.pm)


def thickness(m, p):
    m.dimension('Size_Thickness', m.faces[4], value=p.value, limits=p.limits)


def fits(m, p):
    m.dimension('Size_Diameter', m.faces[0], value=p.value, fit=(True, 'H', p.hole))
    m.dimension('Size_Diameter', m.faces[1], value=p.value, fit=(False, 'G', p.shaft))
    m.dimension('Size_Diameter', m.faces[2], value=p.value, fit=(True, 'JS', p.shaft))


def angles(m, p):
    m.dimension('Location_Angular', m.faces[0], m.faces[2], value=p.value, pm=p.pm)
    # OpenCascade writes the side only beside a qualifier
    m.dimension('Location_Angular', m.faces[1], m.faces[4], value=p.value * 2, side='Large', qualifier='Max')
    m.dimension('Location_Angular', m.faces[0], m.faces[4], value=p.value * 3, side='Small', qualifier='Min')
    m.dimension('Size_Angular', m.faces[5], value=p.other, limits=p.limits)


def round_sizes(m, p):
    for i, name in enumerate(('Size_Diameter', 'Size_Radius', 'Size_SphericalDiameter', 'Size_SphericalRadius',
                              'Size_CurveLength', 'Size_Thickness')):
        m.dimension(name, m.faces[i], value=p.value + i)


def ring_sizes(m, p):
    names = DIMENSIONS[6:14]
    for i, name in enumerate(names):
        m.dimension(name, m.faces[i % 6], value=p.value + i)


def distances(m, p):
    for i, name in enumerate(DIMENSIONS[15:25]):
        m.dimension(name, m.faces[i % 6], m.faces[(i + 1) % 6], value=p.value + i)


def modifiers(names):
    def build(m, p):
        for i, name in enumerate(names):
            m.dimension('Size_Diameter', m.faces[i % 6], value=p.value + i, modifiers=[name])
    return build


def several_modifiers(m, p):
    m.dimension('Size_Diameter', m.faces[0], value=p.value, pm=p.pm, digits=p.digits,
                modifiers=['Square', 'ContinuousFeature', 'FreeStateCondition'])


def qualifiers(m, p):
    m.dimension('Size_Radius', m.faces[0], value=p.value, qualifier='Min')
    m.dimension('Size_Radius', m.faces[1], value=p.value + 1, qualifier='Max')


def digits(m, p):
    m.dimension('Size_Thickness', m.faces[0], value=p.value, digits=p.one)
    m.dimension('Size_Thickness', m.faces[1], value=p.value + 1, digits=p.two)


def edges(m, p):
    m.dimension('Size_CurveLength', m.edges[0], value=p.value)
    m.dimension('Location_LinearDistance', m.edges[1], m.edges[5], value=p.value + 1)
    m.dimension('Location_LinearDistance', m.faces[0], m.edges[7], value=p.value + 2)


def several_faces(m, p):
    m.dimension('Size_Diameter', [m.faces[0], m.faces[1], m.faces[2]], value=p.value)
    m.dimension('Location_LinearDistance', [m.faces[0], m.faces[1]], [m.faces[4], m.faces[5]], value=p.value + 1)


def form(m, p):
    for i, name in enumerate(('Flatness', 'CircularityOrRoundness', 'Cylindricity', 'Straightness')):
        m.tolerance(name, m.faces[i], p.value + i * 0.01)


def profiles(m, p):
    m.tolerance('ProfileOfLine', m.faces[0], p.value)
    m.tolerance('ProfileOfSurface', m.faces[1], p.value + 0.1)
    # Without datums, a position is allowed too
    m.tolerance('Position', m.faces[2], p.value + 0.2)


def three_datums(m, p):
    first = m.tolerance('Position', m.faces[0], p.value, zone='Diameter')
    second = m.tolerance('Perpendicularity', m.faces[4], p.value / 2)
    for i, letter in enumerate('ABC'):
        datum = m.datum(letter, m.faces[i + 1], first, i + 1)
        if letter == 'A':
            m.tool.SetDatumToGeomTol(datum, second)


def common_datum(m, p):
    one = m.tolerance('TotalRunout', m.faces[0], p.value)
    m.datum('A', m.faces[1], one, 1)
    m.datum('B', m.faces[2], one, 1)
    m.datum('C', m.faces[3], one, 2)


def with_datums(names):
    def build(m, p):
        first = None
        for i, name in enumerate(names):
            one = m.tolerance(name, m.faces[i % 5], p.value + i * 0.01)
            if first is None:
                first = m.datum('A', m.faces[5], one)
            else:
                m.tool.SetDatumToGeomTol(first, one)
    return build


def material(m, p):
    for i, how in enumerate(('M', 'L')):
        m.tolerance('Position', m.faces[i], p.value + i, material=how)
    m.tolerance('Position', m.faces[2], p.value + 2, material='M', modifiers=['Reciprocity_Requirement'])


def other_modifiers(names):
    def build(m, p):
        for i, name in enumerate(names):
            m.tolerance('Position', m.faces[i % 6], p.value + i * 0.01, modifiers=[name])
    return build


def zones(m, p):
    m.tolerance('Position', m.faces[0], p.value, zone='Diameter')
    m.tolerance('Position', m.faces[1], p.value + 1, zone='SphericalDiameter')
    m.tolerance('Position', m.faces[2], p.value + 2)


def largest(m, p):
    one = m.tolerance('Perpendicularity', m.faces[0], p.value, zone='Diameter', material='M', most=p.most)
    m.datum('A', m.faces[1], one)
    m.dimension('Size_Diameter', m.faces[2], value=p.most)


def datum_modifiers(m, p):
    one = m.tolerance('Position', m.faces[0], p.value)
    m.datum('A', m.faces[1], one, 1, ['AnyCrossSection', 'FreeState', 'Translation'])
    m.datum('B', m.faces[2], one, 2, ['MaximumMaterialRequirement'])
    m.datum('C', m.faces[3], one, 3, ['DegreeOfFreedomConstraintX', 'DegreeOfFreedomConstraintZ', 'Plane'])


def more_datum_modifiers(names):
    def build(m, p):
        one = m.tolerance('Position', m.faces[0], p.value)
        m.datum('A', m.faces[1], one, 1, names)
    return build


def targets(one, two):
    def build(m, p):
        t = m.tolerance('Position', m.faces[0], p.value)
        m.datum('A', m.faces[1], t, 1, target=(one, 1, p.at, p.along, p.sizes))
        m.datum('B', m.faces[2], t, 2, target=(two, 2, p.other, p.along, p.sizes))
    return build


def inches(m, p):
    m.dimension('Size_Diameter', m.faces[0], value=p.value, pm=p.pm)
    m.dimension('Location_LinearDistance', m.faces[0], m.faces[1], value=p.size[0], limits=p.limits)
    one = m.tolerance('Position', m.faces[2], p.tolerance)
    m.datum('A', m.faces[3], one)


def twice(m, p):
    m.dimension('Size_Diameter', m.faces[0], value=p.value)
    m.dimension('Location_LinearDistance', m.faces[0], m.faces[1], value=p.size[0])
    one = m.tolerance('Flatness', m.faces[2], p.tolerance)


def far(m, p):
    m.dimension('Location_LinearDistance', m.faces[0], m.faces[1], value=p.size[0], pm=p.pm)
    one = m.tolerance('Parallelism', m.faces[3], p.tolerance)
    m.datum('A', m.faces[2], one)


def frame_of_lines(points):
    """A closed polygon of edges, as the frame of a note."""
    compound, builder = TopoDS_Compound(), BRep_Builder()
    builder.MakeCompound(compound)
    for a, b in zip(points, points[1:] + points[:1]):
        builder.Add(compound, BRepBuilderAPI_MakeEdge(gp_Pnt(*map(float, a)), gp_Pnt(*map(float, b))).Edge())
    return compound


def notes(m, p):
    frame = frame_of_lines([(x, y, 40) for x, y in p.frame])
    m.dimension('Size_Diameter', m.faces[0], value=p.value, presentation=frame)
    m.tolerance('Flatness', m.faces[1], 0.1, presentation=frame_of_lines([(x, y, 45) for x, y in p.frame]))


def extremes(m, p):
    m.dimension('Size_Thickness', m.faces[0], value=p.large, pm=p.pm)
    m.dimension('Size_Thickness', m.faces[1], value=p.small)
    m.tolerance('Flatness', m.faces[2], p.small)


def mixed(m, p):
    m.dimension('Size_Diameter', m.faces[0], value=p.value, pm=p.pm)
    m.dimension('Location_LinearDistance', m.faces[2], m.faces[3], value=p.size[1], qualifier='Max')
    m.tolerance('Flatness', m.faces[4], p.tolerance, modifiers=['Common_Zone'])
    one = m.tolerance('Position', m.faces[0], p.tolerance * 2, zone='Diameter', material='M')
    m.datum('D', m.faces[1], one)


SIZE = [10, 20, 30]

CASES = [
    case('distance_pm', 'A distance with a deviation below and above.', dict(size=SIZE, value=10, pm=[0.1, 0.25]),
         distance_pm, lambda p: {'dimensions': 1, 'd0_value': p.value, 'd0_below': -p.pm[0], 'd0_above': p.pm[1],
                                 'd0_kind': kind('Location_LinearDistance')}),
    case('thickness_limits', 'A thickness with its least and largest size.',
         dict(size=SIZE, value=30, limits=[29.5, 30.25]), thickness,
         lambda p: {'d0_value': sum(p.limits) / 2, 'd0_low': p.limits[0], 'd0_high': p.limits[1],
                    'd0_kind': kind('Size_Thickness'), 'd0_from_size': p.size[0] * p.size[1]}),
    case('fits', 'Classes of ISO 286; OpenCascade writes the number of the grade in its own way.',
         dict(size=SIZE, value=8, hole=7, shaft=6), fits,
         lambda p: {'dimensions': 3, 'd0_grade': p.hole, 'd0_letters': 8}),
    case('angles', 'Angles with their side, in radians in the file.',
         dict(size=SIZE, value=0.75, other=1.25, pm=[0.01, 0.02], limits=[1.2, 1.3]), angles,
         lambda p: {'dimensions': 4, 'd0_value': p.other, 'd1_above': p.pm[1]}),
    case('round_sizes', 'Diameters and radii of rounds and balls, and a length of a curve.',
         dict(size=SIZE, value=4), round_sizes, lambda p: {'dimensions': 6, 'd0_value': p.value}),
    case('ring_sizes', 'The eight sizes of a ring.', dict(size=SIZE, value=12), ring_sizes,
         lambda p: {'dimensions': 8, 'd0_value': p.value}),
    case('distances', 'Every kind of distance, from the middle, the inner and the outer side.',
         dict(size=SIZE, value=5), distances, lambda p: {'dimensions': 10}),
    case('modifiers_of_sizes', 'Rules of ISO 14405, the first half.', dict(size=SIZE, value=6),
         modifiers([x for x in SIZE_MODIFIERS[:12] if x]),
         lambda p: {'dimensions': 12, 'd0_modifier0': 1, 'd11_modifier11': 1}),
    case('more_modifiers_of_sizes', 'Rules of ISO 14405, the second half.', dict(size=SIZE, value=6),
         modifiers([x for x in SIZE_MODIFIERS[12:] if x]), lambda p: {'dimensions': 11, 'd0_modifier12': 1}),
    case('several_modifiers', 'Several rules, a number of digits and a deviation on one size.',
         dict(size=SIZE, value=6, pm=[0.05, 0.05], digits=[2, 3]), several_modifiers,
         lambda p: {'d0_modifier1': 1, 'd0_modifier3': 1, 'd0_above': p.pm[1]}),
    case('least_and_largest', 'A size that is a least or a largest one.', dict(size=SIZE, value=2), qualifiers,
         lambda p: {'dimensions': 2, 'd1_value': p.value + 1}),
    case('digits', 'How many digits are shown.', dict(size=SIZE, value=7.5, one=[1, 1], two=[4, 2]), digits,
         lambda p: {'dimensions': 2, 'd0_value': p.value}),
    case('on_edges', 'Sizes and distances of edges.', dict(size=SIZE, value=3), edges,
         lambda p: {'dimensions': 3}),
    case('several_faces', 'A size of several faces and a distance between two pairs of them.',
         dict(size=SIZE, value=9), several_faces, lambda p: {'dimensions': 2}),
    case('form', 'The tolerances of form, which need no datum.', dict(size=SIZE, value=0.05), form,
         lambda p: {'tolerances': 4, 'datums': 0}),
    case('profiles', 'Profiles and a position without datums.', dict(size=SIZE, value=0.2), profiles,
         lambda p: {'tolerances': 3}),
    case('three_datums', 'A position from three datums in their order, and one that shares the first.',
         dict(size=SIZE, value=0.1), three_datums,
         lambda p: {'tolerances': 2, 'datums': 3, 't1_datums': 3, 't1_datum0': 1, 't1_datum1': 2, 't1_datum2': 3}),
    case('common_datum', 'Two faces that are one datum, A-B, and a second one.', dict(size=SIZE, value=0.1),
         common_datum, lambda p: {'datums': 3, 't0_datums': 2, 't0_datum0': 29, 't0_datum1': 3}),
    case('orientation_kinds', 'Tolerances of orientation and location, which need a datum.',
         dict(size=SIZE, value=0.05),
         with_datums(['Angularity', 'Parallelism', 'Perpendicularity', 'Coaxiality', 'Concentricity']),
         lambda p: {'tolerances': 5, 'datums': 1}),
    case('runout_kinds', 'Run-out, symmetry, and position from a datum.', dict(size=SIZE, value=0.05),
         with_datums(['CircularRunout', 'TotalRunout', 'Symmetry', 'Position']), lambda p: {'tolerances': 4}),
    case('material', 'Maximum and least material conditions and reciprocity.', dict(size=SIZE, value=0.1), material,
         lambda p: {'t0_modifier0': 1, 't1_modifier1': 1, 't2_modifier0': 1, 't2_modifier2': 1}),
    case('modifiers_of_tolerances', 'Further rules for a value, the first half.', dict(size=SIZE, value=0.1),
         other_modifiers(TOLERANCE_MODIFIERS[3:9]), lambda p: {'tolerances': 6, 't0_modifier3': 1}),
    case('more_modifiers_of_tolerances', 'Further rules for a value, the second half.', dict(size=SIZE, value=0.1),
         other_modifiers(TOLERANCE_MODIFIERS[9:]), lambda p: {'tolerances': 6, 't0_modifier9': 1}),
    case('zones', 'Zones that are a width, a cylinder and a ball.', dict(size=SIZE, value=0.2), zones,
         lambda p: {'t0_zone': 1, 't1_zone': 2, 't2_zone': 0}),
    case('largest_value', 'A largest value with the maximum material condition.',
         dict(size=SIZE, value=0.1, most=0.3), largest, lambda p: {'t0_value': p.value, 't0_modifier0': 1}),
    case('datum_modifiers', 'Rules for each datum of a frame.', dict(size=SIZE, value=0.1), datum_modifiers,
         lambda p: {'t0_datums': 3, 't0_datum1_modifier15': 1}),
    case('more_datum_modifiers', 'The other rules for a datum.', dict(size=SIZE, value=0.1),
         more_datum_modifiers(DATUM_MODIFIERS[1:6] + DATUM_MODIFIERS[9:15]),
         lambda p: {'t0_datum0_modifier2': 1}),
    case('targets_point_line', 'Datum targets that are a point and a line.',
         dict(size=SIZE, value=0.1, at=[0, 5, 7], other=[3, 0, 9], along=[0, 1, 0], sizes=[4, 2]),
         targets('Point', 'Line'), lambda p: {'targets': 2, 'g0_shape': 0, 'g1_length': p.sizes[0]}),
    case('targets_areas', 'Datum targets that are a rectangle and a disc.',
         dict(size=SIZE, value=0.1, at=[0, 5, 7], other=[3, 0, 9], along=[1, 0, 0], sizes=[4, 2]),
         targets('Rectangle', 'Circle'),
         lambda p: {'targets': 2, 'g0_width': p.sizes[1], 'g1_length': p.sizes[0], 'g1_shape': 3}),
    case('inches', 'A file in inches: every length comes in millimetres.',
         dict(size=SIZE, value=12.7, pm=[0.127, 0.254], limits=[9.9, 10.1], tolerance=0.254), inches,
         lambda p: {'d0_value': 25.4 * p.value, 'd0_above': 25.4 * p.pm[1], 't0_value': 25.4 * p.tolerance}, unit='INCH'),
    case('part_used_twice', 'A part that stands twice in an assembly has its dimensions once.',
         dict(size=SIZE, value=4, tolerance=0.05, uses=[0, 40]), twice,
         lambda p: {'dimensions': 2, 'tolerances': 1}),
    case('far_away', 'A part far from the origin.',
         dict(size=SIZE, offset=[500000, -250000, 125000], pm=[0.1, 0.1], tolerance=0.02), far,
         lambda p: {'d0_from_x': 0, 't0_value': p.tolerance, 'd0_from_size': p.size[1] * p.size[2]}),
    case('extremes', 'Very large and very small values.',
         dict(size=SIZE, large=100000.5, small=0.001, pm=[0.0005, 0.0005]), extremes,
         lambda p: {'t0_value': p.small, 'dimensions': 2}),
    case('mixed', 'Dimensions, tolerances and a datum together.',
         dict(size=SIZE, value=5, pm=[0.1, 0.2], tolerance=0.05), mixed,
         lambda p: {'dimensions': 2, 'tolerances': 2, 'datums': 1, 'a0_letter': 4}),
    case('drawn_notes', 'The lines that are drawn for a reader, which OpenCascade writes tessellated.',
         dict(size=SIZE, value=5, frame=[[0, 0], [8, 0], [8, 6], [0, 6]]), notes,
         lambda p: {'d0_drawn': 28, 't0_drawn': 28}),
]
