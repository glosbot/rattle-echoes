# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Tessellation: circles in chosen steps, as OpenSCAD's $fn, $fa and $fs."""
import math

from judge import Case
from occt import Refused, box, cut, extrude, join, moved, polygon, solids

from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepLib import BRepLib
from OCP.TopoDS import TopoDS


# OpenSCAD moves corners to a grid, so a slanted flat side of its body can be two faces: its faces are not counted
def SIZES(m):
    return {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}


def steps(r, p):
    """In how many steps a circle of radius r goes: OpenSCAD's rule, from its handbook."""
    if 'n' in p.__dict__:
        return int(p.n)
    return int(max(min(360.0 / p.fa, 2 * math.pi * r / p.fs), 5) - 1e-9) + 1


def ring(r, n, z, at=(0, 0)):
    return [(at[0] + r * math.cos(2 * math.pi * i / n), at[1] + r * math.sin(2 * math.pi * i / n), z) for i in range(n)]


def closed(faces):
    """A solid from flat faces that share their sides."""
    sewing = BRepBuilderAPI_Sewing(1e-7)
    for corners in faces:
        sewing.Add(polygon(corners))
    sewing.Perform()
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(sewing.SewedShape())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def frustum(r1, r2, n, h, z=0, at=(0, 0)):
    """A cylinder or cone whose circles are polygons with the first corner on x."""
    low = ring(r1, n, z, at)
    if r1 == r2:
        return extrude(polygon(low), h)
    if r2 == 0:
        tip = (at[0], at[1], z + h)
        return closed([low[::-1]] + [[low[i], low[(i + 1) % n], tip] for i in range(n)])
    high = ring(r2, n, z + h, at)
    return closed([low[::-1], high] + [[low[i], low[(i + 1) % n], high[(i + 1) % n], high[i]] for i in range(n)])


def area_of(n, r):
    return n / 2 * r * r * math.sin(2 * math.pi / n)


def volume_of(p, r1, r2, h):
    n = steps(max(r1, r2), p)
    return area_of(n, 1) * h * (r1 * r1 + r1 * r2 + r2 * r2) / 3


def rule(p):
    return '$fn = %d;' % p['n'] if 'n' in p else '$fn = 0; $fa = %r; $fs = %r;' % (float(p['fa']), float(p['fs']))


def cyl(name, why, given, *, counts=(), **more):
    r2 = given.get('r2', given['r'])
    at = tuple(given.get('at', (0, 0, 0)))
    return Case(name, why, given,
                occt=lambda p: moved(frustum(p.r, getattr(p, 'r2', p.r), steps(p.r, p), p.h), at),
                scad=rule(given) + ' translate(%s) cylinder(r1 = r, r2 = %s, h = h);'
                % (list(map(float, at)), 'r2' if 'r2' in given else 'r'),
                formula=lambda p: dict(counts, volume=volume_of(p, p.r, getattr(p, 'r2', p.r), p.h)),
                **more)


def tube_shape(p):
    n, m = steps(p.r, p), steps(p.inner, p)
    return cut(frustum(p.r, p.r, n, p.h), frustum(p.inner, p.inner, m, p.h + 2, -1))


def plate_shape(p):
    shape = box(p.size, (-p.size[0] / 2, -p.size[1] / 2, -p.size[2] / 2))
    for x, y, r in zip(p.x, p.y, p.radii):
        shape = cut(shape, frustum(r, r, steps(r, p), p.size[2] + 2, -p.size[2] / 2 - 1, (x, y)))
    return shape


def plate_formula(p):
    taken = sum(area_of(steps(r, p), r) for r in p.radii)
    return {'volume': (p.size[0] * p.size[1] - taken) * p.size[2]}


def plate(name, why, given):
    return Case(name, why, given, occt=plate_shape,
                scad=rule(given) + ''' difference() { cube(size, center = true);
    for (i = [0 : len(radii) - 1]) translate([x[i], y[i], -size[2]/2 - 1]) cylinder(r = radii[i], h = size[2] + 2); }''',
                formula=plate_formula)


def stepped_shape(p):
    return join(frustum(p.r, p.r, steps(p.r, p), p.h), frustum(p.top, p.top, steps(p.top, p), p.h, p.h - 0.5))


