# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Solids of even thickness that become sheet metal: the folded sheet, whose sharp edges have got a radius.

Our side gets the solid with sharp edges. The judges build what has to come out of it: the outer and inner faces of the
walls stay where they are, each sharp edge is rounded with the inner radius `r` inside and `r + t` outside, and arcs that
the solid has already stay. Profiles are lines and arcs as in `sheet-metal-contour.py`, whose builders are used here with
the radius `r`. Boxes are a floor and four walls whose upright edges are open.
"""
import importlib
import math

from judge import Case
from occt import box, cut, cylinder

from ops.sheet_metal_help import SCAD_LIB, edge_place, fuse, numbers, occ, scad, walk

contour = importlib.import_module('ops.sheet-metal-contour')
L = contour.L


def profile(name, why, line, **given):
    p = dict(kind='profile', t=2.0, r=3.0, radius=3.0, left=True, reach=[0.0, 30.0], line=line)
    p.update(given)
    p['radius'] = p['r']
    return Case(name, why, p, occt=contour.occ_shape, scad=contour.scad_text(p), formula=contour.by_hand)


# A box: the outer size x, y, z; the walls end `free` before the upright edges

def walls(p):
    (x, y, z), t, r, free = p['size'], p['t'], p['r'], p['free']
    pieces = walk(t, [[90, r, z - r - t]])
    corners = [(0, 0), (x, 0), (x, y), (0, y)]
    sides = [(corners[i], corners[(i + 1) % 4]) for i in range(4)]
    return [(pieces, edge_place(a, b, r + t), free, math.dist(a, b) - free) for a, b in sides]


def floor(p):
    (x, y, _), m, free = p['size'], p['t'] + p['r'], p['free']
    return [((x - 2 * m, y - 2 * free, p['t']), (m, free, 0)), ((x - 2 * free, y - 2 * m, p['t']), (free, m, 0))]


def occt_box(p):
    p = dict(vars(p))
    body = fuse([box(size, at) for size, at in floor(p)] + [occ(p['t'], *w) for w in walls(p)])
    for x, y, radius in p['holes']:
        body = cut(body, cylinder(radius, p['t'] + 2, (x, y, -1)))
    return body


def scad_box(p):
    text = SCAD_LIB + 'difference() {\nunion() {\n'
    text += ''.join('translate(%s) cube(%s);\n' % (numbers(at), numbers(size)) for size, at in floor(p))
    text += '\n'.join(scad(p['t'], *w) for w in walls(p)) + '\n}\n'
    return text + ''.join('translate([%r, %r, -1]) cylinder(r = %r, h = t + 2);\n' % tuple(h) for h in p['holes']) + '}'


def box_by_hand(p):
    p = dict(vars(p))
    (x, y, z), t, r, free = p['size'], p['t'], p['r'], p['free']
    m = r + t
    flat = x * y - 4 * free ** 2 - 2 * (x + y - 4 * free) * m - sum(math.pi * h[2] ** 2 for h in p['holes'])
    wall = math.pi / 2 * (r + t / 2) + z - m
    return {'volume': t * (flat + 2 * (x + y - 4 * free) * wall), 'bodies': 1}


def open_box(name, why, size, **given):
    p = dict(kind='box', t=1.5, r=1.0, size=size, free=4.0, holes=[[30.0, 20.0, 5.0]])
    p.update(given)
    return Case(name, why, p, occt=occt_box, scad=scad_box(p), formula=box_by_hand)


CASES = [
    profile('angle', 'An angle with sharp edges gets one bend.', L((0, 0), (40, 0), (40, 30))),
    profile('angle_outside', 'The same with the thickness on the other side of the line: the inner edge is the line.',
            L((0, 0), (40, 0), (40, 30)), left=False),
    profile('blunt', 'Walls at 135 degrees: a bend by 45.', L((0, 0), (40, 0), (65, 25))),
    profile('acute', 'Walls at 45 degrees: a bend by 135, far from the sharp edge.', L((0, 0), (50, 0), (20, 30))),
    profile('channel', 'A channel: two bends the same way.', L((0, 25), (0, 0), (50, 0), (50, 25))),
    profile('zed', 'A Z: the second bend turns against the first.', L((0, 0), (30, 0), (30, 25), (60, 25))),
    profile('hat', 'A hat: four bends.', L((0, 0), (20, 0), (20, 25), (55, 25), (55, 0), (75, 0)), r=1.5),
    profile('thick', 'A plate of 8 mm with a radius smaller than it is thick.', L((0, 0), (60, 0), (60, 50)), t=8.0,
            r=2.0),
    profile('thin', 'Sheet of half a millimetre.', L((0, 0), (30, 0), (30, 20)), t=0.5, r=0.5),
    profile('kept_arc', 'A solid that is round already keeps its radius of 10 on the inner side.',
            [*L((0, 0), (30, 0)), [1, 30, 12, 12.0, -90, 0], *L((42, 12), (42, 40))]),
    profile('arc_and_edge', 'A round bend that stays and a sharp edge that gets the radius.',
            [*L((0, 0), (30, 0)), [1, 30, 12, 12.0, -90, 0], *L((42, 12), (42, 40), (70, 40))]),
    profile('far', 'Far from the origin and with walls that no axis runs along.',
            L((500, 300), (530, 320), (510, 355)), reach=[1000.0, 1040.0]),
    open_box('box', 'A box without a lid, open at its upright edges, with a hole in its floor.', [60.0, 40.0, 20.0]),
    open_box('box_large', 'A flat tray with two holes.', [200.0, 120.0, 15.0], t=1.0, r=2.0, free=3.0,
             holes=[[40.0, 40.0, 8.0], [150.0, 70.0, 20.0]]),
]
