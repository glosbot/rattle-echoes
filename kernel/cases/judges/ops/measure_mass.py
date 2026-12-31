# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Mass: volume, area, length, centre, moments, main axes and radius of gyration."""
from math import cos, pi, radians, sin, sqrt

import numpy as np
from judge import Case
from occt import (MISSING, Refused, box, common, cone, cut, cylinder, edges, extrude, fillet, line, moved, revolve, sphere, torus,
                  turned)

if not MISSING:
    from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire,
                                    BRepBuilderAPI_NurbsConvert)
    from OCP.BRepGProp import BRepGProp
    from OCP.GC import GC_MakeArcOfEllipse
    from OCP.GProp import GProp_GProps
    from OCP.Standard import Standard_DomainError
    from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt

FLAT = 'OpenSCAD has no such number or cannot build it exactly; the formula stands in'


def said(props):
    """The numbers of a sum of OpenCascade."""
    p, about, main = props.CentreOfMass(), props.MatrixOfInertia(), props.PrincipalProperties()
    amount, moments = props.Mass(), sorted(main.Moments())
    return {'centre': [p.X(), p.Y(), p.Z()], 'main': moments, 'gyration': [sqrt(m / amount) for m in moments],
            'inertia': [about.Value(*at) for at in ((1, 1), (2, 2), (3, 3), (1, 2), (2, 3), (3, 1))]}


def solid(shape, density=1.0):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-10, False, False)
    whole = GProp_GProps()
    try:
        whole.Add(props, density)
    except Standard_DomainError as error:
        raise Refused('a density has to be above 0') from error
    return whole


def skin(shape):
    props = GProp_GProps()
    BRepGProp.SurfaceProperties_s(shape, props, 1e-10, False)
    return props


def body(shape, density=1.0):
    """A solid: its mass and its moments, its volume and its area."""
    return {'volume': solid(shape).Mass(), 'mass': solid(shape, density).Mass(), 'area': skin(shape).Mass(),
            **said(solid(shape, density))}


def group(shapes, densities):
    whole = GProp_GProps()
    for shape, density in zip(shapes, densities):
        whole.Add(solid(shape), density)
    return {'mass': whole.Mass(), **said(whole)}


def sheet(shape):
    return {'area': skin(shape).Mass(), **said(skin(shape))}


def wire(edges_):
    whole = GProp_GProps()
    for edge in edges_:
        props = GProp_GProps()
        BRepGProp.LinearProperties_s(edge, props, False, False)
        whole.Add(props, 1.0)
    return {'length': whole.Mass(), **said(whole)}


def tensor(moments, along):
    """The six entries of the moments about main axes, the rows of `along`."""
    m = sum(k * np.outer(a, a) for k, a in zip(moments, np.array(along, dtype=float)))
    return [m[0][0], m[1][1], m[2][2], m[0][1], m[1][2], m[2][0]]


def known(amount, centre, moments, along=((1, 0, 0), (0, 1, 0), (0, 0, 1)), **more):
    return {'centre': centre, 'main': sorted(moments), 'gyration': [sqrt(m / amount) for m in sorted(moments)],
            'inertia': tensor(moments, along), **more}


def turned_axes(angle):
    c, s = cos(radians(angle)), sin(radians(angle))
    return (c, s, 0), (-s, c, 0), (0, 0, 1)


def block_by_hand(p):
    a, b, c = p.size
    volume, axes = a * b * c, turned_axes(p.angle)
    centre = [sum(axes[i][k] * p.size[i] / 2 for i in range(3)) + p.at[k] for k in range(3)]
    mass = volume * p.density
    return known(mass, centre, [mass * (q * q + r * r) / 12 for q, r in ((b, c), (a, c), (a, b))], axes,
                 volume=volume, mass=mass, area=2 * (a * b + b * c + c * a))


def cone_by_hand(p):
    r, h = p.r, p.h
    volume = pi * r * r * h / 3
    across = 3 / 80 * volume * (4 * r * r + h * h)
    return known(volume, [0, 0, h / 4], [across, across, 0.3 * volume * r * r],
                 volume=volume, mass=volume, area=pi * r * (r + sqrt(r * r + h * h)))


