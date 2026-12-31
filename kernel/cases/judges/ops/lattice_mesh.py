# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lattice mesh: the mesh of all points of a box where a function is below zero, for bodies that are known."""
from math import pi, sqrt

from judge import Case
from occt import box, common, cone, cut, cylinder, join, sphere, torus

# `shape` names the body, `low` and `high` are the box in which it is meshed; the body is cut to that box. `at` is the
# centre of the body, `r` a radius, a cylinder, tube and cone stand along z with their height `h`.


def mesh_case(name, why, shape, limits, given, occt, scad, formula, **more):
    given = dict(shape=shape, low=limits[0], high=limits[1], **given)
    return Case(name, why, given, occt=occt, scad=scad, formula=formula, **more)


def under(p):
    """The point half the height below the centre."""
    return [p.at[0], p.at[1], p.at[2] - p.h / 2]


def ball_values(r, at):
    return {'volume': 4 / 3 * pi * r ** 3, 'area': 4 * pi * r * r, 'centre': at, 'bodies': 1, 'cavities': 0}


def overlap(p):
    d = sqrt(sum((a - b) ** 2 for a, b in zip(p.at, p.other)))
    return {'volume': 8 / 3 * pi * p.r ** 3 - pi * (4 * p.r + d) * (2 * p.r - d) ** 2 / 12,
            'area': 4 * pi * p.r * (p.r + d / 2), 'bodies': 1}


def frustum(p):
    a, b, h = p.r, p.top, p.h
    return {'volume': pi * h * (a * a + a * b + b * b) / 3,
            'area': pi * (a + b) * sqrt(h * h + (a - b) ** 2) + pi * (a * a + b * b), 'bodies': 1, 'faces': 3}


def block_less_ball(p):
    """A ball at a corner of the block takes an eighth of itself away."""
    a, b, c = p.size
    return {'volume': a * b * c - pi * p.r ** 3 / 6,
            'area': 2 * (a * b + b * c + c * a) - 3 * pi * p.r ** 2 / 4 + pi * p.r ** 2 / 2, 'bodies': 1, 'faces': 7}


def capped(p):
    """The box ends at the height `high` z and takes a cap of the height t off the ball."""
    cap = p.at[2] + p.r - p.high[2]
    rim = p.r ** 2 - (p.r - cap) ** 2
    return {'volume': 4 / 3 * pi * p.r ** 3 - pi * cap ** 2 * (3 * p.r - cap) / 3,
            'area': 4 * pi * p.r ** 2 - 2 * pi * p.r * cap + pi * rim, 'bodies': 1, 'faces': 2}


BALL = 'translate(at) sphere(r);'

