# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""BREP files of OpenCascade with every kind of curve and surface that the format has, in all versions, and with triangles.

The surface that a curve makes on a line is in `wave` of `iges_brep_read`."""
import types

from judge import Case
from ops.iges_entities import LINES, SURFACES, face
from ops.iges_help import SHAPES, bezier, edge

FILES = {}      # What `make.py` writes: the name of a case, how the shape is made, and what is special about its file
KNOWN = {case.name: case for case in SURFACES + LINES}


def case(name, why, given, made, version=3, triangles=False, **more):
    FILES[name] = (lambda: made(types.SimpleNamespace(**given))), version, triangles
    return Case(name, why, {'file': 'tests/brep/data/kinds/%s.brep' % name, **given}, occt=made, **more)


def known(name, why):
    """The shape of a case of `iges_entities`."""
    old = KNOWN[name]
    given = {k: v for k, v in old.given.items() if k != 'file'}
    return case(name, why, given, old.occt, no_scad=old.no_scad, formula=old.formula, wider=old.wider, wider_why=old.wider_why)


def shape(name, how, why, **more):
    old = SHAPES[name]
    return case('%s_%s' % (name, how), why, old.given, old.occt, scad=old.scad, formula=old.formula, **more)


def beside(p):
    from OCP.Geom import Geom_OffsetCurve
    from OCP.gp import gp_Dir
    return edge(Geom_OffsetCurve(bezier(p.poles), p.by, gp_Dir(0, 0, 1)))


def cut_out(p):
    """A part of a turned surface that is itself trimmed."""
    from OCP.Geom import Geom_RectangularTrimmedSurface, Geom_SurfaceOfRevolution
    from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt
    axis = gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))
    whole = Geom_SurfaceOfRevolution(bezier([(r, 0, z) for r, z in p.poles]), axis)
    return face(Geom_RectangularTrimmedSurface(whole, *p.u, *p.v))


SHEET = 'OpenSCAD has no surface bodies'
CASES = [
    shape('crossed', 'v1', 'The first version of the text: sharp edges without a word about smoothness.', version=1),
    shape('crossed', 'v2', 'The second version: the ends of each curve on its surface stand beside it.', version=2),
    shape('crossed', 'mesh', 'The third version with triangles, their normals and the polygons on them, which are left out.', triangles=True),
    shape('hollow', 'mesh', 'The first version with triangles.', version=1, triangles=True),
    known('patch', 'A Bezier surface.'),
    known('patch_heavy', 'A rational Bezier surface.'),
    known('shifted_patch', 'An offset surface over a Bezier surface.'),
    known('turned', 'A surface of revolution, not over a whole turn.'),
    case('cut_out', 'A trimmed surface as the surface of a face.', {'poles': [[4, 0], [8, 3], [6, 6], [5, 10]], 'u': [0.3, 1.9], 'v': [0.2, 0.9]},
         cut_out, no_scad=SHEET),
    known('ellipse', 'A piece of an ellipse.'),
    known('hyperbola', 'A piece of a hyperbola.'),
    known('parabola', 'A piece of a parabola.'),
    known('spline', 'A Bezier curve.'),
    case('beside', 'An offset curve.', {'poles': [[0, 0, 0], [3, 4, 0], [7, 4, 0], [10, 1, 0]], 'by': 1.5}, beside,
         no_scad='OpenSCAD has no curves'),
]
