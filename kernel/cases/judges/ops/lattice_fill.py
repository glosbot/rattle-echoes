# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lattice fill: round bars inside a body, with and without a solid skin."""
import itertools
from math import floor, pi, sqrt

from judge import Case
from occt import box, common, cut, sphere, torus
from ops.lattice_bars import SCAD_BAR, joined, lattice_bars, solids_of, straightened

# `body` is a word: `ball` (radius `r`, at the origin), `block` (`size`, a corner at the origin), `ring` (`R` to the
# middle of the tube, `r` of the tube, about z). The bars are either the parameter `bars`, one row each as in
# lattice_bars.py, or the cells `kind` `cell` `radius`, repeated without end with a corner of a cell at the origin.
# The result is the body in common with the bars, joined with the body minus the body made smaller by `skin` on all
# sides (0: no skin). OpenCascade builds it as the body minus (the smaller body minus the bars): the same set.


def shapes(p):
    """The body and, when there is a skin, the body made smaller by it."""
    skin = p.skin
    if p.body == 'ball':
        return sphere(p.r), skin and sphere(p.r - skin)
    if p.body == 'ring':
        return torus(p.R, p.r), skin and torus(p.R, p.r - skin)
    return box(p.size), skin and box([s - 2 * skin for s in p.size], [skin] * 3)


def limits(p):
    """The box around the body."""
    if p.body == 'ball':
        return [-p.r] * 3, [p.r] * 3
    if p.body == 'ring':
        return [-p.R - p.r, -p.R - p.r, -p.r], [p.R + p.r, p.R + p.r, p.r]
    return [0, 0, 0], p.size


def bars_of(p):
    """The bars of the case; of a lattice without end those that can reach into the box around the body."""
    if hasattr(p, 'bars'):
        return p.bars
    low, high = limits(p)
    first = [floor((x - p.radius) / c) - 1 for x, c in zip(low, p.cell)]
    last = [floor((x + p.radius) / c) + 2 for x, c in zip(high, p.cell)]
    return [b for b in lattice_bars(p.kind, p.cell, first, last, p.radius)
            if all(min(b[a], b[a + 3]) - p.radius < high[a] and max(b[a], b[a + 3]) + p.radius > low[a]
                   for a in range(3))]


def filled(p):
    body, inner = shapes(p)
    net = joined(bars_of(p))
    return cut(body, cut(inner, net)) if p.skin else common(body, net)


def filled_bar_by_bar(p):
    """The same, the bars taken away one after the other. With one solid of all of them OpenCascade loses the bars of
    `ball_own_bars_skin` and leaves the bare skin."""
    body, inner = shapes(p)
    return cut(body, cut(inner, *solids_of(straightened(bars_of(p)))))


SCAD_BODY = {
    'ball': ('sphere(r);', 'sphere(r - skin);'),
    'ring': ('rotate_extrude() translate([R, 0]) circle(r);', 'rotate_extrude() translate([R, 0]) circle(r - skin);'),
    'block': ('cube(size);', 'translate([skin, skin, skin]) cube(size - 2 * [skin, skin, skin]);'),
}


# A bar whose two balls lie wholly outside the box around the body is given to OpenSCAD as a plain cylinder: the same
# set inside the body, and much quicker than a turned outline.
SCAD_ROD = '''
module rod(b) {
    p = [b[0], b[1], b[2]];
    d = [b[3], b[4], b[5]] - p;
    l = norm(d);
    translate(p) rotate([0, acos(d[2] / l), atan2(d[1], d[0])]) cylinder(r = b[6], h = l);
}
'''


def outside(p, r, low, high):
    return any(x + r < a or x - r > b for x, a, b in zip(p, low, high))


def scad_net(p):
    low, high = limits(p)
    rods, whole = [], []
    for b in straightened(bars_of(p)):
        plain = b[6] == b[7] and outside(b[:3], b[6], low, high) and outside(b[3:6], b[7], low, high)
        (rods if plain else whole).append([float(x) for x in b])
    return 'union() { %s }' % ' '.join(
        'for (b = %s) %s(b);' % (found, name) for found, name in ((rods, 'rod'), (whole, 'bar')) if found)


