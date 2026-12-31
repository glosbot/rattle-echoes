# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Clashes of the parts of an assembly: the solids that two parts share, and counts of those that only touch or are near.

A part is a row of numbers: kind, three sizes, the place x y z, a turn about z in degrees, and 1 for a mirror at x = 0
before the turn. Kinds: 0 a box (sizes) from its corner, 1 a cylinder (radius, height, axis 0 z, 1 x, 2 y) from its
end, 2 a ball (radius), 3 a ring (radius, tube, axis), 4 a tube (radius, bore, height) along z, 5 a cone (radius, radius
at the top, height) along z."""
import math

from judge import Case
from occt import (box, common, compound, cone, cut, cylinder, distance, mirrored, moved, sphere, torus, turned)

AXES = ((0, 0, 1), (1, 0, 0), (0, 1, 0))


def shape(p):
    kind, a, b, c = int(p[0]), p[1], p[2], p[3]
    if kind == 0:
        return box((a, b, c))
    if kind == 1:
        return cylinder(a, b, up=AXES[int(c)])
    if kind == 2:
        return sphere(a)
    if kind == 3:
        return torus(a, b, up=AXES[int(c)])
    if kind == 4:
        return cut(cylinder(a, c), cylinder(b, c + 2, origin=(0, 0, -1)))
    return cone(a, b, c)


def part(p):
    made = shape(p)
    if p[8]:
        made = mirrored(made, (1, 0, 0))
    if p[7]:
        made = turned(made, p[7])
    return moved(made, p[4:7])


def volume_of(made):
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(made, props)
    return props.Mass()


def shared(p):
    """The solids that pairs of parts share, as one compound."""
    bodies = [part(q) for q in p.parts]
    found = []
    for i in range(len(bodies)):
        for j in range(i + 1, len(bodies)):
            both = common(bodies[i], bodies[j])
            if volume_of(both) > 1e-9:
                found.append(both)
    return found[0] if len(found) == 1 else compound(found)


def touching_area(a, b):
    """The area that faces of two parts have in common."""
    from occt import faces, surface_of
    total = 0.0
    for one in faces(a):
        for two in faces(b):
            try:
                total += surface_of(common(one, two)).Mass()
            except Exception:
                pass
    return total


def counted(p):
    """How many pairs overlap, touch or are nearer than the clearance, the smallest such gap and the area in touch."""
    bodies = [part(q) for q in p.parts]
    overlaps, touches, near, gaps, area = 0, 0, 0, [], 0.0
    for i in range(len(bodies)):
        for j in range(i + 1, len(bodies)):
            if volume_of(common(bodies[i], bodies[j])) > 1e-9:
                overlaps += 1
                continue
            gap = distance(bodies[i], bodies[j])
            if gap < 1e-6:
                touches += 1
                area += touching_area(bodies[i], bodies[j])
            elif gap < p.clearance:
                near += 1
                gaps.append(gap)
    return {'overlaps': overlaps, 'touches': touches, 'near': near, 'distance': min(gaps, default=0.0), 'area': area}


SCAD = '''
module shape(p) {
    if (p[0] == 0) cube([p[1], p[2], p[3]]);
    if (p[0] == 1) axis(p[3]) cylinder(r = p[1], h = p[2]);
    if (p[0] == 2) sphere(r = p[1]);
    if (p[0] == 3) axis(p[3]) rotate_extrude() translate([p[1], 0]) circle(r = p[2]);
    if (p[0] == 4) difference() {
        cylinder(r = p[1], h = p[3]);
        translate([0, 0, -1]) cylinder(r = p[2], h = p[3] + 2);
    }
    if (p[0] == 5) cylinder(r1 = p[1], r2 = p[2], h = p[3]);
}
module axis(a) {
    if (a == 0) children();
    if (a == 1) rotate([0, 90, 0]) children();
    if (a == 2) rotate([-90, 0, 0]) children();
}
module part(p) {
    translate([p[4], p[5], p[6]]) rotate([0, 0, p[7]]) {
        if (p[8] == 1) mirror([1, 0, 0]) shape(p);
        if (p[8] == 0) shape(p);
    }
}
for (i = [0 : len(parts) - 1], j = [0 : len(parts) - 1])
    if (j > i) intersection() { part(parts[i]); part(parts[j]); }
'''


def row(kind, a=0, b=0, c=0, at=(0, 0, 0), turn=0, mirror=0):
    return [kind, a, b, c, *at, turn, mirror]


def box_(size, at=(0, 0, 0), **more):
    return row(0, *size, at=at, **more)


def rod(r, h, at=(0, 0, 0), axis=0, **more):
    return row(1, r, h, axis, at=at, **more)


def ball(r, at=(0, 0, 0)):
    return row(2, r, at=at)


def ring(r, tube, at=(0, 0, 0), axis=0):
    return row(3, r, tube, axis, at=at)


def overlap(name, why, parts, formula=None, **more):
    return Case(name, why, dict(parts=parts), occt=shared, scad=SCAD, formula=formula, **more)


def numbers(name, why, parts, clearance, formula=None):
    return Case(name, why, dict(parts=parts, clearance=clearance), occt=counted,
                no_scad='OpenSCAD measures nothing but volumes', formula=formula)


def lens(r, d):
    return math.pi * (4 * r + d) * (2 * r - d) ** 2 / 12


CASES = [
    overlap('balls_share_a_lens', 'Two balls: the common solid has two round faces and one circle.',
            [ball(10), ball(10, (0, 0, 12))], lambda p: {'volume': lens(10, 12)}, fn=(96, 192, 384)),
    overlap('blocks', 'Two blocks that overlap in a corner: flat faces and straight edges.',
            [box_((10, 10, 10)), box_((8, 9, 7), (6, 5, 4))], lambda p: {'volume': 4 * 5 * 6}),
    overlap('turned_blocks', 'A block that is turned by 30 degrees into another one.',
            [box_((20, 20, 5)), box_((8, 8, 9), (12, 3, -2), turn=30)]),
    overlap('crossing_rods', 'Two rods that cross at a right angle share the solid of Steinmetz.',
            [rod(4, 20, (0, 0, -10)), rod(4, 20, (-10, 0, 0), axis=1)], lambda p: {'volume': 16 * 4 ** 3 / 3}),
    overlap('thick_shaft', 'A shaft 0.02 mm thicker than its bearing: a thin tube is what they share.',
            [row(4, 9, 5.02, 10), rod(5.04, 20, (0, 0, -5))],
            lambda p: {'volume': math.pi * (5.04 ** 2 - 5.02 ** 2) * 10}),
    overlap('ball_inside', 'A ball wholly inside a block shares all of itself.',
            [box_((30, 30, 30)), ball(4, (15, 14, 13))], lambda p: {'volume': 4 / 3 * math.pi * 64}),
    overlap('ring_through_block', 'A ring that runs through a block: two pieces of its tube.',
            [ring(10, 2, (0, 0, 0)), box_((8, 30, 8), (-4, -15, -4))], fn=(96, 192, 384)),
    overlap('far_from_origin', 'Balls far from the origin: no digits may be lost.',
            [ball(10, (1000, -2000, 3000)), ball(10, (1000, -2000, 3012))],
            lambda p: {'volume': lens(10, 12)}, fn=(96, 192, 384)),
    overlap('tiny_on_huge', 'A pin of 0.5 mm that sinks 0.2 mm into a plate of 500 mm.',
            [box_((500, 500, 10)), rod(0.25, 2, (123.4, 56.7, 9.8))], lambda p: {'volume': math.pi / 16 * 0.2}),
    overlap('mirrored_cone', 'A mirrored copy of a cone on a block: the turned-round triangles stay right.',
            [box_((10, 10, 3), (-8, -5, -1)), row(5, 4, 1, 8, at=(1, 0, 0), mirror=1)]),
    overlap('assembly_of_five', 'Five parts of which three pairs overlap and others stay apart.',
            [box_((30, 10, 4)), rod(2, 12, (5, 5, -4)), rod(2, 12, (25, 5, -4)), ball(3, (15, 5, 6)),
             box_((4, 4, 4), (40, 0, 0))],
            lambda p: {'volume': 2 * math.pi * 4 * 4 + math.pi * 1 * 1 * (3 * 3 - 1) / 3, 'bodies': 3},
            fn=(96, 192, 384)),
    numbers('pin_on_plate', 'A pin that stands on a plate touches it on a disc.',
            [box_((20, 20, 2), (-10, -10, -2)), rod(3, 8)], 0.5,
            lambda p: {'overlaps': 0, 'touches': 1, 'near': 0, 'distance': 0, 'area': 9 * math.pi}),
    numbers('rod_on_plate', 'A rod that lies on a plate touches it in a line.',
            [box_((20, 20, 2), (-10, -10, -2)), rod(4, 12, (-6, 0, 4), axis=1)], 0.5,
            lambda p: {'overlaps': 0, 'touches': 1, 'near': 0, 'distance': 0, 'area': 0}),
    numbers('shaft_in_bearing', 'A shaft with 0.02 mm clearance is near, and not in touch.',
            [row(4, 9, 5.02, 10), rod(5, 20, (0, 0, -5))], 0.05,
            lambda p: {'overlaps': 0, 'touches': 0, 'near': 1, 'distance': 0.02, 'area': 0}),
    numbers('linked_rings', 'Two rings that hang in each other without touching.',
            [ring(10, 2), ring(10, 2, (10, 0, 0), axis=2)], 7,
            lambda p: {'overlaps': 0, 'touches': 0, 'near': 1, 'distance': 6, 'area': 0}),
    numbers('balls_apart', 'Balls farther apart than the clearance are not listed.',
            [ball(2), ball(2, (9, 0, 0))], 3,
            lambda p: {'overlaps': 0, 'touches': 0, 'near': 0, 'distance': 0, 'area': 0}),
    numbers('faces_on_each_other', 'Blocks that stand face on face touch on a part of the face.',
            [box_((10, 10, 10)), box_((10, 10, 10), (10, 4, 0))], 0.5,
            lambda p: {'overlaps': 0, 'touches': 1, 'near': 0, 'distance': 0, 'area': 60}),
    Case('empty_part', 'A part without any shape is refused.', dict(parts=[box_((1, 1, 1))]),
         occt=lambda p: {'distance': distance(part(p.parts[0]), compound([]))}, refused=True),
]
