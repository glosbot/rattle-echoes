# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""USD: a body at its places, as the triangles, corners and matrices of a file say it."""
import os
import sys
from importlib import import_module
from math import cos, pi, radians, sin, sqrt
from types import SimpleNamespace

from judge import Case
from occt import MISSING, Refused, box, compound, cone, cut, cylinder, extrude, moved, placed, sphere, torus, turned

if not MISSING:
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Trsf

sys.path.append(os.path.dirname(__file__))
twisted = import_module('basic-bodies_twisted')

# `shape` names the body and `s` its sizes, `at` moves the body itself. Each row of `places` is a place where it stands:
# a move x y z, then a turn about x (tilt) and one about z in degrees, 1 for a mirror at the y-z plane, and a scale.
# From the body outwards: scale, mirror, tilt, turn, move.
HERE = [[0, 0, 0, 0, 0, 0, 1]]

SCAD = '''
module one() {
    if (shape == "block") cube(s);
    if (shape == "holed") difference() { cube([s[0], s[1], s[2]]); translate([s[4], s[5], -1]) cylinder(r = s[3], h = s[2] + 2); }
    if (shape == "cone") cylinder(r1 = s[0], r2 = s[1], h = s[2]);
    if (shape == "ball") sphere(s[0]);
    if (shape == "ring") rotate_extrude() translate([s[0], 0]) circle(s[1]);
    if (shape == "hollow") difference() { cube([s[0], s[1], s[2]]); translate([s[0] / 2, s[1] / 2, s[2] / 2]) sphere(s[3]); }
    if (shape == "step") { cube([s[0], s[1], s[2]]); cube([s[3], s[1], s[2] + s[4]]); }
}
for (p = places) translate([p[0], p[1], p[2]]) rotate([p[3], 0, p[4]]) mirror([p[5], 0, 0]) scale(p[6]) translate(at) one();
'''


def one(p):
    s = p.s
    if p.shape == 'block':
        return box(s)
    if p.shape == 'holed':
        return cut(box(s[:3]), cylinder(s[3], s[2] + 2, (s[4], s[5], -1)))
    if p.shape == 'cone':
        return cylinder(s[0], s[2]) if s[0] == s[1] else cone(s[0], s[1], s[2])
    if p.shape == 'ball':
        return sphere(s[0])
    if p.shape == 'ring':
        return torus(s[0], s[1])
    if p.shape == 'hollow':
        return cut(box(s[:3]), sphere(s[3], [x / 2 for x in s[:3]]))
    if p.shape == 'step':
        # One flat outline, so that no face is in two pieces
        from occt import polygon
        a, b, c, d, e = s
        return extrude(polygon([(0, 0, 0), (a, 0, 0), (a, 0, c), (d, 0, c), (d, 0, c + e), (0, 0, c + e)]), (0, b, 0))
    if p.shape == 'twisted':
        size = dict(bottom=[s[0], s[0]], top=[s[0], s[0]], shift=[0, 0], height=s[1], turn=s[2])
        return twisted.ruled(SimpleNamespace(**size, **twisted.place.PLAIN))
    if p.shape == 'half_tube':
        arc = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), float(s[0])), 0.0, pi).Edge()
        return extrude(arc, (0, 0, s[1]))
    raise ValueError(p.shape)


def there(p):
    body, all_ = moved(one(p), p.at), []
    for x, y, z, tilt, turn, mirror, scale in p.places:
        if scale <= 0:
            raise Refused('a place that leaves nothing of the body')
        change = gp_Trsf()
        change.SetScale(gp_Pnt(0, 0, 0), float(scale))
        new = placed(body, change)
        if mirror:
            change = gp_Trsf()
            change.SetMirror(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(1, 0, 0)))
            new = placed(new, change)
        all_.append(moved(turned(turned(new, tilt, (1, 0, 0)), turn), (x, y, z)))
    return all_[0] if len(all_) == 1 else compound(all_)


