# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Roundings that reach farther than the faces beside their edge: over faces, holes, pins, walls and ledges."""
import math
from math import pi

from judge import Case
from occt import box, common, cut, cylinder, join, polygon, extrude, moved, turned

# The rule under test: the rounding stays the surface that the ball leaves between both faces as if they went on without
# end, and whatever else the body has there stays as it is. So the judges get the body the second way: the plain body is
# rounded first, and the hole, pin or wall is made afterwards. The rounding is a tool made of a square prism and a
# cylinder, because OpenCascade's own rounding drops or refuses the faces beside these edges.

X, Y, Z = 40, 30, 20                # the block: x along the edge, the edge at y = 0 and z = Z
AREA = 1 - pi / 4                   # what a ball of radius 1 leaves in a corner of 90 degrees
LEDGE = 40 * 30 * 5 + 40 * 5 * 15   # a floor of 5 with a wall of 5 along y = 0, up to z = 20; inner edge y = 5, z = 5


def depth(d, r):
    """How far below the face the rounding lies, at the distance d from the other face."""
    return r - math.sqrt(max(r * r - (r - d) ** 2, 0.0)) if 0 <= d < r else 0.0


def integral(a, b, f, steps=20000):
    if b <= a:
        return 0.0
    h = (b - a) / steps
    return sum((f(a + i * h) + 4 * f(a + (i + .5) * h) + f(a + (i + 1) * h)) * h / 6 for i in range(steps))


def over_disc(cy, big, r, edge=0.0):
    """The integral of `depth` over a disc with its centre at y = cy, from the edge on."""
    at = lambda y: math.acos(max(-1.0, min(1.0, (cy - y) / big)))
    first, last = at(max(edge, cy - big)), at(min(edge + r, cy + big))
    return integral(first, last, lambda t: 2 * (big * math.sin(t)) ** 2 * depth(cy - big * math.cos(t) - edge, r))


def disc_part(cy, big):
    """The area of a disc on the side y >= 0."""
    if cy >= big:
        return pi * big * big
    half = math.acos(-cy / big)
    return big * big * (half - math.sin(half) * math.cos(half))


# ---- the tools ----

def outer_tool(r, grow=0.0):
    """What the rounding takes from the edge y = 0, z = Z."""
    square = box((X + 2, r + 1, r), (-1, -1, Z - r))
    return cut(square, cylinder(r, X + 4, (-2, r, Z - r), (1, 0, 0)))


def inner_tool(r, y, z):
    """What the rounding adds at the inner edge at y and z, the material below z and before y."""
    square = box((X, r, r), (0, y, z))
    return cut(square, cylinder(r, X + 4, (-2, y + r, z + r), (1, 0, 0)))


SCAD_TOOLS = '''
X = 40; Y = 30; Z = 20;
module along_x(y, z, r, x0, h) { translate([x0, y, z]) rotate([0, 90, 0]) cylinder(r = r, h = h); }
module outer(r) {
    difference() { translate([-1, -1, Z - r]) cube([X + 2, r + 1, r]); along_x(r, Z - r, r, -2, X + 4); }
}
module inner(r, y, z) {
    difference() {
        translate([0, y - 0.02, z - 0.02]) cube([X, r + 0.02, r + 0.02]);
        along_x(y + r, z + r, r, -2, X + 4);
    }
}
module rounded(r) { difference() { cube([X, Y, Z]); outer(r); } }
module ledge() { union() { cube([40, 30, 5]); cube([40, 5, 20]); } }
'''


block = lambda: box((X, Y, Z))
ledge = lambda: join(box((40, 30, 5)), box((40, 5, 20)))
rounded = lambda r: cut(block(), outer_tool(r))


def plain_formula(volume):
    return {'volume': volume, 'bodies': 1}


def sharp_formula(p):
    return plain_formula(X * Y * Z - AREA * p.r ** 2 * X)


# ---- a) faces that the ball covers ----

turn_of = lambda p, shape: turned(shape, p.angle, p.axis) if hasattr(p, 'axis') else shape


def covered(name, why, r, **more):
    """A bevel or a step along the edge that is gone when the ball has rolled over it."""
    return Case(name, why, dict(r=r, **more), occt=lambda p: turn_of(p, rounded(p.r)),
                scad=SCAD_TOOLS + ('rotate(a = angle, v = axis) rounded(r);' if 'axis' in more else 'rounded(r);'),
                formula=sharp_formula)