def ring_by_hand(p):
    big, small = p.ring, p.tube
    volume = 2 * pi ** 2 * big * small ** 2
    across = volume * (big ** 2 / 2 + 5 / 8 * small ** 2)
    axis = np.array(p.up) / np.linalg.norm(p.up)
    about = volume * (big ** 2 + 3 / 4 * small ** 2)
    m = across * np.eye(3) + (about - across) * np.outer(axis, axis)
    return {'centre': p.at, 'main': sorted([across, across, about]),
            'gyration': [sqrt(k / volume) for k in sorted([across, across, about])],
            'inertia': [m[0][0], m[1][1], m[2][2], m[0][1], m[1][2], m[2][0]],
            'volume': volume, 'mass': volume, 'area': 4 * pi ** 2 * big * small}


def block(p):
    return moved(turned(box(p.size), p.angle), p.at)


BLOCK = 'translate(at) rotate(angle) cube(size);'


def pot(p):
    """A block with a round hole and a round hollow."""
    return cut(box(p.size), cylinder(p.r, p.size[2] + 2, (p.hole[0], p.hole[1], -1)), sphere(p.ball, p.hollow))


def pot_by_hand(p):
    a, b, c = p.size
    parts_ = [(a * b * c, (a / 2, b / 2, c / 2), (b * b + c * c, a * a + c * c, a * a + b * b), 1 / 12),
              (-pi * p.r ** 2 * c, (*p.hole, c / 2), (p.r ** 2 / 4 + c * c / 12,) * 2 + (p.r ** 2 / 2,), 1),
              (-4 / 3 * pi * p.ball ** 3, p.hollow, (p.ball ** 2,) * 3, 2 / 5)]
    volume = sum(v for v, *_ in parts_)
    centre = sum(v * np.array(at) for v, at, *_ in parts_) / volume
    m = np.zeros((3, 3))
    for v, at, own, by in parts_:
        d = np.array(at) - centre
        m += v * (np.diag(own) * by + d @ d * np.eye(3) - np.outer(d, d))
    main = sorted(np.linalg.eigvalsh(m))
    return {'centre': list(centre), 'main': main, 'gyration': [sqrt(k / volume) for k in main],
            'inertia': [m[0][0], m[1][1], m[2][2], m[0][1], m[1][2], m[2][0]], 'volume': volume, 'mass': volume,
            'area': 2 * (a * b + b * c + c * a) - 2 * pi * p.r ** 2 + 2 * pi * p.r * c + 4 * pi * p.ball ** 2}


def bent(p):
    """A straight piece and an arc that goes on from it."""
    r = p.r
    arc = BRepBuilderAPI_MakeEdge(GC_MakeArcOfEllipse(
        gp_Elips(gp_Ax2(gp_Pnt(p.long, r, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), r, r), -pi / 2, 0, True).Value()).Edge()
    return [line((0, 0, 0), (p.long, 0, 0)), arc]


def bent_by_hand(p):
    l, r = p.long, p.r
    arc = r * pi / 2
    whole = l + arc
    at = np.array([(l * l / 2 + arc * (l + 2 * r / pi)) / whole, arc * (r - 2 * r / pi) / whole])
    # Of the arc: x = l + r sin s, y = r - r cos s for s from 0 to a quarter turn.
    xx = l ** 3 / 3 + r * (l * l * pi / 2 + 2 * l * r + r * r * pi / 4)
    yy = r * (r * r * pi / 2 - 2 * r * r + r * r * pi / 4)
    xy = r * (l * r * pi / 2 - l * r + r * r - r * r / 2)
    m = np.array([[yy, -xy, 0], [-xy, xx, 0], [0, 0, xx + yy]])
    d = np.array([*at, 0])
    m -= whole * (d @ d * np.eye(3) - np.outer(d, d))
    main = sorted(np.linalg.eigvalsh(m))
    return {'centre': [*at, 0], 'main': main, 'gyration': [sqrt(k / whole) for k in main], 'length': whole,
            'inertia': [m[0][0], m[1][1], m[2][2], m[0][1], m[1][2], m[2][0]]}


def ellipse_face(a, b):
    edge = BRepBuilderAPI_MakeEdge(gp_Elips(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), a, b)).Edge()
    return BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakeWire(edge).Wire()).Face()


def as_splines(shape):
    """OpenCascade measures the pushed ellipse itself with too few places: its area is 0.3 % too small."""
    return BRepBuilderAPI_NurbsConvert(shape, True).Shape()


