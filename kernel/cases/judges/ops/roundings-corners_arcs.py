# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Corners of roundings and bevels: arcs that end in a leaning plane, and edges that go straight on."""
import math
from math import acos, cos, pi, sin, tan

import numpy as np

from judge import Case
from occt import box, cut, cylinder, edges, faces, join, merged, moved, near, revolve, turned
from ops.roundings_corners_help import (SEC, bevelled, change, height, numeric, over, put, sewn, step_plate, taken,
                                        tool)

try:
    from OCP.BRepAdaptor import BRepAdaptor_Curve
except ImportError:
    pass    # judge.py says so


# ---- e) an arc that ends in a leaning plane ----
# The plane runs through (off, 0, level); what is in front of it, towards (sin slope, 0, cos slope), is cut away.

def leaning(body, p, level):
    block = turned(box((200, 200, 100), (-100, -100, 0)), math.degrees(p.slope), (0, 1, 0))
    return cut(body, moved(block, (p.off, 0, level)))


def arc_edges(body, level):
    def on(edge):
        curve = BRepAdaptor_Curve(edge)
        a, b = curve.FirstParameter(), curve.LastParameter()
        spots = [curve.Value(a + (b - a) * k / 4) for k in range(5)]
        return all(near(q.Z(), level, 1e-5) and near(math.hypot(q.X(), q.Y()), 10, 1e-5) for q in spots)
    return [e for e in edges(body) if on(e)]


def whole_of(p):
    """The body before the cut and the height of its round edge."""
    if p.shape == 'bar':
        return cylinder(10, 20), 20
    plate = box((60, 60, 8), (-30, -30, -8))
    if p.shape == 'foot':
        return join(plate, cylinder(10, 13, (0, 0, -1))), 0
    return cut(plate, cylinder(10, 10, (0, 0, -9))), 0


def slanted(p):
    body, level = whole_of(p)
    if getattr(p, 'first', 0):
        return leaning(change(body, p, arc_edges(body, level)), p, level)
    body = leaning(body, p, level)
    return change(body, p, arc_edges(body, level))


def kept(p, rho, z, level):
    """The angle of the circle of radius rho at the height z that the plane leaves."""
    c = (p.off * sin(p.slope) - (z - level) * cos(p.slope)) / (rho * sin(p.slope))
    return 2 * (pi - acos(min(1.0, max(-1.0, c))))


def stays(p, x, low, high, level):
    """The length between the heights `low` and `high` that the plane leaves at x."""
    z = level - (x - p.off) * tan(p.slope)
    part = min(high, max(low, z))
    return part - low if cos(p.slope) > 0 else high - part


def disc_sum(p, low, high, level, radius=10, n=20000):
    """The integral over the disc of `stays`, with x = radius cos(a)."""
    total, step = 0.0, pi / n
    for i in range(n):
        a = step * (i + 0.5)
        total += stays(p, radius * cos(a), low, high, level) * 2 * (radius * sin(a)) ** 2 * step
    return total


def slanted_formula(p):
    plate = sum(stays(p, -30 + 0.003 * (i + 0.5), -8, 0, 0) for i in range(20000)) * 0.003 * 60
    # What the rounding changes: rho and z of a place of the section, and the sign of the change.
    if p.shape == 'bar':
        whole, sign, place = disc_sum(p, 0, 20, 20), -1, lambda u, w: (10 - u, 20 - w)
    elif p.shape == 'foot':
        whole, sign, place = plate + disc_sum(p, 0, 12, 0), 1, lambda u, w: (10 + u, w)
    else:
        whole, sign, place = plate - disc_sum(p, -8, 0, 0), -1, lambda u, w: (10 + u, -w)
    level = 20 if p.shape == 'bar' else 0

    def ring(u):
        h = height(u, p.r, bevelled(p))
        def at(w):
            rho, z = place(u, w)
            return rho * kept(p, rho, z, level)
        return numeric(at, 0, h, 200)
    ts, ws = np.polynomial.legendre.leggauss(200)
    changed = sum(w / 2 * ring(p.r * ((t + 1) / 2) ** 2) * p.r * (t + 1) for t, w in zip(ts, ws))
    return {'volume': whole + sign * changed, 'bodies': 1}