def step_partly(p):
    """A step of 1 along the edge and a ball that does not clear it: the tread goes on into the rounding."""
    stepped = cut(block(), box((X + 2, 2, 2), (-1, -1, Z - 1)))
    above = box((X + 4, 20, 5), (-2, -2, Z - 1))
    return cut(stepped, common(moved(outer_tool(p.r), (0, 1, 0)), above))


def step_partly_formula(p):
    lost = integral(0, 1, lambda d: depth(d, p.r))
    return plain_formula(X * Y * Z - X * (1 + lost))


def bevel_small(p):
    """The bevel stays: its upper edge is one of 135 degrees."""
    whole = cut(block(), extrude(polygon([(-1, -1, Z - 3), (-1, 3, Z + 1), (-1, -1, Z + 1)]), (X + 2, 0, 0)))
    r, t = p.r, p.r * math.tan(pi / 8)
    u = math.sqrt(.5)
    centre = (2 + t, Z - r)
    ring = [(centre[0], Z), (2 - t * u, Z - t * u), (2 - 1, Z + 1)]
    wedge = extrude(polygon([(-1, 2 - t * u, Z - t * u), (-1, 2 - t * u, Z + 1), (-1, centre[0], Z + 1),
                             (-1, centre[0], Z), (-1, 2, Z - 3 * t)]), (X + 2, 0, 0))
    return cut(whole, cut(wedge, cylinder(r, X + 4, (-2, *centre), (1, 0, 0))))


def bevel_small_formula(p):
    return plain_formula(X * Y * Z - 2 * X - p.r ** 2 * (math.tan(pi / 8) - pi / 8) * X)


BEVEL_SMALL_SCAD = SCAD_TOOLS + '''
t = r * tan(22.5); u = sqrt(0.5); n = $fn / 8;
c = [2 + t, Z - r];
arc = [for (k = [0:n]) c + r * [cos(135 - 45 * k / n), sin(135 - 45 * k / n)]];
section = concat([[0, 0], [30, 0], [30, Z]], [for (k = [n:-1:0]) arc[k]], [[0, Z - 2]]);
rotate([90, 0, 90]) linear_extrude(X) polygon(section);
'''


def strip(p):
    """The face beside the edge is a strip 3 wide, and behind it the block goes on 2 lower."""
    low = box((X, Y, Z - 2))
    if p.r <= 3:
        whole = join(low, box((X, 3, Z)))
        return cut(whole, outer_tool(p.r))
    return cut(low, moved(outer_tool(p.r), (0, 0, -2)))


def strip_formula(p):
    if p.r <= 3:
        return plain_formula(X * (Y * (Z - 2) + 6) - AREA * p.r ** 2 * X)
    return plain_formula(X * Y * (Z - 2) - AREA * p.r ** 2 * X)


STRIP_SCAD = SCAD_TOOLS + '''
if (r <= 3) difference() { union() { cube([X, Y, Z - 2]); cube([X, 3, Z]); } outer(r); }
else difference() { cube([X, Y, Z - 2]); translate([0, 0, -2]) outer(r); }
'''


def strip_case(name, why, r):
    return Case(name, why, dict(r=r), occt=strip, scad=STRIP_SCAD, formula=strip_formula)


# Around a bar of radius 10 and height 20

def ring_tool(r, at):
    """What the rounding takes from the rim of radius `at` at the height Z."""
    ring = cut(cylinder(at + 1.5, r, (0, 0, Z - r)), cylinder(at - r, r, (0, 0, Z - r)))
    from occt import torus
    return cut(ring, torus(at - r, r, (0, 0, Z - r)))


bar_sharp = lambda p: cut(cylinder(10, Z), ring_tool(p.r, 10))


def bar_lost(r, at):
    """Pappus: the area of the section times the way of its centre."""
    arm = (10 - 3 * pi) / (12 - 3 * pi) * r
    return AREA * r * r * 2 * pi * (at - arm)


BAR_SCAD = '''
n = $fn / 4; Z = 20;
function arc(at) = [for (k = [0:n]) [at - r + r * cos(90 * k / n), Z - r + r * sin(90 * k / n)]];
'''


def bar_step_partly(p):
    stepped = cut(cylinder(10, Z), cut(cylinder(11, 2, (0, 0, Z - 1)), cylinder(9, 2, (0, 0, Z - 1))))
    return cut(stepped, common(ring_tool(p.r, 9), box((30, 30, 5), (-15, -15, Z - 1))))


