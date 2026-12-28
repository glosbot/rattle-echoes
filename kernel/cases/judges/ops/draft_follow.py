# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Draft, 2: roundings beside a wall that leans. The ball rolls along the wall where it is now, with the radius it had.

OpenCascade cannot lean a wall that has such a rounding beside it. There the same body is made in another order: first the
walls lean, then the edges are rounded. `part` is `rounded`, a block with roundings of radius r on its `rims`: `front`, `top`,
`upright`, `eight` (upright and top); `soft`, upright ones of radius r and then r2 around the top; `rim`, a block with an
upright hole of radius r whose upper rim is rounded with r2; `foot`, a post of radius r on a plate, with an inner rounding r2.
"""
import math

from ops.draft import FLOOR, UP, WALLS, T, frustum, lean
from judge import Case
from occt import box, cut, cylinder, edges, fillet, join, moved, near


def followed(p):
    size, t = p.size, T(p.angle)
    x, y, z = size
    if p.part in ('rim', 'foot'):
        plane = [[0, 0, p.plate if p.part == 'foot' else 0], [0, 0, 1]]
        if p.part == 'rim':
            solid = cut(box(size), cylinder(p.r, z + 2, (*p.at, -1)))
            height, ring = z / 2, z
        else:
            solid = join(box((x, y, p.plate)), cylinder(p.r, z, (*p.at, 0)))
            height, ring = (p.plate + z) / 2, p.plate
        solid = lean(solid, [(p.at[0] + p.r, p.at[1], height)], p.pull, p.angle, plane)
        return fillet(solid, p.r2, edges(solid, lambda a, b, c: near(c, ring) and math.dist((a, b), p.at) < 1.6 * p.r))
    if p.part == 'soft':
        plain = box(size)
        solid = lean(fillet(plain, p.r, edges(plain, lambda a, b, c: near(c, z / 2))), p.on, p.pull, p.angle, p.plane)
        return fillet(solid, p.r2, edges(solid, lambda a, b, c: near(c, z)))
    solid = lean(box(size), p.on, p.pull, p.angle, p.plane)
    chosen = {'front': lambda a, b, c: near(c, z) and b < y / 4,
              'top': lambda a, b, c: near(c, z),
              'upright': lambda a, b, c: 0.1 * z < c < 0.9 * z,
              'eight': lambda a, b, c: c > 0.1 * z}[p.rims]
    result = fillet(solid, p.r, edges(solid, chosen))
    return moved(result, p.far) if 'far' in vars(p) else result


def corner(r, angle):
    """What a rounding takes away from a corner with this angle inside, across its edge."""
    return r * r * (1 / math.tan(angle / 2) - (math.pi - angle) / 2)


def upright(p):
    """Four slanted edges with the radius r, by hand: across the edge the corner is the same all along."""
    x, y, z = p.size
    s = math.sin(math.radians(p.angle))
    return frustum(x, y, z, T(p.angle)) - 4 * z * math.sqrt(1 + 2 * T(p.angle) ** 2) * corner(p.r, math.pi - math.acos(s * s))


# The cross-section of a block of the width w and the height h, whose walls lean by a on the sides `one` and `two` around
# z = 0 and have a rounding r at the top
PROFILE = '''module profile(w, h, r, a, one, two) { hull() { polygon([[0, 0], [w, 0], [w / 2, h]]);
      if (one) translate([r / cos(a) + (h - r) * tan(a), h - r]) circle(r); else square([w / 2, h]);
      if (two) translate([w - r / cos(a) - (h - r) * tan(a), h - r]) circle(r); else translate([w / 2, 0]) square([w / 2, h]); } }
'''
FRONT = PROFILE + 'rotate([90, 0, 90]) linear_extrude(size[0]) profile(size[1], size[2], r, angle, true, false);'
TOP = PROFILE + '''intersection() {
      rotate([90, 0, 90]) translate([0, 0, -100]) linear_extrude(300) profile(size[1], size[2], r, angle, true, true);
      translate([0, 200, 0]) rotate([90, 0, 0]) linear_extrude(400) profile(size[0], size[2], r, angle, true, true); }'''
# A block with leaning walls and a ball of radius r in its four upright edges, and around its top if `ball`. The corners of the
# facets are given one by one, from one line where the ball touches to the next, so that the error falls evenly
BARS = '''function between(a, b, t) = let (w = acos(a * b)) (sin((1 - t) * w) * a + sin(t * w) * b) / sin(w);
    module bars(ball) { n = $fn / 8; t = tan(angle); c = r / cos(angle); m = ball ? n : 0; top = ball ? size[2] - r : size[2];
      p = [for (i = [0, 1], j = [0, 1]) let (x = i == 0 ? 1 : -1, y = j == 0 ? 1 : -1, d = [x * t, y * t, 1],
          at = [i == 0 ? c : size[0] - c, j == 0 ? c : size[1] - c, 0],
          one = [-x * cos(angle), 0, sin(angle)], two = [0, -y * cos(angle), sin(angle)])
        for (k = [0 : n], l = [-1 : m]) let (out = between(one, two, k / n), up = l < 0 ? -2 : top - (ball ? 0 : -2))
          at + up * d + r * (l < 1 ? out : between(out, [0, 0, 1], l / n))];
      intersection() { translate([-100, -100, 0]) cube([300, 300, size[2]]);
        hull() polyhedron(p, [for (i = [0 : len(p) - 3]) [i, i + 1, i + 2]]); } }
'''
SOFT = '''t = tan(angle); m = r - (size[2] - r2) * t - r2 / cos(angle);
      hull() for (x = [r, size[0] - r], y = [r, size[1] - r]) translate([x, y, 0]) {
        cylinder(r1 = r, r2 = r - (size[2] - r2) * t, h = size[2] - r2);
        translate([0, 0, size[2] - r2]) rotate_extrude() intersection() { translate([m, 0]) circle(r2);
          translate([0, -r2]) square([99, 2 * r2]); } }'''
RIM = '''t = tan(angle); m = r + (size[2] - r2) * t + r2 / cos(angle);
      intersection() { cube(size); translate([at[0], at[1], 0]) rotate_extrude() hull() {
        polygon([[r - t, -1], [99, -1], [99, size[2]]]); translate([m, size[2] - r2]) circle(r2); } }'''
FOOT = '''t = tan(angle); c = cos(angle); s = sin(angle); m = r - r2 * t + r2 / c;
      union() { cube([size[0], size[1], plate]); translate([at[0], at[1], plate]) {
        cylinder(r1 = r, r2 = r - (size[2] - plate) * t, h = size[2] - plate);
        rotate_extrude() difference() { polygon([[0, -1], [m, -1], [m, r2], [m - r2 * c, r2 - r2 * s], [0, r2 - r2 * s]]);
          translate([m, r2]) circle(r2); } } }'''

ONE = dict(part='rounded', size=[40, 30, 20], r=4, rims='front', on=[[20, 0, 5]], pull=UP, angle=10, plane=FLOOR)
FOUR = dict(ONE, rims='top', on=[[0, 9, 5], [40, 9, 5], [20, 0, 5], [20, 30, 5]])
HOLE = dict(part='rim', size=[40, 36, 15], at=[20, 18], r=7, r2=3, on=[[27, 18, 5]], pull=UP, angle=8, plane=FLOOR)
BOSS = dict(part='foot', size=[40, 36, 30], at=[20, 18], r=8, r2=3, plate=6, on=[[28, 18, 20]], pull=UP, angle=5,
            plane=[[0, 0, 6], [0, 0, 1]])


def front(p):
    x, y, z = p.size
    return {'volume': x * (y * z - z * z * T(p.angle) / 2 - corner(p.r, math.radians(90 + p.angle)))}


CASES = [
    Case('one_top_edge', 'The rounding along the top of the wall goes with it.', ONE, occt=followed, scad=FRONT,
         formula=lambda p: dict(front(p), faces=7)),
    Case('outwards', 'The wall leans out, so that the ball turns further.', dict(ONE, angle=-15), occt=followed, scad=FRONT,
         formula=front),
    Case('small_ball', 'A tiny rounding on a wall of 40 mm.', dict(ONE, r=0.05), occt=followed, scad=FRONT, formula=front),
    Case('around_the_top', 'Four walls and four roundings that meet at slanted corners.', FOUR, occt=followed, scad=TOP),
    Case('around_the_top_outwards', 'The same, wider at the top.', dict(FOUR, angle=-10), occt=followed, scad=TOP),
    Case('upright', 'Upright roundings between leaning walls keep their radius, as slanted bars.',
         dict(FOUR, rims='upright', r=6), occt=followed, scad=BARS + 'bars(false);',
         formula=lambda p: {'volume': upright(p), 'faces': 10}),
    Case('upright_one_wall', 'Only one of the walls beside the roundings leans.',
         dict(ONE, rims='upright', r=5, on=[[20, 0, 5]]), occt=followed,
         scad='''t = tan(angle); c = cos(angle); s = sin(angle);
           // The front corners: their middle line runs up the slanted wall in the plane x = r
           intersection() { translate([-9, -9, 0]) cube([99, 99, size[2]]); hull() for (x = [r, size[0] - r]) {
             translate([x, r / c, 0]) rotate([-angle, 0, 0]) translate([0, 0, -9]) cylinder(r = r, h = size[2] / c + 18);
             translate([x, size[1] - r, -9]) cylinder(r = r, h = size[2] + 18); } }''',
         formula=lambda p: {'volume': 40 * (600 - 200 * T(10)) - 2 * 20 * corner(5, math.pi / 2) * (1 + 1 / math.cos(
             math.radians(10)))}),
    Case('balls', 'Eight roundings of one radius: a ball in every corner.', dict(FOUR, rims='eight', r=5), occt=followed,
         scad=BARS + 'bars(true);', formula=lambda p: {'faces': 18}),
    Case('balls_outwards', 'The balls move out.', dict(FOUR, rims='eight', r=5, angle=-18), occt=followed,
         scad=BARS + 'bars(true);', formula=lambda p: {'faces': 18}),
    Case('rings', 'Upright roundings that become cones, and a rounding around the top that runs over them as rings.',
         dict(FOUR, part='soft', rims='upright', r=8, r2=2, angle=5, on=[[20, 0, 5]]), occt=followed, scad=SOFT,
         formula=lambda p: {'faces': 18}),
    Case('rim_of_a_hole', 'A hole gets wider, and the ring of its upper rim with it.', HOLE, occt=followed, scad=RIM,
         formula=lambda p: {'faces': 8}),
    Case('foot_of_a_post', 'An inner rounding at the foot of a post.', BOSS, occt=followed, scad=FOOT,
         formula=lambda p: {'faces': 9}),
    Case('far_away', 'Small, and ten metres from the origin.',
         dict(ONE, size=[4, 3, 2], r=0.4, on=[[2, 0, .5]], far=[10000, -8000, 6000]), occt=followed, scad=None,
         no_scad='OpenSCAD writes places with six digits, which leaves 0.1 mm there', formula=front),
]