CASES = [
    mesh_case('ball', 'The plainest curved body: a net that does not sit on it loses volume.',
              'ball', ([-10, -10, -10], [10, 10, 10]), dict(r=7.3, at=[0.4, -0.3, 0.2]),
              lambda p: sphere(p.r, p.at), BALL, lambda p: ball_values(p.r, p.at)),
    mesh_case('ring', 'A ring has a hole through it that the net must keep open.',
              'ring', ([-18, -18, -6], [18, 18, 6]), dict(R=12, r=4, at=[0, 0, 0]),
              lambda p: torus(p.R, p.r, p.at), 'translate(at) rotate_extrude() translate([R, 0]) circle(r);',
              lambda p: {'volume': 2 * pi ** 2 * p.R * p.r ** 2, 'area': 4 * pi ** 2 * p.R * p.r, 'bodies': 1}),
    mesh_case('block', 'Twelve sharp edges that lie between the points of a net must stay sharp.',
              'block', ([-10, -8, -6], [10, 8, 6]), dict(size=[15, 11, 7], at=[0.3, -0.2, 0.1]),
              lambda p: box(p.size, [a - s / 2 for a, s in zip(p.at, p.size)]),
              'translate(at) cube(size, center = true);',
              lambda p: {'volume': 15 * 11 * 7, 'area': 2 * (15 * 11 + 11 * 7 + 7 * 15), 'centre': p.at,
                         'bodies': 1, 'faces': 6, 'edges': 12}),
    mesh_case('cylinder', 'Sharp round rims between a flat and a round face.',
              'cylinder', ([-9, -9, -9], [9, 9, 9]), dict(r=6, h=13, at=[0.2, 0.1, -0.3]),
              lambda p: cylinder(p.r, p.h, under(p)), 'translate(at) cylinder(r = r, h = h, center = true);',
              lambda p: {'volume': pi * p.r ** 2 * p.h, 'area': 2 * pi * p.r * (p.r + p.h), 'bodies': 1,
                         'faces': 3, 'edges': 2}),
    mesh_case('cone_frustum', 'A slanted round face that meets both flat ends in sharp rims.',
              'cone', ([-10, -10, -9], [10, 10, 9]), dict(r=8, top=3, h=14, at=[0, 0, 0]),
              lambda p: cone(p.r, p.top, p.h, under(p)),
              'translate(at) cylinder(r1 = r, r2 = top, h = h, center = true);', frustum),
    mesh_case('balls_touch', 'Two balls with one common point: a net may weld them into one there.',
              'two_balls', ([-13, -7, -7], [13, 7, 7]), dict(r=5, at=[-5, 0, 0], other=[5, 0, 0]),
              lambda p: join(sphere(p.r, p.at), sphere(p.r, p.other)),
              'translate(at) sphere(r); translate(other) sphere(r);',
              lambda p: {'volume': 8 / 3 * pi * p.r ** 3, 'area': 8 * pi * p.r ** 2, 'bodies': 2}),
    mesh_case('balls_overlap', 'Two balls that overlap leave a sharp round valley between them.',
              'two_balls', ([-13, -8, -8], [13, 8, 8]), dict(r=6, at=[-4, 0, 0], other=[4, 0, 0]),
              lambda p: join(sphere(p.r, p.at), sphere(p.r, p.other)),
              'translate(at) sphere(r); translate(other) sphere(r);', overlap),
    mesh_case('ball_cut_from_block', 'A ball takes a corner off a block: a round hollow with three sharp arcs.',
              'block_less_ball', ([-2, -2, -2], [18, 14, 12]), dict(size=[16, 12, 10], r=6),
              lambda p: cut(box(p.size), sphere(p.r, p.size)),
              'difference() { cube(size); translate(size) sphere(r); }', block_less_ball),
    mesh_case('tube', 'A hollow cylinder: an inner and an outer wall, four sharp rims.',
              'tube', ([-11, -11, -9], [11, 11, 9]), dict(r=8, inner=6, h=14, at=[0, 0, 0]),
              lambda p: cut(cylinder(p.r, p.h, under(p)), cylinder(p.inner, p.h, under(p))),
              'translate(at) difference() { cylinder(r = r, h = h, center = true); '
              'cylinder(r = inner, h = h + 2, center = true); }',
              lambda p: {'volume': pi * (p.r ** 2 - p.inner ** 2) * p.h,
                         'area': 2 * pi * (p.r + p.inner) * p.h + 2 * pi * (p.r ** 2 - p.inner ** 2), 'bodies': 1,
                         'faces': 4, 'edges': 4}),
    mesh_case('ball_far_away', 'A ball far from the origin loses digits where coordinates are subtracted.',
              'ball', ([4992, 2992, -2008], [5008, 3008, -1992]), dict(r=6, at=[5000, 3000, -2000]),
              lambda p: sphere(p.r, p.at), BALL, lambda p: ball_values(p.r, p.at)),
    mesh_case('thin_wall', 'A wall eighty times thinner than it is wide can fall through a coarse net.',
              'block', ([-22, -22, -3], [22, 22, 3]), dict(size=[40, 40, 0.5], at=[0.1, 0.2, 0.3]),
              lambda p: box(p.size, [a - s / 2 for a, s in zip(p.at, p.size)]),
              'translate(at) cube(size, center = true);',
              lambda p: {'volume': 800, 'area': 2 * 1600 + 4 * 20, 'centre': p.at, 'bodies': 1, 'faces': 6}),
    mesh_case('ball_cut_by_the_box', 'The box ends inside the ball: the mesh has to close with a flat face there.',
              'ball', ([-10, -10, -10], [10, 10, 3.5]), dict(r=7, at=[0, 0, 0]),
              lambda p: common(sphere(p.r, p.at), box([b - a for a, b in zip(p.low, p.high)], p.low)),
              # Half the outline cut in 2D, then turned; the cut at half the radius goes through a corner of the outline.
              'translate(at) rotate_extrude() intersection() { circle(r); '
              'translate([0, -r]) square([r, r + high[2] - at[2]]); }', capped),
]
