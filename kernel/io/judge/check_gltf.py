# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Reads the glTF files in `tests/data/meshes` with OpenCascade and compares volume and box with the body that they hold.

The Python bindings that the judges use (OCP 7.8.1) have no way to call `RWGltf_CafReader`; those of OCP 7.9 have. In an
environment of its own: `pip install cadquery-ocp`, `python check_gltf.py`.
"""
import glob
import os

from OCP.BRep import BRep_Tool
from OCP.Message import Message_ProgressRange
from OCP.RWGltf import RWGltf_CafReader
from OCP.TCollection import TCollection_AsciiString, TCollection_ExtendedString
from OCP.TDocStd import TDocStd_Document
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
from OCP.TopExp import TopExp_Explorer
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS

FILES = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'tests', 'data', 'meshes')


def triangles(path):
    """Three corners each, in millimetres with z up."""
    document = TDocStd_Document(TCollection_ExtendedString('any'))
    reader = RWGltf_CafReader()
    reader.SetDocument(document)
    if not reader.Perform(TCollection_AsciiString(path), Message_ProgressRange()):
        raise SystemExit('%s: not read' % path)
    walk = TopExp_Explorer(reader.SingleShape(), TopAbs_FACE)
    while walk.More():
        place = TopLoc_Location()
        face = TopoDS.Face_s(walk.Current()) if hasattr(TopoDS, 'Face_s') else TopoDS.Face(walk.Current())
        mesh = BRep_Tool.Triangulation_s(face, place)
        for number in range(1, mesh.NbTriangles() + 1):
            nodes = [mesh.Node(i).Transformed(place.Transformation()) for i in mesh.Triangle(number).Get()]
            corners = [(1000 * p.X(), -1000 * p.Z(), 1000 * p.Y()) for p in nodes]
            yield corners[::-1] if face.Orientation() == TopAbs_REVERSED else corners
        walk.Next()


def size(found):
    volume = sum(a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) +
                 a[2] * (b[0] * c[1] - b[1] * c[0]) for a, b, c in found) / 6
    points = [p for one in found for p in one]
    return [volume, *(min(p[i] for p in points) for i in range(3)), *(max(p[i] for p in points) for i in range(3))]


def off(path):
    with open(path) as f:
        rows = [line.split() for line in f][1:]
    count = int(rows[0][0])
    points = [tuple(map(float, row)) for row in rows[1:1 + count]]
    return [[points[int(i)] for i in row[1:]] for row in rows[1 + count:]]


wrong = 0
for path in sorted(glob.glob(os.path.join(FILES, 'o*.gl*'))):
    shape = os.path.basename(path).split('.')[0].split('_')[1]
    ours, wanted = size(list(triangles(path))), size(off(os.path.join(FILES, shape + '.off')))
    apart = [abs(a - b) for a, b in zip(ours, wanted)]
    # The numbers of these files have 32 bits: ten metres away a corner moves by 0.001 mm
    good = apart[0] <= 1e-5 * wanted[0] and max(apart[1:]) <= 1e-3
    wrong += not good
    print('%-26s %s volume %.9g of %.9g, box %.2g mm' % (os.path.basename(path), 'EQUAL  ' if good else 'DIFFERS', ours[0],
                                                         wanted[0], max(apart[1:])))
raise SystemExit(1 if wrong else 0)
