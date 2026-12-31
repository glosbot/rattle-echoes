# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: from a plane beside the sketch or from faces of a body, on tilted sketch planes."""
import math

import numpy as np
from OCP.BRepOffsetAPI import BRepOffsetAPI_ThruSections
from OCP.BRepTools import BRepTools
from OCP.TopoDS import TopoDS

from judge import Case
from occt import common, cut, cylinder, disc, done, extrude, join, moved, polygon, turned

# The sketch plane is turned by `tilt` degrees around `spin` through the origin and then moved to `origin`. The outline is
# a rectangle [x0, y0, x1, y1] or a circle [x, y, r] in that plane. It begins at `start` above the plane and goes `ends`
# down and up, with a taper of `degrees` for each side, outwards from the plane where it begins.
SCAD = '''
module place() translate(origin) rotate(a = tilt, v = spin) children();
'''
PLAIN = SCAD + '''
module ring(z, g) translate([0, 0, z]) linear_extrude(1e-4, center = true)
    if (len(shape) == 3) translate([shape[0], shape[1]]) circle(shape[2] + g);
    else translate([shape[0] - g, shape[1] - g]) square([shape[2] - shape[0] + 2 * g, shape[3] - shape[1] + 2 * g]);
module flat() if (len(shape) == 3) translate([shape[0], shape[1]]) circle(shape[2]);
    else translate([shape[0], shape[1]]) square([shape[2] - shape[0], shape[3] - shape[1]]);
module side(h, d, s) translate([0, 0, start]) scale([1, 1, s])
    if (d == 0) linear_extrude(h) flat();
    else if (len(shape) == 3) translate([shape[0], shape[1], 0]) cylinder(r1 = shape[2], r2 = shape[2] + h * tan(d), h = h);
    else polyhedron(concat([for (p = c(0)) [p[0], p[1], 0]], [for (p = c(h * tan(d))) [p[0], p[1], h]]),
        [[0, 1, 2, 3], [7, 6, 5, 4], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]]);
function c(g) = [[shape[0] - g, shape[1] - g], [shape[2] + g, shape[1] - g], [shape[2] + g, shape[3] + g],
    [shape[0] - g, shape[3] + g]];
place() { if (ends[1] > 0) side(ends[1], degrees[1], 1); if (ends[0] > 0) side(ends[0], degrees[0], -1); }
'''


def outline(shape, z, grow=0.0):
    if len(shape) == 3:
        return disc(shape[2] + grow, (shape[0], shape[1], z))
    x0, y0, x1, y1 = shape
    return polygon([(x0 - grow, y0 - grow, z), (x1 + grow, y0 - grow, z), (x1 + grow, y1 + grow, z),
                    (x0 - grow, y1 + grow, z)])


def placed(p, shape):
    return moved(turned(shape, p.tilt, p.spin), p.origin)


def side(p, length, degrees, sign):
    low, high = p.start, p.start + sign * length
    if degrees == 0:
        return extrude(outline(p.shape, low), (0, 0, high - low))
    maker = BRepOffsetAPI_ThruSections(True, True)
    for f in (outline(p.shape, low), outline(p.shape, high, length * math.tan(math.radians(degrees)))):
        maker.AddWire(BRepTools.OuterWire_s(TopoDS.Face_s(f)))
    return done(maker, 'loft')


def occt(p):
    down, up = p.ends
    if p.degrees == [0, 0]:
        solid = extrude(outline(p.shape, p.start - down), (0, 0, down + up))
    else:
        parts = [side(p, l, d, s) for l, d, s in ((down, p.degrees[0], -1), (up, p.degrees[1], 1)) if l > 0]
        solid = parts[0] if len(parts) == 1 else join(*parts)
    return placed(p, solid)


def area(shape):
    return math.pi * shape[2] ** 2 if len(shape) == 3 else (shape[2] - shape[0]) * (shape[3] - shape[1])


def volume(p):
    total = 0.0
    for length, degrees in zip(p.ends, p.degrees):
        t = math.tan(math.radians(degrees))
        g = lambda h: (math.pi * (p.shape[2] + h * t) ** 2 if len(p.shape) == 3 else
                       (p.shape[2] - p.shape[0] + 2 * h * t) * (p.shape[3] - p.shape[1] + 2 * h * t))
        total += length / 6 * (g(0) + 4 * g(length / 2) + g(length))
    return {'volume': total}


def given(shape, ends, start=0, tilt=0, spin=(1, 0, 0), origin=(0, 0, 0), degrees=(0, 0)):
    return dict(shape=list(shape), ends=list(ends), start=start, tilt=tilt, spin=list(spin), origin=list(origin),
                degrees=list(degrees))


RECT, DISC = [-6, -4, 9, 5], [2, 3, 5]
TILT = dict(tilt=33, spin=[1, 2, 0.5], origin=[7, -3, 11])


def case(name, why, params, **more):
    return Case(name, why, params, occt=occt, scad=PLAIN, formula=volume, **more)