def slanted_scad(p):
    shape, bevel = p['shape'], 'true' if p.get('bevel') else 'false'
    level = 20 if shape == 'bar' else 0
    half = 'translate([off, 0, %d]) rotate([0, slope * 180 / PI, 0]) translate([-100, -100, 0]) cube([200, 200, 100]);'
    half %= level
    plate = 'translate([-30, -30, -8]) cube([60, 60, 8]);'
    if shape == 'bar':
        body = ('rotate_extrude() difference() { square([10, 20]); '
                'translate([10, 20]) rotate(225) polygon(sec(90, r, %s)); }')
    elif shape == 'foot':
        body = plate + (' rotate_extrude() { translate([0, -1]) square([10, 13]); '
                        'translate([10, 0]) rotate(45) polygon(sec(90, r, %s)); }')
        body = 'union() { ' + body + ' }'
    else:
        body = 'difference() { ' + plate + (' rotate_extrude() { translate([0, -9]) square([10, 10]); '
                                            'translate([10, 0]) rotate(-45) polygon(sec(90, r, %s)); } }')
    return SEC + 'difference() { %s\n%s }' % (body % bevel, half)


def slant(name, why, shape, slope, off, r, **more):
    given = dict(shape=shape, slope=slope, off=off, r=r, **more)
    return Case(name, why, given, occt=slanted, scad=lambda: slanted_scad(given), formula=slanted_formula)


# Where OpenCascade's rounding of the cut body fails, `first` lets it round the whole rim and cut then.
ROUNDS_FIRST = ' OpenCascade rounds the whole rim first and cuts then, because '


# ---- f) and g) edges that go on straight into each other ----

POINTS = [(0, 0, 0), (10, 0, 0), (10, 20, 0), (0, 20, 0), (0, 0, 8), (10, 0, 8), (10, 20, 8), (0, 20, 8),
          (6, 40, 0), (0, 40, 0), (10, 40, 8), (0, 40, 8), (2, 20, 0), (2, 40, 0)]
FACES = [[4, 5, 6, 10, 11, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 12, 6], [12, 13, 10, 6], [9, 11, 10, 13],
         [0, 4, 7, 3], [3, 7, 11, 9], [0, 3, 9, 13, 12, 2, 1]]


def leaning_bar():
    return merged(sewn([[POINTS[i] for i in face] for face in FACES], 'bar'))


def along_halves(p):
    """Each half of the upper edge is cut by its own prism, which ends in the plane y = 20. 0 is no rounding."""
    body = leaning_bar()
    bevel = bevelled(p)
    lean = (-1, 0, -1)
    if p.first:
        body = cut(body, tool((10, -1, 8), (0, 1, 0), [(-1, 0, 0), (0, 0, -1)], p.first, 21, bevel))
    if p.second:
        body = cut(body, tool((10, 20, 8), (0, 1, 0), [(-1, 0, 0), lean], p.second, 21, bevel))
    return body


def halves_formula(p):
    bevel = bevelled(p)
    lost = 20 * (taken(90, p.first, bevel) if p.first else 0) + 20 * (taken(45, p.second, bevel) if p.second else 0)
    return {'volume': 1600 + 960 - lost, 'bodies': 1}


def halves_scad(p):
    bevel = 'true' if p.get('bevel') else 'false'
    points = ', '.join('[%d, %d, %d]' % q for q in POINTS)
    body = 'polyhedron([%s], %s);' % (points, [f[::-1] for f in FACES])
    tools = ''
    if p['first']:
        tools += put((10, -1, 8), (0, 1, 0), [(-1, 0, 0), (0, 0, -1)], 'sec(90, first, %s)' % bevel) % '21'
    if p['second']:
        tools += ' ' + put((10, 20, 8), (0, 1, 0), [(-1, 0, 0), (-1, 0, -1)], 'sec(45, second, %s)' % bevel) % '21'
    return SEC + 'difference() { %s %s }' % (body, tools)


def along(name, why, first, second, **more):
    given = dict(first=first, second=second, **more)
    return Case(name, why, given, occt=along_halves, scad=lambda: halves_scad(given), formula=halves_formula)


def quarter(p, sx, sy, size):
    """The tool of a quarter turn around the axis of a corner."""
    turn = {(1, 1): 0, (-1, 1): 90, (-1, -1): 180, (1, -1): 270}[(sx, sy)]
    flat = tool((3, 0, 10), (0, 1, 0), [(-1, 0, 0), (0, 0, -1)], size, 1.0, bevelled(p))
    face = faces(flat, lambda x, y, z: near(y, 0))[0]
    return moved(turned(revolve(face, 90), turn), (sx * 7, sy * 12, 0))


def steps(p):
    body = step_plate()
    tools = []
    for s in (1, -1):
        tools.append(tool((s * 10, -12, 10), (0, 1, 0), [(-s, 0, 0), (0, 0, -1)], p.r, 24, bevelled(p)))
        tools.append(tool((-7, s * 15, 10), (1, 0, 0), [(0, -s, 0), (0, 0, -1)], p.r, 14, bevelled(p)))
    tools += [quarter(p, sx, sy, p.small) for sx in (1, -1) for sy in (1, -1)]
    return cut(body, *tools)


