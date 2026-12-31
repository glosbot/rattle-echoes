# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Measures STEP files against the precision that the car industry asks for: `python3 limits.py OUT.jsonl FILE...`

Each FILE is a file or a folder with files.

OpenCascade reads each file and measures its solids and its open surfaces: PASS, or FAIL with the reasons and the places.
All values go to OUT, one line of JSON for each file; files that stand there already are left out. It ends with 1 when a
file fails.

The limits are the "automotive industry threshold values" for design data of MIL-STD-31000 revision A, appendix C, as
printed in table 1 of T. Hedberg and others, "Testing the Digital Thread in Support of Model-Based Manufacturing and
Inspection", 2016 (https://doi.org/10.1115/1.4032697). The table names no unit for its angles; degrees are taken.
"""
import json
import math
import multiprocessing
import os
import sys
import time

try:
    from OCP.BRepCheck import BRepCheck_Analyzer
except ImportError:
    # Any Python will do to start this: the one with the judge is known.
    import subprocess
    PYTHON = os.environ.get('JUDGES_PYTHON') or os.path.expanduser('~/judges/bin/python')
    if not os.path.exists(PYTHON) or os.path.samefile(sys.executable, PYTHON):
        raise SystemExit('OpenCascade is not here (cadquery-ocp); JUDGES_PYTHON names a Python that has it')
    raise SystemExit(subprocess.call([PYTHON, os.path.abspath(__file__), *sys.argv[1:]]))

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.GeomAbs import GeomAbs_BSplineCurve, GeomAbs_BSplineSurface, GeomAbs_BezierSurface
from OCP.GeomAPI import GeomAPI_ProjectPointOnSurf
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.ShapeAnalysis import ShapeAnalysis_Surface
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED, TopAbs_SHELL, TopAbs_SOLID
from OCP.TopExp import TopExp, TopExp_Explorer
from OCP.TopTools import TopTools_IndexedDataMapOfShapeListOfShape, TopTools_IndexedMapOfShape
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt, gp_Pnt2d, gp_Vec

GAP = 0.01          # mm: from an edge to its faces, from a corner to its edges
OWN = 0.001         # mm: the same as this kernel wants it; a file above it passes, and is named
TINY = 0.01         # mm: length of an edge
NARROW = 0.01       # mm: width of a face, on average
KINK = 2.0          # degrees: inside of one curve
SMOOTH = 0.1        # degrees: up to here two faces run into each other
SAMPLES = 7
AT_ONCE = 4         # so many files are measured at the same time
MOST = 200000       # edges of one file that are measured at most; the rest is counted as not measured (50,000: 4 min)


class Face:
    def __init__(self, face):
        self.face = face
        self.surface = BRep_Tool.Surface_s(face)
        self.near = ShapeAnalysis_Surface(self.surface)
        self.turned = face.Orientation() == TopAbs_REVERSED

    def at(self, point, edge, t):
        """How far the point lies from the surface, and the outer normal there."""
        line = BRep_Tool.CurveOnSurface_s(edge, self.face, 0.0, 0.0)
        uv = line.Value(t) if line is not None else self.near.ValueOfUV(point, 1e-7)
        away = self.surface.Value(uv.X(), uv.Y()).Distance(point)
        if away > 1e-7:
            uv2 = self.near.NextValueOfUV(uv, point, 1e-9)
            there = self.surface.Value(uv2.X(), uv2.Y()).Distance(point)
            if there < away:
                away, uv = there, uv2
        if away > 1e-3:
            found = GeomAPI_ProjectPointOnSurf(point, self.surface)
            if found.NbPoints():
                away = min(away, found.LowerDistance())
        p, du, dv = gp_Pnt(), gp_Vec(), gp_Vec()
        self.surface.D1(uv.X(), uv.Y(), p, du, dv)
        normal = du.Crossed(dv)
        if normal.Magnitude() < 1e-9 * max(du.Magnitude(), dv.Magnitude(), 1e-9) or normal.Magnitude() < 1e-14:
            return away, None
        normal.Normalize()
        return away, normal.Reversed() if self.turned else normal


def spot(p):
    return [round(p.X(), 4), round(p.Y(), 4), round(p.Z(), 4)]


def kinks(curve):
    """The largest angle inside of a spline, at knots where it is only joined."""
    if curve.GetType() != GeomAbs_BSplineCurve:
        return 0.0
    spline, worst = curve.BSpline(), 0.0
    for k in range(spline.FirstUKnotIndex() + 1, spline.LastUKnotIndex()):
        if spline.Multiplicity(k) >= spline.Degree():
            t, step = spline.Knot(k), 1e-7 * (spline.LastParameter() - spline.FirstParameter())
            a, b = spline.DN(t - step, 1), spline.DN(t + step, 1)
            if a.Magnitude() > 1e-9 and b.Magnitude() > 1e-9:
                worst = max(worst, math.degrees(a.Angle(b)))
    return worst


def closes(skin):
    """Whether no edge of a skin has a face on one side only."""
    of = TopTools_IndexedDataMapOfShapeListOfShape()
    TopExp.MapShapesAndAncestors_s(skin, TopAbs_EDGE, TopAbs_FACE, of)
    for n in range(1, of.Extent() + 1):
        edge, beside = TopoDS.Edge_s(of.FindKey(n)), list(of.FindFromIndex(n))
        if BRep_Tool.Degenerated_s(edge) or len(beside) > 1:
            continue
        if not BRep_Tool.IsClosed_s(edge, TopoDS.Face_s(beside[0])):
            return False
    return True


def look(path):
    began = time.time()
    reader = STEPControl_Reader()
    if reader.ReadFile(path) != IFSelect_RetDone:
        return {'error': 'OpenCascade cannot read it'}
    reader.TransferRoots()
    shape = reader.OneShape()
    out = {k: 0 for k in ('solids surfaces open invalid faces edges free overused tiny narrow gaps corner_gaps kinks nearly '
                          'knife not_measured degree').split()}
    out.update(gap=0.0, corner=0.0, shortest=1e9, narrowest=1e9, kink=0.0, nearly_most=0.0)
    where = {}
    # Skins that are no solid: those that the file calls open are meant so. In the others a face is missing, unless they
    # close: then the surface is meant as one that goes all the way round, such as a net of triangles from a file.
    loose, skins = TopExp_Explorer(shape, TopAbs_SHELL, TopAbs_SOLID), []
    while loose.More():
        if not any(loose.Current().IsPartner(skin) for skin in skins):
            skins.append(loose.Current())
        loose.Next()
    with open(path, 'rb') as file:
        meant = file.read().count(b'=OPEN_SHELL(')
    out['open'] = max(0, sum(not closes(skin) for skin in skins) - meant)
    solids, pieces = TopExp_Explorer(shape, TopAbs_SOLID), []
    while solids.More():
        pieces.append((solids.Current(), True))
        solids.Next()
    for piece, whole in pieces + [(skin, False) for skin in skins]:
        out['solids' if whole else 'surfaces'] += 1
        out['invalid'] += whole and not BRepCheck_Analyzer(piece).IsValid()
        of = TopTools_IndexedDataMapOfShapeListOfShape()
        TopExp.MapShapesAndAncestors_s(piece, TopAbs_EDGE, TopAbs_FACE, of)
        faces = TopTools_IndexedMapOfShape()
        TopExp.MapShapes_s(piece, TopAbs_FACE, faces)
        known = {}
        for n in range(1, faces.Extent() + 1):
            face = TopoDS.Face_s(faces.FindKey(n))
            known[n] = Face(face)
            out['faces'] += 1
            kind = BRepAdaptor_Surface(face, False)
            if kind.GetType() in (GeomAbs_BSplineSurface, GeomAbs_BezierSurface):
                out['degree'] = max(out['degree'], kind.UDegree(), kind.VDegree())
            area, border = GProp_GProps(), GProp_GProps()
            BRepGProp.SurfaceProperties_s(face, area, 1e-4)
            BRepGProp.LinearProperties_s(face, border)
            wide = 2 * abs(area.Mass()) / border.Mass() if border.Mass() > 0 else 1e9
            if wide < out['narrowest']:
                out['narrowest'], where['narrowest'] = wide, spot(area.CentreOfMass())
            out['narrow'] += wide < NARROW
        for n in range(1, of.Extent() + 1):
            edge = TopoDS.Edge_s(of.FindKey(n))
            if BRep_Tool.Degenerated_s(edge):
                continue
            out['edges'] += 1
            beside = list(of.FindFromIndex(n))
            uses = len(beside)
            out['free'] += whole and uses == 1 and not BRep_Tool.IsClosed_s(edge, TopoDS.Face_s(beside[0]))
            out['overused'] += uses > 2
            if out['edges'] > MOST:
                out['not_measured'] += 1
                continue
            curve = BRepAdaptor_Curve(edge)
            first, last = curve.FirstParameter(), curve.LastParameter()
            length = GProp_GProps()
            BRepGProp.LinearProperties_s(edge, length)
            if length.Mass() < out['shortest']:
                out['shortest'], p = length.Mass(), curve.Value((first + last) / 2)
                where['shortest'] = spot(p)
            out['tiny'] += length.Mass() < TINY
            bend = kinks(curve)
            out['kink'] = max(out['kink'], bend)
            out['kinks'] += bend > KINK
            sides = [known[faces.FindIndex(face)] for face in {faces.FindIndex(f): f for f in beside}.values()]
            most, angles = 0.0, []
            for i in range(SAMPLES):
                t = first + (last - first) * (0.02 + 0.96 * i / (SAMPLES - 1))
                point = curve.Value(t)
                normals = []
                for side in sides:
                    away, normal = side.at(point, edge, t)
                    most = max(most, away)
                    normals.append(normal)
                if len(normals) == 2 and None not in normals:
                    angles.append(math.degrees(normals[0].Angle(normals[1])))
            if most > out['gap']:
                out['gap'], p = most, curve.Value((first + last) / 2)
                where['gap'] = spot(p)
            out['gaps'] += most > GAP
            if angles:
                worst = max(angles)
                if SMOOTH < worst <= KINK:
                    out['nearly'] += 1
                    out['nearly_most'] = max(out['nearly_most'], worst)
                out['knife'] += min(angles) > 178
            ends = [(TopExp.FirstVertex_s(edge), first), (TopExp.LastVertex_s(edge), last)]
            for vertex, t in ends:
                if not vertex.IsNull():
                    away = BRep_Tool.Pnt_s(vertex).Distance(curve.Value(t))
                    out['corner'] = max(out['corner'], away)
                    out['corner_gaps'] += away > GAP
    out['where'] = where
    out['seconds'] = round(time.time() - began, 1)
    return out


def verdict(found):
    """The line about one file, and whether it fails."""
    name = found['file']
    if 'error' in found:
        return f'FAIL {name} | not measured: {found["error"]}', True
    where, wrong = found['where'], []
    told = [
        ('open', 'skins that do not close'), ('invalid', 'solids that OpenCascade calls not valid'),
        ('free', 'edges with one face only'), ('overused', 'edges with more than two faces'),
        ('gaps', f'edges further than {GAP} mm from a face, the most {found["gap"]:.4f} mm at {where.get("gap")}'),
        ('corner_gaps', f'edges that end further than {GAP} mm from their corner, the most {found["corner"]:.4f} mm'),
        ('tiny', f'edges shorter than {TINY} mm, the shortest {found["shortest"]:.5f} mm at {where.get("shortest")}'),
        ('narrow',
         f'faces narrower than {NARROW} mm, the narrowest {found["narrowest"]:.5f} mm at {where.get("narrowest")}'),
        ('kinks', f'curves with a kink above {KINK} degrees, the most {found["kink"]:.2f}'),
        ('not_measured', 'edges too many, not measured'),
    ]
    wrong = [f'{found[key]} {words}' for key, words in told if found[key]]
    gap = max(found['gap'], found['corner'])
    notes = [f'largest gap {gap:.1e} mm'] + ([f'above {OWN} mm, the rule of this kernel'] if OWN < gap <= GAP else [])
    if found['nearly']:
        notes.append(f'{found["nearly"]} edges almost smooth, up to {found["nearly_most"]:.2f} degrees')
    return ' | '.join([f'{"FAIL" if wrong else "PASS"} {name}', *wrong, *notes]), bool(wrong)


def one(path):
    try:
        found = look(path)
    except Exception as error:     # a judge's error is written down, never taken for a good answer
        found = {'error': f'{type(error).__name__}: {error}'[:200]}
    return {'file': os.path.basename(path), 'size': os.path.getsize(path), **found}


if __name__ == '__main__':
    out, files = (sys.argv + [''])[1], sys.argv[2:]
    if not files:
        raise SystemExit(__doc__)
    inside = lambda f: [os.path.join(f, name) for name in os.listdir(f) if name.endswith('.step')]
    files = [path for f in files for path in (inside(f) if os.path.isdir(f) else [f])]
    done = set()
    if os.path.exists(out):
        done = {json.loads(line)['file'] for line in open(out, encoding='utf-8')}
    files = sorted((f for f in files if os.path.basename(f) not in done), key=os.path.getsize)
    faults = 0
    pool = multiprocessing.Pool(AT_ONCE, maxtasksperchild=20)
    with pool, open(out, 'a', encoding='utf-8', newline='\n') as lines:
        for found in pool.imap_unordered(one, files):
            lines.write(json.dumps(found) + '\n')
            lines.flush()
            line, fails = verdict(found)
            faults += fails
            print(line, flush=True)
    print(f'{len(files)} files looked at, {faults} fail')
    raise SystemExit(1 if faults else 0)
