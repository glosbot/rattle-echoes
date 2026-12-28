# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Project to surface: flat curves wrapped around a cylinder or a cone without stretching them."""
import os
import sys
from math import cos, pi, sin, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from judge import Case
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.BRepLib import BRepLib
from OCP.Geom import Geom_ConicalSurface, Geom_CylindricalSurface
from OCP.Geom2dAPI import Geom2dAPI_Interpolate
from OCP.TopAbs import TopAbs_FACE
from OCP.TColgp import TColgp_HArray1OfPnt2d
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Pnt2d
from sections_parts import body, curve, measured

X, Y, Z = [1, 0, 0], [0, 1, 0], [0, 0, 1]
COUNT = 400


def wrapped(p):
    """A curve in the plane of u and v of a surface of OpenCascade, and what of it lies on the face."""
    r1, r2, height = map(float, p.parts[0][1:4])
    axis, out = np.array([0.0, 0.0, 1.0]), np.array(p.out, dtype=float)
    out /= np.linalg.norm(out)
    around, bottom = np.cross(axis, out), np.array(p.parts[0][4:7], dtype=float)
    place = gp_Ax3(gp_Pnt(*bottom), gp_Dir(0, 0, 1), gp_Dir(*out))
    lean = np.arctan2(r2 - r1, height)
    surface = Geom_ConicalSurface(place, lean, r1) if lean else Geom_CylindricalSurface(place, r1)
    line = out * sin(lean) + axis * cos(lean)       # along the surface, where the plane touches it
    foot = bottom + out * r1
    pieces = []
    for row in p.curves:
        run = BRepAdaptor_Curve(curve(row))
        flat = []
        for t in np.linspace(run.FirstParameter(), run.LastParameter(), COUNT + 1):
            q = run.Value(float(t))
            q = np.array([q.X(), q.Y(), q.Z()])
            q = np.array(p.origin) + q[0] * np.array(p.along) + q[1] * np.cross(p.up, p.along)
            a, b = (q - foot) @ around, (q - foot) @ line
            if lean:
                far = r1 / sin(lean) + b            # from the tip, along the line
                size = np.hypot(a, far)
                u, v = np.arctan2(a, abs(far)) / sin(abs(lean)), size * np.sign(far) - r1 / sin(lean)
            else:
                u, v = a / r1, b
            flat.append((u, v))
        points = TColgp_HArray1OfPnt2d(1, len(flat))
        for i, (u, v) in enumerate(flat):
            points.SetValue(i + 1, gp_Pnt2d(float(u), float(v)))
        maker = Geom2dAPI_Interpolate(points, False, 1e-12)
        maker.Perform()
        edge = BRepBuilderAPI_MakeEdge(maker.Curve(), surface).Edge()
        BRepLib.BuildCurves3d_s(edge, 1e-8)
        pieces.append(occt.common(edge, occt.compound([f for f in occt.parts(body(p.parts), TopAbs_FACE) if not is_flat(f)])))
    return measured(occt.compound(pieces))


def is_flat(face):
    return BRepAdaptor_Surface(face).GetType() == occt.GeomAbs_Plane


def case(name, why, parts, curves, out=X, origin=None, up=None, along=None, **more):
    """`out` leads from the axis to the line on which the plane touches."""
    r1, r2, h = parts[0][1:4]
    if up is None:
        size = sqrt(h * h + (r1 - r2) ** 2)
        up = [out[0] * h / size, out[1] * h / size, (r1 - r2) / size]
        along = [-out[1], out[0], 0]
        origin = [parts[0][4] + out[0] * r1, parts[0][5] + out[1] * r1, parts[0][6]]
    given = dict(parts=parts, curves=curves, out=out, origin=origin, up=up, along=along)
    return Case(name, why, given, occt=wrapped, no_scad='OpenSCAD has no curves on a body', **more)


def circle(r, x, y):
    return [2, r, x, y, 0, *Z, *X, 0, 360]


POST = [[2, 10, 10, 40, 0, 0, 0, *Z]]
CONE = [[2, 14, 8, 30, 0, 0, 0, *Z]]
CASES = [
    case('level_line', 'A level line around a cylinder: an arc as long as the line.', POST, [[1, -8, 12, 0, 9, 12, 0]],
         formula=lambda p: {'length': 17, 'chains': 1}),
    case('upright_line', 'A line along the axis stays a line.', POST, [[1, 6, 5, 0, 6, 25, 0]],
         formula=lambda p: {'length': 20, 'centre': [10 * cos(.6), 10 * sin(.6), 15]}),
    case('slanted_line', 'A slanted line becomes a piece of a helix.', POST, [[1, -20, 4, 0, 25, 34, 0]],
         formula=lambda p: {'length': sqrt(45 ** 2 + 30 ** 2)}),
    case('twice_around', 'A line longer than the way around: a helix of nearly two turns.', POST,
         [[1, -60, 4, 0, 60, 36, 0]], formula=lambda p: {'length': sqrt(120 ** 2 + 32 ** 2)}),
    case('circle', 'A circle: its length stays, its shape is bent.', POST, [circle(7, 0, 20)],
         formula=lambda p: {'length': 14 * pi, 'chains': 1}),
    case('free_curve', 'A free curve.', POST, [[3, -12, 8, 0, -4, 30, 0, 6, 0, 0, 14, 28, 0]]),
    case('triangle', 'A closed border of three lines.', POST,
         [[1, -9, 10, 0, 12, 10, 0], [1, 12, 10, 0, 3, 30, 0], [1, 3, 30, 0, -9, 10, 0]],
         formula=lambda p: {'length': 21 + sqrt(81 + 400) + sqrt(144 + 400), 'chains': 1}),
    case('over_the_end', 'A circle that reaches beyond the end of the cylinder: only the rest is there.', POST,
         [circle(6, 0, 37)], formula=lambda p: {'length': 12 * pi * 2 / 3, 'chains': 1}),
    case('other_side', 'A plane that touches on another side.', POST, [circle(5, 4, 15)], out=[0.6, -0.8, 0],
         formula=lambda p: {'length': 10 * pi}),
    case('cone_line', 'A line on the flat skin of a cone.', CONE, [[1, -8, 6, 0, 10, 22, 0]],
         formula=lambda p: {'length': sqrt(18 ** 2 + 16 ** 2)}),
    case('cone_circle', 'A circle on a cone.', CONE, [circle(6, 2, 14)],
         formula=lambda p: {'length': 12 * pi, 'chains': 1}),
    case('cone_free_curve', 'A free curve on a cone.', CONE, [[3, -12, 8, 0, -4, 30, 0, 6, 0, 0, 14, 20, 0]]),
    case('wide_cone_circle', 'The same on a cone that opens upwards.', [[2, 8, 14, 30, 0, 0, 0, *Z]],
         [circle(6, 2, 14)], formula=lambda p: {'length': 12 * pi, 'chains': 1}),
    case('far_away', 'A post ten metres away.', [[2, 10, 10, 40, 10000, 10000, 0, *Z]], [circle(7, 0, 20)],
         formula=lambda p: {'length': 14 * pi, 'chains': 1}),
]
