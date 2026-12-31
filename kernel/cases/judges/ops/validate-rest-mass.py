# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Mass: volume, centre and moments of inertia of solids, about the centre of mass for a density of 1."""
from math import cos, pi, radians, sin, sqrt

import numpy as np

from judge import Case
import occt as o


def rotation(axis, angle):
    k = np.array(axis, float)
    k /= np.linalg.norm(k)
    x, y, z = k
    cross = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    a = radians(angle)
    return np.eye(3) + sin(a) * cross + (1 - cos(a)) * cross @ cross


def six(m):
    return [m[0, 0], m[1, 1], m[2, 2], m[0, 1], m[1, 2], m[2, 0]]


def turned(local, p):
    """A tensor in the frame of the body, turned as the body is."""
    r = rotation(p.axis, p.angle)
    return r @ local @ r.T


def answer(volume, centre, local, p):
    r = rotation(p.axis, p.angle)
    return {'volume': volume, 'centre': list(r @ np.array(centre, float) + np.array(p.at, float)),
            'inertia': six(turned(local, p))}


def place(shape, p):
    return o.moved(o.turned(shape, p.angle, p.axis), p.at)


SCAD = 'translate(at) rotate(a=angle, v=axis) '


def box_tensor(a, b, c):
    v = a * b * c
    return v / 12 * np.diag([b * b + c * c, c * c + a * a, a * a + b * b])


def cylinder_tensor(r, h):
    v = pi * r * r * h
    side = v * (3 * r * r + h * h) / 12
    return np.diag([side, side, v * r * r / 2])


def box(p):
    a, b, c = p.size
    return answer(a * b * c, [a / 2, b / 2, c / 2], box_tensor(a, b, c), p)


def cylinder(p):
    return answer(pi * p.r ** 2 * p.h, [0, 0, p.h / 2], cylinder_tensor(p.r, p.h), p)


def cone(p):
    """A frustum from radius r at z = 0 to s at z = h, by integration over its height."""
    nodes, weights = np.polynomial.legendre.leggauss(12)
    z = (nodes + 1) / 2 * p.h
    w = weights / 2 * p.h
    rad = p.r + (p.s - p.r) * z / p.h
    area = pi * rad ** 2
    v = (w * area).sum()
    c = (w * area * z).sum() / v
    axial = (w * area * rad ** 2 / 2).sum()
    side = (w * area * (rad ** 2 / 4 + (z - c) ** 2)).sum()
    return answer(v, [0, 0, c], np.diag([side, side, axial]), p)


def ball(p):
    v = 4 * pi * p.r ** 3 / 3
    return answer(v, [0, 0, 0], np.eye(3) * (2 * v * p.r ** 2 / 5), p)


def ring(p):
    v = 2 * pi ** 2 * p.major * p.minor ** 2
    axial = v * (p.major ** 2 + 3 * p.minor ** 2 / 4)
    side = v * (p.major ** 2 / 2 + 5 * p.minor ** 2 / 8)
    return answer(v, [0, 0, 0], np.diag([side, side, axial]), p)


def tube(p):
    outer, inner = cylinder_tensor(p.r, p.h), cylinder_tensor(p.s, p.h)
    return answer(pi * (p.r ** 2 - p.s ** 2) * p.h, [0, 0, p.h / 2], outer - inner, p)


def tetrahedron(p):
    """By the covariance of the four corners."""
    pts = np.array(p.corners, float)
    v = abs(np.linalg.det(pts[1:] - pts[0])) / 6
    c = pts.mean(axis=0)
    rel = pts - c
    cov = v / 20 * rel.T @ rel                 # integral of r r^T about the centre
    local = np.eye(3) * np.trace(cov) - cov
    return answer(v, c, local, p)


def drilled(p):
    """A plate with a round hole along z, whose axis is at (x, y)."""
    a, b, c = p.size
    x, y = p.hole
    plate, hole = a * b * c, pi * p.r ** 2 * c
    v = plate - hole
    centre = np.array([(plate * a / 2 - hole * x) / v, (plate * b / 2 - hole * y) / v, c / 2])

    def shifted(tensor, mass, at):
        d = np.array(at) - centre
        return tensor + mass * (d @ d * np.eye(3) - np.outer(d, d))

    local = shifted(box_tensor(a, b, c), plate, [a / 2, b / 2, c / 2])
    local -= shifted(cylinder_tensor(p.r, c), hole, [x, y, c / 2])
    return answer(v, centre, local, p)


def hollow(p):
    """A box with a box-shaped room in it that touches no side."""
    a, b, c = p.size
    d, e, f = p.room
    g = np.array(p.shift, float)
    v = a * b * c - d * e * f
    centre = np.array([a / 2, b / 2, c / 2])
    mid = centre + g
    com = (a * b * c * centre - d * e * f * mid) / v

    def moved(tensor, mass, at):
        s = at - com
        return tensor + mass * (s @ s * np.eye(3) - np.outer(s, s))

    local = moved(box_tensor(a, b, c), a * b * c, centre) - moved(box_tensor(d, e, f), d * e * f, mid)
    return answer(v, com, local, p)


def tet_shape(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.TopoDS import TopoDS
    pts = [tuple(c) for c in p.corners]
    sew = BRepBuilderAPI_Sewing(1e-7)
    for f in ((0, 2, 1), (0, 1, 3), (1, 2, 3), (0, 3, 2)):
        sew.Add(o.polygon([pts[i] for i in f]))
    sew.Perform()
    return o.done(BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(sew.SewedShape())), 'tetrahedron')


