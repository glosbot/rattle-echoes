# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A body stretched, sheared, mirrored or resized: `multmatrix()` and `resize()` of OpenSCAD."""
import itertools
import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import occt
from judge import Case
from OCP.BRepBuilderAPI import (BRepBuilderAPI_GTransform, BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace,
                                BRepBuilderAPI_MakeWire)
from OCP.ShapeUpgrade import ShapeUpgrade_ShapeDivideClosed
from OCP.TopAbs import TopAbs_EDGE
from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_GTrsf, gp_Pnt

MATRIX = 'multmatrix(matrix) '


def put(shape, matrix):
    """The shape through a matrix of three rows of four numbers, as `multmatrix` takes it."""
    change = gp_GTrsf()
    for row in range(3):
        for column in range(4):
            change.SetValue(row + 1, column + 1, float(matrix[row][column]))
    return BRepBuilderAPI_GTransform(shape, change, True).Shape()


def divided(shape):
    """Curved faces in 64 pieces: OpenCascade measures a stretched spline face only to about 0.002 %, and each
    split brings it nearer to the integral (a ring stretched to an oval: 2113.089 whole, 2113.05125 in pieces, which
    is the integral by hand and what OpenSCAD extrapolates)."""
    maker = ShapeUpgrade_ShapeDivideClosed(shape)
    maker.SetNbSplitPoints(7)
    maker.Perform()
    return maker.Result()


def ellipse_prism(centre, major, minor, up):
    """An exact cylinder with an elliptical cross section: the ellipse at `centre`, pushed along `up`."""
    round = gp_Elips(gp_Ax2(gp_Pnt(*centre), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), major, minor)
    wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(round).Edge()).Wire()
    return occt.extrude(BRepBuilderAPI_MakeFace(wire, True).Face(), up)


def det(m):
    a = [row[:3] for row in m]
    return abs(a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
               + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))


def diagonal(x, y, z):
    return [[x, 0, 0, 0], [0, y, 0, 0], [0, 0, z, 0]]


def resize_factors(extent, size, auto):
    """OpenSCAD's rule, found by trials: an automatic direction takes the factor of the largest wanted size."""
    factors = [size[i] / extent[i] if size[i] > 0 else 1.0 for i in range(3)]
    wanted = [i for i in range(3) if size[i] > 0]
    if wanted:
        largest = max(wanted, key=lambda i: (size[i], -i))
        factors = [factors[largest] if size[i] == 0 and auto[i] else factors[i] for i in range(3)]
    return factors


# One builder of each body: by OpenCascade, the text for OpenSCAD and the volume
BOX = dict(size=[10, 20, 30], at=[2, 3, 4])
BODIES = {
    'box': (lambda p: occt.box(p.size, p.at), 'translate(at) cube(size);', lambda p: math.prod(p.size)),
    'cylinder': (lambda p: occt.cylinder(p.r, p.h, p.at), 'translate(at) cylinder(r=r, h=h);',
                 lambda p: math.pi * p.r ** 2 * p.h),
    'ball': (lambda p: occt.sphere(p.r, p.at), 'translate(at) sphere(r);', lambda p: 4 / 3 * math.pi * p.r ** 3),
    'ring': (lambda p: occt.torus(p.ring, p.tube, p.at), 'translate(at) rotate_extrude() translate([ring, 0]) circle(tube);',
             lambda p: 2 * math.pi ** 2 * p.ring * p.tube ** 2),
    'cone': (lambda p: occt.cone(p.r1, p.r2, p.h, p.at), 'translate(at) cylinder(r1=r1, r2=r2, h=h);',
             lambda p: math.pi * p.h / 3 * (p.r1 ** 2 + p.r1 * p.r2 + p.r2 ** 2)),
    'drilled': (lambda p: occt.cut(occt.box(p.size), occt.cylinder(p.r, p.size[2] + 2, [p.size[0] / 2, p.size[1] / 2, -1])),
                'difference() { cube(size); translate([size[0]/2, size[1]/2, -1]) cylinder(r=r, h=size[2]+2); }',
                lambda p: math.prod(p.size) - math.pi * p.r ** 2 * p.size[2]),
}


def stretched(name, why, kind, matrix, exact=None, faces=None, **given):
    """`exact` builds the same body by OpenCascade with surfaces of its own. With `faces` (faces and edges, counted
    by hand) the stretched spline faces are divided, and OpenCascade's own count does not judge."""
    build, scad, volume = BODIES[kind]
    given = dict(given, matrix=matrix)

    def known(p):
        found = {'volume': det(p.matrix) * volume(p)}
        if faces:
            found.update(faces=faces[0], edges=faces[1])
        return found

    plain = exact or (lambda p: put(build(p), p.matrix))
    shape = (lambda p: divided(plain(p))) if faces else plain
    more = {'pieces': 'OpenCascade has to divide a stretched spline face to measure it'} if faces else {}
    return Case(name, why, given, occt=shape, scad=MATRIX + scad, formula=known, **more)


def resized(name, why, kind, wanted, auto, extent, exact=None, faces=None, **given):
    """`extent` is the length of the body along x, y and z, worked out by hand."""
    build, scad, volume = BODIES[kind]
    given = dict(given, wanted=wanted, auto=[int(a) for a in auto])

    def shape(p):
        f = resize_factors(extent, p.wanted, p.auto)
        return put(build(p), diagonal(*f))

    more = {'pieces': 'OpenCascade has to divide an elliptic face to measure it'} if faces else {}
    plain = exact or shape
    occt_shape = (lambda p: divided(plain(p))) if faces else plain

    def known(p):
        found = {'volume': math.prod(resize_factors(extent, p.wanted, p.auto)) * volume(p)}
        if faces:
            found.update(faces=faces[0], edges=faces[1])
        return found

    return Case(name, why, given, occt=occt_shape, **more, scad='resize(wanted, auto=[auto[0]==1, auto[1]==1, auto[2]==1]) ' + scad,
                formula=known)


