# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Rounding all edges that a rule chooses: of one face, between two groups of faces, all outer or all inner ones.

Every case has `turn` = [ax, ay, az, degrees] and `at` = [x, y, z]: the body as described here is turned about the axis
(ax, ay, az) through the origin, then moved by `at`. All edges get the radius r. The word `rule` says which edges:
face (all edges of the face that `face` names), between (the edges between the groups `one` and `other`), outer (all
convex edges), inner (all concave edges). The word `kind` says which body; faces are named before turning.

kind block: 0 <= x <= w, 0 <= y <= d, 0 <= z <= h. face = top: the top z = h. between with pair = top_front_back:
  one = the top, other = the faces y = 0 and y = d (two edges). pair = uprights: one = the faces y = 0 and x = w,
  other = y = d and x = 0 (the two upright edges at (x, y) = (0, 0) and (w, d)).
kind lplate: the outline `outline` (six corners in (x, y), an L), 0 <= z <= h, with a round hole of radius `hole` at
  (hx, hy) through it. face = top: the six outline edges and the rim of the hole.
kind step: a prism along y, 0 <= y <= d, of the outline `outline` in (x, z) (a block with a step).
kind pinplate: a plate |x|, |y| <= pw/2, 0 <= z <= th with a pin of radius `radius`, height h, about the z axis on it.
kind pocket: the block 0 <= x <= w, 0 <= y <= d, 0 <= z <= h with a rectangular pocket pw by pd, depth `depth`, open
  to the top and in the middle.