def fill_case(name, why, given, formula=None, **more):
    p = type('P', (), given)
    body, inner = SCAD_BODY[given['body']]
    net = scad_net(p)
    if given['skin']:
        text = 'difference() { %s difference() { %s %s } }' % (body, inner, net)
    else:
        text = 'intersection() { %s %s }' % (body, net)
    scad = more.pop('scad', SCAD_BAR + SCAD_ROD + text)
    more.setdefault('fn', (16, 32, 64))
    occt = more.pop('occt', filled)
    return Case(name, why, given, occt=occt, scad=scad, formula=formula, **more)


def cells(kind):
    return dict(kind=kind, cell=[10, 10, 10], radius=1.6)


def whole_cells(p):
    """A block that the cubic cells fill exactly: each cell holds 3 pi r^2 a - 8 sqrt(2) r^3."""
    a, r = p.cell[0], p.radius
    number = p.size[0] * p.size[1] * p.size[2] / a ** 3
    return {'volume': number * (3 * pi * r * r * a - 8 * sqrt(2) * r ** 3), 'bodies': 1}


CASES = [
    fill_case('ball_cubic', 'A cubic net cut by a ball: round cuts through slanted and straight bar walls.',
              dict(body='ball', r=9, skin=0, **cells('cubic')), fn=(32, 64, 128)),
    fill_case('ball_cubic_skin', 'The same with a skin: the bars run into the inside of a hollow ball.',
              dict(body='ball', r=9, skin=1.2, **cells('cubic'))),
    fill_case('ball_body_centred_skin', 'Slanted bars inside a hollow ball, joined to it along curved seams.',
              dict(body='ball', r=9, skin=1.2, **cells('body_centred')), scad=None,
              no_scad='NOT RUN: OpenSCAD 2021.01 takes more than two minutes'),
    fill_case('block_cubic_whole_cells', 'Two cells fill the block exactly, bars are halved and quartered by faces.',
              dict(body='block', size=[20, 10, 10], skin=0, **cells('cubic')), whole_cells, fn=(24, 48, 96)),
    fill_case('block_cubic', 'Faces of the block that cut bars at places that are no whole cells.',
              dict(body='block', size=[17, 13, 12], skin=0, **cells('cubic')), fn=(24, 48, 96)),
    fill_case('block_cubic_skin', 'A hollow block with a cubic net inside: flat and round faces meet in the walls.',
              dict(body='block', size=[17, 13, 12], skin=1.2, **cells('cubic'))),
    fill_case('block_body_centred', 'Slanted bars cut by the flat faces of a block leave elliptic faces.',
              dict(body='block', size=[17, 13, 12], skin=0, **cells('body_centred')), scad=None,
              no_scad='NOT RUN: in OpenSCAD 2021.01 the number of bodies changes with the number of facets'),
    fill_case('block_body_centred_skin', 'A hollow block with slanted bars that end in its walls.',
              dict(body='block', size=[17, 13, 12], skin=1.2, **cells('body_centred'))),
    fill_case('ring_cubic', 'A cubic net cut by a ring: the curve where a torus cuts a cylinder is hard.',
              dict(body='ring', R=10, r=4, skin=0, **cells('cubic')), scad=None,
              no_scad='NOT RUN: OpenSCAD 2021.01 does not converge to 0.001 % with up to 128 facets (area)'),
    fill_case('ring_cubic_skin', 'A hollow ring with a cubic net inside.',
              dict(body='ring', R=10, r=4, skin=1.2, **cells('cubic')), scad=None,
              no_scad='NOT RUN: OpenSCAD 2021.01 does not converge to 0.001 % with up to 128 facets (area)'),
    fill_case('ball_own_bars_skin', 'Bars of ones own with two radii inside a hollow ball, one ends inside.',
              dict(body='ball', r=10, skin=1, bars=[[-12, 0, 0, 12, 0, 0, 2, 2], [0, -12, 1, 0, 12, 1, 1.5, 1.5],
                                                    [0, 0, 0, 3, 4, 12, 2.5, 1]]), occt=filled_bar_by_bar),
    fill_case('block_own_bars', 'Bars of ones own that stick out of a block on several sides.',
              dict(body='block', size=[16, 12, 10], skin=0, bars=[[-3, 6, 5, 19, 6, 5, 2.5, 2.5],
                                                                  [8, -3, 4, 8, 15, 6, 2, 2],
                                                                  [2, 2, -2, 14, 10, 12, 1.5, 3]])),
]