def ellipse_by_hand(p):
    """The way around by the arithmetic-geometric mean (Gauss, Legendre)."""
    a, b, h = p.a, p.b, p.h
    x, y, power, rest = a, b, 0.5, a * a - (a * a - b * b) / 2
    for _ in range(12):
        half = (x - y) / 2
        x, y, power = (x + y) / 2, sqrt(x * y), 2 * power
        rest -= power * half * half
    volume = pi * a * b * h
    moments = [volume * (b * b / 4 + h * h / 12), volume * (a * a / 4 + h * h / 12), volume * (a * a + b * b) / 4]
    return known(volume, [0, 0, h / 2], moments, volume=volume, mass=volume, area=2 * pi * a * b + 2 * pi * rest / x * h)


def rounded(p):
    whole = box(p.size)
    return fillet(whole, p.r, edges(whole))


def rounded_by_hand(p):
    a, b, c = (size - 2 * p.r for size in p.size)
    faces, long = a * b + b * c + c * a, a + b + c
    return {'volume': a * b * c + 2 * p.r * faces + pi * p.r ** 2 * long + 4 / 3 * pi * p.r ** 3,
            'area': 2 * faces + 2 * pi * p.r * long + 4 * pi * p.r ** 2, 'centre': [size / 2 for size in p.size]}


def half_pipe(p):
    return revolve(line((p.r, 0, 0), (p.r, 0, p.h)), 180)


def pipe_by_hand(p):
    area, off = pi * p.r * p.h, 2 * p.r / pi
    xx, yy, zz = p.r ** 2 / 2, p.r ** 2 / 2 - off ** 2, p.h ** 2 / 12
    return known(area, [0, off, p.h / 2], [area * (yy + zz), area * (xx + zz), area * (xx + yy)], area=area)


def group_by_hand(p):
    a, b, c = p.size
    masses = [d * v for d, v in zip(p.densities, (a * b * c, pi * p.r ** 2 * p.h, 4 / 3 * pi * p.ball ** 3))]
    places = np.array([(a / 2, b / 2, c / 2), (p.at[0], p.at[1], p.at[2] + p.h / 2), p.top], dtype=float)
    across = p.r ** 2 / 4 + p.h ** 2 / 12
    own = [((b * b + c * c) / 12, (a * a + c * c) / 12, (a * a + b * b) / 12), (across, across, p.r ** 2 / 2),
           (0.4 * p.ball ** 2,) * 3]
    mass = sum(masses)
    centre = sum(m * at for m, at in zip(masses, places)) / mass
    whole = np.zeros((3, 3))
    for m, at, about in zip(masses, places - centre, own):
        whole += m * (np.diag(about) + at @ at * np.eye(3) - np.outer(at, at))
    main, axes = np.linalg.eigh(whole)
    return {'mass': mass, **known(mass, list(centre), list(main), axes.T)}


SCAD = dict(scad_is=lambda m: {'volume': m.volume, 'area': m.area, 'centre': m.centre})
ALL = dict(scad_is=lambda m: {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'inertia': m.inertia})