The shape at a corner: two rounded edges that meet in a corner where the third edge is inner (the L, the pocket rim,
the step) pass into each other in a sharp mitre; where three rounded edges meet at a right corner there is an eighth of
a ball. OpenCascade: BRepFilletAPI on the chosen edges. OpenSCAD: a polyhedron through the outlines moved inwards, or a turned outline.
"""
import math
from math import pi

from judge import Case
from occt import box, cut, cylinder, edges, fillet, join, near
import occt
from ops.roundings_rules_help import (AREA, ARM, CORR, Outline, plain, place, scad_place, offset_ring, arc_steps,
                                      scad_fn_rings, rounded, rounded_prism_rings, rounded_prism_volume, along_y,
                                      scad_along_y, turned_body, scad_turned)


def case(name, why, shape, scad, formula, turn=(0, 0, 1, 0), at=(0, 0, 0), **given):
    given = dict(**given, turn=list(turn), at=list(at))
    p = type('P', (), given)
    return Case(name, why, given, occt=lambda p: place(shape(p), p), scad=scad_place(scad(p)), formula=formula)


def top_rings(points, h, r, n, low=0.0):
    """From z = low up to the top, the outline moved inwards along a quarter circle."""
    rings = [[(x, y, low) for x, y in points]]
    rings += [[(x, y, h - r + r * up) for x, y in offset_ring(points, r * d)] for d, up in arc_steps(n)]
    return rings, False


def ball_box(size, r):
    """A block with all edges rounded, as one polyhedron."""
    w, d, h = size
    return scad_fn_rings(lambda n: rounded_prism_rings([(0, 0), (w, 0), (w, h), (0, h)], r, d, n))


# ---- block ----

def top_edges(p):
    body = box((p.w, p.d, p.h))
    return fillet(body, p.r, edges(body, lambda x, y, z: near(z, p.h)))


def rect(w, d):
    return [(0, 0), (w, 0), (w, d), (0, d)]


def block_top(name, why, **more):
    return case(name, why, top_edges, lambda p: scad_fn_rings(lambda n: top_rings(rect(p.w, p.d), p.h, p.r, n)),
                lambda p: {'volume': p.w * p.d * p.h - AREA * p.r ** 2 * 2 * (p.w + p.d) + 4 * CORR * p.r ** 3,
                           'bodies': 1, 'faces': 10, 'edges': 12}, kind='block', rule='face', face='top', **more)


def front_back(p):
    body = box((p.w, p.d, p.h))
    return fillet(body, p.r, edges(body, lambda x, y, z: near(z, p.h) and (near(y, 0) or near(y, p.d))))


def uprights(p):
    body = box((p.w, p.d, p.h))
    return fillet(body, p.r, edges(body, lambda x, y, z: (near(x, 0) and near(y, 0)) or (near(x, p.w) and
                                                                                        near(y, p.d))))


def two_volume(length):
    return lambda p: {'volume': p.w * p.d * p.h - 2 * AREA * p.r ** 2 * length(p), 'bodies': 1, 'faces': 8,
                      'edges': 14}


def uprights_scad(p):
    out = rounded(rect(p.w, p.d), {0: p.r, 2: p.r})
    return 'linear_extrude(h) %s' % out.polygon()


def front_back_scad(p):
    out = rounded(rect(p.d, p.h), {2: p.r, 3: p.r})
    return 'rotate([90, 0, 90]) linear_extrude(w) %s' % out.polygon()


# ---- the L plate with a hole ----

def l_shape(p):
    body = occt.extrude(occt.polygon(p.outline), p.h)
    return cut(body, cylinder(p.hole, p.h + 2, (p.hx, p.hy, -1)))


def l_top(p):
    body = l_shape(p)
    return fillet(body, p.r, edges(body, lambda x, y, z: near(z, p.h)))


def l_scad(p):
    a, h, r = p.hole, p.h, p.r
    tool = Outline((0, -1)).line((a, -1)).line((a, h - r)).arc((a + r, h - r), (a + r, h), False)
    tool.line((a + r, h + 1)).line((0, h + 1))
    return 'difference() {\n%s\n%s\n}' % (
        scad_fn_rings(lambda n: top_rings(p.outline, h, r, n)), scad_turned(tool, centre=(p.hx, p.hy)))


def l_volume(p):
    pts = p.outline
    flat = abs(sum(pts[i - 1][0] * pts[i][1] - pts[i][0] * pts[i - 1][1] for i in range(len(pts)))) / 2
    around = sum(math.dist(pts[i - 1], pts[i]) for i in range(len(pts)))
    rim = 2 * pi * (p.hole + ARM * p.r) * AREA * p.r ** 2
    return {'volume': flat * p.h - AREA * p.r ** 2 * around + 4 * CORR * p.r ** 3 - pi * p.hole ** 2 * p.h - rim,
            'bodies': 1, 'faces': 16, 'edges': 19}


# ---- the stepped block ----

def step_body(p):
    return along_y(plain(p.outline), 0, p.d)


def is_step_inner(p):
    x, z = p.outline[3]
    return lambda a, b, c: near(a, x) and near(c, z)


def step_outer(p):
    body = step_body(p)
    inner = is_step_inner(p)
    return fillet(body, p.r, edges(body, lambda a, b, c: not inner(a, b, c)))


def step_inner(p):
    body = step_body(p)
    return fillet(body, p.r, edges(body, is_step_inner(p)))


def step_inner_outline(p):
    return rounded(p.outline, {3: p.r})


def step_inner_volume(p):
    x, z = zip(*p.outline)
    flat = abs(sum(x[i - 1] * z[i] - x[i] * z[i - 1] for i in range(len(x)))) / 2
    return {'volume': (flat + AREA * p.r ** 2) * p.d, 'bodies': 1, 'faces': 9, 'edges': 19}


# ---- the pin on a plate ----

def pinplate(p):
    return join(box((p.pw, p.pw, p.th), (-p.pw / 2, -p.pw / 2, 0)), cylinder(p.radius, p.h, (0, 0, p.th)))


def is_foot(p):
    return lambda x, y, z: near(z, p.th) and near(math.hypot(x, y), p.radius, 1e-4)


def pin_outer(p):
    body = pinplate(p)
    foot = is_foot(p)
    seam = lambda x, y, z: near(math.hypot(x, y), p.radius, 1e-4) and near(z, p.th + p.h / 2)
    return fillet(body, p.r, edges(body, lambda x, y, z: not foot(x, y, z) and not seam(x, y, z)))


def pin_inner(p):
    body = pinplate(p)
    return fillet(body, p.r, edges(body, is_foot(p)))


def pin_outer_scad(p):
    low = p.th - 0.02              # into the plate, whose top is flat around the pin
    out = Outline((0, low)).line((p.radius, low)).line((p.radius, p.th + p.h - p.r))
    out.arc((p.radius - p.r, p.th + p.h - p.r), (p.radius - p.r, p.th + p.h), True).line((0, p.th + p.h))
    return 'union() {\ntranslate([-pw / 2, -pw / 2, 0]) %s\n%s\n}' % (ball_box((p.pw, p.pw, p.th), p.r),
                                                                    scad_turned(out))


def box_rounded(w, d, h, r):
    """Steiner for a block, all edges rounded."""
    a, b, c = w - 2 * r, d - 2 * r, h - 2 * r
    return a * b * c + 2 * r * (a * b + b * c + c * a) + pi * r * r * (a + b + c) + 4 / 3 * pi * r ** 3


def pin_outer_volume(p):
    rim = 2 * pi * (p.radius - ARM * p.r) * AREA * p.r ** 2
    return {'volume': box_rounded(p.pw, p.pw, p.th, p.r) + pi * p.radius ** 2 * p.h - rim, 'bodies': 1, 'faces': 29,
            'edges': 1}


def pin_inner_scad(p):
    low = p.th - 0.02
    out = Outline((0, low)).line((p.radius + p.r, low)).line((p.radius + p.r, p.th))
    out.arc((p.radius + p.r, p.th + p.r), (p.radius, p.th + p.r), False).line((p.radius, p.th + p.h))
    out.line((0, p.th + p.h))
    return 'union() {\ntranslate([-pw / 2, -pw / 2, 0]) cube([pw, pw, th]);\n%s\n}' % scad_turned(out)


def pin_inner_volume(p):
    rim = 2 * pi * (p.radius + ARM * p.r) * AREA * p.r ** 2
    return {'volume': p.pw ** 2 * p.th + pi * p.radius ** 2 * p.h + rim, 'bodies': 1, 'faces': 9, 'edges': 13}


# ---- the block with a pocket ----

def pocket_rect(p):
    x, y = (p.w - p.pw) / 2, (p.d - p.pd) / 2
    return [(x, y), (x + p.pw, y), (x + p.pw, y + p.pd), (x, y + p.pd)]


def pocket(p):
    x, y = pocket_rect(p)[0]
    return cut(box((p.w, p.d, p.h)), box((p.pw, p.pd, p.depth + 1), (x, y, p.h - p.depth)))


def pocket_inside(p):
    x, y = pocket_rect(p)[0]
    return lambda a, b, c: (x - 1e-6 <= a <= x + p.pw + 1e-6 and y - 1e-6 <= b <= y + p.pd + 1e-6 and
                            c < p.h - 1e-6)


def pocket_inner(p):
    body = pocket(p)
    return fillet(body, p.r, edges(body, pocket_inside(p)))


def pocket_outer(p):
    body = pocket(p)
    inside = pocket_inside(p)
    return fillet(body, p.r, edges(body, lambda a, b, c: not inside(a, b, c)))


def pocket_outer_scad(p):
    def tool(n):
        pts = pocket_rect(p)
        rings = [[(x, y, p.h - p.depth) for x, y in pts]]
        rings += [[(x, y, p.h - p.r + p.r * up) for x, y in offset_ring(pts, -p.r * d)] for d, up in arc_steps(n)]
        rings += [[(x, y, p.h + 1) for x, y in offset_ring(pts, -p.r)]]
        return rings, False
    return 'difference() {\n%s\n%s\n}' % (ball_box((p.w, p.d, p.h), p.r), scad_fn_rings(tool))


def pocket_outer_volume(p):
    rim = 2 * (p.pw + p.pd) * AREA * p.r ** 2 + 4 * CORR * p.r ** 3
    return {'volume': box_rounded(p.w, p.d, p.h, p.r) - p.pw * p.pd * p.depth - rim, 'bodies': 1, 'faces': 35,
            'edges': 12}


def pocket_inner_scad(p):
    r, floor = p.r, p.h - p.depth

    def tool(n):
        pts = pocket_rect(p)
        rings = [[(x, y, floor + r * (1 - math.cos(pi / 2 * i / n)))
                  for x, y in offset_ring(pts, r * (1 - math.sin(pi / 2 * i / n)), r, n)] for i in range(n + 1)]
        rings.append([(x, y, p.h + 1) for x, y in offset_ring(pts, 0, r, n)])
        return rings, False
    return 'difference() {\ncube([w, d, h]);\n%s\n}' % scad_fn_rings(tool)


def pocket_inner_volume(p):
    r = p.r
    a, b = p.pw - 2 * r, p.pd - 2 * r
    tool = a * b * r + pi * r * r * (a + b) / 2 + 2 * pi * r ** 3 / 3 + (p.pw * p.pd - (4 - pi) * r * r) * (p.depth - r)
    return {'volume': p.w * p.d * p.h - tool, 'bodies': 1, 'faces': 23, 'edges': 20}


# ---- refused ----

def too_large(p):
    return top_edges(p)         # OpenCascade refuses these


L_OUTLINE = [[0, 0], [40, 0], [40, 18], [22, 18], [22, 34], [0, 34]]
STEP = [[0, 0], [36, 0], [36, 12], [18, 12], [18, 26], [0, 26]]

CASES = [
    block_top('top_of_block', 'All four edges of the top face: mitres in the corners.', w=30, d=20, h=10, r=3),
    block_top('top_turned', 'The same on a block turned in space.', w=24, d=16, h=12, r=4, turn=(1, 1, 0, 40),
              at=(2, -3, 4)),
    case('top_of_l_plate', 'The top face of an L plate with a hole: outline with an inner corner, and the hole rim.',
         l_top, l_scad, l_volume, kind='lplate', rule='face', face='top', outline=L_OUTLINE, h=10, hole=4, hx=11,
         hy=11, r=3),
    case('top_front_back', 'Front and back face against the top: two edges that do not meet.', front_back,
         front_back_scad, two_volume(lambda p: p.w), kind='block', rule='between', pair='top_front_back', w=30, d=20,
         h=10, r=4),
    case('uprights', 'Front and right against back and left: the two upright edges that separate the groups.',
         uprights, uprights_scad, two_volume(lambda p: p.h), kind='block', rule='between', pair='uprights', w=30, d=20,
         h=10, r=5),
    case('step_outer', 'All outer edges of a stepped block: two mitres at the ends of the inner edge.', step_outer,
         lambda p: scad_fn_rings(lambda n: rounded_prism_rings(p.outline, p.r, p.d, n)),
         lambda p: {'volume': rounded_prism_volume(p.outline, p.r, p.d), 'bodies': 1, 'faces': 35, 'edges': 3},
         kind='step', rule='outer', outline=STEP, d=20, r=3),
    case('step_inner', 'The inner edges of a stepped block: one.', step_inner,
         lambda p: scad_along_y(step_inner_outline(p), 0, p.d), step_inner_volume, kind='step', rule='inner',
         outline=STEP, d=20, r=5),
    case('pin_outer', 'All outer edges of a plate with a pin: its foot stays sharp.', pin_outer, pin_outer_scad,
         pin_outer_volume, kind='pinplate', rule='outer', pw=40, th=8, radius=9, h=12, r=2.5),
    case('pin_inner', 'The inner edge of a plate with a pin: its foot.', pin_inner, pin_inner_scad, pin_inner_volume,
         kind='pinplate', rule='inner', pw=40, th=8, radius=9, h=12, r=4),
    case('pocket_outer', 'All outer edges of a block with a pocket: the inner edges stay sharp.', pocket_outer,
         pocket_outer_scad, pocket_outer_volume, kind='pocket', rule='outer', w=40, d=30, h=20, pw=20, pd=14, depth=10,
         r=2),
    case('pocket_inner', 'All inner edges of a block with a pocket: three meet in each floor corner.', pocket_inner,
         pocket_inner_scad, pocket_inner_volume, kind='pocket', rule='inner', w=40, d=30, h=20, pw=20, pd=14,
         depth=10, r=4),
    Case('too_large', 'A radius larger than the height of the block.',
         dict(kind='block', rule='face', face='top', w=30, d=20, h=10, r=12, turn=[0, 0, 1, 0], at=[0, 0, 0]),
         occt=too_large, refused=True),
    Case('radius_zero', 'A radius of 0.',
         dict(kind='block', rule='face', face='top', w=30, d=20, h=10, r=0, turn=[0, 0, 1, 0], at=[0, 0, 0]),
         occt=too_large, refused=True),
]
