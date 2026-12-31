# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Full round: the middle face goes away, and in its place lies the round face that touches side, middle and other side.

Every case has `turn` = [ax, ay, az, degrees] and `at` = [x, y, z]: the body as described here is turned about the axis
(ax, ay, az) through the origin, then moved by `at`. The word `kind` says which body it is. The operation is
full_round(side, middle, other); the faces are named before turning.

kind bar, ends, hole_bar, shallow, same: a bar along y, 0 <= y <= l. Its cross-section in (x, z) is the trapezoid
  (h*cot t1, 0), (w - h*cot t2, 0), (w, h), (0, h): the top face z = h has the width w, and t1, t2 (degrees) are the
  angles in the material at its edges x = 0 and x = w. side = the face through the edge (x = 0, z = h), middle = the
  top z = h, other = the face through (x = w, z = h). The radius is r = w / (cot(t1/2) + cot(t2/2)).
  kind ends: the two end faces are the planes y = front[0]*x + front[1]*z and y = l + back[0]*x + back[1]*z.
  kind hole_bar: a round hole of radius `hole` straight through along x, axis at y = l/2, z = zc.
  kind shallow: the sides are lower than r: refused. kind same: `other` is the face of `side` again: refused.
kind taper: |x| <= w(y)/2, 0 <= z <= h, 0 <= y <= l, where w(y) goes evenly from w0 to w1. side = the face x = -w(y)/2,
  middle = the top z = h, other = the face x = +w(y)/2. The round face is a cone.
kind ring: a ring wall about the z axis, 0 <= z <= h; in (radius, z) the trapezoid (ri + h*cot t1, 0),
  (ri + w - h*cot t2, 0), (ri + w, h), (ri, h). side = the inner face (cylinder or cone), middle = the flat ring z = h,
  other = the outer face.
kind cup: a racetrack of the outer radius `radius` about the line from (0, 0) to (len, 0) (two straight walls
  y = -radius and y = +radius, two half circles). Wall thickness t, height h, floor of thickness f inside (0 <= z <= f).
  side = the four inner wall faces above the floor, middle = the flat ring z = h, other = the four outer wall faces.
kind open: as cup without floor and without the half circle at x = 0: the wall ends in two flat faces in the plane
  x = 0 (at -radius <= y <= -radius + t and radius - t <= y <= radius). side = the three inner faces, middle = the top,
  other = the three outer faces.
kind groove: a block 0 <= x <= bw, 0 <= y <= l, 0 <= z <= height with a groove of width gw and depth g along y, its
  walls x = x0 and x = x0 + gw, its floor z = height - g. side = the wall x = x0, middle = the floor, other = the wall
  x = x0 + gw. Here r = gw/2, material is added, and the lowest line of the round stays at the floor.
kind lever: in (x, y) a strip 0 <= x <= len, |y| <= w/2, extruded 0 <= z <= t, with a round hole of radius `hole`
  along z at (hx, 0). side = the face y = -w/2, middle = the end face x = len, other = the face y = +w/2.