CASES = [
    Case('block', 'A block askew: its main axes are not those of the coordinates.',
         dict(size=[30, 20, 7], angle=25, at=[4, -9, 3], density=0.00785), occt=lambda p: body(block(p), p.density),
         scad=BLOCK, formula=block_by_hand, **SCAD),
    Case('sheet_metal', 'A thousand times as long as thick: the smallest moment is a millionth of the largest.',
         dict(size=[1000, 40, 1], angle=0, at=[0, 0, 0], density=1), occt=lambda p: body(block(p), p.density),
         scad=BLOCK, formula=block_by_hand, **ALL),
    Case('cube', 'All three main moments are equal: every direction is a main axis.',
         dict(size=[12, 12, 12], angle=33, at=[1, 2, 3], density=2), occt=lambda p: body(block(p), p.density),
         scad=BLOCK, formula=block_by_hand, **SCAD),
    Case('cone', 'A cone up to its tip, where the surface has no normal.', dict(r=9, h=24),
         occt=lambda p: body(cone(p.r, 0, p.h)), scad='cylinder(r1=r, r2=0, h=h);', formula=cone_by_hand, **ALL),
    Case('ring', 'A whole ring askew: a surface without any border.', dict(ring=20, tube=6, at=[3, -4, 5], up=[1, 2, 2]),
         occt=lambda p: body(torus(p.ring, p.tube, p.at, p.up)), no_scad=FLAT, formula=ring_by_hand),
    Case('pot', 'A block with a round hole and a hollow inside: parts that are taken away.',
         dict(size=[40, 30, 20], r=5, hole=[10, 12], ball=6, hollow=[28, 16, 10]),
         occt=lambda p: body(pot(p)), formula=pot_by_hand, **ALL,
         scad='difference() { cube(size); translate([hole[0], hole[1], -1]) cylinder(r=r, h=size[2]+2);'
              ' translate(hollow) sphere(r=ball); }'),
    Case('crossing_rods', 'What two rods of different radii have in common: edges that are no circles.',
         dict(r=6, other=8, long=30),
         occt=lambda p: body(common(cylinder(p.r, 2 * p.long, (0, 0, -p.long)),
                                    cylinder(p.other, 2 * p.long, (-p.long, 0, 0), (1, 0, 0)))), **ALL,
         scad='intersection() { translate([0, 0, -long]) cylinder(r=r, h=2*long);'
              ' translate([-long, 0, 0]) rotate([0, 90, 0]) cylinder(r=other, h=2*long); }'),
    Case('drilled_ball', 'A ball with a hole beside its middle.', dict(r=12, hole=4, beside=5),
         occt=lambda p: body(cut(sphere(p.r), cylinder(p.hole, 4 * p.r, (p.beside, 0, -2 * p.r)))), **ALL,
         scad='difference() { sphere(r=r); translate([beside, 0, -2*r]) cylinder(r=hole, h=4*r); }'),
    Case('rounded_block', 'All edges of a block rounded: cylinders and parts of balls that go on smoothly.',
         dict(size=[30, 20, 12], r=3), occt=lambda p: body(rounded(p)),
         scad='minkowski() { translate([r, r, r]) cube([size[0]-2*r, size[1]-2*r, size[2]-2*r]); sphere(r=r); }',
         formula=rounded_by_hand, **ALL),
    Case('elliptical_rod', 'A rod over an ellipse: with us its side is a spline surface.', dict(a=10, b=6, h=25),
         occt=lambda p: body(as_splines(extrude(ellipse_face(p.a, p.b), (0, 0, p.h)))),
         scad='linear_extrude(h) scale([a, b]) circle(r=1);', formula=ellipse_by_hand, **ALL),
    Case('slanted_rod', 'A round rod cut off askew.', dict(r=7, h=30, size=[60, 60, 60], angle=35),
         occt=lambda p: body(cut(cylinder(p.r, p.h), moved(turned(moved(box(p.size), (-30, -30, 0)), p.angle, (0, 1, 0)),
                                                          (0, 0, p.h - 10)))), **ALL,
         scad='difference() { cylinder(r=r, h=h); translate([0, 0, h-10]) rotate([0, angle, 0]) translate([-30, -30, 0])'
              ' cube(size); }'),
    Case('far_away', 'A bored block ten metres from the origin.',
         dict(size=[40, 30, 20], r=5, hole=[10, 12], ball=6, hollow=[28, 16, 10], by=[1e4, -5e3, 2e3]),
         occt=lambda p: body(moved(pot(p), p.by)), no_scad=FLAT,
         formula=lambda p: {**pot_by_hand(p), 'centre': [a + b for a, b in zip(pot_by_hand(p)['centre'], p.by)]}),
    Case('group', 'A steel plate, a brass rod and a plastic ball, each with a density of its own.',
         dict(size=[60, 40, 5], r=4, h=30, at=[20, 15, 5], ball=9, top=[45, 25, 14], densities=[7.85e-6, 8.5e-6, 1.2e-6]),
         occt=lambda p: group([box(p.size), cylinder(p.r, p.h, p.at), sphere(p.ball, p.top)], p.densities), no_scad=FLAT,
         formula=group_by_hand),
    Case('half_pipe', 'A skin without a thickness.', dict(r=8, h=20),
         occt=lambda p: sheet(half_pipe(p)), no_scad=FLAT, formula=pipe_by_hand),
    Case('bent_wire', 'A wire of a straight piece and a quarter of a circle.', dict(long=25, r=10),
         occt=lambda p: wire(bent(p)), no_scad=FLAT, formula=bent_by_hand),
    Case('no_density', 'A body whose material weighs nothing.', dict(size=[10, 10, 10], density=0),
         occt=lambda p: solid(box(p.size), p.density), no_scad=FLAT, refused=True),
    Case('negative_density', 'A body whose material weighs less than nothing.', dict(size=[10, 10, 10], density=-1),
         occt=lambda p: solid(box(p.size), p.density), no_scad=FLAT, refused=True),
]