def bar_step_partly_formula(p):
    lost = integral(0, 1, lambda d: pi * (81 - (9 - depth(d, p.r)) ** 2))
    return plain_formula(pi * 100 * Z - pi * 19 - lost)


BAR_STEP_SCAD = BAR_SCAD + '''
last = asin((r - 1) / r);                        // the angle of the arc where it meets the tread
a = [for (k = [0:n]) last + (90 - last) * k / n];
rotate_extrude() polygon(concat([[0, 0], [10, 0], [10, Z - 1]],
    [for (k = [0:n]) [9 - r + r * cos(a[k]), Z - r + r * sin(a[k])]], [[0, Z]]));
'''


# Inner edges with a bevel or a step in them

inner_sharp = lambda p: join(ledge(), inner_tool(p.r, 5, 5))
inner_sharp_formula = lambda p: plain_formula(LEDGE + AREA * p.r ** 2 * X)


def inner_step_partly(p):
    body = join(ledge(), box((40, 1, 1), (0, 5, 5)))
    return join(body, common(inner_tool(p.r, 6, 5), box((40, 30, 1), (0, 0, 5))))


def inner_step_formula(p):
    return plain_formula(LEDGE + X * (1 + integral(0, 1, lambda d: depth(d, p.r))))


INNER_SCAD = SCAD_TOOLS + 'union() { ledge(); inner(r, 5, 5); }'
INNER_STEP_SCAD = SCAD_TOOLS + '''union() {
    ledge();
    translate([0, 4.98, 4.98]) cube([40, 1.02, 1.02]);
    intersection() { inner(r, 6, 5); translate([-1, 0, 4]) cube([42, 30, 2]); }
}'''


# ---- b) holes and pins beside the edge ----

round_at = lambda p, z0, z1: cylinder(p.big, z1 - z0, (20, p.y, z0))


hole_body = lambda p: cut(rounded(p.r), round_at(p, p.bottom, Z + 5))


def hole_formula(p):
    deep = Z - max(p.bottom, 0)
    return plain_formula(X * Y * Z - AREA * p.r ** 2 * X - disc_part(p.y, p.big) * deep + over_disc(p.y, p.big, p.r))


HOLE_SCAD = SCAD_TOOLS + 'difference() { rounded(r); translate([20, y, bottom]) cylinder(r = big, h = 25 - bottom); }'


def hole(name, why, r, y=3, big=1.5, bottom=-1):
    return Case(name, why, dict(r=r, y=y, big=big, bottom=bottom), occt=hole_body, scad=HOLE_SCAD,
                formula=hole_formula)


def pin_body(p):
    """The pin is put into the rounded block from deep inside it."""
    return join(rounded(p.r), round_at(p, Z - p.r - 1, Z + 5))


def pin_formula(p):
    return plain_formula(X * Y * Z - AREA * p.r ** 2 * X + pi * p.big ** 2 * 5 + over_disc(p.y, p.big, p.r))


PIN_SCAD = SCAD_TOOLS + 'union() { rounded(r); translate([20, y, Z - r - 1]) cylinder(r = big, h = r + 6); }'


def pin(name, why, r, y=3, big=1.5):
    return Case(name, why, dict(r=r, y=y, big=big), occt=pin_body, scad=PIN_SCAD, formula=pin_formula)


def square_pin_body(p):
    return join(rounded(p.r), box((4, 4, p.r + 6), (18, 2, Z - p.r - 1)))


def square_pin_formula(p):
    volume = X * Y * Z - AREA * p.r ** 2 * X + 80 + 4 * integral(2, min(6, p.r), lambda y: depth(y, p.r))
    return plain_formula(volume)


def rod_body(p):
    """A rod that stands half before the front face, from z = 5 on past the edge."""
    return join(rounded(p.r), round_at(p, 5, 30))


def rod_formula(p):
    volume = X * Y * Z - AREA * p.r ** 2 * X + pi * p.big ** 2 * 25 - disc_part(p.y, p.big) * (Z - 5)
    return plain_formula(volume + over_disc(p.y, p.big, p.r))


def rod(name, why, r):
    return Case(name, why, dict(r=r, y=0.5, big=1.5), occt=rod_body,
                scad=SCAD_TOOLS + 'union() { rounded(r); translate([20, y, 5]) cylinder(r = big, h = 25); }',
                formula=rod_formula)


