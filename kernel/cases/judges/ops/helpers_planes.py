# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Helping planes: halfway between two faces, through two edges, touching round faces."""
import math

import numpy as np

import occt
from judge import Case

from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace
from OCP.BRepLib import BRepLib_FindSurface
from OCP.BRepPrimAPI import (BRepPrimAPI_MakeCone, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakeSphere,
                             BRepPrimAPI_MakeTorus)
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.gce import gce_MakePln
from OCP.Geom import Geom_BSplineSurface, Geom_Plane
from OCP.GeomAPI import GeomAPI_IntSS, GeomAPI_ProjectPointOnSurf
from OCP.GeomLProp import GeomLProp_SLProps
from OCP.gp import gp_Ax1, gp_Ax2, gp_Ax3, gp_Dir, gp_Pln, gp_Pnt, gp_Trsf, gp_Vec
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.TopAbs import TopAbs_FACE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

NO_SCAD = 'OpenSCAD has no helping planes'


def v(p):
    return np.array(p, dtype=float)


def unit(a):
    return a / np.linalg.norm(a)


def signed(n, d):
    """The normal and the distance from the origin, with the first number that is not 0 positive."""
    n, d = v(n), float(d)
    for x in (*n, d):
        if abs(x) > 1e-9:
            if x < 0:
                n, d = -n, -d
            break
    return {'nx': float(n[0]), 'ny': float(n[1]), 'nz': float(n[2]), 'd': d}


def of_plane(point, normal):
    n = unit(v(normal))
    return signed(n, n @ v(point))


def of_pln(pln):
    o, z = pln.Location(), pln.Axis().Direction()
    return of_plane((o.X(), o.Y(), o.Z()), (z.X(), z.Y(), z.Z()))


def pnt(p):
    return gp_Pnt(*map(float, p))


def dirn(p):
    return gp_Dir(*map(float, p))


# The plane in the middle

def middle_occt(p):
    (o1, n1), (o2, n2) = [(v(x[:3]), unit(v(x[3:]))) for x in (p.one, p.other)]
    one, other = gp_Pln(pnt(o1), dirn(n1)), gp_Pln(pnt(o2), dirn(n2))
    cut = GeomAPI_IntSS(Geom_Plane(one), Geom_Plane(other), 1e-7)
    d1, d2 = one.Axis().Direction(), other.Axis().Direction()
    difference = gp_Vec(d1).Subtracted(gp_Vec(d2))
    if difference.Magnitude() < 1e-9:
        # Parallel and looking the same way: halfway between the feet of a point
        foot = one.Location()
        distance = gp_Vec(foot, other.Location()).Dot(gp_Vec(d1))
        middle = gp_Pln(gp_Pnt(foot.XYZ() + gp_Vec(d1).Multiplied(distance / 2).XYZ()), d1)
    else:
        normal = gp_Dir(difference)
        if cut.NbLines():
            at = cut.Line(1).Lin().Location()
        else:
            foot = one.Location()
            distance = gp_Vec(foot, other.Location()).Dot(gp_Vec(d1))
            at = gp_Pnt(foot.XYZ() + gp_Vec(d1).Multiplied(distance / 2).XYZ())
        middle = gp_Pln(at, normal)
        # The mirror through the middle has to take one plane onto the other
        mirror = gp_Trsf()
        mirror.SetMirror(gp_Ax2(middle.Location(), normal))
        image = one.Transformed(mirror)
        image_normal = v([image.Axis().Direction().Coord(i) for i in (1, 2, 3)])
        if (np.linalg.norm(np.cross(image_normal, v([d2.Coord(i) for i in (1, 2, 3)]))) > 1e-9
                or image.Distance(other.Location()) > 1e-6):
            raise occt.Refused('the mirror does not take one plane onto the other')
    return of_pln(middle)


def middle_formula(p):
    (o1, n1), (o2, n2) = [(v(x[:3]), unit(v(x[3:]))) for x in (p.one, p.other)]
    d1, d2 = n1 @ o1, n2 @ o2
    if np.linalg.norm(n1 - n2) < 1e-9:
        return signed(n1, (d1 + n1 @ o2) / 2)
    size = np.linalg.norm(n1 - n2)
    return signed((n1 - n2) / size, (d1 - d2) / size)


