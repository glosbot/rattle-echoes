# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shrinkage: the body as a mould needs it. Every length along x, y and z of a frame is divided by 1 - `shares`.

The frame lies at `still` and is turned around z by `turn` degrees. The body before is put together from lists: `boxes` with a corner
and a size, `cones` with the middle of one end, the direction of the axis, both radii and the height, `balls` with middle and
radius, `rings` with middle, axis and both radii, and an `outline` raised to `height`. Lists with `no_` before their name are cut
away afterwards.
"""
import math

from judge import Case
from occt import Refused, box, cone, cut, cylinder, done, extrude, join, polygon, sphere, torus


def pieces(p, before=''):
    g, found = vars(p), []
    found += [box(b[3:], b[:3]) for b in g.get(before + 'boxes', [])]
    found += [cylinder(c[6], c[8], c[:3], c[3:6]) if c[6] == c[7] else cone(c[6], c[7], c[8], c[:3], c[3:6])
              for c in g.get(before + 'cones', [])]
    found += [sphere(b[3], b[:3]) for b in g.get(before + 'balls', [])]
    found += [torus(r[6], r[7], r[:3], r[3:6]) for r in g.get(before + 'rings', [])]
    if before + 'outline' in g:
        found.append(extrude(polygon(g[before + 'outline']), g[before + 'height']))
    return found


def solid(p, before=''):
    result = join(*pieces(p, before))
    less = pieces(p, 'no_' + before)
    return cut(result, *less) if less else result


# The same for OpenSCAD; a list that a case does not have counts as empty
LISTS = '''module along(q) { translate([q[0], q[1], q[2]]) rotate([0, acos(q[5] / norm([q[3], q[4], q[5]])), atan2(q[4], q[3])]) children(); }
module ball(q) { translate([q[0], q[1], q[2]]) rotate_extrude() polygon([for (i = [0 : $fn / 2]) let (t = 360 * i / $fn - 90)
  [i == 0 || i == $fn / 2 ? 0 : q[3] * cos(t), q[3] * sin(t)]]); }
module all(boxes, cones, balls, rings, outline, height) {
  for (q = is_undef(boxes) ? [] : boxes) translate([q[0], q[1], q[2]]) cube([q[3], q[4], q[5]]);
  for (q = is_undef(cones) ? [] : cones) along(q) cylinder(r1 = q[6], r2 = q[7], h = q[8]);
  for (q = is_undef(balls) ? [] : balls) ball(q);
  for (q = is_undef(rings) ? [] : rings) along(q) rotate_extrude() translate([q[6], 0]) circle(q[7]);
  if (!is_undef(outline)) linear_extrude(height) polygon(outline); }
'''


def text(name, before, known):
    """A module that builds the lists of a case."""
    def call(b):
        keys = ('boxes', 'cones', 'balls', 'rings', 'outline', 'height')
        return 'all(%s);' % ', '.join('%s = %s' % (k, b + k) for k in keys if b + k in known)
    less = 'no_' + before
    if not any(k.startswith(less) for k in known):
        return 'module %s() { %s }\n' % (name, call(before))
    return 'module %s() { difference() { union() { %s } %s } }\n' % (name, call(before), call(less))


def grown(p):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform, BRepBuilderAPI_Transform
    from OCP.gp import gp_GTrsf, gp_Mat, gp_Pnt, gp_Trsf, gp_XYZ
    if any(not -1 < s < 1 for s in p.shares):
        raise Refused('a share of 1 leaves nothing')
    still, turn = getattr(p, 'still', [0, 0, 0]), math.radians(getattr(p, 'turn', 0))
    a, b, c = (1 / (1 - s) for s in p.shares)
    if a == b == c:
        change = gp_Trsf()
        change.SetScale(gp_Pnt(*map(float, still)), a)
        return done(BRepBuilderAPI_Transform(solid(p), change, True), 'scale')
    x, y = math.cos(turn), math.sin(turn)
    m = [[a * x * x + b * y * y, (a - b) * x * y, 0], [(a - b) * x * y, a * y * y + b * x * x, 0], [0, 0, c]]
    move = [still[i] - sum(m[i][k] * still[k] for k in range(3)) for i in range(3)]
    change = gp_GTrsf(gp_Mat(*(float(v) for row in m for v in row)), gp_XYZ(*map(float, move)))
    return done(BRepBuilderAPI_GTransform(solid(p), change, True), 'stretch')


def case(name, why, given, volume=None, **more):
    turn, scad = 'turn' in given, LISTS + text('part', '', given)
    around = 'rotate([0, 0, turn]) scale(f) rotate([0, 0, -turn])' if turn else 'scale(f)'
    if 'still' in given:
        around = 'translate(still) %s translate(-still)' % around
    scad += 'f = [for (s = shares) 1 / (1 - s)]; %s part();' % around
    f = 1.0
    for s in given['shares']:
        f /= 1 - s
    more.setdefault('scad', None if 'no_scad' in more else scad)
    if volume is not None:
        counts = more.pop('counts', {})
        more['formula'] = lambda p: dict(counts, volume=volume * f)
    return Case(name, why, given, occt=grown, **more)


pi = math.pi
ROUNDED = 'OpenCascade adds up the moments of a stretched wall too roughly: a stretched ball or ring, and a cone, whose two moments across its axis it finds unequal'


def cone_moments():
    """A cone with the radii 10 and 6 and the height 15, each length divided by 1 - share."""
    a, b, h = 10 / 0.99, 6 / 0.99, 15 / 0.9
    # The integrals of r^2, r^2 z, r^2 z^2 and r^4 along the axis, by Simpson's rule, which is exact enough with 2000 steps
    n = 2000
    add = lambda f: sum(f(i / n) * (1 if i in (0, n) else 2 + 2 * (i % 2)) for i in range(n + 1)) / 3 / n * h
    r = lambda t: a + (b - a) * t
    v, m1, m2 = (pi * add(lambda t, k=k: r(t) ** 2 * (h * t) ** k) for k in range(3))
    round_, along = pi / 2 * add(lambda t: r(t) ** 4), m2 - m1 ** 2 / v
    return {'inertia': [round_ / 2 + along, round_ / 2 + along, round_, 0, 0, 0]}


def ball_moments():
    """An ellipsoid: a fifth of its volume times the squares of two half axes."""
    a, b, c = 3 / 0.9, 3 / 0.95, 3.0
    v = 4 / 3 * pi * a * b * c / 5
    return {'inertia': [v * (b * b + c * c), v * (a * a + c * c), v * (a * a + b * b), 0, 0, 0]}


def ring_moments():
    """A ring with the radii 6 and 1.5: the integrals of x^2 and y^2 are V (R^2 / 2 + 3 r^2 / 8), that of z^2 is V r^2 / 4."""
    a, b, c = 1 / 0.92, 1.0, 1 / 0.96
    v = 27 * pi ** 2 * a * b * c
    x, y, z = v * a * a * (18 + 27 / 32), v * b * b * (18 + 27 / 32), v * c * c * 9 / 16
    return {'inertia': [y + z, x + z, x + y, 0, 0, 0]}


EVEN, UNEVEN = [0.02, 0.02, 0.02], [0.02, 0.005, 0.012]
BLOCK, HOLE = [[0, 0, 0, 40, 30, 10]], [[20, 15, -1, 0, 0, 1, 6, 6, 12]]
CASES = [
    case('block', 'Divided by 1 - 0.02, not times 1.02.', dict(boxes=BLOCK, shares=EVEN), 12000, counts={'faces': 6, 'edges': 12}),
    case('drilled', 'A hole gets larger, too.', dict(boxes=BLOCK, no_cones=HOLE, shares=EVEN), 12000 - 360 * pi,
         counts={'faces': 7, 'edges': 14}),
    case('around_a_place', 'The place that stays is not the origin.',
         dict(boxes=BLOCK, no_cones=HOLE, shares=EVEN, still=[40, 0, 10]), 12000 - 360 * pi),
    case('round_part', 'Ball, cone and ring keep their kinds.',
         dict(balls=[[0, 0, 0, 10]], cones=[[30, 0, 0, 0, 0, 1, 8, 4, 12]], rings=[[0, 40, 0, 1, 0, 0, 12, 3]], shares=[0.05] * 3),
         4000 / 3 * pi + 4 * pi * (64 + 32 + 16) + 216 * pi ** 2, counts={'bodies': 3}),
    case('block_unevenly', 'Three different shares.', dict(boxes=BLOCK, shares=UNEVEN), 12000, counts={'faces': 6, 'edges': 12}),
    case('bore_becomes_oval', 'A round hole across uneven shares is an ellipse.',
         dict(boxes=BLOCK, no_cones=HOLE, shares=[0.1, 0.0, 0.02]), 12000 - 360 * pi, counts={'faces': 7, 'edges': 14}),
    case('bore_stays_round', 'Uneven only along the axis.', dict(boxes=BLOCK, no_cones=HOLE, shares=[0.02, 0.02, 0.005]),
         12000 - 360 * pi, counts={'faces': 7, 'edges': 14}),
    case('cone_gets_flatter', 'A cone along the odd axis gets another angle.',
         dict(cones=[[3, 2, 1, 0, 0, 1, 10, 6, 15]], shares=[0.01, 0.01, 0.1]), 5 * pi * (100 + 60 + 36),
         counts=dict(cone_moments(), faces=3, edges=2), wider={'inertia': 1e-4}, wider_why=ROUNDED),
    case('ball_unevenly', 'A ball becomes an ellipsoid, which has poles and a seam.', dict(balls=[[2, 2, 2, 3]], shares=[0.1, 0.05, 0.0]),
         36 * pi, counts=dict(ball_moments(), faces=1), wider={'inertia': 1e-4}, wider_why=ROUNDED),
    case('ring_unevenly', 'A ring that is no ring afterwards.', dict(rings=[[0, 0, 0, 0, 0, 1, 6, 1.5]], shares=[0.08, 0.0, 0.04]),
         27 * pi ** 2, counts=dict(ring_moments(), faces=1), wider={'inertia': 1e-4}, wider_why=ROUNDED),
    case('half_ball_and_cone', 'Faces that are only parts of a ball and a cone.',
         dict(balls=[[0, 0, 0, 4]], cones=[[0, 0, 0, 0, 0, 1, 5, 2, 7]], no_boxes=[[-30, -30, -30, 60, 60, 30], [0, -30, -1, 30, 60, 40]],
              shares=[0.03, 0.01, 0.0])),
    case('frame_at_an_angle', 'The flow of the plastic runs aslant through the part.',
         dict(boxes=BLOCK, no_cones=HOLE, shares=[0.05, 0.01, 0.02], turn=30, still=[20, 15, 0]), 12000 - 360 * pi,
         counts={'faces': 7, 'edges': 14}),
    case('part_that_grows', 'A share below 0.', dict(boxes=BLOCK, no_cones=HOLE, shares=[-0.01] * 3), 12000 - 360 * pi),
    case('no_shrinkage', 'Nothing may change.', dict(boxes=BLOCK, no_cones=HOLE, shares=[0, 0, 0]), 12000 - 360 * pi),
    case('tiny_on_huge', 'A hole of 2 mm in a plate of nearly a metre.',
         dict(boxes=[[0, 0, 0, 900, 800, 5]], no_cones=[[20, 20, -1, 0, 0, 1, 1, 1, 7]], shares=[0.02, 0.01, 0.0]),
         3600000 - 5 * pi, counts={'faces': 7, 'edges': 14},
         no_scad='the facets of the small hole change so little of the volume that the tool takes the body for flat'),
    case('far_away', 'Ten metres from the place that stays.',
         dict(boxes=[[10000, -8000, 6000, 40, 30, 10]], no_cones=[[10020, -7985, 5999, 0, 0, 1, 6, 6, 12]], shares=UNEVEN),
         12000 - 360 * pi, no_scad='OpenSCAD writes places with six digits, which leaves 0.1 mm there'),
    Case('nothing_left', 'A share of 1.', dict(boxes=BLOCK, shares=[1, 0, 0]), occt=grown, refused=True),
]
