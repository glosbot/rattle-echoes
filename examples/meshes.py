# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Does OpenCascade's mesher fill every face of a solid with triangles?

Slicers and viewers mesh a STEP file themselves. A face can be valid and measured right, and still be left out by the
mesher; the part then has a hole there. `judge.py` asks here for every solid.
"""
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Surface
from OCP.BRepGProp import BRepGProp
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.GProp import GProp_GProps
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Vec

import pieces

COARSE = (0.05, 0.2)        # how far a triangle may lie off its surface in mm, and in radians
FINE = (0.002, 0.05)
SHARE = 0.03                # of the area of a face that its triangles may miss, because they are flat
SMALL = 0.01                # mm2 that they may miss on any face


def triangles(face):
    """The area of the triangles of `face`; 0 when it has none."""
    mesh = BRep_Tool.Triangulation_s(face, TopLoc_Location())
    if mesh is None:
        return 0.0
    points = [mesh.Node(number) for number in range(1, mesh.NbNodes() + 1)]
    total = 0.0
    for number in range(1, mesh.NbTriangles() + 1):
        a, b, c = (points[corner - 1] for corner in mesh.Triangle(number).Get())
        total += gp_Vec(a, b).Crossed(gp_Vec(a, c)).Magnitude() / 2.0
    return total


def holes(solid):
    """A line for each face of `solid` that has no mesh, or one that covers only a part of it."""
    BRepMesh_IncrementalMesh(solid, COARSE[0], False, COARSE[1], False)
    lines = []
    for face in map(TopoDS.Face_s, pieces.faces(solid)):
        props = GProp_GProps()
        BRepGProp.SurfaceProperties_s(face, props, 1e-5)
        area, found = abs(props.Mass()), triangles(face)
        if abs(found - area) > SHARE * area + SMALL and found > 0.0:
            # Only coarse beside a border that bends, or really another face?
            BRepMesh_IncrementalMesh(face, FINE[0], False, FINE[1], False)
            found = triangles(face)
        if abs(found - area) > SHARE * area + SMALL or (found == 0.0 and area > 1e-6):
            middle = ', '.join(f'{value:.3f}' for value in props.CentreOfMass().Coord())
            kind = str(BRepAdaptor_Surface(face, False).GetType()).rsplit('_', 1)[-1].lower()
            lines.append(f'{kind} of {area:.4f} mm2 around {middle} has {found:.4f} mm2 of triangles')
    return lines
