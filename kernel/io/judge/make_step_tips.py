# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes the files `tests/step/tips_*.step` with OpenCascade: bodies turned around an axis that they touch in two tips,
with one face around both, and balls that are cut only by narrow slots. Read by `cases/judges/ops/step_tips.py`.

    ~/judges/bin/python make_step_tips.py [name ...]
"""
import math
import pathlib
import sys

from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                BRepBuilderAPI_NurbsConvert, BRepBuilderAPI_Transform)
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakeRevol,
                             BRepPrimAPI_MakeSphere)
from OCP.GC import GC_MakeArcOfCircle
from OCP.GeomAPI import GeomAPI_PointsToBSpline
from OCP.IFSelect import IFSelect_RetDone
from OCP.Interface import Interface_Static
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.gp import gp_Ax1, gp_Ax2, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

OUT = pathlib.Path(__file__).resolve().parent.parent / 'tests' / 'step'
AXIS = gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1))


def turned(curve, low, high):
    """The area between a curve in the plane y = 0 and the axis, turned around."""
    side = BRepBuilderAPI_MakeEdge(curve).Edge()
    back = BRepBuilderAPI_MakeEdge(gp_Pnt(0, 0, high), gp_Pnt(0, 0, low)).Edge()
    outline = BRepBuilderAPI_MakeWire(side, back).Wire()
    return BRepPrimAPI_MakeRevol(BRepBuilderAPI_MakeFace(outline, True).Face(), AXIS).Shape()


def ring(out, r=30.0):
    """An arc with the radius r whose middle lies `out` beyond the axis: a lemon behind it, an apple before it."""
    high = math.sqrt(r * r - out * out)
    arc = GC_MakeArcOfCircle(gp_Pnt(0, 0, -high), gp_Pnt(out + r, 0, 0), gp_Pnt(0, 0, high)).Value()
    return turned(arc, -high, high)


def spindle():
    """A pear: the outline is a spline through points."""
    points = [(0, -30), (9, -26), (17, -14), (15, 2), (8, 17), (5, 28), (0, 34)]
    array = TColgp_Array1OfPnt(1, len(points))
    for i, (x, z) in enumerate(points):
        array.SetValue(i + 1, gp_Pnt(x, 0, z))
    return turned(GeomAPI_PointsToBSpline(array, 3, 3).Curve(), -30, 34)


def box(low, high):
    return BRepPrimAPI_MakeBox(gp_Pnt(*map(float, low)), gp_Pnt(*map(float, high))).Shape()


def bar(r, h, at, way):
    return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(*map(float, at)), gp_Dir(*map(float, way))), r, h).Shape()


def cut(body, *others):
    for other in others:
        maker = BRepAlgoAPI_Cut(body, other)
        assert maker.IsDone()
        body = maker.Shape()
    return body


def placed(shape, by=(0, 0, 0), angle=0.0, axis=(0, 0, 1), scale=None, mirror=False):
    if mirror:
        change = gp_Trsf()
        change.SetMirror(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(1, 0, 0)))
        shape = BRepBuilderAPI_Transform(shape, change, True).Shape()
    if scale is not None:
        change = gp_Trsf()
        change.SetScale(gp_Pnt(0, 0, 0), scale)
        shape = BRepBuilderAPI_Transform(shape, change, True).Shape()
    change = gp_Trsf()
    change.SetRotation(gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(*axis)), math.radians(angle))
    change.SetTranslationPart(gp_Vec(*map(float, by)))
    return BRepBuilderAPI_Transform(shape, change, True).Shape()


def slots(turns):
    """Slots of 0.05 mm, 3 mm deep, around a ball of 20 mm; each leaves a bridge of 6 mm, so that the skin is one face."""
    result = []
    for z in turns:
        r = math.sqrt(400 - z * z)
        plate = bar(r + 5, 0.05, (0, 0, z), (0, 0, 1))
        result.append(cut(plate, bar(r - 3, 1, (0, 0, z - 0.5), (0, 0, 1)), box((0, -3, z - 1), (40, 3, z + 1))))
    return result


LEMON, APPLE = -12.0, 12.0
WINDOW = ((5, -6, -4), (60, 6, 8))
FILES = {
    'lemon': lambda: ring(LEMON),
    'apple': lambda: ring(APPLE),
    'pear': spindle,
    'lemon_window': lambda: cut(ring(LEMON), box(*WINDOW)),
    'apple_window': lambda: cut(ring(APPLE), box((20, -6, -4), (60, 6, 8))),
    'lemon_drilled': lambda: cut(ring(LEMON), bar(4, 80, (-40, 0, 3), (1, 0, 0)), bar(2.5, 80, (0, -40, -9), (0, 1, 0))),
    'lemon_quarter': lambda: cut(ring(LEMON), box((0, 0, -50), (50, 50, 50))),
    'apple_quarter': lambda: cut(ring(APPLE), box((0, 0, -50), (50, 50, 50))),
    'lemon_upper_eighth': lambda: cut(ring(LEMON), box((0, 0, 4), (50, 50, 50))),
    'lemon_nurbs': lambda: BRepBuilderAPI_NurbsConvert(cut(ring(LEMON), box(*WINDOW)), True).Shape(),
    'lemon_far': lambda: placed(cut(ring(LEMON), box(*WINDOW)), (750, -300, 2000), 25, (1, 2, 0.5)),
    'apple_far': lambda: placed(ring(APPLE), (-4000, 750, 0), 40, (1, 0, 0)),
    'lemon_mirrored': lambda: placed(cut(ring(LEMON), box((4, 1, -9), (60, 9, 2))), (10, 0, 0), 70, (0, 1, 0), mirror=True),
    'lemon_tiny': lambda: placed(cut(ring(LEMON), box(*WINDOW)), scale=0.01),
    'lemon_hollow': lambda: cut(ring(LEMON), placed(ring(LEMON), scale=0.8)),
    'ball_window': lambda: cut(BRepPrimAPI_MakeSphere(20.0).Shape(), bar(0.3, 30, (0, 0, 0), (1, 1, 1))),
    'ball_slots': lambda: cut(BRepPrimAPI_MakeSphere(20.0).Shape(), *slots([-12, -8, -4, 0, 4, 8, 12])),
}


def write(name):
    writer = STEPControl_Writer()
    assert Interface_Static.SetCVal_s('write.step.schema', 'AP214IS')
    assert writer.Transfer(FILES[name](), STEPControl_AsIs) == IFSelect_RetDone, name
    path = OUT / ('tips_%s.step' % name)
    assert writer.Write(str(path)) == IFSelect_RetDone, name
    text = path.read_text(encoding='utf-8')
    start = text.index('FILE_NAME(') + len('FILE_NAME(')
    parts = text[start:].split("'", 4)
    parts[1], parts[3] = 'Example', '2026-01-01T00:00:00'
    path.write_text(text[:start] + "'".join(parts), encoding='utf-8', newline='\n')
    print('%-24s %6d bytes' % (name, path.stat().st_size))


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for one in sys.argv[1:] or list(FILES):
        write(one)
