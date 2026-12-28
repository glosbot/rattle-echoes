# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""A second way for OpenCascade to measure a solid: every face is cut into pieces by planes, and the pieces are added up.

OpenCascade measures a round wall slightly wrong when its border is one whole loop around another round wall. The same wall
in pieces is measured right. `judge.py` asks here when the first measure and that of the kernel are not the same.
"""
from OCP.BRepAlgoAPI import BRepAlgoAPI_Splitter
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepGProp import BRepGProp
from OCP.Bnd import Bnd_Box
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Dir, gp_Pln, gp_Pnt

EXACT = 1e-9        # the error that the integral of a piece may have, of the value itself


def faces(shape):
    explorer = TopExp_Explorer(shape, TopAbs_FACE)
    while explorer.More():
        yield explorer.Current()
        explorer.Next()


def planes(solid, count):
    """The planes that divide the box around `solid` into `count` parts along each axis.

    They stand a little off the round fractions, so that they do not lie in a face or along a seam of the design.
    """
    box = Bnd_Box()
    BRepBndLib.Add_s(solid, box)
    low, high = ([p.X(), p.Y(), p.Z()] for p in (box.CornerMin(), box.CornerMax()))
    far = 2.0 * max(b - a for a, b in zip(low, high)) + 1.0
    for axis in range(3):
        for number in range(1, count):
            point = [(a + b) / 2.0 for a, b in zip(low, high)]
            point[axis] = low[axis] + (high[axis] - low[axis]) * (number + 0.0371 * (axis + 1)) / count
            across = [float(axis == other) for other in range(3)]
            yield BRepBuilderAPI_MakeFace(gp_Pln(gp_Pnt(*point), gp_Dir(*across)), -far, far, -far, far).Face()


def measured(solid, count):
    """Volume and area of `solid`, its faces cut by the planes for `count` parts along each axis."""
    skin, tools = TopTools_ListOfShape(), TopTools_ListOfShape()
    for face in faces(solid):
        skin.Append(face)
    for plane in planes(solid, count):
        tools.Append(plane)
    splitter = BRepAlgoAPI_Splitter()
    splitter.SetArguments(skin)
    splitter.SetTools(tools)
    splitter.Build()
    if not splitter.IsDone():
        raise ValueError('OpenCascade cannot cut the faces into pieces')
    # All pieces in one call: a single face would be measured about its own centre.
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(splitter.Shape(), volume, EXACT)
    BRepGProp.SurfaceProperties_s(splitter.Shape(), area, EXACT)
    return volume.Mass(), area.Mass()