def inner_pin_body(p):
    return join(join(ledge(), inner_tool(p.r, 5, 5)), cylinder(p.big, 21, (20, p.y, 4)))


def inner_pin_formula(p):
    return plain_formula(LEDGE + AREA * p.r ** 2 * X + pi * p.big ** 2 * 20 - over_disc(p.y, p.big, p.r, 5))


def inner_hole_body(p):
    return cut(join(ledge(), inner_tool(p.r, 5, 5)), cylinder(p.big, 30, (20, p.y, -2)))


def inner_hole_formula(p):
    return plain_formula(LEDGE + AREA * p.r ** 2 * X - pi * p.big ** 2 * 5 - over_disc(p.y, p.big, p.r, 5))


def inner_round(name, why, r, made):
    body, formula, tail = ((inner_pin_body, inner_pin_formula,
                            'union() { union() { ledge(); inner(r, 5, 5); } '
                            'translate([20, y, 4]) cylinder(r = big, h = 21); }') if made == 'pin' else
                           (inner_hole_body, inner_hole_formula,
                            'difference() { union() { ledge(); inner(r, 5, 5); } '
                            'translate([20, y, -2]) cylinder(r = big, h = 30); }'))
    return Case(name, why, dict(r=r, y=8, big=1.5), occt=body, scad=SCAD_TOOLS + tail, formula=formula)


# A disc of radius 10 with three holes at its rim

def disc_holes(p):
    body = cut(cylinder(10, Z), ring_tool(p.r, 10))
    for turn in p.turns:
        a = math.radians(turn)
        body = cut(body, cylinder(1.5, Z + 10, (p.at * math.cos(a), p.at * math.sin(a), -1)))
    return body


def disc_holes_formula(p):
    c, big = p.at, 1.5
    low, high = c - big, min(10, c + big)
    mid, half = (c + big + low) / 2, (c + big - low) / 2
    top = math.acos(max(-1.0, min(1.0, (mid - high) / half)))

    def wide(t):
        rho = mid - half * math.cos(t)
        angle = 2 * math.acos(max(-1.0, min(1.0, (rho * rho + c * c - big * big) / (2 * rho * c))))
        return rho * angle * (Z - depth(10 - rho, p.r)) * half * math.sin(t)
    return plain_formula(pi * 100 * Z - bar_lost(p.r, 10) - 3 * integral(0, top, wide))


DISC_SCAD = BAR_SCAD + '''
difference() {
    rotate_extrude() polygon(concat([[0, 0], [10, 0]], arc(10), [[0, Z]]));
    for (a = turns) translate([at * cos(a), at * sin(a), -1]) cylinder(r = 1.5, h = 30);
}'''


def ring_holes(name, why, at, r, **more):
    return Case(name, why, dict(at=at, r=r, turns=[0, 120, 240]), occt=disc_holes, scad=DISC_SCAD,
                formula=disc_holes_formula, **more)


# ---- c) walls, grooves, ledges and a corner ----

def wall_body(p):
    """A wall 10 high that stands 3 behind the edge."""
    return join(rounded(p.r), box((X, Y - 3, p.r + 11), (0, 3, Z - p.r - 1)))


def wall_formula(p):
    volume = X * Y * Z + X * (Y - 3) * 10 - AREA * p.r ** 2 * X + X * integral(3, p.r, lambda y: depth(y, p.r))
    return plain_formula(volume)


def wall(name, why, r):
    tail = 'union() { rounded(r); translate([0, 3, Z - r - 1]) cube([X, Y - 3, r + 11]); }'
    return Case(name, why, dict(r=r), occt=wall_body, scad=SCAD_TOOLS + tail, formula=wall_formula)


def groove_body(p):
    """A groove 6 wide and 10 deep; the block ends at y = p.back."""
    body = cut(box((X, p.back, Z)), box((X + 2, 6, 20), (-1, 10, 10)))
    return join(body, common(inner_tool(p.r, 10, 10), box((X, p.back, Z))))


def groove_formula(p):
    """In the groove up to the far wall; beyond it inside the block, or in the open, where nothing stays."""
    return plain_formula(X * p.back * Z - X * 6 * 10 + X * integral(0, min(6, p.r), lambda d: depth(d, p.r)))


