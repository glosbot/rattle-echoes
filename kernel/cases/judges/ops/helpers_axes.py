# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Helping axes: of round faces and edges, where two planes meet, through two points, square to a round face."""
import math

import numpy as np

import occt
from judge import Case

from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakeSphere,
                             BRepPrimAPI_MakeTorus)
from OCP.gce import gce_MakeLin
from OCP.Geom import Geom_Plane
from OCP.GeomAPI import GeomAPI_IntSS, GeomAPI_ProjectPointOnSurf
from OCP.GeomLProp import GeomLProp_SLProps
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Elips, gp_Pln, gp_Pnt
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

NO_SCAD = 'OpenSCAD has no helping axes'


def v(p):
    return np.array(p, dtype=float)


def unit(a):
    return a / np.linalg.norm(a)


def pnt(p):
    return gp_Pnt(*map(float, p))


def dirn(p):
    return gp_Dir(*map(float, p))


def xyz(a):
    return v([a.Coord(i) for i in (1, 2, 3)])


def signed(point, direction):
    """The direction with its first number that is not 0 positive, and the point of the axis nearest to the origin."""
    d = unit(v(direction))
    for x in d:
        if abs(x) > 1e-9:
            if x < 0:
                d = -d
            break
    p = v(point)
    p = p - d * (p @ d)
    return {'dx': float(d[0]), 'dy': float(d[1]), 'dz': float(d[2]),
            'px': float(p[0]), 'py': float(p[1]), 'pz': float(p[2])}


def of_ax(axis):
    return signed(xyz(axis.Location()), xyz(axis.Direction()))


def ax2(p):
    return gp_Ax2(pnt(p.origin), dirn(p.z), dirn(p.x))


def face_of(shape, plane=False):
    """The first face of a real body that is round, or flat when `plane` is set."""
    explorer = TopExp_Explorer(shape, TopAbs_FACE)
    while explorer.More():
        face = TopoDS.Face_s(explorer.Current())
        kind = BRep_Tool.Surface_s(face).DynamicType().Name()
        if (kind == 'Geom_Plane') == plane:
            return face
        explorer.Next()
    raise occt.Refused('no such face')


def body(p):
    if p.surface in ('cylinder', 'flat'):
        return BRepPrimAPI_MakeCylinder(ax2(p), p.radius, p.height).Shape()
    if p.surface == 'cone':
        far = p.radius + p.height * math.tan(math.radians(p.half))
        return BRepPrimAPI_MakeCone(ax2(p), p.radius, far, p.height).Shape()
    if p.surface == 'ball':
        return BRepPrimAPI_MakeSphere(ax2(p), p.radius).Shape()
    return BRepPrimAPI_MakeTorus(ax2(p), p.major, p.minor).Shape()


def surface_occt(p):
    adaptor = BRepAdaptor_Surface(face_of(body(p), p.surface == 'flat'))
    ask = {'cylinder': adaptor.Cylinder, 'cone': adaptor.Cone, 'ring': adaptor.Torus, 'flat': adaptor.Cylinder,
           'ball': adaptor.Cylinder}[p.surface]
    try:
        axis = ask().Axis()
    except Exception as error:      # the adaptor raises its own kind of error for a face without such an axis
        raise occt.Refused('%s: no axis' % type(error).__name__) from None
    return of_ax(axis)


def surface_formula(p):
    return signed(p.origin, p.z)


def curve_occt(p):
    frame = ax2(p)
    if p.curve == 'circle':
        maker = BRepBuilderAPI_MakeEdge(gp_Circ(frame, p.radius), math.radians(p.span[0]), math.radians(p.span[1]))
    else:
        maker = BRepBuilderAPI_MakeEdge(gp_Elips(frame, p.radius, p.minor), math.radians(p.span[0]),
                                        math.radians(p.span[1]))
    adaptor = BRepAdaptor_Curve(maker.Edge())
    return of_ax((adaptor.Circle() if p.curve == 'circle' else adaptor.Ellipse()).Axis())


