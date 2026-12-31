# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The lines of a view as OpenCascade gives them, and their lengths; no cases of its own.

A line may be given twice, or lie under another one. Both sides count each place of the drawing once: first the visible
edges and outlines, then the visible smooth edges, then hidden edges and outlines, then hidden smooth edges. A piece that
runs along one that was counted before is left out. Its lines of the kind `RgN` are the seams of round faces, which are no edges.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepLib import BRepLib
from OCP.GCPnts import GCPnts_AbscissaPoint
from OCP.GeomAPI import GeomAPI_ProjectPointOnCurve
from OCP.BRep import BRep_Builder, BRep_Tool
from OCP.GeomAbs import GeomAbs_G1, GeomAbs_Line
from OCP.HLRAlgo import HLRAlgo_Projector
from OCP.HLRBRep import (HLRBRep_Algo, HLRBRep_HLRToShape, HLRBRep_OutLine, HLRBRep_Rg1Line, HLRBRep_Sharp)
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED
from OCP.TopExp import TopExp
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

import occt
from sections_parts import body, lines

SAME = 2e-4         # lines this close to each other are one: its outlines are no better


def spot(p):
    return np.array([p.X(), p.Y(), p.Z()])


class Line:
    def __init__(self, edge):
        self.run = BRepAdaptor_Curve(edge)
        self.low, self.high = self.run.FirstParameter(), self.run.LastParameter()
        self.curve = BRep_Tool.Curve_s(edge, 0.0, 1.0)

    def at(self, t):
        return spot(self.run.Value(float(t)))

    def way(self, t):
        from OCP.gp import gp_Vec
        p, v = gp_Pnt(), gp_Vec()
        self.run.D1(float(t), p, v)
        v = spot(v)
        return v / max(np.linalg.norm(v), 1e-300)

    def near(self, p):
        """The nearest parameter and the distance."""
        best = min(((np.linalg.norm(self.at(t) - p), t) for t in (self.low, self.high)))
        found = GeomAPI_ProjectPointOnCurve(gp_Pnt(*p), self.curve, self.low, self.high)
        for k in range(1, found.NbPoints() + 1):
            best = min(best, (found.Distance(k), found.Parameter(k)))
        return best[1], best[0]

    def length(self, a, b):
        return GCPnts_AbscissaPoint.Length_s(self.run, float(a), float(b), 1e-10)


def normal(edge, face, share):
    """The normal of a face, outwards, at a share of the way along one of its edges."""
    from OCP.BRepAdaptor import BRepAdaptor_Curve2d, BRepAdaptor_Surface
    from OCP.gp import gp_Vec
    flat = BRepAdaptor_Curve2d(edge, face)
    low, high = flat.FirstParameter(), flat.LastParameter()
    q, p, u, v = flat.Value(low + (high - low) * share), gp_Pnt(), gp_Vec(), gp_Vec()
    BRepAdaptor_Surface(face).D1(q.X(), q.Y(), p, u, v)
    out = np.cross(spot(u), spot(v))
    return out / np.linalg.norm(out) * (-1 if face.Orientation() == TopAbs_REVERSED else 1)


def smooth(shape):
    """Writes into the shape which edges are smooth. `BRepLib.EncodeRegularity` misses the rim between a round bar and a
    ball that do not have the same axes, so the normals on both sides are compared here."""
    faces = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndAncestors_s(shape, TopAbs_EDGE, TopAbs_FACE, faces)
    for i in range(1, faces.Extent() + 1):
        edge, own = TopoDS.Edge_s(faces.FindKey(i)), [TopoDS.Face_s(f) for f in faces.FindFromIndex(i)]
        if len(own) != 2 or own[0].IsSame(own[1]) or BRep_Tool.Degenerated_s(edge):
            continue
        if all(normal(edge, own[0], s) @ normal(edge, own[1], s) > 1 - 1e-9 for s in (0.21, 0.5, 0.83)):
            BRep_Builder().Continuity(edge, *own, GeomAbs_G1)


def seen(shape, up, along, eye=None):
    """The lines on the plane of the view: visible sharp and outline, visible smooth, the same hidden."""
    search = HLRBRep_Algo()
    for one in shape if isinstance(shape, list) else [shape]:
        smooth(one)
        search.Add(one)
    place = gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(*map(float, up)), gp_Dir(*map(float, along)))
    search.Projector(HLRAlgo_Projector(place) if eye is None else HLRAlgo_Projector(place, float(eye)))
    search.Update()
    search.Hide()
    found, groups = HLRBRep_HLRToShape(search), []
    for visible in (True, False):
        for kinds in ((HLRBRep_Sharp, HLRBRep_OutLine), (HLRBRep_Rg1Line,)):
            own = []
            for kind in kinds:
                some = found.CompoundOfEdges(kind, visible, False)
                if some is not None and not some.IsNull():
                    BRepLib.BuildCurves3d_s(some)
                    own += [Line(e) for e in lines(some)]
            groups.append(own)
    return groups


def once(groups):
    """The pieces of each group that do not run along one that was taken before."""
    taken, result = [], []
    for group in groups:
        own = []
        for line in group:
            stops = [line.low, line.high]
            for other, a, b in taken:
                for t in (a, b):
                    s, far = line.near(other.at(t))
                    if far < SAME:
                        stops.append(s)
            stops = sorted(stops)
            for a, b in zip(stops, stops[1:]):
                if b - a <= 1e-9 or line.length(a, b) < 1e-5:
                    continue
                m = (a + b) / 2
                p, w = line.at(m), line.way(m)
                known = False
                for other, c, d in taken:
                    s, far = other.near(p)
                    if far < SAME and c - 1e-9 <= s <= d + 1e-9 and np.linalg.norm(np.cross(other.way(s), w)) < 1e-2:
                        known = True
                        break
                if not known:
                    own.append((line, a, b))
                    taken.append((line, a, b))
        result.append(own)
    return result


NAMES = ('visible', 'visible_smooth', 'hidden', 'hidden_smooth')


def view(shape, up, along, eye=None):
    """The lengths of the four groups, and the box and the centre of what is visible."""
    groups = once(seen(shape, up, along, eye))
    result = {name: sum(line.length(a, b) for line, a, b in own) for name, own in zip(NAMES, groups)}
    result = {name: size for name, size in result.items() if size > 1e-9}
    from OCP.GeomAdaptor import GeomAdaptor_Curve
    from OCP.BndLib import BndLib_Add3dCurve
    from OCP.Bnd import Bnd_Box
    limits, moment, whole = Bnd_Box(), np.zeros(3), 0.0
    x, w = np.polynomial.legendre.leggauss(4)
    for line, a, b in groups[0] + groups[1]:
        BndLib_Add3dCurve.AddOptimal_s(line.run, a, b, 1e-9, limits)
        # A circle seen from its side turns back, and there its speed is 0: many pieces
        stops = np.linspace(a, b, 2 if line.run.GetType() == GeomAbs_Line else 801)
        for c, d in zip(stops, stops[1:]):
            from OCP.gp import gp_Vec
            for xi, wi in zip(x, w):
                t = (c + d) / 2 + (d - c) / 2 * xi
                p, v = gp_Pnt(), gp_Vec()
                line.run.D1(float(t), p, v)
                size = v.Magnitude() * wi * (d - c) / 2
                moment, whole = moment + spot(p) * size, whole + size
    limits.SetGap(0.0)
    result['box'] = list(limits.Get())
    result['box'][2] = result['box'][5] = 0.0
    result['centre'] = [*(moment / whole)[:2].tolist(), 0.0]
    return result