def steps_formula(p):
    bevel = bevelled(p)
    lost = taken(90, p.r, bevel) * 2 * (14 + 24) + over(p.small, lambda u: 2 * pi * (3 - u), bevel)
    return {'volume': (600 - (4 - pi) * 9) * 10 - lost, 'bodies': 1}


def steps_scad(p):
    bevel = 'true' if p.get('bevel') else 'false'
    tools = ''
    for s in (1, -1):
        tools += put((s * 10, -12, 10), (0, 1, 0), [(-s, 0, 0), (0, 0, -1)], 'sec(90, r, %s)' % bevel) % '24' + '\n'
        tools += put((-7, s * 15, 10), (1, 0, 0), [(0, -s, 0), (0, 0, -1)], 'sec(90, r, %s)' % bevel) % '14' + '\n'
    for sx, sy, turn in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        tools += ('translate([%d, %d, 0]) rotate(%d) rotate_extrude(angle = 90) translate([3, 10]) rotate(225) '
                  'polygon(sec(90, small, %s));\n' % (sx * 7, sy * 12, turn, bevel))
    plate = ('hull() for (x = [-7, 7]) for (y = [-12, 12]) translate([x, y, 0]) cylinder(r = 3, h = 10);')
    return SEC + 'difference() { %s\n%s }' % (plate, tools)


def step(name, why, r, small, **more):
    given = dict(r=r, small=small, **more)
    return Case(name, why, given, occt=steps, scad=lambda: steps_scad(given), formula=steps_formula)


CASES = [
    # e)
    slant('end_slant_bar_03', 'The rim of a bar cut by a leaning plane: the arc ends in it, at 0.3 rad.',
          'bar', 0.3, -6, 0.5),
    slant('end_slant_bar_03_wide', 'The same with a radius of 3 and a long arc.' + ROUNDS_FIRST
          + 'the other way gives it a shape that is not valid.', 'bar', 0.3, 9, 3, first=1),
    slant('end_slant_bar_11', 'A plane at 1.1 rad.', 'bar', 1.1, -6, 3),
    slant('end_slant_bar_11_long', 'A plane at 1.1 rad that leaves a long arc.', 'bar', 1.1, 9, 0.5),
    slant('end_slant_bar_19', 'A plane that leans over, at 1.9 rad.' + ROUNDS_FIRST
          + 'the other way gives it 3.4 mm3 more than the formula.', 'bar', 1.9, 9, 3, first=1),
    slant('end_slant_bar_19_short', 'At 1.9 rad and a short arc.', 'bar', 1.9, -6, 0.5),
    slant('end_slant_bar_first', 'The whole rim is rounded first and then cut: the same body.',
          'bar', 1.1, -6, 3, first=1),
    slant('end_slant_bar_bevel', 'A bevel of the arc that ends in the leaning plane.' + ROUNDS_FIRST
          + 'its bevel of the cut body does not finish.', 'bar', 1.1, 9, 2, bevel=1, first=1),
    slant('end_slant_foot_07', 'The foot of a round post, an inner arc, ends in the leaning plane.',
          'foot', 0.7, 3, 2),
    slant('end_slant_foot_20', 'The same with a plane that leans over.', 'foot', 2.0, -6, 2),
    slant('end_slant_foot_bevel', 'A bevel of the foot.', 'foot', 1.2, 3, 2, bevel=1),
    slant('end_slant_hole_07', 'The rim of a hole that the leaning plane cuts open.', 'hole', 0.7, 3, 2),
    slant('end_slant_hole_12', 'The same at 1.2 rad.', 'hole', 1.2, -6, 2),
    slant('end_slant_hole_bevel', 'A bevel of the rim of the hole.', 'hole', 2.0, 3, 2, bevel=1),
    # f)
    step('end_step_radii', 'Straight edges with 2 and arcs with 1.2 go smoothly into each other: each ends flat, '
         'with a step. OpenCascade cuts the parts apart.', 2, 1.2),
    step('end_step_bevels', 'The same with two bevels.', 2, 1.2, bevel=1),
    along('end_step_halves', 'One line with two faces beside it, a radius for each half: a step where they meet.',
          0.5, 2),
    # g)
    along('end_along_first', 'The half of a line beside which the side goes on: it ends flat.', 2, 0),
    along('end_along_small', 'The same with a small radius.', 0.5, 0),
    along('end_along_second', 'The other half, of 45 degrees.', 0, 0.5),
    along('end_along_both', 'Both halves with one radius: the sections differ and leave a step.', 1, 1),
    along('end_along_bevel', 'A bevel of the first half.', 2, 0, bevel=1),
]
