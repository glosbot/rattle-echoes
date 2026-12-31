# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Round between faces: a ball of radius r rolls between two groups of faces that need not touch; what lies between goes.

Every case has `turn` = [ax, ay, az, degrees] and `at` = [x, y, z]: the body as described here is turned about the axis
(ax, ay, az) through the origin, then moved by `at`. The word `kind` says which body it is and which faces are in the
two groups `one` and `other` (named before turning). Unless said, the body is a prism along y, 0 <= y <= l.

kind bevel: in (x, z) the trapezoid with the upright side x = 0, bottom z = 0, top z = h and a slanted right side that
  meets the top in the point (w, h) with the angle t (degrees) in the material; its bottom corner is (w - h*cot t, 0).
  The corner at (w, h) is cut off by a flat bevel that begins a from it on both faces (a = 0: no bevel). one = top
  z = h, other = the slanted right face. The result is the rounding of the sharp corner.
kind step: the block 0 <= x <= w, 0 <= z <= h with a rebate along the edge x = w, z = h, a wide (in x) and b deep (in z).
  one = the top z = h, other = the face x = w.
kind inner: an L: (0, 0), (ww, 0), (ww, th), (th + a, th), (th, th + a), (th, hh), (0, hh) in (x, z). The inner corner
  at (th, th) is filled by a bevel. one = the floor z = th (x > th + a), other = the wall x = th (z > th + a).
kind relief: the same L without a bevel, with a groove of square cross-section around the inner corner:
  (0, 0), (ww, 0), (ww, th), (th + g, th), (th + g, th - g), (th - g, th - g), (th - g, th + g), (th, th + g),
  (th, hh), (0, hh). one = the floor z = th, other = the wall x = th; the three faces of the groove lie between.
kind pin_rim: a pin of radius `radius` and height h about the z axis from z = 0, its upper rim bevelled by a (45
  degrees). one = the top disc, other = the cylinder.
kind pin_foot: a plate |x|, |y| <= pw/2, 0 <= z <= th with a pin of radius `radius` and height h above its top face,
  about the z axis, and at its foot a conical bevel of a (from radius + a on the plate to z = th + a on the pin).
  one = the top face of the plate, other = the cylinder of the pin.
kind two: the block 0 <= x <= w, 0 <= y <= d, 0 <= z <= h. one = the top z = h, other = the two faces y = 0 and x = w.
kind parallel: the block of kind two, one = the top, other = the bottom z = 0: refused.

