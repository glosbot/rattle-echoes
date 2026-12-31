# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the files of OpenCascade that `iges_read` and `iges_brep_read` name, and those of `iges_entities`
and `iges_brep_kinds`:

    python ops/iges_help/make.py

Our own files beside them come from the tests: `JUDGED_RENEW=1 cargo test -p io --test judged_iges --test judged_brep`.
"""
import os
import re
import sys
import types

sys.path.insert(0, os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')))
import judge  # noqa: E402,F401
from ops.iges_brep_kinds import FILES as KINDS  # noqa: E402
from ops.iges_entities import FILES  # noqa: E402
from ops.iges_help import IO, SHAPES, path  # noqa: E402
from ops.iges_read import CHOSEN  # noqa: E402


def write(shape, file, version=3, triangles=False):
    from OCP.BRepTools import BRepTools
    from OCP.IGESControl import IGESControl_Controller, IGESControl_Writer
    from OCP.Message import Message_ProgressRange
    os.makedirs(os.path.dirname(file), exist_ok=True)
    if file.endswith('.brep'):
        from OCP.TopTools import TopTools_FormatVersion
        if triangles:
            from OCP.BRepMesh import BRepMesh_IncrementalMesh
            BRepMesh_IncrementalMesh(shape, 0.5, False, 0.5)
        kind = getattr(TopTools_FormatVersion, 'TopTools_FormatVersion_VERSION_%d' % version)
        BRepTools.Write_s(shape, file, triangles, triangles and version == 3, kind, Message_ProgressRange())
        return
    IGESControl_Controller.Init_s()
    writer = IGESControl_Writer('IN' if 'inch' in file else 'MM', 0 if 'faces' in file else 1)
    writer.AddShape(shape, Message_ProgressRange())
    writer.ComputeModel()
    writer.Write(file)


if __name__ == '__main__':
    for name, how in CHOSEN + [(name, 'brep') for name in SHAPES]:
        shape = SHAPES[name]
        write(shape.occt(types.SimpleNamespace(**shape.given)), os.path.join(IO, path('occt', name, how)))
    for name, (made, version, triangles) in KINDS.items():
        write(made(), os.path.join(IO, 'tests/brep/data/kinds', name + '.brep'), version, triangles)
    folder = os.path.join(IO, 'tests/iges/data/made')
    os.makedirs(folder, exist_ok=True)
    for name, text in FILES.items():
        with open(os.path.join(folder, name + '.igs'), 'w', encoding='ascii', newline='\n') as out:
            out.write(text())