def ring_shape(p):
    n = int(p.n)
    at = []
    for i in range(n):
        u = 2 * math.pi * i / n
        at.append([])
        for j in range(n):
            v = 2 * math.pi * j / n
            d = p.major + p.minor * math.cos(v)
            at[-1].append((d * math.cos(u), d * math.sin(u), p.minor * math.sin(v)))
    return closed([[at[i][j], at[(i + 1) % n][j], at[(i + 1) % n][(j + 1) % n], at[i][(j + 1) % n]]
                   for i in range(n) for j in range(n)])


def two_corners(p):
    """A circle in two steps is a face without area."""
    shape = extrude(polygon(ring(p.r, int(p.n), 0)), p.h)
    if not solids(shape):
        raise Refused('a polygon of %d corners makes no solid' % p.n)
    return shape


CASES = [
    cyl('cylinder_fn16', 'A cylinder in sixteen steps.', dict(r=10, h=20, n=16)),
    cyl('cylinder_fn3', 'A circle in three steps is a triangle.', dict(r=10, h=5, n=3)),
    cyl('cylinder_angle_decides', 'Of $fa and $fs the angle gives fewer steps: 30.', dict(r=10, h=8, fa=12, fs=2)),
    cyl('cylinder_length_decides', 'Here the length gives fewer steps: 13.', dict(r=3, h=8, fa=6, fs=1.5)),
    cyl('five_at_least', 'A small circle has five steps with $fa and $fs, not two.', dict(r=0.5, h=2, fa=12, fs=2)),
    cyl('frustum_fn4', 'A cut cone in four steps: every corner lies on the grid of OpenSCAD.',
        dict(r=10, r2=4, h=12, n=4)),
    cyl('frustum_fn12', 'A cut cone: both circles in the same steps.', dict(r=10, r2=4, h=12, n=12),
        scad_is=SIZES, counts={'faces': 14, 'edges': 36}),
    cyl('cone_tip_fn9', 'A cone with a tip in nine steps.', dict(r=8, r2=0, h=10, n=9)),
    cyl('far_away', 'A cylinder 37 m from the origin.', dict(r=6, h=4, n=18, at=[10000, -20000, 30000])),
    cyl('tiny', 'A pin of 0.03 mm in four steps.', dict(r=0.015625, h=0.03125, n=4)),
    Case('tube_fn24', 'A tube: both walls in 24 steps.', dict(r=10, inner=7, h=15, n=24), occt=tube_shape,
         scad='$fn = n; difference() { cylinder(r = r, h = h); translate([0, 0, -1]) cylinder(r = inner, h = h + 2); }',
         formula=lambda p: {'volume': (area_of(int(p.n), p.r) - area_of(int(p.n), p.inner)) * p.h}),
    plate('plate_bores_fragments', 'Three bores of different radii get 16, 7 and 13 steps.',
          dict(size=[40, 30, 6], x=[3, -12, 13], y=[2, 8, -6], radii=[5, 2, 4], fa=12, fs=2)),
    plate('tiny_on_huge', 'Two bores below 1 mm in a plate of 300 mm.',
          dict(size=[300, 200, 20], x=[0, 120], y=[0, 30], radii=[0.2, 0.3], n=8)),
    Case('stepped_shaft', 'Two joined cylinders, each with the steps of its own radius.',
         dict(r=8, top=3, h=10, fa=12, fs=2), occt=stepped_shape,
         scad='$fn = 0; $fa = fa; $fs = fs; union() { cylinder(r = r, h = h); translate([0, 0, h - 0.5]) cylinder(r = top, h = h); }'),
    Case('ring_fn12', 'A ring: twelve steps around the axis and around the tube.', dict(major=10, minor=3, n=12),
         occt=ring_shape, scad='$fn = n; rotate_extrude() translate([major, 0]) circle(r = minor);',
         formula=lambda p: {'volume': area_of(12, 1) * 2 * p.major * area_of(12, p.minor), 'faces': 144, 'edges': 288},
         scad_is=SIZES),
    Case('two_steps', 'A circle in two steps has no inside.', dict(r=5, h=3, n=2), occt=two_corners, refused=True),
]