OpenCascade has no full round: the wanted body is built exactly from its outline with arcs (extruded or turned; the
cone of kind taper is the cone that touches the three planes). OpenSCAD: the same outline as polygon or polyhedron.
"""
import math
from math import pi

from judge import Case
from occt import box, common, cut, cylinder, edges, fillet, join, near
import occt
from ops.roundings_rules_help import (Outline, place, scad_place, solid_of, scad_rings, scad_fn_rings, refuse,
                                      along_y, scad_along_y, scad_prism_rings,
                                      turned_body, scad_turned, spandrel)

try:
    from OCP.gp import gp_Pnt
except ImportError:
    pass

NO_TURN = dict(turn=[0, 0, 1, 0], at=[0, 0, 0])


def cot(deg):
    return 1 / math.tan(math.radians(deg))


def radius(w, t1, t2):
    return w / (1 / math.tan(math.radians(t1) / 2) + 1 / math.tan(math.radians(t2) / 2))


def section(x, w, h, t1, t2):
    """The trapezoid with its top made round; x moves it along the first axis."""
    r = radius(w, t1, t2)
    reach1, reach2 = (r / math.tan(math.radians(t) / 2) for t in (t1, t2))
    if max(reach1 * math.sin(math.radians(t1)), reach2 * math.sin(math.radians(t2))) > h:
        refuse('the ball touches the planes of the sides below the side faces')
    a1, a2 = math.radians(t1), math.radians(t2)
    left = (x + reach1 * math.cos(a1), h - reach1 * math.sin(a1))
    right = (x + w - reach2 * math.cos(a2), h - reach2 * math.sin(a2))
    out = Outline((x + h * cot(t1), 0)).line((x + w - h * cot(t2), 0)).line(right)
    return out.arc((x + reach1, h - r), left, True)


def area(p):
    """The area of the trapezoid less what the two corners lose."""
    r = radius(p.w, p.t1, p.t2)
    whole = p.h * (2 * p.w - p.h * (cot(p.t1) + cot(p.t2))) / 2
    return whole - sum(spandrel(r, math.radians(t)) for t in (p.t1, p.t2))


def bar(p):
    return along_y(section(0, p.w, p.h, p.t1, p.t2), 0, p.l)


def scad_bar(given):
    return scad_along_y(section(0, *[given[k] for k in ('w', 'h', 't1', 't2')]), 0, given['l'])


def bar_case(name, why, w, h, l, t1=90, t2=90, turn=(0, 0, 1, 0), at=(0, 0, 0), rings=False, **more):
    given = dict(kind='bar', w=w, h=h, l=l, t1=t1, t2=t2, turn=list(turn), at=list(at))
    return Case(name, why, given, occt=lambda p: place(bar(p), p), scad=scad_place(scad_prism_rings(section(0, w, h, t1, t2), 0, l) if rings else scad_bar(given)),
                formula=lambda p: {'volume': area(p) * p.l, 'bodies': 1, 'faces': 6, 'edges': 10}, **more)


# ---- slanted ends ----

def end_box(p, big):
    """Eight corners around the cross-section between the two end planes."""
    reach = p.h * (abs(cot(p.t1)) + abs(cot(p.t2))) + big
    corners = [(-reach, -big), (p.w + reach, -big), (p.w + reach, p.h + big), (-reach, p.h + big)]
    return [[(x, p.front[0] * x + p.front[1] * z, z) for x, z in corners],
            [(x, p.l + p.back[0] * x + p.back[1] * z, z) for x, z in corners]]


def ends_shape(p):
    long = along_y(section(0, p.w, p.h, p.t1, p.t2), -30, p.l + 30)
    return place(common(long, solid_of(end_box(p, 1.0))), p)


def ends_formula(p):
    _a, mx, mz = section(0, p.w, p.h, p.t1, p.t2).moments()
    return {'volume': area(p) * p.l + (p.back[0] - p.front[0]) * mx + (p.back[1] - p.front[1]) * mz,
            'bodies': 1, 'faces': 6, 'edges': 10}


def ends_case():
    given = dict(kind='ends', w=8, h=15, l=40, t1=90, t2=90, front=[0.3, 0.1], back=[-0.2, 0.25], **NO_TURN)
    p = type('P', (), given)
    scad = 'intersection() {\n%s\n%s\n}' % (
        scad_along_y(section(0, p.w, p.h, p.t1, p.t2), -30, p.l + 30), scad_rings(end_box(p, 1.0)))
    return Case('slanted_ends', 'The end faces are slanted planes: the round face ends in two ellipses.', given,
                occt=ends_shape, scad=scad_place(scad), formula=ends_formula)


# ---- the tapered bar: a cone ----

def taper_half(p, y):
    return (p.w0 + (p.w1 - p.w0) * y / p.l) / 2


def taper_cos(p):
    return 1 / math.hypot(1, (p.w1 - p.w0) / (2 * p.l))


def taper_block(p, extra, top):
    """A prism with the taper of the bar, wider by `extra`, from below up to top(W) at each end."""
    rings = []
    for y in (0, p.l):
        W = taper_half(p, y)
        rings.append([(-W - extra, y, -extra), (W + extra, y, -extra), (W + extra, y, top(W)),
                      (-W - extra, y, top(W))])
    return solid_of(rings)


def taper_shape(p):
    k = (p.w1 - p.w0) / (2 * p.l)
    sin_a = k * taper_cos(p)                    # how fast the radius of the ball grows along y
    apex = (0, -p.w0 / (2 * k), p.h)
    up = 1 if k > 0 else -1
    size = math.hypot(1, sin_a)
    axis = (0, up / size, -up * sin_a / size)
    long = 2 * (abs(apex[1]) + p.l)
    cone = occt.cone(0, long * abs(sin_a), long, apex, axis)
    rings = []
    for y in (0, p.l):
        W = taper_half(p, y)
        rings.append([(-W, y, 0), (W, y, 0), (W, y, p.h), (-W, y, p.h)])
    whole = solid_of(rings)
    below = common(whole, taper_block(p, 1.0, lambda W: p.h - W / taper_cos(p)))
    return place(join(below, common(whole, cone)), p)


def taper_rings(p, n):
    rings = []
    for y in (0, p.l):
        W = taper_half(p, y)
        D = W / taper_cos(p)
        rings.append([(-W, y, 0), (W, y, 0)] +
                     [(W * math.cos(pi * i / (2 * n)), y, p.h - D + D * math.sin(pi * i / (2 * n)))
                      for i in range(2 * n + 1)])
    return rings, False


def taper_case():
    given = dict(kind='taper', w0=12, w1=6, h=20, l=50, **NO_TURN)
    p = type('P', (), given)
    W0, W1 = p.w0 / 2, p.w1 / 2
    return Case('tapered', 'Sides that are not parallel: the round face is a part of a cone.', given, occt=taper_shape,
                scad=scad_place(scad_fn_rings(lambda n: taper_rings(p, n))),
                formula=lambda p: {'volume': p.h * p.l * (W0 + W1) -
                                   (2 - pi / 2) / taper_cos(p) * p.l * (W0 * W0 + W0 * W1 + W1 * W1) / 3,
                                   'bodies': 1, 'faces': 6, 'edges': 10})


# ---- ring walls ----

def ring_case(name, why, ri, w, h, t1=90, t2=90):
    given = dict(kind='ring', ri=ri, w=w, h=h, t1=t1, t2=t2, **NO_TURN)
    out = section(ri, w, h, t1, t2)
    return Case(name, why, given, occt=lambda p: place(turned_body(section(p.ri, p.w, p.h, p.t1, p.t2)), p),
                scad=scad_place(scad_turned(out)),
                formula=lambda p: {'volume': 2 * pi * section(p.ri, p.w, p.h, p.t1, p.t2).moments()[1],
                                   'bodies': 1, 'faces': 4, 'edges': 2})


# ---- the racetrack wall ----

def wall_section(t, h):
    """In (q, z), where q <= 0 is measured inwards from the outer face."""
    return section(-t, t, h, 90, 90)


def wall_shape(p, floor):
    R, L = p.radius, p.len
    cross = wall_section(p.t, p.h)
    low = occt.extrude(cross.face(lambda q, z: (0, -(R + q), z)), (L, 0, 0))
    high = occt.extrude(cross.face(lambda q, z: (0, R + q, z)), (L, 0, 0))
    far = occt.revolve(cross.face(lambda q, z: (L, -(R + q), z)), 180, (L, 0, 0))
    body = join(low, high, far)
    if floor:
        near_end = occt.revolve(cross.face(lambda q, z: (0, R + q, z)), 180)
        a = R - p.t
        inside = Outline((0, -a)).line((L, -a)).arc((L, 0), (L, a), True).line((0, a)).arc((0, 0), (0, -a), True)
        body = join(body, near_end, occt.extrude(inside.face(lambda u, v: (u, v, 0)), p.f))
    return place(body, p)


def section_points(t, h, n):
    r = t / 2
    return [(-t, 0), (0, 0)] + [(-r + r * math.cos(pi * i / (2 * n)), h - r + r * math.sin(pi * i / (2 * n)))
                                for i in range(2 * n + 1)]


def wall_rings(p, n, closed):
    """The section at each station of the path: two on each straight line, 2n + 1 on each half circle."""
    stations = [(0, -90)] + [(p.len, -90 + 180 * i / (2 * n)) for i in range(2 * n + 1)] + [(p.len, 90), (0, 90)]
    if closed:
        stations += [(0, 90 + 180 * i / (2 * n)) for i in range(1, 2 * n)]
    cross = section_points(p.t, p.h, n)
    rings = []
    for cx, angle in stations:
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        ring = [(cx + (p.radius + q) * c, (p.radius + q) * s, z) for q, z in cross]
        if not rings or math.dist(ring[0], rings[-1][0]) > 1e-9:
            rings.append(ring)
    return rings, closed


def wall_volume(p, floor):
    S, Mq, _ = wall_section(p.t, p.h).moments()
    ends = 2 if floor else 1
    v = 2 * p.len * S + ends * pi * (p.radius * S + Mq)
    if floor:
        a = p.radius - p.t
        v += p.f * (2 * p.len * a + pi * a * a)
    return v


def cup_case(name, why, given_kind='cup', **given):
    floor = given_kind == 'cup'
    given = dict(kind=given_kind, **given, **NO_TURN)
    p = type('P', (), given)
    scad = scad_fn_rings(lambda n: wall_rings(p, n, floor))
    if floor:
        # The floor reaches 0.02 mm into the wall; its arcs have the same stations as those of the wall.
        pts = ('concat([[0, -a]], [for (i = [0 : $fn]) [%r + a * cos(-90 + 180 * i / $fn), '
               'a * sin(-90 + 180 * i / $fn)]], [for (i = [0 : $fn]) [a * cos(90 + 180 * i / $fn), '
               'a * sin(90 + 180 * i / $fn)]])' % float(p.len))
        scad = 'union() {\n%s\nlinear_extrude(%r) { a = %r; polygon(%s); }\n}' % (
            scad, float(p.f), p.radius - p.t + 0.02, pts)
    return Case(name, why, given, occt=lambda p: wall_shape(p, floor), scad=scad_place(scad),
                formula=lambda p: {'volume': wall_volume(p, floor), 'bodies': 1, 'faces': 14 if floor else 12,
                                   'edges': 8 if floor else 14})


# ---- the groove, the lever, the bar with a hole ----

def groove_section(p):
    r = p.gw / 2
    y = p.height - p.g + r
    out = Outline((0, 0)).line((p.bw, 0)).line((p.bw, p.height)).line((p.x0 + p.gw, p.height)).line((p.x0 + p.gw, y))
    return out.arc((p.x0 + r, y), (p.x0, y), False).line((p.x0, p.height)).line((0, p.height))


def groove_case():
    given = dict(kind='groove', bw=30, height=20, l=40, x0=10, gw=8, g=10, **NO_TURN)
    p = type('P', (), given)
    return Case('groove_floor', 'The floor of a groove becomes round: material is added in both inner corners.', given,
                occt=lambda p: place(along_y(groove_section(p), 0, p.l), p),
                scad=scad_place(scad_along_y(groove_section(p), 0, p.l)),
                formula=lambda p: {'volume': (p.bw * p.height - p.gw * p.g + (2 - pi / 2) * (p.gw / 2) ** 2) * p.l,
                                   'bodies': 1, 'faces': 10, 'edges': 22})


def lever_section(p):
    a, c = p.w / 2, p.len - p.w / 2
    return Outline((0, -a)).line((c, -a)).arc((c, 0), (c, a), True).line((0, a))


def lever_case():
    given = dict(kind='lever', len=50, w=12, t=5, hx=8, hole=3, **NO_TURN)
    p = type('P', (), given)

    def shape(p):
        plate = occt.extrude(lever_section(p).face(lambda u, v: (u, v, 0)), p.t)
        return place(cut(plate, cylinder(p.hole, p.t + 2, (p.hx, 0, -1))), p)
    scad = ('difference() { linear_extrude(t) %s translate([hx, 0, -1]) cylinder(r = hole, h = t + 2); }'
            % lever_section(p).polygon())
    return Case('lever_end', 'The narrow end face of a flat lever becomes round between two parallel sides.', given,
                occt=shape, scad=scad_place(scad),
                formula=lambda p: {'volume': ((p.len - p.w / 2) * p.w + pi * (p.w / 2) ** 2 / 2 - pi * p.hole ** 2) *
                                   p.t, 'bodies': 1, 'faces': 7, 'edges': 12})


def hole_case():
    given = dict(kind='hole_bar', w=10, h=30, l=40, t1=90, t2=90, hole=4, zc=18, **NO_TURN)

    def shape(p):
        return place(cut(bar(p), cylinder(p.hole, p.w + 2, (-1, p.l / 2, p.zc), (1, 0, 0))), p)
    scad = ('difference() { %s translate([-1, l / 2, zc]) rotate([0, 90, 0]) cylinder(r = hole, h = w + 2); }'
            % scad_bar(given))
    return Case('rib_with_hole', 'A rib with a hole below the round: the hole stays as it is.', given, occt=shape,
                scad=scad_place(scad),
                formula=lambda p: {'volume': area(p) * p.l - pi * p.hole ** 2 * p.w, 'bodies': 1, 'faces': 7,
                                   'edges': 12})


# ---- refused ----

def shallow(p):
    body = box((p.w, p.l, p.h))
    return fillet(body, p.w / 2, edges(body, lambda x, y, z: near(z, p.h) and (near(x, 0) or near(x, p.w))))


def same(p):
    refuse('side and other are the same face: no ball touches three faces')


CASES = [
    bar_case('upright', 'Upright sides: the round face is half a cylinder, r = w/2.', 10, 20, 50),
    bar_case('lean_in', 'Sides that lean in (100 degrees in the material at the top).', 10, 20, 50, 100, 100),
    bar_case('lean_out', 'Sides that lean out (72 degrees): the ball is small and high.', 14, 16, 40, 72, 72),
    bar_case('unequal', 'Two different angles, 70 and 110 degrees: the round touches the top off the middle.', 10, 18,
             45, 70, 110),
    bar_case('turned', 'Unequal angles, the whole bar turned in space.', 9, 14, 30, 80, 95, turn=(1, 2, 2, 35),
             at=(5, -3, 2)),
    bar_case('thin', 'A bar 0.5 wide and 80 long.', 0.5, 3, 80, rings=True),
    bar_case('far', 'A bar 1000 mm away from the origin.', 6, 10, 30, at=(1000, 1000, -1000)),
    ends_case(),
    taper_case(),
    ring_case('ring_wall', 'The upper face of a ring wall becomes half a torus.', 15, 5, 12),
    ring_case('ring_cones', 'A ring wall with conical sides, 80 and 100 degrees.', 18, 6, 14, 80, 100),
    cup_case('cup_rim', 'The rim of a racetrack cup: half cylinders and half tori in one chain.', len=30, radius=15,
             t=4, h=20, f=3),
    cup_case('open_wall', 'A racetrack wall that ends in two flat faces.', 'open', len=25, radius=12, t=3, h=10),
    groove_case(),
    lever_case(),
    hole_case(),
    Case('shallow_sides', 'Sides of 3 under a top of width 10: the ball would touch below the sides.',
         dict(kind='shallow', w=10, h=3, l=20, t1=90, t2=90, **NO_TURN), occt=shallow, refused=True),
    Case('side_is_other', 'The same face as side and as other side.',
         dict(kind='same', w=10, h=20, l=20, t1=90, t2=90, **NO_TURN), occt=same, refused=True),
]
