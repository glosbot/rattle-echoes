# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Grilles: many equal openings that lie wholly inside an outline."""
from math import cos, hypot, pi, radians, sin, sqrt

from judge import Case
from occt import box, cut, cylinder, extrude, join, polygon

# The body is a plate, `size`, or a disc, `round`: radius and height. `kind` is 0 for a circle, 1 for a square, 2 for a
# hexagon, 3 for a slot, `own` holds its sizes. `places` was worked out by `fits` below, which knows nothing of our code.
TEXT = '''
module opening() if (kind == 0) circle(d = own[0]);
  else if (kind == 1) square(own[0], center = true);
  else if (kind == 2) polygon([for (i = [0 : 5]) own[0] / sqrt(3) * [cos(30 + 60 * i), sin(30 + 60 * i)]]);
  else { square([own[0] - own[1], own[1]], center = true); for (i = [-1, 1]) translate([i * (own[0] - own[1]) / 2, 0]) circle(d = own[1]); }
module body() if (len(round) > 0) cylinder(r = round[0], h = round[1]); else cube(size);
high = len(round) > 0 ? round[1] : size[2];
difference() { body(); for (p = places) translate([p[0], p[1], depth > 0 ? high - depth : -1]) rotate([0, 0, turn])
  linear_extrude((depth > 0 ? depth : high) + 2) opening(); }
'''


def reach(kind, own):
    """Corners of an opening around its middle, and the radius around each of them."""
    if kind == 0:
        return [(0, 0)], own[0] / 2
    if kind == 1:
        return [(x, y) for x in (-own[0] / 2, own[0] / 2) for y in (-own[0] / 2, own[0] / 2)], 0
    if kind == 2:
        r = own[0] / sqrt(3)
        return [(r * cos(radians(30 + 60 * i)), r * sin(radians(30 + 60 * i))) for i in range(6)], 0
    return [(-(own[0] - own[1]) / 2, 0), ((own[0] - own[1]) / 2, 0)], own[1] / 2


def fits(g):
    """All places of the grid whose openings stay `margin` inside of the field: a rectangle or a circle."""
    corners, r = reach(g['kind'], g['own'])
    c, s = cos(radians(g['turn'])), sin(radians(g['turn']))
    found, field, m = [], g['field'], g['margin'] - 1e-9
    for j in range(-60, 61):
        for i in range(-60, 61):
            u, v = (i + (0.5 if g['shifted'] and j % 2 else 0)) * g['step'][0], j * g['step'][1]
            x, y = g['start'][0] + u * c - v * s, g['start'][1] + u * s + v * c
            at = [(x + a * c - b * s, y + a * s + b * c) for a, b in corners]
            if len(field) == 4:
                ok = all(field[0] + r + m <= a <= field[2] - r - m and field[1] + r + m <= b <= field[3] - r - m for a, b in at)
            else:
                ok = all(hypot(a - field[0], b - field[1]) + r + m <= field[2] for a, b in at)
            if ok:
                found.append([x, y])
    return found


def flat(p):
    """The size of one opening."""
    a = p.own[0]
    return [pi * a * a / 4, a * a, sqrt(3) / 2 * a * a, (a - p.own[-1]) * p.own[-1] + pi * p.own[-1] ** 2 / 4][p.kind]


def grille(p):
    body, high = (cylinder(*p.round), p.round[1]) if p.round else (box(p.size), p.size[2])
    corners, r = reach(p.kind, p.own)
    low, tall = (high - p.depth, p.depth + 2) if p.depth else (-1, high + 2)
    c, s, tools = cos(radians(p.turn)), sin(radians(p.turn)), []
    for x, y in p.places:
        at = [(x + a * c - b * s, y + a * s + b * c, low) for a, b in corners]
        if p.kind == 1:
            at = [at[0], at[1], at[3], at[2]]
        if r:
            tool = [cylinder(r, tall, q) for q in at]
            if p.kind == 3:
                w = [(-s * r, c * r), (s * r, -c * r)]
                side = [(at[0][0] + w[0][0], at[0][1] + w[0][1], low), (at[1][0] + w[0][0], at[1][1] + w[0][1], low),
                        (at[1][0] + w[1][0], at[1][1] + w[1][1], low), (at[0][0] + w[1][0], at[0][1] + w[1][1], low)]
                tool.append(extrude(polygon(side), tall))
            tools.append(join(*tool))
        else:
            tools.append(extrude(polygon(at), tall))
    return cut(body, *tools)


def case(name, why, **given):
    g = {**dict(size=[60, 40, 3], round=[], kind=0, own=[4], start=[30, 20], step=[6, 6], shifted=0, turn=0,
                field=[0, 0, 60, 40], margin=2, depth=0), **given}
    g['places'] = fits(g)

    def formula(p):
        whole, high = (pi * p.round[0] ** 2 * p.round[1], p.round[1]) if p.round else (p.size[0] * p.size[1] * p.size[2], p.size[2])
        return {'volume': whole - len(p.places) * flat(p) * (p.depth or high)}
    return Case(name, why, g, occt=grille, scad=TEXT, formula=formula, fn=(24, 48, 96))


HONEY = [6, 6 * sqrt(3) / 2]
CASES = [
    case('holes', 'Rows of round holes in a plate.'),
    case('shifted', 'Every second row is shifted.', step=[6, 5.25], shifted=1),
    case('honeycomb', 'Six-sided holes with six neighbours each.', kind=2, own=[5], step=HONEY, shifted=1),
    case('honeycomb_in_a_circle', 'The same in a round field.', kind=2, own=[5], step=HONEY, shifted=1, round=[25, 4],
         start=[0, 0], field=[0, 0, 22], margin=0.5),
    case('squares', 'Square holes that nearly touch.', kind=1, own=[5], step=[5.5, 5.5]),
    case('slots', 'Slots with round ends.', kind=3, own=[14, 3], step=[17, 5]),
    case('turned', 'The rows run at 30 degrees.', kind=3, own=[10, 3], step=[13, 5], shifted=1, turn=30),
    case('in_a_circle', 'Round holes in a round field.', round=[25, 4], start=[0, 0], field=[0, 0, 22], step=[5, 5], own=[3]),
    case('blind', 'Openings that do not go through.', depth=2, step=[8, 8]),
    case('one', 'A field with room for a single opening.', field=[20, 10, 40, 30], margin=5),
    case('touching', 'The openings end exactly at the margin.', field=[0, 0, 60, 40], margin=6, step=[11, 12], own=[4],
         start=[30, 20]),
    case('margin_none', 'Without a margin the outermost ones touch the field.', field=[8, 8, 52, 32], margin=0, step=[8, 5],
         own=[4]),
]