OpenCascade judges with the second way: it rounds the sharp edge of the body without bevel, step or groove (the ball
gives the same). OpenSCAD: the outline of the result as polygon, turned or extruded. Refused by us, because the ball
would touch the planes where the faces are gone: a > r*cot(t/2), r = 0, two parallel faces.
"""
import math
from math import pi

from judge import Case
from occt import box, cut, cylinder, edges, fillet, join, near
import occt
from ops.roundings_rules_help import (AREA, ARM, CORR, Outline, plain, rounded, place, scad_place, refuse, along_y,
                                      scad_along_y, scad_along_x, along_x, turned_body, scad_turned, spandrel)

try:
    from OCP.BRep import BRep_Tool
except ImportError:
    pass


def case(name, why, kind, shape, scad, formula, turn=(0, 0, 1, 0), at=(0, 0, 0), **given):
    given = dict(kind=kind, **given, turn=list(turn), at=list(at))
    p = type('P', (), given)
    return Case(name, why, given, occt=lambda p: place(shape(p), p), scad=scad_place(scad(p)), formula=formula)


def refused(name, why, kind, shape, **given):
    return Case(name, why, dict(kind=kind, **given, turn=[0, 0, 1, 0], at=[0, 0, 0]), occt=shape, refused=True)


def corner_edge(body, x, z):
    """The edge of a prism along y through the point (x, z) of its cross-section."""
    return edges(body, lambda a, b, c: near(a, x, 1e-5) and near(c, z, 1e-5) and not near(b, 0, 1e-3))


# ---- a slanted edge, with or without a bevel ----

def trapezoid(p):
    return [(0, 0), (p.w - p.h / math.tan(math.radians(p.t)), 0), (p.w, p.h), (0, p.h)]


def sharp_prism(p):
    return along_y(plain(trapezoid(p)), 0, p.l)


def bevel_shape(p):
    if p.a > p.r / math.tan(math.radians(p.t) / 2):
        refuse('the ball touches the planes %g from the edge, where the bevel of %g has taken the faces away' %
               (p.r / math.tan(math.radians(p.t) / 2), p.a))
    body = sharp_prism(p)
    return fillet(body, p.r, corner_edge(body, p.w, p.h))


def bevel_outline(p):
    return rounded(trapezoid(p), {2: p.r})


def bevel(name, why, a, r, t=90, w=20, h=12, l=30, **more):
    return case(name, why, 'bevel', bevel_shape, lambda p: scad_along_y(bevel_outline(p), 0, p.l),
                lambda p: {'volume': (p.h * (2 * p.w - p.h / math.tan(math.radians(p.t))) / 2 -
                                      spandrel(p.r, math.radians(p.t))) * p.l, 'bodies': 1, 'faces': 7, 'edges': 13},
                w=w, h=h, l=l, t=t, a=a, r=r, **more)


# ---- a rebate ----

def block_xz(p):
    return plain([(0, 0), (p.w, 0), (p.w, p.h), (0, p.h)])


def step_shape(p):
    body = along_y(block_xz(p), 0, p.l)
    return fillet(body, p.r, corner_edge(body, p.w, p.h))


def step_outline(p):
    return rounded([(0, 0), (p.w, 0), (p.w, p.h), (0, p.h)], {2: p.r})


# ---- the inner corner ----

def ell(p):
    return [(0, 0), (p.ww, 0), (p.ww, p.th), (p.th, p.th), (p.th, p.hh), (0, p.hh)]


def inner_shape(p):
    body = along_y(plain(ell(p)), 0, p.l)
    return fillet(body, p.r, corner_edge(body, p.th, p.th))


def inner_scad(p):
    return scad_along_y(rounded(ell(p), {3: p.r}), 0, p.l)


def inner_volume(p):
    return {'volume': (p.ww * p.th + p.th * (p.hh - p.th) + AREA * p.r ** 2) * p.l, 'bodies': 1, 'faces': 9,
            'edges': 19}


# ---- pins ----

def pin_rim_shape(p):
    body = cylinder(p.radius, p.h)
    return fillet(body, p.r, edges(body, lambda x, y, z: near(z, p.h)))


def pin_rim_outline(p):
    return rounded([(0, 0), (p.radius, 0), (p.radius, p.h), (0, p.h)], {2: p.r})


def pin_on_plate(p):
    return join(box((p.pw, p.pw, p.th), (-p.pw / 2, -p.pw / 2, 0)), cylinder(p.radius, p.h, (0, 0, p.th)))


def pin_foot_shape(p):
    body = pin_on_plate(p)
    foot = edges(body, lambda x, y, z: near(z, p.th) and near(math.hypot(x, y), p.radius, 1e-4))
    return fillet(body, p.r, foot)


def pin_foot_scad(p):
    low = p.th - 0.02
    out = Outline((0, low)).line((p.radius + p.r, low)).line((p.radius + p.r, p.th))
    out.arc((p.radius + p.r, p.th + p.r), (p.radius, p.th + p.r), False).line((p.radius, p.th + p.h))
    out.line((0, p.th + p.h))
    return 'union() {\ntranslate([-pw / 2, -pw / 2, 0]) cube([pw, pw, th]);\n%s\n}' % scad_turned(out)


# ---- two edges of a block ----

def two_shape(p):
    body = box((p.w, p.d, p.h))
    chosen = edges(body, lambda x, y, z: near(z, p.h) and (near(y, 0) or near(x, p.w)))
    return fillet(body, p.r, chosen)


def two_scad(p):
    front = rounded([(0, -1), (p.d + 1, -1), (p.d + 1, p.h), (0, p.h)], {3: p.r})
    right = rounded([(-1, -1), (p.w, -1), (p.w, p.h), (-1, p.h)], {2: p.r})
    return 'intersection() {\ncube([w, d, h]);\n%s\n%s\n}' % (scad_along_x(front, -1, p.w + 1),
                                                             scad_along_y(right, -1, p.d + 1))


def two_case(name, why, **more):
    return case(name, why, 'two', two_shape, two_scad,
                lambda p: {'volume': p.w * p.d * p.h - AREA * p.r ** 2 * (p.w + p.d) + CORR * p.r ** 3, 'bodies': 1,
                           'faces': 8}, **more)


def parallel(p):
    refuse('the two faces have no edge in common and are parallel: no ball of this radius touches both')


def radius_zero(p):
    body = sharp_prism(p)
    return fillet(body, p.r, corner_edge(body, p.w, p.h))


CASES = [
    bevel('bevel_small', 'A bevel of 1 that the ball of radius 5 covers: the sharp edge rounded.', 1, 5),
    bevel('bevel_touching', 'The bevel just touches the ball, a = (2 - sqrt 2) r.', (2 - math.sqrt(2)) * 5, 5),
    bevel('bevel_deep', 'The bevel reaches into the rounding (a = 4, r = 5): material is added.', 4, 5),
    bevel('bevel_60', 'An edge of 60 degrees that lost a bevel.', 2, 4, t=60),
    bevel('bevel_120', 'An edge of 120 degrees that lost a bevel.', 2, 6, t=120),
    bevel('touching', 'The groups already meet in an edge: the plain rounding.', 0, 3),
    bevel('turned', 'A bevel at 70 degrees on a body turned in space.', 1.5, 3, t=70, turn=(2, -1, 1, 50), at=(3, 4, 5)),
    case('step_away', 'A small rebate at the edge goes away.', 'step', step_shape,
         lambda p: scad_along_y(step_outline(p), 0, p.l),
         lambda p: {'volume': (p.w * p.h - AREA * p.r ** 2) * p.l, 'bodies': 1, 'faces': 7, 'edges': 13},
         w=20, h=12, l=30, a=1, b=0.5, r=5),
    case('inner_bevel', 'An inner corner with a bevel in it: the sharp inner corner, rounded.', 'inner', inner_shape,
         inner_scad, inner_volume, ww=30, th=8, hh=25, l=20, a=1.5, r=5),
    case('inner_relief', 'An inner corner with a relief groove: the groove is filled.', 'relief', inner_shape,
         inner_scad, inner_volume, ww=30, th=8, hh=25, l=20, g=0.5, r=3),
    case('pin_rim', 'The rim of a pin with a bevel.', 'pin_rim', pin_rim_shape,
         lambda p: scad_turned(pin_rim_outline(p)),
         lambda p: {'volume': pi * p.radius ** 2 * p.h - 2 * pi * (p.radius - ARM * p.r) * AREA * p.r ** 2,
                    'bodies': 1, 'faces': 4, 'edges': 1}, radius=10, h=12, a=1, r=3),
    case('pin_foot', 'The foot of a pin on a plate, with a conical bevel there.', 'pin_foot', pin_foot_shape,
         pin_foot_scad,
         lambda p: {'volume': p.pw ** 2 * p.th + pi * p.radius ** 2 * p.h +
                    2 * pi * (p.radius + ARM * p.r) * AREA * p.r ** 2, 'bodies': 1, 'faces': 9, 'edges': 13},
         pw=40, th=6, radius=8, h=10, a=1, r=3),
    two_case('two_edges', 'One group of two faces (front and right) against the top: two edges with a mitre.', w=30,
             d=20, h=15, r=4),
    refused('bevel_too_big', 'A bevel of 6 with a ball of radius 5: it touches beside the faces.', 'bevel',
            bevel_shape, w=20, h=12, l=30, t=90, a=6, r=5),
    refused('radius_zero', 'A radius of 0.', 'bevel', radius_zero, w=20, h=12, l=30, t=90, a=0, r=0),
    refused('parallel', 'Two parallel faces.', 'parallel', parallel, w=30, d=20, h=12, r=5),
]
