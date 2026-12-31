# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""STEP files whose bodies are mended when they are read: solids that look inwards, three faces at an edge."""
import math
import os

from judge import Case

import occt

from OCP.BRepBuilderAPI import BRepBuilderAPI_Copy
from OCP.TopAbs import TopAbs_FACE
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader

FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'io', 'tests', 'step')
NO_SCAD = 'OpenSCAD reads no STEP file'


def read(p):
    reader = STEPControl_Reader()
    assert reader.ReadFile(os.path.join(FOLDER, p.file + '.step')) == IFSelect_RetDone
    reader.TransferRoots()
    return reader.OneShape()


PLATES = '''for (a = [0, 90, 200]) rotate(a) translate([3, -0.5, 0]) cube([8, 1, 10]);'''


def apart(p):
    """The faces of the file, each with edges of its own."""
    faces = occt.parts(read(p), TopAbs_FACE)
    return occt.compound([BRepBuilderAPI_Copy(face).Shape() for face in faces])


def case(name, file, why, formula=None, scad=None, **more):
    given = dict(file=file)
    return Case(name, why, given, occt=read, scad=scad, no_scad=None if scad else NO_SCAD,
                formula=None if formula is None else (lambda p, f=formula: dict(f)), **more)


HOLED = 480 - 16 * math.pi

CASES = [
    case('damaged_reversed_solid', 'reversed_solid', 'A solid written with its faces looking in.',
         formula=dict(volume=HOLED, bodies=1)),
    Case('surface_non_manifold', 'Three faces at one edge: they are read as separate sheets.',
         dict(file='non_manifold'), occt=apart, scad=PLATES, scad_is=lambda m: {'area': m.volume},
         formula=lambda p: dict(area=240, faces=3)),
    case('damaged_shell_inside_out', 'hand_shell_inside_out', 'A closed shell whose faces all look inwards.',
         formula=dict(volume=480, area=376, bodies=1)),
]