def rounded():
    """A box with all edges rounded, stretched: OpenSCAD has the hull of eight balls."""
    def shape(p):
        box = occt.box(p.size)
        return put(occt.fillet(box, p.r, occt.parts(box, TopAbs_EDGE)), p.matrix)

    scad = MATRIX + '''hull() for (x = [r, size[0]-r], y = [r, size[1]-r], z = [r, size[2]-r])
        translate([x, y, z]) sphere(r);'''
    return Case('rounded_box', 'A box with rounded edges and corners, stretched unevenly.',
                dict(size=[20, 14, 10], r=3, matrix=diagonal(1.5, 1, 2)), occt=shape, scad=scad, fn=(32, 64, 128))


CASES = [
    stretched('box_sheared', 'A sheared box is a slanted block with flat faces.', 'box',
              [[1, 0.5, 0, 3], [0, 1, 0, 0], [0, 0, 2, -1]], **BOX),
    stretched('box_mirrored', 'A mirror that stretches: the faces stay outward.', 'box',
              [[-2, 0, 0, 5], [0, 1, 0, 0], [0, 0, 0.5, 0]], **BOX),
    stretched('box_general', 'All nine numbers of the matrix.', 'box',
              [[1.25, 0.25, -0.25, 0], [0, 1, 0.5, 0], [-0.25, 0.25, 1, 0]], **BOX),
    stretched('cylinder_elliptic', 'A cylinder stretched across its axis gets an elliptical cross section.',
              'cylinder', diagonal(2, 1, 1),
              exact=lambda p: ellipse_prism((2, 0, 0), 10, 5, (0, 0, 12)), faces=(3, 2), r=5, h=12, at=[1, 0, 0]),
    stretched('cylinder_long', 'Stretched along its axis only, a cylinder stays one.', 'cylinder', diagonal(1, 1, 3),
              r=5, h=12, at=[0, 0, 0]),
    stretched('cylinder_sheared', 'A sheared cylinder leans, and its cross section stays a circle.', 'cylinder',
              [[1, 0, 0.5, 0], [0, 1, 0, 0], [0, 0, 1, 0]],
              exact=lambda p: occt.extrude(occt.disc(5), (6, 0, 12)), faces=(3, 2), r=5, h=12, at=[0, 0, 0]),
    stretched('ball_ellipsoid', 'A ball stretched along three axes is an ellipsoid.', 'ball', diagonal(1.5, 1, 0.6),
              r=10, at=[0, 0, 0]),
    stretched('ball_mirrored', 'A ball mirrored and sheared.', 'ball',
              [[1, 0, 0.4, 0], [0, -1.3, 0, 2], [0, 0, 1, 0]], r=6, at=[3, 1, 0]),
    stretched('ball_grown', 'A ball made three times as large needs finer facets.', 'ball', diagonal(3, 3, 3), r=8,
              at=[1, 2, 3]),
    stretched('ring_stretched', 'A ring stretched to an oval.', 'ring', diagonal(2, 1, 1), faces=(1, 0), ring=10, tube=3, at=[0, 0, 0]),
    stretched('cone_sheared', 'A cut cone, sheared and stretched.', 'cone',
              [[1.25, 0, 0, 0], [0, 1, 0, 0], [0.25, 0, 1.5, 0]], faces=(3, 2), r1=8, r2=3, h=10, at=[0, 0, 0]),
    stretched('cone_mirrored', 'A cone turned upside down and made taller stays a cone.', 'cone', diagonal(2, 2, -1.5),
              exact=lambda p: occt.cone(12, 4, 13.5, (2, 2, -1.5), (0, 0, -1)), r1=6, r2=2, h=9, at=[1, 1, 1]),
    stretched('drilled_sheared', 'A block with a hole, sheared: the hole leans.', 'drilled',
              [[1, 0, 0.3, 0], [0.2, 1, 0, 0], [0, 0, 1, 0]], size=[30, 20, 12], r=5),
    stretched('thin_plate_wide', 'A thin plate made a hundred times as wide.', 'box', diagonal(100, 100, 1),
              size=[10, 8, 0.05], at=[0, 0, 0]),
    rounded(),
    resized('resize_box', 'resize about the origin: the body moves, and `auto` follows the largest size.', 'box',
            [20, 0, 60], [1, 1, 1], [10, 20, 30], **BOX),
    resized('resize_auto_one', 'The automatic direction takes the factor of the largest wanted size.', 'box',
            [15, 0, 40], [0, 1, 0], [10, 20, 30], **BOX),
    resized('resize_cylinder', 'A cylinder brought to 30 by 10, its height as it was.', 'cylinder', [30, 10, 0],
            [0, 0, 0], [10, 10, 12], exact=lambda p: ellipse_prism((21, 0, 0), 15, 5, (0, 0, 12)), faces=(3, 2), r=5, h=12, at=[7, 0, 0]),
    resized('resize_ball', 'A ball brought to three sizes.', 'ball', [30, 20, 10], [0, 0, 0], [16, 16, 16], r=8,
            at=[0, 0, 0]),
]