def planes_occt(p):
    one, other = [Geom_Plane(gp_Pln(pnt(x[:3]), dirn(x[3:]))) for x in (p.one, p.other)]
    cut = GeomAPI_IntSS(one, other, 1e-7)
    if not cut.IsDone() or cut.NbLines() != 1:
        raise occt.Refused('the planes share no single line')
    return of_ax(cut.Line(1).Lin().Position())


def planes_formula(p):
    (o1, n1), (o2, n2) = [(v(x[:3]), unit(v(x[3:]))) for x in (p.one, p.other)]
    way = unit(np.cross(n1, n2))
    point = np.linalg.solve(np.array([n1, n2, way]), np.array([n1 @ o1, n2 @ o2, 0.0]))
    return signed(point, way)


def points_occt(p):
    made = gce_MakeLin(pnt(p.start), pnt(p.to))
    if not made.IsDone():
        raise occt.Refused('two points in one place give no line')
    return of_ax(made.Value().Position())


def square_occt(p):
    surface = BRep_Tool.Surface_s(face_of(body(p)))
    found = GeomAPI_ProjectPointOnSurf(pnt(p.at), surface)
    if found.NbPoints() == 0:
        raise occt.Refused('no nearest place')
    props = GeomLProp_SLProps(surface, *found.LowerDistanceParameters(), 1, 1e-9)
    if not props.IsNormalDefined():
        raise occt.Refused('the surface has no normal there')
    return signed(xyz(props.Value()), xyz(props.Normal()))


def square_formula(p):
    o, z = v(p.origin), unit(v(p.z))
    local = v(p.at) - o
    out = local - z * (local @ z)
    out = unit(out) if np.linalg.norm(out) > 1e-9 else unit(np.cross(z, [1, 0, 0]))
    if p.surface == 'cylinder':
        foot = o + out * p.radius + z * (local @ z)
        return signed(foot, out)
    if p.surface == 'ball':
        return signed(o, unit(local))
    if p.surface == 'ring':
        tube = o + out * p.major
        return signed(tube, unit(v(p.at) - tube))
    a = math.radians(p.half)
    n = out * math.cos(a) - z * math.sin(a)
    wall = out * math.sin(a) + z * math.cos(a)
    start = o + out * p.radius
    return signed(start + wall * ((v(p.at) - start) @ wall), n)


AT = dict(origin=[5.0, -3.0, 2.0], z=[1.0, 2.0, 2.0], x=[2.0, -2.0, 1.0])
FLAT = dict(origin=[0.0, 0.0, 0.0], z=[0.0, 0.0, 1.0], x=[1.0, 0.0, 0.0])
FAR = dict(origin=[5000.0, -4000.0, 3000.0], z=[-3.0, 1.0, 2.0], x=[1.0, 1.0, 1.0])


def of_surface(name, why, surface, frame, refused=False, **size):
    given = dict(what='surface', surface=surface, height=20.0, **frame, **size)
    if refused:
        return Case(name, why, given, occt=surface_occt, refused=True)
    return Case(name, why, given, occt=surface_occt, no_scad=NO_SCAD, formula=surface_formula)


def of_curve(name, why, curve, frame, span=(0.0, 360.0), **size):
    given = dict(what='curve', curve=curve, span=list(span), **frame, **size)
    return Case(name, why, given, occt=curve_occt, no_scad=NO_SCAD, formula=surface_formula)


def of_planes(name, why, one, other, refused=False):
    given = dict(what='planes', one=[float(x) for x in one], other=[float(x) for x in other])
    if refused:
        return Case(name, why, given, occt=planes_occt, refused=True)
    return Case(name, why, given, occt=planes_occt, no_scad=NO_SCAD, formula=planes_formula)