def middle(name, why, one, other):
    return Case(name, why, dict(what='middle', one=one, other=other), occt=middle_occt, no_scad=NO_SCAD,
                formula=middle_formula)


def rot(angle, axis=(1, 0, 0)):
    """A turn by an angle in degrees about an axis through the origin."""
    a, k = math.radians(angle), unit(v(axis))
    return lambda x: v(x) * math.cos(a) + np.cross(k, v(x)) * math.sin(a) + k * (k @ v(x)) * (1 - math.cos(a))


def flat(o, n):
    return [round(float(x), 12) for x in (*o, *n)]


def angled(name, why, degrees, far=(0, 0, 0), tilt=None):
    turn = tilt or (lambda x: v(x))
    one = flat(v(far) + turn([0, 0, 0]), turn([0, 0, 1]))
    other = flat(v(far) + turn([3, 4, 12]), turn(rot(degrees, (1, 1, 0))([0, 0, 1])))
    return middle(name, why, one, other)


# The plane through two straight edges

def ends(p):
    return [v(x) for x in (p.one[:3], p.one[3:], p.other[:3], p.other[3:])]


def edges_occt(p):
    a, b, c, e = ends(p)
    way = unit(b - a)
    beside = lambda q: np.linalg.norm((q - a) - way * ((q - a) @ way))
    third = c if beside(c) >= beside(e) else e
    made = gce_MakePln(pnt(a), pnt(b), pnt(third))
    if not made.IsDone():
        raise occt.Refused('no plane through three points of one line')
    pln = made.Value()
    if max(pln.Distance(pnt(q)) for q in (a, b, c, e)) > 1e-5:
        raise occt.Refused('no plane holds all four ends')
    return of_pln(pln)


def edges_formula(p):
    a, b, c, e = ends(p)
    way = unit(b - a)
    other = max((c - a, e - a), key=lambda q: np.linalg.norm(np.cross(way, q)))
    n = unit(np.cross(way, other))
    return signed(n, n @ a)


def edges(name, why, one, other, refused=False):
    given = dict(what='edges', one=[float(x) for x in one], other=[float(x) for x in other])
    if refused:
        return Case(name, why, given, occt=edges_occt, refused=True)
    return Case(name, why, given, occt=edges_occt, no_scad=NO_SCAD, formula=edges_formula)


# The plane that touches a surface

FRAME = dict(origin=[5.0, -3.0, 2.0], z=[1.0, 2.0, 2.0], x=[1.0, 0.0, 0.0])


def axes(p):
    z = unit(v(p.z))
    x = v(p.x) - z * (v(p.x) @ z)
    x = unit(x)
    return v(p.origin), x, np.cross(z, x), z


def ax2(p):
    return gp_Ax2(pnt(p.origin), dirn(p.z), dirn(p.x))


def first_face(shape, want):
    explorer = TopExp_Explorer(shape, TopAbs_FACE)
    while explorer.More():
        face = TopoDS.Face_s(explorer.Current())
        surface = BRep_Tool.Surface_s(face)
        if surface.DynamicType().Name() == want:
            return surface
        explorer.Next()
    raise occt.Refused('no such face')


def surface_of(p):
    """The surface of a face of a real body."""
    kind = p.surface
    if kind == 'cylinder':
        return first_face(BRepPrimAPI_MakeCylinder(ax2(p), p.radius, 30.0).Shape(), 'Geom_CylindricalSurface')
    if kind == 'cone':
        far = p.radius + 20.0 * math.tan(math.radians(p.half))
        return first_face(BRepPrimAPI_MakeCone(ax2(p), p.radius, far, 20.0).Shape(), 'Geom_ConicalSurface')
    if kind == 'ball':
        return first_face(BRepPrimAPI_MakeSphere(ax2(p), p.radius).Shape(), 'Geom_SphericalSurface')
    if kind == 'ring':
        return first_face(BRepPrimAPI_MakeTorus(ax2(p), p.major, p.minor).Shape(), 'Geom_ToroidalSurface')
    points = TColgp_Array2OfPnt(1, 4, 1, 4)
    for i in range(4):
        for j in range(4):
            points.SetValue(i + 1, j + 1, pnt(p.points[4 * i + j]))
    knots, mults = TColStd_Array1OfReal(1, 2), TColStd_Array1OfInteger(1, 2)
    for i, (k, m) in enumerate(((0.0, 4), (1.0, 4))):
        knots.SetValue(i + 1, k)
        mults.SetValue(i + 1, m)
    return Geom_BSplineSurface(points, knots, knots, mults, mults, 3, 3)


