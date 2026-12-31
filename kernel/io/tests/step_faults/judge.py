# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lets OpenCascade read the files that the tests of this folder wrote: `python judge.py FOLDER [WORD]...`

Beside each NAME.step stands NAME.txt with the volume, the area and the number of solids that the kernel has, for a random
body also the number of faces. OpenCascade reads the file, asks whether each body is valid, and measures it twice: as it is,
and with every face cut into pieces (see `rattle/examples/pieces.py`), because it measures long faces with one round border
slightly wrong. Around the flanks of a thread its volume is up to 1 % off both ways, and the area sometimes, too. Then its
own triangles have to agree, within COARSE; the line says so. A line begins with GOOD or WRONG; the end is 1 when one is
WRONG. A file that takes longer than LONGEST seconds to read is WRONG, too.
"""
import multiprocessing
import os
import sys
import time

from OCP.BRep import BRep_Tool
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_REVERSED, TopAbs_SHELL, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopLoc import TopLoc_Location
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Vec

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', '..', '..', '..', 'examples'))
import pieces       # noqa: E402

NEAR = 1e-5         # of the value itself
COARSE = 1e-4       # the same for triangles
FINE = 0.002, 0.02  # how far triangles lie beside a face, in mm, and how far they turn, in radians
SAME = 1e-6         # two ways of cutting agree up to this
PARTS = (3, 5, 8, 13)
AT_ONCE = 4
LONGEST = 300


def each(shape, kind, outside=None):
    walk = TopExp_Explorer(shape, kind) if outside is None else TopExp_Explorer(shape, kind, outside)
    while walk.More():
        yield walk.Current()
        walk.Next()


def sizes(shape):
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, volume, 1e-7)
    BRepGProp.SurfaceProperties_s(shape, area, 1e-7)
    return volume.Mass(), area.Mass()


def far(found, wanted, limit=NEAR):
    return any(abs(a - b) > limit * max(abs(b), 1e-3) for a, b in zip(found, wanted))


def in_pieces(bodies, wanted):
    last = None
    for count in PARTS:
        try:
            now = [sum(values) for values in zip(*(pieces.measured(body, count) for body in bodies))]
        except ValueError:
            continue
        if last and not far(now, last, SAME):
            return now
        last = now
    return last


def in_triangles(bodies):
    volume = area = 0.0
    for body in bodies:
        BRepMesh_IncrementalMesh(body, FINE[0], False, FINE[1], True)
        for face in each(body, TopAbs_FACE):
            mesh = BRep_Tool.Triangulation_s(TopoDS.Face_s(face), TopLoc_Location())
            if mesh is None:
                return None
            sign = -1.0 if face.Orientation() == TopAbs_REVERSED else 1.0
            for number in range(1, mesh.NbTriangles() + 1):
                a, b, c = (mesh.Node(corner) for corner in mesh.Triangle(number).Get())
                ab, ac = gp_Vec(a, b), gp_Vec(a, c)
                across = ab.Crossed(ac)
                area += across.Magnitude() / 2.0
                volume += sign * across.Dot(gp_Vec(a.X(), a.Y(), a.Z())) / 6.0
    return [volume, area]


def look(path):
    words = open(path[:-5] + '.txt', encoding='utf-8').read().split()
    volume, area, solids = [float(word) for word in words[:3]]
    began = time.time()
    reader = STEPControl_Reader()
    if reader.ReadFile(path) != IFSelect_RetDone:
        return False, 'OpenCascade cannot read it'
    reader.TransferRoots()
    shape = reader.OneShape()
    if shape is None or shape.IsNull():
        return False, 'nothing comes out of it'
    if solids:
        bodies = list(each(shape, TopAbs_SOLID))
    else:
        bodies = list(each(shape, TopAbs_SHELL, TopAbs_SOLID)) or [shape]
    wrong = []
    invalid = sum(not BRepCheck_Analyzer(body).IsValid() for body in bodies)
    if invalid:
        wrong.append(f'{invalid} of {len(bodies)} bodies are not valid')
    if solids and len(bodies) != solids:
        wrong.append(f'{len(bodies)} solids instead of {solids:.0f}')
    seconds = time.time() - began
    if seconds > LONGEST:
        wrong.append(f'it took {seconds:.0f} s to read')
    faces = sum(1 for _ in each(shape, TopAbs_FACE))
    if len(words) > 3 and faces != int(words[3]):
        wrong.append(f'{faces} faces instead of {words[3]}')
    loose = max((BRep_Tool.Tolerance_s(TopoDS.Edge_s(edge)) for edge in each(shape, TopAbs_EDGE)), default=0.0)
    found = [sum(values) for values in zip(*(sizes(body) for body in bodies))] or [0.0, 0.0]
    wanted = [volume, area]
    if not solids:
        found[0] = wanted[0] = 0.0
    how = ''
    if far(found, wanted):
        again = in_pieces(bodies, wanted) if solids and not invalid else None
        if again and not far(again, wanted):
            how = f' in pieces; whole {found[0]:.6f} mm3, {found[1]:.6f} mm2'
            found = again
        elif solids and not invalid and not far(coarse := in_triangles(bodies) or [0.0, 0.0], wanted, COARSE):
            how = f' in triangles; whole {found[0]:.6f} mm3, {found[1]:.6f} mm2'
            found = coarse
        else:
            wrong.append(f'the kernel has {volume:.6f} mm3, {area:.6f} mm2')
    told = f'{found[0]:.6f} mm3, {found[1]:.6f} mm2{how}, {faces} faces, edges within {loose:.1e} mm, {seconds:.1f} s'
    return not wrong, ' | '.join([told, *wrong])


def one(path):
    name = os.path.basename(path)[:-5]
    try:
        good, line = look(path)
    except Exception as error:      # a judge's error is written down, never taken for a good answer
        good, line = False, f'{type(error).__name__}: {error}'[:200]
    return good, f'{"GOOD " if good else "WRONG"} {name} | {line}'


def main(folder, words):
    paths = [os.path.join(folder, name) for name in sorted(os.listdir(folder)) if name.endswith('.step')]
    paths = [path for path in paths if not words or any(word in path for word in words)]
    faults = 0
    with multiprocessing.Pool(AT_ONCE, maxtasksperchild=20) as pool:
        for good, line in pool.imap(one, paths):
            faults += not good
            print(line, flush=True)
    print(f'{len(paths)} files, {faults} wrong')
    return 1 if faults or not paths else 0


if __name__ == '__main__':
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    raise SystemExit(main(sys.argv[1], sys.argv[2:]))