def groove(name, why, r, back=30):
    tail = '''union() {
        difference() { cube([X, back, Z]); translate([-1, 10, 10]) cube([X + 2, 6, 20]); }
        intersection() { inner(r, 10, 10); cube([X, back, Z]); }
    }'''
    return Case(name, why, dict(r=r, back=back), occt=groove_body, scad=SCAD_TOOLS + tail, formula=groove_formula)


def short_ledge_body(p):
    body = cut(ledge(), box((X + 2, 30, 30), (-1, 8, -1)))
    return join(body, common(inner_tool(p.r, 5, 5), box((X, 8, 30))))


def short_ledge_formula(p):
    return plain_formula(40 * 8 * 5 + 40 * 5 * 15 + X * integral(0, min(3, p.r), lambda d: depth(d, p.r)))


def short_ledge(name, why, r):
    tail = '''union() {
        difference() { ledge(); translate([-1, 8, -1]) cube([X + 2, 30, 30]); }
        intersection() { inner(r, 5, 5); cube([X, 8, 30]); }
    }'''
    return Case(name, why, dict(r=r), occt=short_ledge_body, scad=SCAD_TOOLS + tail, formula=short_ledge_formula)


def corner_body(p):
    """Seen from above an L: beyond x = 20 the block is only 3 deep."""
    body = cut(block(), box((30, 30, 40), (20, 3, -1)))
    return cut(body, outer_tool(p.r))


def corner_formula(p):
    narrow = integral(0, min(3, p.r), lambda y: depth(y, p.r))
    return plain_formula(X * Y * Z - 20 * 27 * Z - 20 * AREA * p.r ** 2 - 20 * narrow)


def corner(name, why, r):
    tail = 'difference() { cube([X, Y, Z]); translate([20, 3, -1]) cube([30, 30, 40]); outer(r); }'
    return Case(name, why, dict(r=r), occt=corner_body, scad=SCAD_TOOLS + tail, formula=corner_formula)