def at_surface(surface, u, w):
    props = GeomLProp_SLProps(surface, u, w, 1, 1e-9)
    if not props.IsNormalDefined():
        raise occt.Refused('the surface has no normal there')
    o, n = props.Value(), props.Normal()
    return of_plane((o.X(), o.Y(), o.Z()), (n.X(), n.Y(), n.Z()))


def touch_occt(p):
    surface = surface_of(p)
    found = GeomAPI_ProjectPointOnSurf(pnt(p.at), surface)
    if found.NbPoints() == 0:
        raise occt.Refused('no nearest place')
    u, w = found.LowerDistanceParameters()
    if p.surface == 'cone':
        # The tip has no normal, although a derivative of higher order may give one
        near = found.NearestPoint()
        o, x, y, z = axes(p)
        tip = o - z * (p.radius / math.tan(math.radians(p.half)))
        if np.linalg.norm(v([near.X(), near.Y(), near.Z()]) - tip) < 1e-5:
            raise occt.Refused('the tip of the cone')
    return at_surface(surface, u, w)


def touch_formula(p):
    at = v(p.at)
    if p.surface == 'spline':
        return spline_formula(p)
    o, x, y, z = axes(p)
    local = at - o
    out = local - z * (local @ z)
    out = unit(out) if np.linalg.norm(out) > 1e-9 else x
    if p.surface == 'cylinder':
        return signed(out, out @ o + p.radius)
    if p.surface == 'ball':
        n = unit(local)
        return signed(n, n @ o + p.radius)
    if p.surface == 'ring':
        tube = o + out * p.major
        n = unit(at - tube)
        return signed(n, n @ tube + p.minor)
    a = math.radians(p.half)
    n = out * math.cos(a) - z * math.sin(a)
    return signed(n, n @ (o + out * p.radius))


def bezier(t):
    s = 1 - t
    return (v([s**3, 3 * s * s * t, 3 * s * t * t, t**3]), v([-3 * s * s, 3 * s * s - 6 * s * t,
                                                             6 * s * t - 3 * t * t, 3 * t * t]))


def spline_formula(p):
    """Newton's way to the nearest place of a Bezier patch, written here."""
    net = v(p.points).reshape(4, 4, 3)
    at = v(p.at)

    def parts(u, w):
        (a, da), (b, db) = bezier(u), bezier(w)
        return (np.einsum('i,j,ijk->k', a, b, net), np.einsum('i,j,ijk->k', da, b, net),
                np.einsum('i,j,ijk->k', a, db, net))

    grid = [(np.linalg.norm(parts(i / 20, j / 20)[0] - at), i / 20, j / 20) for i in range(21) for j in range(21)]
    _, u, w = min(grid)
    for _ in range(50):
        s, su, sw = parts(u, w)
        step = np.linalg.lstsq(np.column_stack([su, sw]), at - s, rcond=None)[0]
        u, w = u + step[0], w + step[1]
    s, su, sw = parts(u, w)
    n = unit(np.cross(su, sw))
    return signed(n, n @ s)


def touch(name, why, surface, at, refused=False, frame=FRAME, **more):
    given = dict(what='touch', surface=surface, at=[float(x) for x in at], **(frame if surface != 'spline' else {}),
                 **more)
    if refused:
        return Case(name, why, given, occt=touch_occt, refused=True)
    return Case(name, why, given, occt=touch_occt, no_scad=NO_SCAD, formula=touch_formula)


def local(p, frame=FRAME):
    """A point given in the axes of a frame."""
    z = unit(v(frame['z']))
    x = v(frame['x']) - z * (v(frame['x']) @ z)
    x = unit(x)
    return v(frame['origin']) + x * p[0] + np.cross(z, x) * p[1] + z * p[2]