def of_points(name, why, start, to, refused=False):
    given = dict(what='points', start=[float(x) for x in start], to=[float(x) for x in to])
    if refused:
        return Case(name, why, given, occt=points_occt, refused=True)
    return Case(name, why, given, occt=points_occt, no_scad=NO_SCAD,
                formula=lambda p: signed(p.start, v(p.to) - v(p.start)))


def square(name, why, surface, at, frame=AT, **size):
    given = dict(what='square', surface=surface, height=20.0, at=[float(x) for x in at], **frame, **size)
    return Case(name, why, given, occt=square_occt, no_scad=NO_SCAD, formula=square_formula)


CASES = [
    of_surface('cylinder_upright', 'The axis of a cylinder along z through the origin.', 'cylinder', FLAT, radius=4.0),
    of_surface('cylinder_aslant', 'The axis of a cylinder moved aslant.', 'cylinder', AT, radius=4.0),
    of_surface('cylinder_far', 'A cylinder 5 m away, whose axis passes far from the origin.', 'cylinder', FAR,
               radius=4.0),
    of_surface('cone_widening', 'The axis of a widening cone.', 'cone', AT, radius=3.0, half=20.0),
    of_surface('cone_narrowing', 'A narrowing cone has the same axis.', 'cone', AT, radius=9.0, half=-15.0),
    of_surface('ring_aslant', 'The axis of a ring runs through its middle, square to it.', 'ring', AT, major=15.0,
               minor=4.0),
    of_surface('ring_far', 'A ring 5 m away.', 'ring', FAR, major=15.0, minor=4.0),
    of_curve('circle_edge', 'The axis of a full circle edge.', 'circle', AT, radius=6.0),
    of_curve('arc_edge', 'A short arc has its axis through a centre outside of it.', 'circle', AT, span=(20, 50),
             radius=6.0),
    of_curve('ellipse_edge', 'The axis of an ellipse edge.', 'ellipse', AT, radius=8.0, minor=3.0),
    of_planes('two_planes_square', 'The line of two square planes.', [1, 2, 3, 1, 0, 0], [4, 5, 6, 0, 1, 0]),
    of_planes('two_planes_aslant', 'The line of two planes at an angle, aslant.', [1, 2, 3, 1, 2, 2],
              [7, -1, 4, 2, -1, 3]),
    of_planes('two_planes_far', 'Two planes whose line lies 5 m away.', [5000, 5000, 1, 1, 1, 0],
              [5000, 0, 5000, 1, 0, 1]),
    of_planes('two_planes_narrow', 'Two planes at 1 degree.', [0, 0, 5, 0, 0, 1],
              [0, 0, 6, 0, math.sin(math.radians(1)), math.cos(math.radians(1))]),
    of_points('two_points', 'The line through two points.', [1, 2, 3], [4, 6, -9]),
    of_points('two_points_far', 'Two points 5 m away, close together.', [5000, 5000, 5000], [5000.1, 5000, 5000.2]),
    square('square_to_cylinder', 'The line square to a cylinder wall near a point outside.', 'cylinder', [17, 9, 4],
           radius=7.0),
    square('square_to_cone', 'The line square to a cone wall.', 'cone', [17, 9, 4], radius=8.0, half=17.0),
    square('square_to_ball', 'Square to a ball: the line goes through the centre.', 'ball', [13, -5, 8], radius=9.0),
    square('square_to_ring', 'Square to a ring: the line goes through the middle of the tube.', 'ring', [30, 10, 3],
           major=20.0, minor=6.0),
    of_surface('flat_face', 'A flat face has no axis.', 'flat', AT, refused=True, radius=4.0),
    of_surface('ball_face', 'A ball turns around every line through its centre: none is its own.', 'ball', AT,
               refused=True, radius=4.0),
    of_planes('two_planes_parallel', 'Parallel planes share no line.', [0, 0, 0, 0, 0, 1], [0, 0, 4, 0, 0, 1],
              refused=True),
    of_points('two_points_same', 'One point twice gives no axis.', [3, 4, 5], [3, 4, 5], refused=True),
]