CASES = [
    covered('cover_bevel_one', 'A bevel of 2 along the edge, a ball of 8 on one of its edges: it covers the bevel.', 8),
    covered('cover_bevel_both', 'The same with both edges of the bevel chosen.', 8),
    Case('cover_bevel_small', 'A ball of 3 rounds the upper edge of the bevel and leaves the bevel.', dict(r=3),
         occt=bevel_small, scad=BEVEL_SMALL_SCAD, formula=bevel_small_formula),
    covered('cover_step_near', 'A step of 1 along the edge and a ball of 3.5, just past where it rests on the front.',
            3.5),
    covered('cover_step_five', 'The same with 5 and both outer edges of the step chosen.', 5),
    covered('cover_step_eight', 'The same with 8.', 8),
    Case('cover_step_three', 'A ball of 3 does not clear the step: the tread goes on into the rounding.', dict(r=3),
         occt=step_partly, scad=SCAD_TOOLS + '''difference() {
             cube([X, Y, Z]);
             translate([-1, -1, Z - 1]) cube([X + 2, 2, 2]);
             intersection() { translate([0, 1, 0]) outer(r); translate([-2, -2, Z - 1]) cube([X + 4, 20, 5]); }
         }''', formula=step_partly_formula),
    strip_case('cover_strip_on', 'The face beside the edge is 3 wide and the block goes on lower behind it: a ball '
               'of 2 stays on the strip.', 2),
    strip_case('cover_strip_over', 'A ball of 5 covers the strip and rests on the lower face.', 5),
    Case('cover_bar_bevel', 'A bevelled rim of a bar and a ball that covers the bevel.', dict(r=5), occt=bar_sharp,
         scad=BAR_SCAD + 'rotate_extrude() polygon(concat([[0, 0], [10, 0]], arc(10), [[0, Z]]));',
         formula=lambda p: {'volume': pi * 100 * Z - bar_lost(p.r, 10), 'bodies': 1}),
    Case('cover_bar_step', 'A step around the rim of a bar and a ball that covers it.', dict(r=5), occt=bar_sharp,
         scad=BAR_SCAD + 'rotate_extrude() polygon(concat([[0, 0], [10, 0]], arc(10), [[0, Z]]));',
         formula=lambda p: {'volume': pi * 100 * Z - bar_lost(p.r, 10), 'bodies': 1}),
    Case('cover_bar_step_three', 'A ball of 3 on the rim step of a bar: the tread goes on into the rounding.',
         dict(r=3), occt=bar_step_partly, scad=BAR_STEP_SCAD, formula=bar_step_partly_formula),
    Case('cover_inner_bevel', 'A bevel in an inner edge and a ball of 8 that covers it.', dict(r=8), occt=inner_sharp,
         scad=INNER_SCAD, formula=inner_sharp_formula),
    Case('cover_inner_step', 'A step in an inner edge and a ball of 8 that covers it.', dict(r=8), occt=inner_sharp,
         scad=INNER_SCAD, formula=inner_sharp_formula),
    Case('cover_inner_step_three', 'A ball of 3 in a step of an inner edge: the tread goes on into the rounding.',
         dict(r=3), occt=inner_step_partly, scad=INNER_STEP_SCAD, formula=inner_step_formula),
    covered('cover_turned', 'A bevel that is covered, on an edge that lies along no axis.', 8, axis=[1, 2, 3],
            angle=35),

    hole('hole_one', 'A hole behind the edge that the rounding does not reach.', 1),
    hole('hole_two', 'The rounding reaches into the hole.', 2),
    hole('hole_four', 'The rounding covers most of the hole.', 4),
    hole('hole_six', 'The rounding reaches past the hole.', 6),
    hole('hole_eight', 'A ball much larger than the way to the hole.', 8),
    hole('hole_blind', 'A blind hole beside the edge.', 4, bottom=15),
    hole('hole_touch_near', 'The line of contact touches the hole on its near side.', 1.5),
    hole('hole_touch_far', 'The line of contact touches the hole on its far side.', 4.5),
    hole('hole_across_two', 'A hole that goes through the edge; both pieces are chosen.', 2, y=0.5),
    hole('hole_across_four', 'The same with 4.', 4, y=0.5),
    hole('hole_across_six', 'The same with 6.', 6, y=0.5),
    ring_holes('hole_rim_across_one', 'Three holes across the rim of a disc.', 9.5, 1, fn=(64, 128, 256)),
    ring_holes('hole_rim_across_four', 'The same with 4.', 9.5, 4, fn=(64, 128, 256)),
    ring_holes('hole_rim_inside_two', 'Three holes beside the rim of a disc.', 7, 2),
    ring_holes('hole_rim_inside_six', 'The same with a ball that reaches past them.', 7, 6),

    pin('pin_two', 'A pin on the face that the rounding reaches.', 2),
    pin('pin_four', 'The rounding runs below most of the pin.', 4),
    pin('pin_six', 'The rounding runs below the whole pin.', 6),
    Case('pin_square', 'A square pin on the face.', dict(r=4), occt=square_pin_body,
         scad=SCAD_TOOLS + 'union() { rounded(r); translate([18, 2, Z - r - 1]) cube([4, 4, r + 6]); }',
         formula=square_pin_formula),
    rod('pin_across_two', 'A rod that stands across the edge; both pieces are chosen.', 2),
    rod('pin_across_four', 'The same with 4.', 4),
    inner_round('pin_inner_two', 'A pin on the floor beside an inner edge.', 2, 'pin'),
    inner_round('pin_inner_six', 'The same, with the pin inside what is added.', 6, 'pin'),
    inner_round('hole_inner_two', 'A hole in the floor beside an inner edge: it goes on through what is added.', 4,
                'hole'),
    inner_round('hole_inner_six', 'The same with 6.', 6, 'hole'),

    wall('wall_two', 'A wall 3 behind the edge that the rounding does not reach.', 2),
    wall('wall_three', 'The line of contact lies in the foot of the wall.', 3),
    wall('wall_four', 'The rounding runs into the wall.', 4),
    wall('wall_six', 'The same with 6.', 6),
    groove('wall_groove_six', 'An inner edge in a groove 6 wide and a ball of 6: it just reaches the other wall.', 6),
    groove('wall_groove_eight', 'A ball wider than the groove: it runs into the other wall.', 8),
    groove('wall_groove_through', 'The same through a thin wall into the open, where nothing stays.', 8, back=16.5),
    short_ledge('wall_ledge_three', 'An inner edge above a ledge 3 wide, the contact at its end.', 3),
    short_ledge('wall_ledge_four', 'The same with a ball that reaches past the ledge: what is added ends there.', 4),
    short_ledge('wall_ledge_six', 'The same with 6.', 6),
    corner('wall_corner_two', 'Half of the face is 3 deep; the rounding stays on it.', 2),
    corner('wall_corner_four', 'Half of the face is 3 deep and the ball needs 4.', 4),
    corner('wall_corner_five', 'The same with 5.', 5),
]