def angle_occt(p):
    surface = surface_of(p)
    o, x, y, z = axes(p)
    level = v(p.level) - z * (v(p.level) @ z)
    turn = gp_Trsf()
    turn.SetRotation(gp_Ax1(pnt(p.origin), dirn(p.z)), math.radians(p.angle))
    way = gp_Vec(*map(float, level)).Transformed(turn)
    out = unit(v([way.X(), way.Y(), way.Z()]))
    return at_surface(surface, math.atan2(out @ y, out @ x), 0.0)


def angle_formula(p):
    o, x, y, z = axes(p)
    level = v(p.level) - z * (v(p.level) @ z)
    out = rot(p.angle, z)(unit(level))
    if p.surface == 'cylinder':
        return signed(out, out @ o + p.radius)
    a = math.radians(p.half)
    n = out * math.cos(a) - z * math.sin(a)
    return signed(n, n @ (o + out * p.radius))


def at_angle(name, why, surface, level, angle, frame=FRAME, **more):
    given = dict(what='angle', surface=surface, level=[float(x) for x in level], angle=float(angle), **frame, **more)
    return Case(name, why, given, occt=angle_occt, no_scad=NO_SCAD, formula=angle_formula)


BUMPS = [[x, y, h] for x, row in zip((-12.0, -4.0, 4.0, 12.0),
                                     ((0, 1, -1, 0), (2, 5, 3, -2), (-1, 4, 6, 1), (0, -2, 1, 2)))
         for y, h in zip((-12.0, -4.0, 4.0, 12.0), map(float, row))]
FAR = dict(origin=[5000.0, -4000.0, 3000.0], z=[1.0, 2.0, 2.0], x=[1.0, 0.0, 0.0])
ASLANT = lambda x: rot(33, (2, -1, 1))(x)