# A block under the sketch plane to begin on: its top is the plane through (0, 0, level) with the normal (-slope, 0, 1)
FACES = SCAD + '''
module flat() translate([shape[0], shape[1]]) square([shape[2] - shape[0], shape[3] - shape[1]]);
h = slope;
module slab(z) multmatrix([[1, 0, 0, 0], [0, 1, 0, 0], [h, 0, 1, z], [0, 0, 0, 1]]) children();
place() intersection() {
    difference() { slab(level + length) translate([-60, -60, -80]) cube([120, 120, 80]);
                   slab(level) translate([-60, -60, -80]) cube([120, 120, 80]); }
    translate([0, 0, -200]) linear_extrude(400) flat();
}
'''


def from_slope(p):
    x0, y0, x1, y1 = p.shape
    long = extrude(outline(p.shape, -200), (0, 0, 400))
    at = lambda z: polygon([(x, y, z + p.slope * x) for x, y in ((x0 - 1, y0 - 1), (x1 + 1, y0 - 1),
                                                                (x1 + 1, y1 + 1), (x0 - 1, y1 + 1))])
    slab = extrude(at(p.level), (0, 0, p.length))
    return placed(p, common(long, slab))


def slope_case(name, why, shape, level, slope, length, **place):
    params = dict(shape=shape, level=level, slope=slope, length=length,
                  tilt=place.get('tilt', 0), spin=place.get('spin', [1, 0, 0]), origin=place.get('origin', [0, 0, 0]))
    return Case(name, why, params, occt=from_slope, scad=FACES,
                formula=lambda p: {'volume': area(p.shape) * p.length, 'faces': 6, 'edges': 12})


# A bar of radius `bar` along y around (0, 0, level): the extrusion begins on its underside, the first of it that it
# meets, and ends `length` further.
ROUND = SCAD + """
place() intersection() {
    difference() { translate([0, 0, level]) rotate([90, 0, 0]) cylinder(r = bar, h = 60, center = true);
                   translate([0, 0, level + length]) rotate([90, 0, 0]) cylinder(r = bar, h = 60, center = true); }
    translate([shape[0], shape[1], level - bar - 2]) cube([shape[2] - shape[0], shape[3] - shape[1], bar + 2]);
}
"""


def from_round(p):
    at = lambda z: cylinder(p.bar, 60, (0, -30, z), (0, 1, 0))
    long = extrude(outline(p.shape, p.level - p.bar - 2), (0, 0, p.bar + 2))
    return placed(p, common(cut(at(p.level), at(p.level + p.length)), long))


CASES = [
    case('above', 'It begins 7 mm above the sketch plane.', given(RECT, [0, 5], start=7)),
    case('below', 'It begins below the plane and crosses it.', given(RECT, [0, 9], start=-4)),
    case('behind', 'The whole body lies below the plane.', given(RECT, [0, 3], start=-12.5)),
    case('two_sides', 'To both sides of a plane beside the sketch, with different lengths.', given(RECT, [2, 6.5], start=5)),
    case('tilted', 'On a tilted sketch plane.', given(RECT, [0, 4], start=3, tilt=25, spin=[0, 1, 0], origin=[7, -3, 11])),
    case('tilted_two', 'Tilted, both sides, beginning below.', given(RECT, [3, 5], start=-2, **TILT)),
    case('tilted_round', 'A circle on a tilted plane.', given(DISC, [0, 8], start=6, **TILT), fn=(96, 192, 384)),
    case('taper', 'Sides that lean from the plane where it begins, not from the sketch.',
         given(RECT, [0, 8], start=4, degrees=(0, 10))),
    case('taper_two', 'Both ways, each with its own lean, tilted.',
         given(RECT, [4, 6], start=-3, degrees=(15, 5), **TILT)),
    case('taper_in', 'Sides that lean inwards from a plane beside.', given(RECT, [0, 5], start=2, degrees=(0, -20))),
    case('taper_round', 'A cone from a plane beside the sketch.', given(DISC, [0, 9], start=-4, degrees=(0, 8)),
         fn=(96, 192, 384)),
    case('far', 'Sketch plane and start far from the origin.', given(RECT, [1, 2], start=100, origin=[2000, -900, 400])),
    case('thin_step', 'A start of 0.001 mm and a length of 0.01 mm.', given(RECT, [0, 0.01], start=0.001)),
    slope_case('from_top', 'From the flat top of a block 10 mm above the sketch.', RECT, 10, 0, 5),
    slope_case('from_below', 'From a face below the sketch plane.', RECT, -20, 0, 4),
    slope_case('from_slope', 'From a slanted face: the end has the same slope.', RECT, 12, 0.25, 6),
    slope_case('from_slope_tilted', 'The same on a tilted sketch plane.', RECT, 12, -0.4, 3, **TILT),
    Case('from_round', 'From a round face: the underside, the first that it meets.',
         dict(shape=[-4, -3, 5, 6], level=20, bar=12, length=5, tilt=0, spin=[1, 0, 0], origin=[0, 0, 0]),
         occt=from_round, scad=ROUND, formula=lambda p: {'volume': 9 * 9 * 5}, fn=(192, 384, 768)),
]