def by_hand(p):
    """Volume and area of one body by the usual formulas, times the squares and cubes of the scales; its centre at each
    place, weighed."""
    s, kind = p.s, p.shape
    middle = None
    if kind == 'block':
        a, b, c = s
        v, f, middle = a * b * c, 2 * (a * b + b * c + c * a), (a / 2, b / 2, c / 2)
    elif kind == 'holed':
        a, b, c, r, x, y = s
        v, f = a * b * c - pi * r * r * c, 2 * (a * b + b * c + c * a) - 2 * pi * r * r + 2 * pi * r * c
        middle = [(a * b * c * m - pi * r * r * c * q) / v for m, q in ((a / 2, x), (b / 2, y), (c / 2, c / 2))]
    elif kind == 'cone':
        a, b, h = s
        v, f = pi * h * (a * a + a * b + b * b) / 3, pi * (a + b) * sqrt(h * h + (a - b) ** 2) + pi * (a * a + b * b)
        middle = (0, 0, h * (a * a + 2 * a * b + 3 * b * b) / 4 / (a * a + a * b + b * b))
    elif kind == 'ball':
        v, f, middle = 4 / 3 * pi * s[0] ** 3, 4 * pi * s[0] ** 2, (0, 0, 0)
    elif kind == 'ring':
        v, f, middle = 2 * pi ** 2 * s[0] * s[1] ** 2, 4 * pi ** 2 * s[0] * s[1], (0, 0, 0)
    elif kind == 'hollow':
        a, b, c, r = s
        v, f = a * b * c - 4 / 3 * pi * r ** 3, 2 * (a * b + b * c + c * a) + 4 * pi * r * r
        middle = (a / 2, b / 2, c / 2)
    elif kind == 'step':
        a, b, c, d, e = s
        v, f = (a * c + d * e) * b, 2 * (a * c + d * e) + 2 * b * (a + c + e)
        middle = [(a * c * m + d * e * q) * b / v for m, q in ((a / 2, d / 2), (b / 2, b / 2), (c / 2, c + e / 2))]
    elif kind == 'twisted':
        # Squares that turn while they rise, their sides straight: the cross-section is that of `by_hand` there
        a, h, w = s[0], s[1], radians(s[2])
        v, f, middle = h * a * a * (4 + 2 * cos(w)) / 6, None, (0, 0, h / 2)
    elif kind == 'half_tube':
        r, h = s
        v, f, middle = None, pi * r * h, (0, 2 * r / pi, h / 2)
    spots, weights = [], []
    for x, y, z, tilt, turn, mirror, scale in p.places:
        u, q, w = (scale * (m + o) for m, o in zip(middle, p.at))
        u = -u if mirror else u
        q, w = q * cos(radians(tilt)) - w * sin(radians(tilt)), q * sin(radians(tilt)) + w * cos(radians(tilt))
        u, q = u * cos(radians(turn)) - q * sin(radians(turn)), u * sin(radians(turn)) + q * cos(radians(turn))
        spots.append((x + u, y + q, z + w))
        weights.append(scale ** (2 if v is None else 3))
    found = {'centre': [sum(w * p_[k] for w, p_ in zip(weights, spots)) / sum(weights) for k in range(3)]}
    if v is not None:
        found.update(volume=v * sum(q[6] ** 3 for q in p.places), bodies=len(p.places),
                     cavities=len(p.places) if kind == 'hollow' else 0)
    if f is not None:
        found['area'] = f * sum(q[6] ** 2 for q in p.places)
    return found


def case(name, why, shape, s, at=(0, 0, 0), places=HERE, **more):
    more = more or dict(scad=SCAD, formula=by_hand)
    return Case(name, why, dict(shape=shape, s=s, at=list(at), places=places), occt=there, **more)


DIGITS = dict(formula=by_hand, no_scad='it writes six digits, too few so far away')
THREE = [[0, 0, 0, 0, 0, 0, 1], [90, 0, 0, 0, 90, 0, 1], [0, 60, 10, 35, 20, 0, 1]]
CASES = [
    case('block', 'Eight corners and twelve triangles.', 'block', [40, 30, 10]),
    case('holed', 'A block with a hole: a face with a border inside, and a wall that looks inwards.',
         'holed', [40, 30, 10, 6, 14, 16]),
    case('cylinder', 'A round face that meets itself.', 'cone', [8, 8, 25]),
    case('cone_with_tip', 'All triangles of the side meet in one point.', 'cone', [12, 0, 20]),
    case('cone_without_tip', 'A cone cut off.', 'cone', [12, 5, 20]),
    case('ball', 'A face without a border.', 'ball', [15]),
    case('ring', 'A face that meets itself in both ways.', 'ring', [20, 6]),
    case('hollow', 'A skin within the body that looks into the hollow.', 'hollow', [40, 40, 40, 15]),
    case('sheet', 'A surface body: half a tube, seen from both sides.', 'half_tube', [12, 30],
         formula=by_hand, no_scad='it has no sheets'),
    case('spline_faces', 'Free faces: a square that turns while it rises.', 'twisted', [20, 30, 40],
         formula=by_hand, no_scad='judged in basic-bodies_twisted, where the same body is built from a net'),
    case('three_places', 'One mesh that stands in three places, turned and tilted.', 'holed', [40, 30, 10, 6, 14, 16],
         places=THREE),
    case('mirrored', 'A mirrored place turns the triangles inside out unless the reader and the file agree.',
         'step', [30, 20, 6, 9, 14], places=[[0, 0, 0, 0, 0, 0, 1], [-5, 0, 0, 0, 0, 1, 1]]),
    case('mirrored_round', 'Mirrored, tilted and turned, with a hole beside the middle.', 'holed', [40, 30, 10, 6, 14, 16],
         places=[[7, -3, 5, 30, 50, 1, 1]]),
    case('larger_and_smaller', 'Places that enlarge and shrink.', 'ball', [10],
         places=[[0, 0, 0, 0, 0, 0, 1.2], [40, 0, 0, 0, 0, 0, 0.25]]),
    case('far_body', '5 m and more from the origin: 32 bits would move its corners by 0.0005 mm.', 'holed',
         [40, 30, 10, 6, 14, 16], at=(5000.25, -7000.5, 12000.125), **DIGITS),
    case('far_place', 'The same distance as a place.', 'holed', [40, 30, 10, 6, 14, 16],
         places=[[5000.25, -7000.5, 12000.125, 0, 30, 0, 1]], **DIGITS),
    case('tiny', 'A tenth of a millimetre.', 'holed', [0.4, 0.3, 0.1, 0.06, 0.14, 0.16], **DIGITS),
    case('tiny_on_huge', 'A hole of 1 mm in a plate of 3 m.', 'holed', [3000, 2000, 10, 0.5, 14, 16], **DIGITS),
    case('no_size', 'A place that shrinks the body to nothing is refused.', 'block', [40, 30, 10],
         places=[[0, 0, 0, 0, 0, 0, 0]], refused=True),
]
