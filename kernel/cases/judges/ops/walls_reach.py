# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extend to a face: free edges of a sheet go on until they reach a given surface and end exactly in it.

`kind`, `faces` and `edges` as in shell_extend.py; kind='prism' is the flat top of a prism with the outline `outline`
and the height h. `to` is the surface: a plane through `at` with `normal` pointing onwards, beyond it; a cylinder
through `at` along `axis`; a ball around `at`; the last two with `radius`. With straight=0 a face goes on on its own
surface, every place of the edge walking square to the edge until it meets `to`, and the edges beside it go on in their
own shape. With straight=1 a flat strip tangent to the face is added.
"""
from math import acos, asin, pi, sqrt

import numpy as np

from judge import Case
from occt import Refused, common, cut, cylinder, extrude, join, line, polygon, revolve, sphere, spot
from ops.shell import SIZE, bow
from ops.shell_offset import BESIDE, WAVE, arc
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.BRepPrimAPI import BRepPrimAPI_MakeHalfSpace
from OCP.IntCurvesFace import IntCurvesFace_ShapeIntersector
from OCP.gp import gp_Dir, gp_Lin, gp_Pln


def beyond(p):
    """Everything on the far side of the plane."""
    plane = BRepBuilderAPI_MakeFace(gp_Pln(spot(p.at), gp_Dir(*map(float, p.normal))), -1e3, 1e3, -1e3, 1e3).Face()
    inside = spot([a + n for a, n in zip(p.at, p.normal)])
    return BRepPrimAPI_MakeHalfSpace(plane, inside).Solid()


# The same in OpenSCAD, for a plane whose normal has no part along y.
BEYOND = ('module beyond() translate(at) rotate([0, atan2(normal[0], normal[2]), 0]) '
          'translate([-200, -200, 0]) cube(400);\n')


def reached(p, sheet):
    """A sheet that goes on far enough, ended in the target."""
    if p.to == 'plane':
        return cut(sheet, beyond(p))
    if p.to == 'ball':
        return common(sheet, sphere(p.radius, p.at))
    post = cylinder(p.radius, 100, (p.at[0], p.at[1], p.at[2] - 50), p.axis)
    # The face begins outside the post, or inside it.
    return common(sheet, post) if p.inside else cut(sheet, post)


def top(far, points=None):
    """The top of the box, or of a prism, longer in x."""
    if points:
        (_, _), (a, b), (_, d), (_, _) = points
        return [[0, 0], [far, b * far / a], [far, d], [0, d]]
    x, y = SIZE[0] / 2, SIZE[1] / 2
    return [[-x, -y], [far, -y], [far, y], [-x, y]]


def flat(far):
    return lambda p: reached(p, polygon([[x, y, SIZE[2]] for x, y in top(far)]))


def prism(p):
    return reached(p, polygon([[x, y, p.h] for x, y in top(60, p.outline)]))


def pipe(p):
    """A quarter of a pipe that goes on over its end on top, around the axis or straight on."""
    parts = [arc(p.r, [0, 0, 0], 0, 90 if p.straight else 180)]
    if p.straight:
        parts.append(line([0, p.r], [-3 * p.r, p.r]))
    sheets = [extrude(part, p.h) for part in parts]
    return reached(p, join(*sheets) if len(sheets) > 1 else sheets[0])


def post(p):
    return reached(p, extrude(arc(p.r, [0, 0, 0], 0, 360), p.h * 2))


def ball(p):
    return reached(p, revolve(arc(p.r, [0, 0, 0], -90, 60, (0, -1, 0))))


def funnel(p):
    far = 3 * p.h
    return reached(p, revolve(line([p.r, 0, 0], [p.r + (p.top - p.r) * far / p.h, 0, far])))


def wave(p):
    return reached(p, extrude(bow(p.bow), 3 * p.h))


def missed(p):
    """The ways of 31 places of the edge of the box, square to it and on in the face."""
    if p.to == 'plane':
        target = BRepBuilderAPI_MakeFace(gp_Pln(spot(p.at), gp_Dir(*map(float, p.normal)))).Face()
    else:
        target = sphere(p.radius, p.at)
    search = IntCurvesFace_ShapeIntersector()
    search.Load(target, 1e-9)
    half = SIZE[1] / 2
    lost = 0
    for y in np.linspace(-half, half, 31):
        search.Perform(gp_Lin(spot([SIZE[0] / 2, y, SIZE[2]]), gp_Dir(1, 0, 0)), 0.0, 1e4)
        lost += search.NbPnt() == 0
    if lost:
        raise Refused('%d of 31 places of the edge never reach the target' % lost)
    return flat(100)(p)


def wave_area(p):
    """Height up to the plane along the curve, by Gauss."""
    at, weight = np.polynomial.legendre.leggauss(60)
    t, w = (at + 1) / 2, weight / 2
    b = np.array(p.bow, float)
    place = np.array([(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t ** 2, t ** 3]).T @ b
    way = np.array([(1 - t) ** 2, 2 * (1 - t) * t, t ** 2]).T @ (3 * np.diff(b, axis=0))
    high = p.at[2] - p.normal[0] / p.normal[2] * (place[:, 0] - p.at[0])
    return float((w * high * np.linalg.norm(way, axis=1)).sum())


def cone_area(p):
    """The side of the cone up to the plane, summed over the turn."""
    k = (p.top - p.r) / p.h
    tilt = p.normal[0] / p.normal[2]
    c = np.cos(np.arange(720) * 2 * pi / 720)
    high = (p.at[2] - tilt * p.r * c) / (1 + tilt * k * c)
    return float(sqrt(1 + k * k) * (p.r * high + k * high ** 2 / 2).mean() * 2 * pi)


def pipe_area(p):
    """The angle up to the plane x = -4 - z / 2, summed over the height."""
    over = lambda u: u * acos(u) - sqrt(1 - u * u)
    return 2 * p.r ** 2 * (over(-4 / p.r) - over(-(4 + p.h / 2) / p.r))


# A plate on a sheet: as many mm3 as the sheet has mm2 times its thickness. For flat sheets 1 mm, else 0.1 mm.
AREA = dict(scad_is=lambda m: {'area': m.volume})
THIN = dict(scad_is=lambda m: {'area': m.volume / 0.1})

BOX = dict(kind='box', size=SIZE, faces=[[0, 0, 20]], edges=[[20, 0, 20]], straight=0)
PIPE = dict(kind='quarter', r=16, h=20, faces=[[11, 12, 10]], edges=[[0, 16, 10]], to='plane', at=[-4, 0, 0],
            normal=[-2, 0, -1])
RING = 'linear_extrude(h) intersection() { difference() { circle(r + 0.05); circle(r - 0.05); } %s }'
WALL = ('translate([0, r + 0.05, 0]) rotate([90, 0, 0]) linear_extrude(0.1) '
        'polygon([[0, 0], [0, h], [-4 - h / 2, h], [-4, 0]]);')


def one(name, why, occt, scad, area, given, faces=1, edges=4, **more):
    counts = dict(faces=faces, **({'edges': edges} if edges else {}))
    return Case(name, why, given, occt=occt, scad=scad, formula=lambda p: {'area': area(p), **counts}, **more)


CASES = [
    one('box_plane', 'A rectangle up to a plane that is slanted to it: a trapezoid.', flat(60),
        'f = function (y) at[0] - normal[1] / normal[0] * (y - at[1]); x = size[0] / 2; y = size[1] / 2; '
        'linear_extrude(1) polygon([[-x, -y], [f(-y), -y], [f(y), y], [-x, y]]);',
        lambda p: 30 * (20 + 32), dict(**BOX, to='plane', at=[32, 0, 20], normal=[2, 1, 2]), **AREA),
    one('prism_plane', 'An edge beside the one that grows is slanted and goes on as the same line.', prism,
        'x = at[0]; linear_extrude(1) polygon([[0, 0], [x, x / 4], [x, 30], [0, 30]]);',
        lambda p: 30 * 30 - 30 * 30 / 8,
        dict(kind='prism', outline=[[0, 0], [20, 5], [20, 30], [0, 30]], h=10, faces=[[8, 15, 10]],
             edges=[[20, 15, 10]], straight=0, to='plane', at=[30, 0, 10], normal=[1, 0, 0]), **AREA),
    one('box_post_outer', 'Up to a cylinder seen from outside: the new border bends into the face.', flat(40),
        'x = size[0] / 2; y = size[1] / 2; linear_extrude(1) difference() { translate([-x, -y]) '
        'square([at[0] + x, size[1]]); translate([at[0], at[1]]) circle(radius); }',
        lambda p: 60 * 30 - (15 * sqrt(18 ** 2 - 15 ** 2) + 18 ** 2 * asin(15 / 18)),
        dict(**BOX, to='cylinder', at=[40, 0, 20], axis=[0, 0, 1], radius=18, inside=0), **AREA),
    one('box_post_hollow', 'Up to a cylinder seen from inside: the new border bends out.', flat(60),
        'x = size[0] / 2; y = size[1] / 2; linear_extrude(1) intersection() { translate([-x, -y]) '
        'square([at[0] + radius + x, size[1]]); translate([at[0], at[1]]) circle(radius); }',
        lambda p: 600 + 15 * sqrt(900 - 225) + 900 * asin(0.5),
        dict(**BOX, to='cylinder', at=[0, 0, 20], axis=[0, 0, 1], radius=30, inside=1), **AREA),
    one('box_ball', 'Up to a ball whose middle lies under the face: the border is a circle smaller than the ball.',
        flat(60),
        'x = size[0] / 2; y = size[1] / 2; linear_extrude(1) intersection() { translate([-x, -y]) '
        'square([80, size[1]]); circle(sqrt(radius * radius - (size[2] - at[2]) * (size[2] - at[2]))); }',
        lambda p: 600 + 15 * sqrt(880 - 225) + 880 * asin(15 / sqrt(880)),
        dict(**BOX, to='ball', at=[0, 0, 8], radius=32), **AREA),
    one('pipe_plane', 'A quarter pipe goes on around its axis up to a slanted plane: the new border is an ellipse.',
        pipe, BEYOND + 'difference() { ' + RING % 'translate([-50, 0]) square([100, 50]);' + ' beyond(); }',
        pipe_area, dict(**PIPE, straight=0), fn=(96, 192, 384), **THIN),
    one('pipe_straight_plane', 'The same pipe goes straight on up to the plane.', pipe,
        RING % 'square(99);' + '\n' + WALL, lambda p: 8 * pi * 20 + 180, dict(**PIPE, straight=1),
        faces=2, edges=0, **THIN),
    one('post_plane', 'The side of a cylinder grows at its upper rim up to a slanted plane: an ellipse.', post,
        BEYOND + 'difference() { linear_extrude(2 * h) difference() { circle(r + 0.05); circle(r - 0.05); } '
        'beyond(); }',
        lambda p: 2 * pi * p.r * p.at[2],
        dict(kind='cylinder', r=10, h=20, faces=[[10, 0, 10]], edges=[[10, 0, 20]], straight=0, to='plane',
             at=[0, 0, 26], normal=[0.3, 0, 1]), edges=2, **THIN),
    # Around the axis the plate of a ball has T * T / 12 * 2 pi mm2 too much (Pappus), which is taken off.
    one('ball_plane', 'Half a ball grows over its rim up to a plane parallel to it.', ball,
        'rotate_extrude() intersection() { difference() { circle(r + 0.25); circle(r - 0.25); } '
        'translate([0, -2 * r]) square([2 * r, 2 * r + at[2]]); }',
        lambda p: 2 * pi * p.r * (p.r + p.at[2]),
        dict(kind='bowl', r=12, faces=[[0, 0, -12]], edges=[[12, 0, 0]], straight=0, to='plane', at=[0, 0, 4],
             normal=[0, 0, 1]), edges=1, fn=(96, 192, 384),
        scad_is=lambda m: {'area': m.volume / 0.5 - 2 * pi * 0.5 ** 2 / 12}),
    # The cone leans the same way everywhere, so its area is 5 / 3 of that of its shadow on the floor (3 : 4 : 5).
    one('cone_plane', 'The side of a cone grows at its wide end up to a slanted plane.', funnel,
        BEYOND + 'linear_extrude(1) difference() { projection() difference() { rotate_extrude() '
        'polygon([[0, 0], [r, 0], [r + 3 * (top - r), 3 * h], [0, 3 * h]]); beyond(); } circle(r); }',
        cone_area, dict(kind='cone', r=6, top=12, h=8, faces=[[9, 0, 4]], edges=[[12, 0, 8]], straight=0, to='plane',
                        at=[0, 0, 14], normal=[0.2, 0, 1]), edges=2,
        scad_is=lambda m: {'area': m.volume * 5 / 3}),
    one('wave_plane', 'A free face grows upwards up to a slanted plane.', wave,
        BEYOND + BESIDE + 'difference() { linear_extrude(3 * h) '
        'polygon(concat([for (i = [0 : $fn]) at(i / $fn, 0.05)], '
        '[for (i = [$fn : -1 : 0]) at(i / $fn, -0.05)])); beyond(); }',
        wave_area, dict(kind='wave', bow=WAVE, h=20, faces=[[19.25, 25, 10]], edges=[[19.25, 25, 20]], straight=0,
                        to='plane', at=[20, 0, 28], normal=[0.2, 0, 1]), **THIN),
    Case('never', 'A plane beside the face and parallel to it: no place of the edge ever reaches it.',
         dict(**BOX, to='plane', at=[0, 0, 30], normal=[0, 0, 1]), occt=missed, refused=True),
    Case('ball_beside', 'A ball beside the way: only a part of the edge meets it.',
         dict(**BOX, to='ball', at=[30, 20, 20], radius=12), occt=missed, refused=True),
]
