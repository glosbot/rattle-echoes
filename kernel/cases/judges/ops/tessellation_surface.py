# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Tessellation: every place of OpenCascade's surface lies within the kernel's 0.002 mm of triangles made within 0.001 mm."""
import importlib.util
import math
import os

from judge import Case

# The bodies of `tessellation_fits`, built the same way
_spec = importlib.util.spec_from_file_location('tessellation_bodies', os.path.join(os.path.dirname(__file__),
                                                                               'tessellation_fits.py'))
_bodies = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_bodies)


def case(name, why, body, scad, *, formula=None, more={}, **given):
    return Case(name, why, dict(body=body, d=0.001, angle=5, **given), occt=_bodies.shape_of, scad=scad,
                formula=formula, **more)


PLATE = '''translate(at) difference() { cube(size, center = true);
    for (i = [0 : len(radii) - 1]) translate([x[i], y[i], -size[2]/2 - 1]) cylinder(r = radii[i], h = size[2] + 2); }'''


def plate_formula(p):
    return {'volume': (p.size[0] * p.size[1] - math.pi * sum(r * r for r in p.radii)) * p.size[2]}


CASES = [
    case('bored_plate', 'A plate with three bores.', 'plate', PLATE, formula=plate_formula, size=[40, 30, 10],
         x=[3, -15, 13], y=[2, 10, 2], radii=[5, 2, 4], at=[0, 0, 0]),
    case('crossing_bores', 'Two bores of different radii cross: their walls meet in a space curve.', 'crossing',
         '''difference() { cube(size, center = true); cylinder(r = r, h = size + 2, center = true);
         rotate([0, 90, 0]) cylinder(r = other, h = size + 2, center = true); }''', size=20, r=5, other=3),
    case('ball', 'A ball has two poles and a seam.', 'ball', 'translate(at) sphere(r = r);', r=8, at=[1, 2, 3],
         formula=lambda p: {'volume': 4 / 3 * math.pi * p.r ** 3, 'area': 4 * math.pi * p.r ** 2}),
    case('ring', 'A ring has one face and no edge.', 'ring', 'rotate_extrude() translate([major, 0]) circle(r = minor);',
         formula=lambda p: {'volume': 2 * math.pi ** 2 * p.major * p.minor ** 2}, major=20, minor=4),
    case('cone', 'A cone has a tip.', 'cone', 'cylinder(r1 = r, r2 = 0, h = h);',
         formula=lambda p: {'volume': math.pi * p.r ** 2 * p.h / 3}, r=10, h=10),
    case('rounded_block', 'A block with all edges rounded: ball corners and cylinders meet smoothly.', 'rounded',
         '''hull() for (i = [-1, 1], j = [-1, 1], k = [-1, 1])
         translate([i * (size[0]/2 - r), j * (size[1]/2 - r), k * (size[2]/2 - r)]) sphere(r = r);''',
         size=[20, 12, 8], r=2),
    case('bezier_bar', 'A bar with a free curve: its wall is no surface of the simple kinds.', 'bezier',
         '''function at(p, t) = p[0]*pow(1-t, 3) + 3*p[1]*t*pow(1-t, 2) + 3*p[2]*t*t*(1-t) + p[3]*pow(t, 3);
         linear_extrude(h) polygon([for (i = [0 : $fn]) [at(x, i/$fn), at(y, i/$fn)]]);''', x=[0, 10, 20, 2], y=[0, -6, 14, 12], h=5,
         formula=_bodies.bezier_sizes, more=_bodies.BEZIER),
    case('half_ball', 'A ball cut through its middle.', 'half_ball',
         'difference() { sphere(r = r); translate([0, 0, -1.5 * r]) cube(3 * r, center = true); }',
         formula=lambda p: {'volume': 2 / 3 * math.pi * p.r ** 3}, r=10),
    case('thin_tube', 'A wall of 0.2 mm.', 'tube',
         'difference() { cylinder(r = r, h = h); translate([0, 0, -1]) cylinder(r = inner, h = h + 2); }',
         formula=lambda p: {'volume': math.pi * (p.r ** 2 - p.inner ** 2) * p.h}, r=10, inner=9.8, h=9),
    case('tiny_on_huge', 'Two bores below 1 mm in a plate of 300 mm.', 'plate', PLATE, formula=plate_formula,
         size=[300, 200, 20], x=[0, 120], y=[0, 30], radii=[0.2, 0.3], at=[0, 0, 0]),
    case('far_away', 'A bored plate 37 m from the origin.', 'plate', PLATE, formula=plate_formula, size=[20, 20, 4],
         x=[0], y=[0], radii=[3], at=[10000, -20000, 30000]),
    case('cavity', 'A ball-shaped hole inside a block: two skins.', 'cavity',
         'difference() { cube(size, center = true); sphere(r = r); }',
         formula=lambda p: {'volume': p.size ** 3 - 4 / 3 * math.pi * p.r ** 3}, size=20, r=5),
]
