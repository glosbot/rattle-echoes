# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the files in `tests/data/meshes` that other programs write: OpenSCAD 2021.01, OpenCascade 7.8.1 (OCP), trimesh
5.2.6 and meshio 5.3.5. `python make_meshes.py`. The files whose names begin with `own_` are written by the kernel itself:
`MAKE_MESHES=1 cargo test -p io --test judged_mesh_files our_files`.

The bodies are those of `cases/judges/ops/mesh-files.py`: OpenSCAD makes them, and their corners are rounded to 1/1024 mm.
"""
import importlib.util
import os
import subprocess
import sys
import tempfile

import meshio
import numpy as np
import trimesh

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'tests', 'data', 'meshes')
JUDGES = os.path.join(HERE, '..', '..', 'cases', 'judges')
sys.path[:0] = [JUDGES]
import judge  # noqa: E402  (its place is known only now)

SHAPES = {}
namespace = {'__file__': os.path.join(JUDGES, 'ops', 'mesh-files.py'), '__name__': 'ops'}
with open(namespace['__file__'], encoding='utf-8') as f:
    exec(compile(f.read(), namespace['__file__'], 'exec'), namespace)


def scad(text, kind):
    with tempfile.TemporaryDirectory() as folder:
        source, out = os.path.join(folder, 'a.scad'), os.path.join(folder, 'a.' + kind)
        with open(source, 'w', encoding='utf-8') as f:
            f.write(text)
        subprocess.run(['openscad', '-o', out, source], check=True, capture_output=True)
        with open(out, 'rb') as f:
            return f.read()


def triangles(name):
    """The corners and triangles of a body."""
    lines = scad(namespace['SHAPES'][name][0], 'off').decode().split('\n')
    numbers = ' '.join(lines).replace('OFF', '', 1).split()
    points, faces = int(numbers[0]), int(numbers[1])
    at = 3 + 3 * points
    places = np.array(list(map(float, numbers[3:at]))).reshape(-1, 3)
    found = []
    for _ in range(faces):
        count = int(numbers[at])
        ring = list(map(int, numbers[at + 1:at + 1 + count]))
        found += [[ring[0], ring[i], ring[i + 1]] for i in range(1, count - 1)]
        at += 1 + count
    return np.round(places * 1024) / 1024, np.array(found)


def keep(name, data):
    with open(os.path.join(OUT, name), 'wb') as f:
        f.write(data.encode() if isinstance(data, str) else data)


def by_meshio(name, points, faces, **options):
    path = os.path.join(OUT, name)
    meshio.Mesh(points, [('triangle', faces)]).write(path, **options)


def main():
    os.makedirs(OUT, exist_ok=True)
    meshes = {name: triangles(name) for name in namespace['SHAPES']}
    for name, (points, faces) in meshes.items():
        rows = ['OFF', '%d %d 0' % (len(points), len(faces))]
        rows += [' '.join(map(repr, map(float, p))) for p in points] + ['3 %d %d %d' % tuple(f) for f in faces]
        keep('%s.off' % name, '\n'.join(rows) + '\n')
    mesh = {name: trimesh.Trimesh(p, f, process=False) for name, (p, f) in meshes.items()}
    text = {name: shape[0] for name, shape in namespace['SHAPES'].items()}
    # OpenSCAD: six digits, enough for these corners
    for name, kind in (('stairs', 'stl'), ('wedge', 'amf'), ('two', 'amf'), ('frame', 'off'),
                       ('plate', '3mf'), ('frame', '3mf'), ('two', '3mf')):
        keep('openscad_%s.%s' % (name, kind), scad(text[name], kind))
    for name, kind in (('two', 'stl'), ('star', 'off'), ('two', 'off'), ('plate', 'obj'), ('star', 'obj'),
                       ('rod', 'obj'), ('two', 'ply'), ('rod', 'ply'), ('star', 'glb'),
                       ('wedge', '3mf'), ('star', '3mf')):
        keep('trimesh_%s.%s' % (name, kind), mesh[name].export(file_type=kind))
    keep('trimesh_star_text.stl', mesh['star'].export(file_type='stl_ascii'))
    keep('trimesh_star_text.ply', mesh['star'].export(file_type='ply', encoding='ascii'))
    by_meshio('meshio_cavity.stl', *meshes['cavity'], binary=True)
    by_meshio('meshio_frame.ply', *meshes['frame'], binary=True)
    by_meshio('meshio_wedge_text.ply', *meshes['wedge'], binary=False)
    by_meshio('meshio_frame.obj', *meshes['frame'])
    by_meshio('meshio_wedge.off', *meshes['wedge'])
    occt(namespace)


def occt(namespace):
    """STL and GLB files by OpenCascade, of its own bodies."""
    import occt
    from OCP.BRepMesh import BRepMesh_IncrementalMesh
    from OCP.Message import Message_ProgressRange
    from OCP.StlAPI import StlAPI_Writer
    from OCP.TCollection import TCollection_AsciiString, TCollection_ExtendedString
    from OCP.TColStd import TColStd_IndexedDataMapOfStringString
    from OCP.TDocStd import TDocStd_Document
    from OCP.RWGltf import RWGltf_CafWriter
    from OCP.XCAFDoc import XCAFDoc_DocumentTool
    for name, kind in (('wedge', 'stl'), ('frame', 'stl'), ('plate', 'glb'), ('stairs', 'glb'), ('two', 'gltf')):
        shape = namespace['SHAPES'][name][1]()
        if kind != 'stl':       # these bindings cannot tell the writer that z is up, so the body is laid down before
            shape = occt.turned(shape, -90, (1, 0, 0))
        BRepMesh_IncrementalMesh(shape, 0.1)
        path = os.path.join(OUT, 'opencascade_%s.%s' % (name, kind))
        if kind == 'stl':
            writer = StlAPI_Writer()
            writer.ASCIIMode = name == 'frame'
            writer.Write(shape, path)
            continue
        document = TDocStd_Document(TCollection_ExtendedString('any'))
        XCAFDoc_DocumentTool.SetLengthUnit_s(document, 0.001)
        XCAFDoc_DocumentTool.ShapeTool_s(document.Main()).AddShape(shape, False)
        writer = RWGltf_CafWriter(TCollection_AsciiString(path), kind == 'glb')
        writer.Perform(document, TColStd_IndexedDataMapOfStringString(), Message_ProgressRange())


main()
