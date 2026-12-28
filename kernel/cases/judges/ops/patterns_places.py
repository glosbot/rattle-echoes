# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Patterns by places: copies on points and frames, in grids and at random inside outlines, patterns of patterns, and
copies that change size or angle.

The places are computed here with own formulas from the plain parameters: for the grids with a brute force over all
grid points and an own point-in-outline test, for `random` with an own SplitMix64 (the generator of Steele, Lea and
Flood, "Fast Splittable Pseudorandom Number Generators", 2014). OpenSCAD computes the grids itself; the random points
it gets as a parameter list that this file computed, because it has no integers of 64 bits.

The body of most cases is an L of two boxes with a small box on top: no turn and no mirror maps it onto itself. It is
made of boxes because OpenSCAD's `linear_extrude` moves corners by up to 1e-5 mm.
"""
from math import cos, pi, radians, sin, sqrt

import numpy as np

from judge import Case
from occt import box, compound, cylinder, join, moved, placed, turned
from OCP.gp import gp_Trsf

SAME = 1e-6


# The body

def made(p):
    """The body at the origin of the case: an L of two boxes with a small box on top, each [x, y, z, sx, sy, sz]."""
    return join(*[moved(box(b[3:]), b[:3]) for b in p.parts])


BODY = 'module body() { for (b = parts) translate([b[0], b[1], b[2]]) cube([b[3], b[4], b[5]]); }\n'


def body_volume(p):
    return sum(b[3] * b[4] * b[5] for b in p.parts)


def parts_of(x, y, leg, height, bump):
    """The boxes of an L of the size x * y, with legs `leg` wide, and a box [x, y, sx, sy, sz] on top."""
    return [[0, 0, 0, x, leg, height], [0, leg, 0, leg, y - leg, height],
            [bump[0], bump[1], height, bump[2], bump[3], bump[4]]]


SIZE = dict(parts=parts_of(5, 4, 1.5, 1.5, [3, 0.25, 1, 1, 1]))


def whole(shapes, apart):
    """`apart`: no two copies touch, then they need no union."""
    return compound(shapes) if apart or len(shapes) == 1 else join(*shapes)


# Onto points

def points_case(name, why, points, base, apart=True, **extra):
    """Copies of the body with its corner at `base`, and on each point of `points` (the point `base` stands for it)."""
    given = dict(SIZE, what='points', points=points, base=base, **extra)

    def spots(p):
        out = [p.base] + [q for q in p.points if np.linalg.norm(np.subtract(q, p.base)) > SAME]
        return out

    def occ(p):
        one = made(p)
        return whole([moved(one, at) for at in spots(p)], apart)

    scad = (BODY + 'translate(base) body();\n'
            'for (q = points) if (norm(q - base) > 1e-6) translate(q) body();')
    formula = None
    if apart:
        formula = lambda p: {'volume': body_volume(p) * len(spots(p)), 'bodies': len(spots(p))}
    return Case(name, why, given, occt=occ, scad=scad, formula=formula)


# Onto frames. A frame is [x, y, z, rx, ry, rz]: the place and the turns in degrees, about x, then y, then z.

def turn3(rx, ry, rz):
    a, b, c = map(radians, (rx, ry, rz))
    mx = np.array([[1, 0, 0], [0, cos(a), -sin(a)], [0, sin(a), cos(a)]])
    my = np.array([[cos(b), 0, sin(b)], [0, 1, 0], [-sin(b), 0, cos(b)]])
    mz = np.array([[cos(c), -sin(c), 0], [sin(c), cos(c), 0], [0, 0, 1]])
    return mz @ my @ mx


def affine(turn, shift):
    change = gp_Trsf()
    values = [[float(turn[i][j]) for j in range(3)] + [float(shift[i])] for i in range(3)]
    change.SetValues(*values[0], *values[1], *values[2])
    return change


def frames_case(name, why, frames, start, apart=True):
    given = dict(SIZE, what='frames', frames=frames, start=start)

    def occ(p):
        one = made(p)
        r0, o0 = turn3(*p.start[3:]), np.array(p.start[:3])
        # The original lies in the frame `start`: the body is made there.
        found = [placed(one, affine(r0, o0))]
        for f in p.frames:
            if f != p.start:
                found.append(placed(one, affine(turn3(*f[3:]), f[:3])))
        return whole(found, apart)

    scad = (BODY + 'module at(f) translate([f[0], f[1], f[2]]) rotate([f[3], f[4], f[5]]) body();\n'
            'at(start);\n'
            'for (f = frames) if (f != start) at(f);')

    def formula(p):
        n = 1 + sum(f != p.start for f in p.frames)
        return {'volume': body_volume(p) * n, 'bodies': n}
    return Case(name, why, given, occt=occ, scad=scad, formula=formula if apart else None)


# Grids inside outlines. The plane is turned by `tilt` about x and then by `yaw` about z, and moved to `origin`.

def loops_of(p):
    """The borders: a polygon or a circle outside, and circles and rectangles as holes."""
    out = [('circle', p.circle)] if p.form == 'circle' else [('polygon', p.outer)]
    out += [('circle', h) for h in p.holes if len(h) == 3]
    out += [('polygon', [[h[0], h[1]], [h[2], h[1]], [h[2], h[3]], [h[0], h[3]]]) for h in p.boxes if len(h) == 4]
    return out


def to_segment(q, a, b):
    ab, aq = np.subtract(b, a), np.subtract(q, a)
    t = max(0.0, min(1.0, float(aq @ ab) / float(ab @ ab)))
    return float(np.linalg.norm(aq - t * ab))


def border_distance(q, loops):
    found = []
    for kind, data in loops:
        if kind == 'circle':
            found.append(abs(np.hypot(q[0] - data[0], q[1] - data[1]) - data[2]))
        else:
            found += [to_segment(q, data[i], data[(i + 1) % len(data)]) for i in range(len(data))]
    return min(found)


def inside(q, loops):
    """Around an odd number of borders."""
    odd = False
    for kind, data in loops:
        if kind == 'circle':
            odd ^= bool(np.hypot(q[0] - data[0], q[1] - data[1]) < data[2])
            continue
        for i in range(len(data)):
            a, b = data[i], data[(i + 1) % len(data)]
            if (a[1] <= q[1]) != (b[1] <= q[1]) and q[0] < a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]):
                odd ^= True
    return odd


def holds(q, loops, margin):
    far = border_distance(q, loops)
    if far < margin - SAME:
        return False
    return far <= SAME or inside(q, loops)


def extent(loops):
    pts = []
    for kind, d in loops:
        if kind == 'circle':
            pts += [[d[0] - d[2], d[1] - d[2]], [d[0] + d[2], d[1] + d[2]]]
        else:
            pts += d
    low = [min(q[i] for q in pts) for i in (0, 1)]
    high = [max(q[i] for q in pts) for i in (0, 1)]
    return low, high


def steps_of(p):
    a = radians(p.angle)
    along, across = np.array([cos(a), sin(a)]), np.array([-sin(a), cos(a)])
    if p.kind == 'square':
        return along * p.spacing, across * p.spacing
    return along * p.spacing, along * p.spacing / 2 + across * p.spacing * sqrt(3) / 2


def reach(p):
    low, high = extent(loops_of(p))
    return int(2.5 * max(map(abs, low + high)) / p.spacing) + 3


def flat_points(p):
    loops, (a, b) = loops_of(p), steps_of(p)
    low, high = extent(loops)
    n = reach(p)
    found = []
    for j in range(-n, n + 1):
        for i in range(-n, n + 1):
            q = i * a + j * b
            if (low[0] - 1 <= q[0] <= high[0] + 1 and low[1] - 1 <= q[1] <= high[1] + 1
                    and holds(q, loops, p.margin)):
                found.append(q)
    return found


def in_space(p, q):
    return turn3(p.tilt, 0, p.yaw) @ np.array([q[0], q[1], 0.0]) + np.array(p.origin, dtype=float)


OUTLINE_SCAD = '''
function seg(q, a, b) = let(t = max(0, min(1, ((q - a) * (b - a)) / ((b - a) * (b - a))))) norm(q - a - t * (b - a));
function corners(h) = [[h[0], h[1]], [h[2], h[1]], [h[2], h[3]], [h[0], h[3]]];
polys = concat(form == "circle" ? [] : [outer], [for (h = boxes) if (len(h) == 4) corners(h)]);
rounds = concat(form == "circle" ? [circle] : [], [for (h = holes) if (len(h) == 3) h]);
function sides(l) = [for (i = [0 : len(l) - 1]) [l[i], l[(i + 1) % len(l)]]];
all_sides = [for (l = polys) each sides(l)];
function far(q) = min(concat([for (s = all_sides) seg(q, s[0], s[1])],
    [for (c = rounds) abs(norm(q - [c[0], c[1]]) - c[2])]));
function crosses(q, a, b) = ((a[1] <= q[1]) != (b[1] <= q[1]))
    && q[0] < a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
function count(q) = len([for (s = all_sides) if (crosses(q, s[0], s[1])) 1])
    + len([for (c = rounds) if (norm(q - [c[0], c[1]]) < c[2]) 1]);
function holds(q) = far(q) >= margin - 1e-6 && (far(q) <= 1e-6 || count(q) % 2 == 1);
'''

GRID_SCAD = OUTLINE_SCAD + '''
along = [cos(angle), sin(angle)];
across = [-sin(angle), cos(angle)];
one = along * spacing;
two = kind == "square" ? across * spacing : along * spacing / 2 + across * spacing * sqrt(3) / 2;
for (j = [-reach : reach], i = [-reach : reach])
    let(q = i * one + j * two)
    if (q[0] >= low[0] - 1 && q[0] <= high[0] + 1 && q[1] >= low[1] - 1 && q[1] <= high[1] + 1 && holds(q))
        translate(origin + [cos(yaw) * q[0] - sin(yaw) * cos(tilt) * q[1],
                            sin(yaw) * q[0] + cos(yaw) * cos(tilt) * q[1], sin(tilt) * q[1]]) body();
'''


def grid_case(name, why, kind, spacing, angle, margin, outer=None, circle=None, holes=(), boxes=(), tilt=0, yaw=0,
              origin=(0, 0, 0), apart=True, parts=None):
    form = 'circle' if circle else 'polygon'
    given = dict(what='grid', parts=parts or parts_of(1.75, 1.5, 0.625, 0.75, [1.0, 0.125, 0.5, 0.375, 0.375]),
                 kind=kind, spacing=spacing, angle=angle, margin=margin, form=form,
                 outer=outer or [[0, 0], [1, 0], [0, 1]], circle=circle or [0, 0, 1],
                 holes=[list(h) for h in holes], boxes=[list(h) for h in boxes],
                 tilt=tilt, yaw=yaw, origin=list(origin))
    from types import SimpleNamespace
    ns = SimpleNamespace(**given)
    low, high = extent(loops_of(ns))
    given.update(low=low, high=high, reach=reach(ns))

    def occ(p):
        one = made(p)
        return whole([moved(one, in_space(p, q)) for q in flat_points(p)], apart)

    def formula(p):
        n = len(flat_points(p))
        out = {'volume': body_volume(p) * n}
        if apart:
            out['bodies'] = n
        return out
    return Case(name, why, given, occt=occ, scad=BODY + GRID_SCAD, formula=formula)


# Random points

MASK = (1 << 64) - 1


def splitmix(state):
    state = (state + 0x9E3779B97F4A7C15) & MASK
    z = state
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
    z ^= z >> 31
    return state, (z >> 11) / (1 << 53)


def darts(p):
    """Darts at the box around the outline, x before y; a dart too near to another one or to a border is thrown away."""
    loops = loops_of(p)
    low, high = extent(loops)
    state, found, thrown = p.seed, [], 0
    while len(found) < p.count:
        if thrown >= 1000 * p.count:
            raise ValueError('no room for the random points of the case')
        thrown += 1
        state, x = splitmix(state)
        state, y = splitmix(state)
        q = np.array([low[0] + (high[0] - low[0]) * x, low[1] + (high[1] - low[1]) * y])
        if any(np.linalg.norm(q - o) < p.distance for o in found) or not holds(q, loops, p.margin):
            continue
        found.append(q)
    return found


def random_case(name, why, count, distance, margin, seed, outer=None, circle=None, holes=(), boxes=(), tilt=0, yaw=0,
                origin=(0, 0, 0)):
    from types import SimpleNamespace
    form = 'circle' if circle else 'polygon'
    given = dict(what='random', parts=parts_of(0.875, 0.75, 0.3125, 0.5, [0.5625, 0.0625, 0.1875, 0.1875, 0.1875]), count=count, distance=distance, margin=margin, seed=seed,
                 form=form, outer=outer or [[0, 0], [1, 0], [0, 1]], circle=circle or [0, 0, 1],
                 holes=[list(h) for h in holes], boxes=[list(h) for h in boxes], tilt=tilt, yaw=yaw,
                 origin=list(origin))
    ns = SimpleNamespace(**given)
    given['spots'] = [[float(x) for x in in_space(ns, q)] for q in darts(ns)]

    def occ(p):
        one = made(p)
        return compound([moved(one, in_space(p, q)) for q in darts(p)])

    return Case(name, why, given, occt=occ, scad=BODY + 'for (s = spots) translate(s) body();',
                formula=lambda p: {'volume': body_volume(p) * p.count, 'bodies': p.count})


# Patterns of patterns. A row is [count, dx, dy, dz]; a ring is [count, degrees] around the z axis through (ax, ay).

def row_places(row):
    n, d = row[0], np.array(row[1:4], dtype=float)
    return [(np.eye(3), d * k) for k in range(n)]


def ring_places(ring, axis):
    n, total = ring
    share = n if abs(total) == 360 else n - 1
    out = []
    for k in range(n):
        r = turn3(0, 0, total * k / share)
        a = np.array([axis[0], axis[1], 0.0])
        out.append((r, a - r @ a))
    return out


def screw_places(screw):
    n, step, rise = screw
    return [(turn3(0, 0, step * k), np.array([0, 0, rise * k])) for k in range(n)]


def nest(first, second):
    """For each place of the first pattern all of the second one: the second is applied first."""
    return [(r1 @ r2, r1 @ t2 + t1) for r1, t1 in first for r2, t2 in second]


PATTERNS = ('function ring_ang(r, k) = r[1] * k / (abs(r[1]) == 360 ? r[0] : r[0] - 1);\n'
            'module in_row(r) for (k = [0 : r[0] - 1]) translate([r[1] * k, r[2] * k, r[3] * k]) children();\n'
            'module in_ring(r) for (k = [0 : r[0] - 1]) translate(axis) rotate([0, 0, ring_ang(r, k)]) '
            'translate(-axis) children();\n'
            'module in_screw(s) for (k = [0 : s[0] - 1]) translate([0, 0, s[2] * k]) rotate([0, 0, s[1] * k]) '
            'children();\n')


def combined_case(name, why, order, apart=True, at=(10, 0, 0), axis=(0, 0, 0), **parts):
    """`order` is a list of words, the outer pattern first."""
    given = dict(SIZE, what='combined', order='+'.join(order), at=list(at), axis=list(axis), **parts)

    def places(p):
        found = [(np.eye(3), np.zeros(3))]
        for word in p.order.split('+'):
            value = getattr(p, word)
            part = (row_places(value) if word.startswith('row') else
                    ring_places(value, p.axis) if word.startswith('ring') else screw_places(value))
            found = nest(found, part)
        return found

    def occ(p):
        one = moved(made(p), p.at)
        return whole([placed(one, affine(r, t)) for r, t in places(p)], apart)

    text = BODY + PATTERNS + ' '.join(
        '%s(%s)' % ('in_row' if w.startswith('row') else 'in_ring' if w.startswith('ring') else 'in_screw', w)
        for w in order) + ' translate(at) body();'

    def formula(p):
        n = len(places(p))
        out = {'volume': body_volume(p) * n}
        if apart:
            out['bodies'] = n
        return out
    return Case(name, why, given, occt=occ, scad=text, formula=formula)


# Varied: copy k is 1 + growth * k times as large and turned by angle * k about the axis through `centre`.

def varied_case(name, why, how, growth=0.0, angle=0.0, axis=(0, 0, 1), centre=(2, 1, 0), count=5, pitch=9, ring=None,
                form='body', apart=True, **extra):
    given = dict(SIZE, what='varied', how=how, growth=growth, angle=angle, axis=list(axis), centre=list(centre), count=count,
                 pitch=pitch, ring=ring or [1, 360], form=form, at=[12 if how == 'ring' else 0, 0, 0],
                 rad=extra.get('rad', 1.5), high=extra.get('high', 3))

    def base(p):
        if p.form == 'body':
            return moved(made(p), p.at)
        return moved(cylinder(p.rad, p.high), p.at)

    def occ(p):
        u = np.array(p.axis, dtype=float)
        u /= np.linalg.norm(u)
        c = np.array(p.centre, dtype=float) + np.array(p.at, dtype=float)
        found = []
        for k in range(p.count):
            one = base(p)
            if k:
                size = 1 + p.growth * k
                grown = gp_Trsf()
                from OCP.gp import gp_Pnt
                grown.SetScale(gp_Pnt(*map(float, c)), float(size))
                one = placed(one, grown)
                one = turned(one, p.angle * k, axis=u, origin=c)
                if p.how == 'row':
                    one = moved(one, (p.pitch * k, 0, 0))
                else:
                    one = turned(one, p.ring[1] * k / p.ring[0], origin=(0, 0, 0))
            found.append(one)
        return whole(found, apart)

    text = (BODY + 'module base() translate(at) { if (form == "body") body(); else cylinder(r = rad, h = high); }\n'
            'c = centre + at;\n'
            'for (k = [0 : count - 1])\n'
            '  translate(how == "row" ? [pitch * k, 0, 0] : [0, 0, 0]) rotate([0, 0, how == "row" ? 0 : '
            'ring[1] * k / ring[0]])\n'
            '  translate(c) rotate(a = angle * k, v = axis) scale((1 + growth * k) * [1, 1, 1]) translate(-c) base();')

    def formula(p):
        v = body_volume(p) if p.form == 'body' else pi * p.rad ** 2 * p.high
        out = {'volume': v * sum((1 + p.growth * k) ** 3 for k in range(p.count))}
        if apart:
            out['bodies'] = p.count
        return out
    return Case(name, why, given, occt=occ, scad=text, formula=formula)


RECT = [[0, 0], [40, 0], [40, 24], [0, 24]]
CONCAVE = [[0, 0], [40, 0], [40, 12], [18, 12], [18, 32], [0, 32]]
ARROW = [[-19, -11], [3, -11], [3, -17], [23, 1], [3, 19], [3, 9], [-19, 9]]

CASES = [
    # onto_points
    points_case('scattered_points', 'Copies on points that lie anywhere in space, with the body away from all of them.',
                [[12, 3, 0], [-9, 7, 2], [4, -15, 6], [20, 20, -5]], [0, 0, 0]),
    points_case('base_among_points', 'One of the points is the place of the original: it must not come twice.',
                [[0, 0, 0], [8, 1, 0], [3, 11, 0], [-7, -2, 4]], [0, 0, 0]),
    points_case('base_in_the_middle', 'The place of the original is the third point of the list, away from the origin.',
                [[30, 0, 0], [20, 9, 0], [5, 6, 2], [-10, 0, 0]], [5, 6, 2]),
    points_case('only_the_original', 'The only point is the place of the original: nothing is added.',
                [[4, 4, 4]], [4, 4, 4]),
    points_case('far_from_origin', 'Points far from the origin, to catch a place that is lost to rounding.',
                [[10000, -20000, 3000], [10012.5, -20000.25, 3000], [10000, -19990, 3007]],
                [10000, -20000, 3000]),
    points_case('wide_spread', 'A small body on points that are a metre apart.',
                [[500, 0, 0], [0, -500, 0], [250, 250, 400], [-500, -500, -500]], [0, 0, 0]),
    points_case('steps_in_space', 'Twenty points on a slanted line in space.',
                [[7 * i, 3 * i, 2 * i] for i in range(1, 21)], [0, 0, 0]),
    points_case('many_points', 'A hundred and twenty points in a slanted array, none touching.',
                [[9 * i + j, 7 * j, 0.5 * i] for i in range(10) for j in range(12)], [0, 0, 0]),
    points_case('overlapping_on_points', 'Copies that overlap by a part: they must become one solid.',
                [[3, 0.5, 0], [6, 1, 0], [20, 0, 0]], [0, 0, 0], apart=False),
    points_case('touching_on_points', 'Copies that touch in faces make one body without a wall between them.',
                [[5, 0, 0], [10, 0, 0], [0, 0, 1.5]], [0, 0, 0], apart=False),

    # onto_frames
    frames_case('quarter_turns', 'Copies turned by quarter turns about z: a wrong hand moves them.',
                [[20, 0, 0, 0, 0, 90], [0, 20, 0, 0, 0, 180], [-20, 0, 0, 0, 0, 270]], [0, 0, 0, 0, 0, 0]),
    frames_case('slanted_frames', 'Frames tilted about all three axes: a wrong order of turns shows.',
                [[15, 3, 2, 30, 45, 60], [-14, 9, 1, -40, 20, 110], [4, -18, 5, 75, -35, -20]],
                [0, 0, 0, 0, 0, 0]),
    frames_case('from_a_slanted_frame', 'The original lies in a frame that is itself turned and moved.',
                [[20, 0, 0, 0, 0, 0], [0, 25, 3, 90, 0, 0], [-18, -6, 4, 0, 30, 90]], [3, 4, 5, 20, -30, 50]),
    frames_case('frame_equals_from', 'One of the frames is the start: it must not come twice.',
                [[0, 0, 0, 0, 0, 0], [12, 0, 0, 0, 0, 45]], [0, 0, 0, 0, 0, 0]),
    frames_case('upside_down', 'Half turns about x, y and z, which a mirror would not tell apart for a symmetric body.',
                [[14, 0, 0, 180, 0, 0], [28, 0, 0, 0, 180, 0], [42, 0, 0, 0, 0, 180]], [0, 0, 0, 0, 0, 0]),
    frames_case('far_frames', 'Frames far from the origin with turns.',
                [[5000, 8000, -3000, 12, 34, 56], [5030, 8000, -3000, -56, 12, -34]],
                [5000, 8050, -3000, 10, 10, 10]),

    # square grids
    grid_case('square_in_rectangle', 'A grid whose points lie on the border of a rectangle: they count as inside.',
              'square', 8, 0, 0, outer=RECT),
    grid_case('square_with_margin', 'With a margin the points on the border drop out and the others stay.',
              'square', 6, 0, 2, outer=RECT),
    grid_case('square_margin_touches', 'The margin is exactly the distance of the outer points from the border.',
              'square', 8, 0, 8, outer=[[0, 0], [48, 0], [48, 32], [0, 32]]),
    grid_case('square_with_holes', 'Holes in the outline, round and square, take points and their margin with them.',
              'square', 5, 0, 1, outer=[[0, 0], [45, 0], [45, 30], [0, 30]], holes=[[12, 12, 5]],
              boxes=[[24, 8, 38, 22]]),
    grid_case('square_in_circle', 'A round outline: the facets must not decide a point.',
              'square', 4.5, 0, 0.5, circle=[3, -2, 17]),
    grid_case('square_in_concave', 'A concave outline, in which the box of the outline holds points that are outside.',
              'square', 5, 0, 1, outer=CONCAVE),
    grid_case('square_turned', 'Rows at 23 degrees: a wrong hand moves every point.', 'square', 5.3, 23, 0.75,
              outer=ARROW),
    grid_case('square_turned_more', 'Rows at 118 degrees in a concave outline.', 'square', 6.1, 118, 0.5,
              outer=CONCAVE),
    grid_case('square_slanted_plane', 'The grid lies in a plane that is tilted and turned and far from the origin.',
              'square', 6, 15, 1, outer=RECT, tilt=35, yaw=50, origin=(1000, -500, 200)),
    grid_case('square_many', 'About a hundred and fifty points in a rectangle.', 'square', 3, 0, 0.5,
              outer=[[0, 0], [45, 0], [45, 30], [0, 30]], apart=False, parts=parts_of(2, 2, 1, 1, [1.25, 0.125, 0.5, 0.5, 0.5])),

    # hexagonal grids
    grid_case('hexagonal_rectangle', 'Every second row is moved by half a step.', 'hexagonal', 6, 0, 1,
              outer=RECT),
    grid_case('hexagonal_border', 'Points on the border of a rectangle with the margin 0.', 'hexagonal', 8, 0, 0,
              outer=[[0, 0], [40, 0], [40, 20], [0, 20]]),
    grid_case('hexagonal_ring', 'A round outline with a round hole.', 'hexagonal', 4.7, 0, 1, circle=[0, 0, 18],
              holes=[[1, 2, 6]]),
    grid_case('hexagonal_concave_turned', 'Turned by 40 degrees in an arrow with a notch.', 'hexagonal', 5.2, 40,
              0.8, outer=ARROW),
    grid_case('hexagonal_slanted_plane', 'A hexagonal grid in a steep plane.', 'hexagonal', 5.5, 10, 1, outer=CONCAVE,
              tilt=80, yaw=-30, origin=(50, 60, -70)),
    grid_case('hexagonal_wide_margin', 'A margin that leaves a few points only, and a box cut out.', 'hexagonal', 5,
              0, 5, outer=[[0, 0], [40, 0], [40, 26], [0, 26]], boxes=[[14, 6, 22, 20]]),

    # random
    random_case('random_in_ring', 'Random points in a ring, with a distance between them and from the borders.', 14,
                4, 1, 7, circle=[3, 4, 20], holes=[[3, 4, 7]]),
    random_case('random_in_concave', 'Random points in a concave outline: none in the notch.', 18, 4, 1, 2024,
                outer=CONCAVE),
    random_case('random_one', 'A single random point.', 1, 0, 0, 1, outer=RECT),
    random_case('random_with_holes', 'Random points beside round and square holes with a margin.', 25, 2.5, 1.5, 99,
                outer=[[0, 0], [45, 0], [45, 30], [0, 30]], holes=[[12, 12, 5]], boxes=[[24, 8, 38, 22]]),
    random_case('random_slanted', 'Random points in a tilted plane far from the origin.', 16, 3, 0.5, 123456789,
                outer=ARROW, tilt=40, yaw=70, origin=(-800, 900, 100)),
    random_case('random_tight', 'Many darts are thrown away because there is little room.', 30, 4.2, 0, 5,
                outer=RECT),

    # combined
    combined_case('row_of_rings', 'A row of rings: the ring goes around its own axis in every copy of the row.',
                  ['row', 'ring'], row=[3, 45, 0, 0], ring=[5, 360]),
    combined_case('ring_of_rows', 'A ring of rows: the row is turned with the ring. The other order gives other places.',
                  ['ring', 'row'], ring=[5, 360], row=[3, 9, 0, 0], at=(14, 0, 0)),
    combined_case('part_ring_of_rows', 'A ring over 100 degrees of rows that climb.', ['ring', 'row'],
                  ring=[3, 100], row=[3, 4, 1, 7], at=(30, 0, 0)),
    combined_case('row_of_row', 'A row of rows, a block of copies.', ['row', 'row_b'], row=[4, 9, 2, 0],
                  row_b=[3, 0, 8, 3]),
    combined_case('screw_of_row', 'A spiral staircase of rows.', ['screw', 'row'], screw=[6, 65, 7],
                  row=[2, 9, 0, 0], at=(12, 0, 0)),
    combined_case('three_patterns', 'A row of rings of rows, built as a pattern of a pattern of a pattern.',
                  ['row', 'ring', 'row_b'], row=[2, 110, 0, 0], ring=[4, 360], row_b=[2, 0, 0, 5], at=(16, 0, 0)),
    combined_case('two_rings', 'A ring of rings around the same axis, turned by different angles.', ['ring', 'ring_b'],
                  ring=[3, 360], ring_b=[2, 50], at=(20, 0, 0), axis=(0, 0, 0)),
    combined_case('ring_off_axis', 'A row of rings whose axis lies away from the origin.', ['row', 'ring'],
                  row=[2, 40, 25, 0], ring=[6, 360], at=(25, 10, 0), axis=(11, 8, 0)),
    combined_case('many_combined', 'A row of fourteen by a row of ten.', ['row', 'row_b'], row=[14, 7, 0, 0],
                  row_b=[10, 1, 6, 0]),

    # varied
    varied_case('growing_row', 'Each copy of a row is 0.1 larger than the one before, around a corner of the body.',
                'row', growth=0.1, pitch=12),
    varied_case('shrinking_row', 'Copies that shrink down to 0.2 of the size.', 'row', growth=-0.2, pitch=9),
    varied_case('growing_ring', 'Copies around a ring grow: the growth goes with the number, not with the place.',
                'ring', growth=0.12, ring=[5, 360]),
    varied_case('turning_row', 'Each copy of a row is turned 25 degrees further about its own foot.', 'row',
                angle=25),
    varied_case('turning_backwards', 'A negative angle turns the other way.', 'row', angle=-40, centre=(1, 0.5, 0)),
    varied_case('turning_slanted_axis', 'The axis of the turn is slanted in space.', 'row', angle=50,
                axis=(1 / sqrt(3), 1 / sqrt(3), 1 / sqrt(3)), pitch=12, count=4),
    varied_case('growth_and_turn', 'Size and angle change together, about a point outside the body.', 'row',
                growth=0.07, angle=33, centre=(-2, -1, 1), pitch=16, count=6),
    varied_case('ring_growth_and_turn', 'A ring of copies that grow and turn.', 'ring', growth=0.05, angle=20,
                ring=[6, 360], count=6),
    varied_case('growing_pins', 'Cylinders that become much larger: their facets must be made anew.', 'row',
                growth=1.5, form='pin', centre=(0, 0, 0), count=4, pitch=22, rad=1, high=2),
]