def case(name, why, given, shape, formula, scad, **more):
    given = dict(given, axis=given.get('axis', [0, 0, 1]), angle=given.get('angle', 0), at=given.get('at', [0, 0, 0]))
    return Case(name, why, given, occt=lambda p: place(shape(p), p), scad=SCAD + scad, formula=formula, **more)


TILT = dict(axis=[1, 2, -0.5], angle=40)
# 60 degrees about (1, 1, 1) is a matrix of thirds: a box of sides in threes keeps whole corners, so OpenSCAD's faces
# stay flat.
THIRDS = dict(axis=[1, 1, 1], angle=60)
BOX = lambda p: o.box(p.size)
CYL = lambda p: o.cylinder(p.r, p.h)

CASES = [
    case('box', 'A box with three different sides; the products of inertia are 0.', dict(size=[2, 3, 4]),
         BOX, box, 'cube(size);'),
    case('box_tilted', 'The same box turned about a slanted axis: all six entries of the tensor count.',
         dict(size=[3, 6, 9], at=[10, -5, 2], **THIRDS), BOX, box, 'cube(size);'),
    case('box_far', 'A box a long way from the origin, where the moments about the origin are huge and about the centre '
         'small.', dict(size=[3, 6, 9], at=[10000, -20000, 5000], **THIRDS), BOX, box, 'cube(size);'),
    case('box_small', 'A box of less than a millimetre.', dict(size=[0.375, 0.1875, 0.75], **THIRDS), BOX, box,
         'cube(size);'),
    case('plate_thin', 'A plate 96 by 60 and 0.09 thick: the moments differ by a factor of 1000.',
         dict(size=[96, 60, 0.09375], **THIRDS), BOX, box, 'cube(size);'),
    case('cube_tilted', 'Three equal main moments: the tensor is a multiple of the unit matrix in any direction.',
         dict(size=[6, 6, 6], at=[1, 2, 3], **THIRDS), BOX, box, 'cube(size);'),
    case('square_bar', 'Two equal main moments.', dict(size=[3, 3, 12], **THIRDS), BOX, box, 'cube(size);'),
    case('cylinder_tilted', 'A tilted cylinder: two equal main moments, round faces.',
         dict(r=5, h=12, at=[3, 4, 5], **TILT), CYL, cylinder, 'cylinder(r=r, h=h);'),
    case('cylinder_small', 'A pin of radius 0.4: the facets alone are far too small.', dict(r=0.4, h=2),
         CYL, cylinder, 'cylinder(r=r, h=h);'),
    case('cone_frustum', 'A frustum of a cone, tilted.', dict(r=6, s=2, h=9, at=[1, 2, 3], **TILT),
         lambda p: o.cone(p.r, p.s, p.h), cone, 'cylinder(r1=r, r2=s, h=h);'),
    case('cone_tip', 'A cone to a point.', dict(r=4, s=0, h=10, **TILT),
         lambda p: o.cone(p.r, p.s, p.h), cone, 'cylinder(r1=r, r2=s, h=h);'),
    case('ball', 'A ball: the same moment about every axis.', dict(r=6, at=[-30, 7, 11]),
         lambda p: o.sphere(p.r), ball, 'sphere(r=r);', fn=(96, 192, 384)),
    case('ring_tilted', 'A tilted torus.', dict(major=9, minor=2.5, at=[5, 5, 5], **TILT),
         lambda p: o.torus(p.major, p.minor), ring,
         'rotate_extrude() translate([major, 0]) circle(r=minor);', fn=(96, 192, 384)),
    case('tube_tilted', 'A thick tube: two cylinders, the inner one looking inwards.',
         dict(r=8, s=6, h=20, at=[0, 0, 40], **TILT),
         lambda p: o.cut(o.cylinder(p.r, p.h), o.cylinder(p.s, p.h)), tube,
         'difference() { cylinder(r=r, h=h); translate([0, 0, -1]) cylinder(r=s, h=h + 2); }'),
    case('tetrahedron', 'A tetrahedron with four unequal sides.',
         dict(corners=[[0, 0, 0], [8, 1, 0], [2, 6, 1], [3, 2, 7]], at=[4, -4, 1], **TILT), tet_shape, tetrahedron,
         'polyhedron(corners, [[0, 1, 2], [0, 3, 1], [1, 3, 2], [0, 2, 3]]);'),
    case('drilled', 'A plate with a hole off the middle: the centre moves, the products are not 0.',
         dict(size=[20, 12, 4], hole=[6, 4], r=3, **TILT),
         lambda p: o.cut(o.box(p.size), o.cylinder(p.r, p.size[2], (p.hole[0], p.hole[1], 0))), drilled,
         'difference() { cube(size); translate([hole[0], hole[1], -1]) cylinder(r=r, h=size[2] + 2); }'),
    case('cavity', 'A box with a closed room inside it, not in the middle.',
         dict(size=[20, 14, 10], room=[6, 4, 3], shift=[3, 2, 1], **TILT),
         lambda p: o.cut(o.box(p.size), o.box(p.room, [p.size[i] / 2 + p.shift[i] - p.room[i] / 2
                                                       for i in range(3)])), hollow,
         'difference() { cube(size); translate(size / 2 + shift - room / 2) cube(room); }'),
]