CASES = [
    middle('middle_parallel_same', 'Two parallel faces that look the same way: the plane halfway, not a face itself.',
           flat([1, 2, 3], [0, 0, 1]), flat([4, -1, 11], [0, 0, 1])),
    middle('middle_parallel_opposite', 'The two walls of a plate: the normals are opposite and the plane is halfway.',
           flat([1, 2, 3], [0, 0, -1]), flat([4, -1, 11], [0, 0, 1])),
    middle('middle_parallel_aslant', 'Parallel faces turned aslant, where the two origins are not above each other.',
           flat([1, 2, 3], unit(v([1, 2, 2]))), flat([9, -4, 7], -unit(v([1, 2, 2])))),
    angled('middle_angle_1', 'Faces at 1 degree: the line they share is far off and the middle must not wander.', 1),
    angled('middle_angle_45', 'Faces at 45 degrees.', 45),
    angled('middle_angle_90', 'Faces at a right angle.', 90),
    angled('middle_angle_179', 'Faces almost back to back: the difference of the normals is nearly 2.', 179),
    angled('middle_far_5m', 'Faces 5 m away from the origin, where rounding costs digits.', 45, far=(5000, 0, 0)),
    angled('middle_far_all', 'Faces 5 m away in all three directions at 179 degrees.', 179, far=(5000, 5000, -5000)),
    angled('middle_aslant_45', 'Faces at 45 degrees turned aslant in space.', 45, tilt=ASLANT),
    angled('middle_aslant_90', 'Faces at a right angle turned aslant and 5 m away.', 90, far=(100, 5000, 7), tilt=ASLANT),
    edges('edges_crossing', 'Two edges that cross in their middle.', [1, 1, 5, 4, 5, 5], [4, 1, 5, 1, 5, 5]),
    edges('edges_beyond_ends', 'Edges whose lines cross only beyond their ends.', [1, 1, 5, 4, 5, 5], [50, 0, 5, 60, 0, 5]),
    edges('edges_parallel', 'Two parallel edges.', [1, 1, 5, 4, 5, 5], [11, 1, 5, 14, 5, 5]),
    edges('edges_parallel_back', 'Parallel edges walked in opposite directions.', [1, 1, 5, 4, 5, 5], [14, 5, 9, 11, 1, 9]),
    edges('edges_corner', 'Two edges that end in one corner.', [0, 0, 0, 7, 1, 2], [7, 1, 2, 3, 9, -4]),
    edges('edges_aslant', 'Edges that cross aslant in space.', [1, 2, 3, 7, 5, 9], [4, 0.5, 8, 4, 6.5, 4]),
    edges('edges_far_5m', 'Edges that cross 5 m away from the origin.', [5000, -5000, 5000, 5006, -4996, 5002],
          [5003, -5000, 5000, 5003, -4996, 5002]),
    edges('edges_narrow', 'Edges at about 1 degree.', [0, 0, 0, 100, 0, 0], [0, -1, 0.5, 100, 0.75, -0.375]),
    edges('edges_tiny', 'Edges 0.1 mm long.', [2, 2, 2, 2.1, 2, 2], [2.05, 1.95, 1.97, 2.05, 2.05, 2.03]),
    edges('edges_miss_1', 'Edges that pass each other 1 mm apart: no plane holds both.', [0, 0, 0, 10, 0, 0],
          [5, -5, 1, 5, 5, 1], refused=True),
    edges('edges_miss_aslant', 'Skew edges aslant in space that miss by 1 mm.', [0, 0, 0, 6, 6, 0], [6, 0, 1, 0, 6, 1],
          refused=True),
    edges('edges_one_line', 'Two edges on one line, which many planes hold.', [0, 0, 0, 5, 0, 0], [9, 0, 0, 14, 0, 0],
          refused=True),
    touch('touch_cylinder', 'A plane touching a cylinder near a point outside.', 'cylinder', local([17, 9, 4]),
          radius=7.0),
    touch('touch_cylinder_inside', 'A point inside the cylinder, near the wall.', 'cylinder', local([-2, 3, 11]),
          radius=7.0),
    touch('touch_cylinder_far', 'A cylinder 5 m away from the origin.', 'cylinder', local([4, -11, 6], FAR),
          radius=7.0, frame=FAR),
    touch('touch_cone', 'A widening cone near a point outside.', 'cone', local([17, 9, 4]), radius=8.0, half=17.0),
    touch('touch_cone_narrow', 'A narrowing cone near a point inside.', 'cone', local([-2, 3, 5]), radius=8.0,
          half=-17.0),
    touch('touch_ball', 'A plane touching a ball.', 'ball', local([13, -5, 8]), radius=9.0),
    touch('touch_ball_pole', 'At the pole of a ball one direction of the surface stands still.', 'ball',
          local([0, 0, 15]), radius=9.0),
    touch('touch_ring_outside', 'The outer side of a ring.', 'ring', local([30, 10, 3]), major=20.0, minor=6.0),
    touch('touch_ring_hollow', 'The hollow side of a ring, where the plane cuts the ring elsewhere.', 'ring',
          local([8, -6, 1]), major=20.0, minor=6.0),
    touch('touch_ring_top', 'The top of a ring, where the normal runs along the axis.', 'ring', local([0, 20, 40]),
          major=20.0, minor=6.0),
    touch('touch_spline', 'A free surface with bumps.', 'spline', [2.0, -3.0, 9.0], points=BUMPS),
    touch('touch_spline_side', 'A free surface near a point at its side, below.', 'spline', [-7.0, 6.0, -5.0],
          points=BUMPS),
    at_angle('angle_cylinder', 'A plane along a cylinder whose normal has 35 degrees to a direction.', 'cylinder',
             [1, 0, 0.5], 35, radius=7.0),
    at_angle('angle_cylinder_negative', 'A negative angle, more than a quarter turn.', 'cylinder', [0, 3, -1], -130,
             radius=2.5),
    at_angle('angle_cone', 'The same on a widening cone: the normal leans with the wall.', 'cone', [1, 0, 0], 100,
             radius=8.0, half=17.0),
    at_angle('angle_cone_narrow', 'A narrowing cone at 250 degrees.', 'cone', [1, 1, 1], 250, radius=12.0, half=-25.0),
    touch('touch_cone_tip', 'At the tip of a cone no plane touches.', 'cone',
          local([0, 0, -8.0 / math.tan(math.radians(17.0))]), radius=8.0, half=17.0, refused=True),
    touch('touch_cylinder_axis', 'A point on the axis of a cylinder is equally near all around.', 'cylinder',
          local([0, 0, 9]), radius=7.0, refused=True),
    touch('touch_ball_centre', 'The centre of a ball is equally near all of it.', 'ball', local([0, 0, 0]), radius=9.0,
          refused=True),
]
