# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Straight roofs: the whole solid between an outline of lines and the roof that rises equally steeply from its sides."""
import math
from math import cos, pi, radians, sin, sqrt, tan

from judge import Case
from occt import Refused, box, cut, extrude, join, merged, polygon, spot
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon

# `rows` holds the corners of all borders: [border, x, y]. Border 0 is the outer one and goes counter-clockwise, holes
# go clockwise. `slope` is in degrees. A side rises from its line: at (x, y) the roof is no higher than
# tan(slope) times the distance from that line towards the inside.
#
# Neither judge has a roof of its own. The body is built in three ways:
#  - every convex part is what lies under the planes of its sides; the body is the union of the parts,
#  - an outline with right angles only is the union of the hipped roofs over its largest rectangles (OpenCascade), and
#    the prism less the outside moved along a square pyramid (OpenSCAD: minkowski),
#  - an outline whose sides all have the same distance from one point is a pyramid to the point above it (OpenSCAD).


def borders(rows):
    found = {}
    for border, x, y in rows:
        found.setdefault(border, []).append((x, y))
    return [found[n] for n in sorted(found)]


def sides(rows):
    """All sides as (a, b). The inside is on their left."""
    return [(o[i], o[(i + 1) % len(o)]) for o in borders(rows) for i in range(len(o))]


def size(outline):
    """The area inside of an outline, positive counter-clockwise."""
    x0, y0 = outline[0]
    return sum((a[0] - x0) * (b[1] - y0) - (b[0] - x0) * (a[1] - y0)
               for a, b in zip(outline, outline[1:] + outline[:1])) / 2


def area(rows):
    return sum(size(o) for o in borders(rows))


def bounds(rows):
    xs, ys = [r[1] for r in rows], [r[2] for r in rows]
    return min(xs), min(ys), max(xs), max(ys)


def line_of(a, b):
    """The line of a side as (nx, ny, c): nx x + ny y - c is the distance to the inside."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    long = math.hypot(dx, dy)
    return -dy / long, dx / long, (-dy * a[0] + dx * a[1]) / long


# OpenCascade: what lies under the planes of some sides.

def under(lines, t, around, high):
    """The solid over the floor below all planes z = t (nx x + ny y - c). `around` is a square that holds it."""
    x0, y0, half = around
    corners = [(x0 - half, y0 - half), (x0 + half, y0 - half), (x0 + half, y0 + half), (x0 - half, y0 + half)]
    body = box((2 * half, 2 * half, high), (x0 - half, y0 - half, 0))
    for nx, ny, c in lines:
        face = polygon([(x, y, t * (nx * x + ny * y - c)) for x, y in corners])
        # All that is higher than the plane goes.
        body = cut(body, extrude(face, (0, 0, high + 8 * half * t)))
    return body


def square(rows):
    x0, y0, x1, y1 = bounds(rows)
    return (x0 + x1) / 2, (y0 + y1) / 2, max(x1 - x0, y1 - y0)


def united(bodies):
    return merged(bodies[0] if len(bodies) == 1 else join(*bodies))


# Outlines with right angles only.

def inside(rows, x, y):
    found = False
    for (ax, ay), (bx, by) in sides(rows):
        if ax == bx and ax > x and min(ay, by) < y < max(ay, by):
            found = not found
    return found


def grid(rows):
    """The lines through all corners, and which cells between them belong to the area."""
    xs, ys = sorted({r[1] for r in rows}), sorted({r[2] for r in rows})
    cells = {(i, j) for i in range(len(xs) - 1) for j in range(len(ys) - 1)
             if inside(rows, (xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2)}
    return xs, ys, cells


def rectangles(rows):
    """The rectangles of the area that lie in no larger one of it: [x0, y0, x1, y1]."""
    xs, ys, cells = grid(rows)
    all_ = []
    for i in range(len(xs) - 1):
        for k in range(i + 1, len(xs)):
            for j in range(len(ys) - 1):
                for m in range(j + 1, len(ys)):
                    if all((a, b) in cells for a in range(i, k) for b in range(j, m)):
                        all_.append((i, j, k, m))
    largest = [r for r in all_ if not any(o != r and o[0] <= r[0] and o[1] <= r[1] and o[2] >= r[2] and o[3] >= r[3]
                                          for o in all_)]
    return [(xs[i], ys[j], xs[k], ys[m]) for i, j, k, m in largest]


def hipped_roofs(p):
    """The union of the hipped roofs over the largest rectangles."""
    t = tan(radians(p.slope))
    found = []
    for x0, y0, x1, y1 in rectangles(p.rows):
        corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        lines = [line_of(corners[i], corners[(i + 1) % 4]) for i in range(4)]
        half = max(x1 - x0, y1 - y0)
        found.append(under(lines, t, ((x0 + x1) / 2, (y0 + y1) / 2, half), t * half))
    return united(found)


def front_area(rows, d):
    """What is left of an area with right angles when every side has moved inwards by d."""
    xs, ys, cells = grid(rows)
    far = 4 * d + 1
    xo, yo = [xs[0] - far, *xs, xs[-1] + far], [ys[0] - far, *ys, ys[-1] + far]
    # The outside, moved out by d.
    out = [(xo[i] - d, yo[j] - d, xo[i + 1] + d, yo[j + 1] + d)
           for i in range(len(xo) - 1) for j in range(len(yo) - 1) if (i - 1, j - 1) not in cells]
    left = 0.0
    for i, j in cells:
        x0, y0, x1, y1 = xs[i], ys[j], xs[i + 1], ys[j + 1]
        near = [o for o in out if o[0] < x1 and o[2] > x0 and o[1] < y1 and o[3] > y0]
        us = sorted({x0, x1, *(v for o in near for v in (o[0], o[2]) if x0 < v < x1)})
        vs = sorted({y0, y1, *(v for o in near for v in (o[1], o[3]) if y0 < v < y1)})
        for a, b in zip(us, us[1:]):
            for c, e in zip(vs, vs[1:]):
                x, y = (a + b) / 2, (c + e) / 2
                if not any(o[0] < x < o[2] and o[1] < y < o[3] for o in near):
                    left += (b - a) * (e - c)
    return left


def depth(rows):
    """How far the front moves until nothing is left of an area with right angles."""
    return max(min(x1 - x0, y1 - y0) / 2 for x0, y0, x1, y1 in rectangles(rows))


def front_volume(rows, t):
    """The volume as the integral of the front's area over the height. Between two events the area is of the second
    degree, so Simpson's rule is exact there."""
    xs, ys, _cells = grid(rows)
    deep = depth(rows)
    steps = {0.0, deep}
    for values in (xs, ys):
        for a in values:
            for b in values:
                steps |= {v for v in (b - a, (b - a) / 2) if 0 < v < deep}
    steps = sorted(steps)
    whole = 0.0
    for a, b in zip(steps, steps[1:]):
        # The ends a little inside, so that no rounding decides what happens at an event.
        e = (b - a) * 1e-9
        whole += (b - a) / 6 * (front_area(rows, a + e) + 4 * front_area(rows, (a + b) / 2) + front_area(rows, b - e))
    return t * whole


def known(rows, slope, volume, deep, **more):
    """What is known by hand. Every side of the roof has the same slope, so its area is that of the floor divided by the
    cosine."""
    x0, y0, x1, y1 = bounds(rows)
    return dict(volume=volume, area=area(rows) * (1 + 1 / cos(radians(slope))),
                box=[x0, y0, 0, x1, y1, deep * tan(radians(slope))], bodies=1, **more)


# OpenSCAD.

OUTLINE = '''
module outline() {
    difference() {
        polygon([for (r = rows) if (r[0] == 0) [r[1], r[2]]]);
        for (b = [1 : 4]) if (len([for (r = rows) if (r[0] == b) 1]) > 0)
            polygon([for (r = rows) if (r[0] == b) [r[1], r[2]]]);
    }
}
'''

# The prism over the outline less everything that is nearer to the outside, along x or y, than the height allows.
SQUARE_OUTSIDE = OUTLINE + '''
xs = [for (r = rows) r[1]];
ys = [for (r = rows) r[2]];
wide = high / tan(slope);
difference() {
    linear_extrude(high) outline();
    minkowski() {
        linear_extrude(1) difference() {
            translate([min(xs) - 8, min(ys) - 8]) square([max(xs) - min(xs) + 16, max(ys) - min(ys) + 16]);
            outline();
        }
        // A square pyramid that stands on its point.
        translate([0, 0, high]) mirror([0, 0, 1]) linear_extrude(high, scale = 0) square(2 * wide, center = true);
    }
}
'''

# A rectangle of the size L x W: what two gabled roofs share, one along x and one along y. OpenSCAD 2021.01 rounds the
# corners of a flat figure to about 2^-16 mm, so it is built 1024 times as large and made small afterwards.
GABLES = '''
l = 1024 * L;
w = 1024 * W;
h = w / 2 * tan(slope);
scale(1 / 1024) intersection() {
    rotate([90, 0, 90]) linear_extrude(l) polygon([[0, 0], [w, 0], [w / 2, h]]);
    translate([0, w, 0]) rotate([90, 0, 0]) linear_extrude(w) polygon([[0, 0], [l, 0], [l - w / 2, h], [w / 2, h]]);
}
'''

PYRAMID = OUTLINE + '''
translate([apex[0], apex[1], 0]) linear_extrude(inner * tan(slope), scale = 0)
    translate([-apex[0], -apex[1]]) outline();
'''

# `planes` holds a x + b y - c = 0 for every side, in whole numbers. `pieces` names the sides of each convex part.
# What is higher than a plane is a block whose floor is that plane; the slope of each is a fraction of 2^20, so that all
# of its corners lie on OpenSCAD's grid and stay in one plane.
PLANES = '''
module higher(p) {
    k = round(tan(slope) / norm([p[0], p[1]]) * 1048576) / 1048576;
    c = [[-half, -half], [half, -half], [half, half], [-half, half]];
    polyhedron(
        points = [for (q = c) [q[0], q[1], k * (p[0] * q[0] + p[1] * q[1] - p[2])], for (q = c) [q[0], q[1], high]],
        faces = [[0, 1, 2, 3], [7, 6, 5, 4], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]]);
}
union() for (piece = pieces) difference() {
    translate([-half, -half, 0]) cube([2 * half, 2 * half, high]);
    for (i = piece) higher(planes[i]);
}
'''


def power(x):
    """The next power of two, at least 1/16: a height for OpenSCAD that its grid holds exactly."""
    return max(1 / 16, 2.0 ** math.ceil(math.log2(x)))


def B(*outlines):
    return [[n, *point] for n, o in enumerate(outlines) for point in o]


def rectangle(x, y, w, h):
    return [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]


def clockwise(outline):
    return [outline[0], *outline[:0:-1]]


def right(name, why, rows, slope, volume=None, **more):
    """An outline with right angles only. `volume` is a closed formula for tan(slope) = 1."""
    t = tan(radians(slope))

    def formula(p):
        integral = front_volume(p.rows, t)
        if volume is not None:
            assert abs(volume * t - integral) < 1e-6 * integral, (name, volume * t, integral)
        return known(p.rows, p.slope, integral if volume is None else volume * t, depth(p.rows), **more)

    return Case(name, why, dict(rows=rows, slope=slope, high=power(t * depth(rows))), occt=hipped_roofs,
                scad=SQUARE_OUTSIDE, formula=formula)


def gabled(name, why, long, wide, slope):
    """A rectangle with sides that OpenSCAD's minkowski rounds too coarsely."""
    t = tan(radians(slope))
    rows = B(rectangle(0, 0, long, wide))
    return Case(name, why, dict(rows=rows, slope=slope, L=long, W=wide), occt=hipped_roofs, scad=GABLES,
                formula=lambda p: known(p.rows, p.slope, hipped(long, wide) * t, wide / 2, faces=5))


def touching(name, why, rows, slope, apex, inner, **more):
    """An outline whose sides all have the distance `inner` from `apex`. `pieces` names the sides of its convex
    parts."""
    pieces = more.pop('pieces', [list(range(len(rows)))])
    t = tan(radians(slope))
    for a, b in sides(rows):
        nx, ny, c = line_of(a, b)
        assert abs(nx * apex[0] + ny * apex[1] - c - inner) < 1e-9 * inner, name

    def make(p):
        lines = [line_of(a, b) for a, b in sides(p.rows)]
        half = square(p.rows)[2]
        return united([under([lines[i] for i in piece], t, square(p.rows), 2 * t * half) for piece in pieces])

    return Case(name, why, dict(rows=rows, slope=slope, apex=list(apex), inner=inner), occt=make, scad=PYRAMID,
                formula=lambda p: known(p.rows, p.slope, area(p.rows) * inner * t / 3, inner, **more))


def lowest(lines, around):
    """The volume, for tan(slope) = 1, under all of these planes: for each plane the floor on which it is the lowest,
    and the distance of the middle of that floor from its line."""
    whole = 0.0
    x0, y0, half = around
    for i, (nx, ny, c) in enumerate(lines):
        floor = [(x0 - half, y0 - half), (x0 + half, y0 - half), (x0 + half, y0 + half), (x0 - half, y0 + half)]
        # Where this plane is above the floor and below all others.
        for a, b, d in [(nx, ny, c)] + [(mx - nx, my - ny, e - c) for j, (mx, my, e) in enumerate(lines) if j != i]:
            kept = []
            for p, q in zip(floor, floor[1:] + floor[:1]):
                u, v = a * p[0] + b * p[1] - d, a * q[0] + b * q[1] - d
                if u >= 0:
                    kept.append(p)
                if (u >= 0) != (v >= 0):
                    s = u / (u - v)
                    kept.append((p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1])))
            floor = kept
            if not floor:
                break
        if len(floor) > 2:
            base = floor[0]
            total = mx_ = my_ = 0.0
            for p, q in zip(floor[1:], floor[2:]):
                part = size([base, p, q])
                total += part
                mx_ += part * (base[0] + p[0] + q[0]) / 3
                my_ += part * (base[1] + p[1] + q[1]) / 3
            if total > 0:
                whole += total * (nx * mx_ / total + ny * my_ / total - c)
    return whole


def angled(name, why, rows, slope, pieces, deep, **more):
    """An outline with other angles: the union of convex parts, each under the planes of its sides. Two parts."""
    t = tan(radians(slope))
    planes = []
    for a, b in sides(rows):
        dx, dy = b[0] - a[0], b[1] - a[1]
        g = math.gcd(dx, dy)
        planes.append([-dy // g, dx // g, (-dy * a[0] + dx * a[1]) // g])

    def make(p):
        lines = [line_of(a, b) for a, b in sides(p.rows)]
        half = square(p.rows)[2]
        return united([under([lines[i] for i in piece], t, square(p.rows), t * half) for piece in pieces])

    def formula(p):
        lines = [line_of(a, b) for a, b in sides(p.rows)]
        one, two = pieces
        both = sorted(set(one) | set(two))
        volume = sum(s * lowest([lines[i] for i in chosen], square(p.rows))
                     for s, chosen in ((1, one), (1, two), (-1, both)))
        return known(p.rows, p.slope, volume * t, deep, **more)

    given = dict(rows=rows, slope=slope, planes=planes, pieces=pieces, half=power(2 * max(map(abs, bounds(rows)))),
                 high=1024)
    return Case(name, why, given, occt=make, scad=PLANES, formula=formula)


def hipped(long, wide):
    """A hipped roof of 45 degrees: width squared, times three lengths less the width, by 12."""
    return wide * wide * (3 * long - wide) / 12


RECTANGLE = B(rectangle(0, 0, 40, 30))
L_EQUAL = B([(0, 0), (60, 0), (60, 20), (20, 20), (20, 60), (0, 60)])
L_WIDTHS = B([(0, 0), (60, 0), (60, 30), (14, 30), (14, 50), (0, 50)])
TEE = B([(20, 0), (40, 0), (40, 30), (60, 30), (60, 50), (0, 50), (0, 30), (20, 30)])
U = B([(0, 0), (40, 0), (40, 40), (28, 40), (28, 10), (12, 10), (12, 40), (0, 40)])
CROSS = B([(10, 0), (20, 0), (20, 10), (30, 10), (30, 20), (20, 20), (20, 30), (10, 30), (10, 20), (0, 20), (0, 10),
           (10, 10)])
YARD = B(rectangle(0, 0, 60, 50), clockwise(rectangle(12, 14, 30, 16)))
ROOMS = B([(0, 0), (20, 0), (20, 8), (40, 8), (40, 0), (60, 0), (60, 20), (40, 20), (40, 12), (20, 12), (20, 20),
           (0, 20)])
COMB = B([(0, 0), (70, 0), (70, 30), (58, 30), (58, 10), (44, 10), (44, 30), (26, 30), (26, 10), (8, 10), (8, 30),
          (0, 30)])
NOTCH = B([(0, 0), (10000 / 2, 0), (10000 / 2, 0.01), (5000.01, 0.01), (5000.01, 0), (10000, 0), (10000, 8000),
           (0, 8000)])
FAR = B([(x + 23000, y - 18000) for x, y in [(0, 0), (60, 0), (60, 20), (20, 20), (20, 60), (0, 60)]])


def many(count, radius):
    return [(radius * cos(2 * pi * i / count), radius * sin(2 * pi * i / count)) for i in range(count)]


# A dart: its two halves are mirrored, so one point of its middle has the same distance from all four lines.
DART = [(0, 0), (30, 15), (60, 0), (30, 40)]
DART_Y = (120 + 30 * sqrt(5)) / (2 * sqrt(5) + 3)


def no_height(p):
    """A roof that does not rise is a block without a height."""
    try:
        return extrude(polygon(borders(p.rows)[0]), (0, 0, tan(radians(p.slope))))
    except Exception as error:      # OpenCascade reports a failure in many ways, and all of them mean "refused"
        raise Refused(str(error)) from None


def touching_hole(p):
    outer, hole = borders(p.rows)

    def wire(points):
        maker = BRepBuilderAPI_MakePolygon()
        for x, y in points:
            maker.Add(spot((x, y)))
        maker.Close()
        return maker.Wire()

    face = BRepBuilderAPI_MakeFace(wire(outer), True)
    face.Add(wire(hole))
    return extrude(face.Face(), 10)


CASES = [
    right('rectangle', 'Four hips and a ridge.', RECTANGLE, 45, hipped(40, 30), faces=5),
    touching('square_pyramid', 'All four faces meet in one point, where the ridge has no length.',
             B(rectangle(0, 0, 30, 30)), 30, (15, 15), 15.0, faces=5),
    touching('triangle', 'Three corners that are all different, and one peak.', B([(0, 0), (40, 0), (0, 30)]), 45,
             (10, 10), 10.0, faces=4),
    touching('many_sides', 'A regular polygon of 48 sides: all of them vanish at one moment.', B(many(48, 20)), 30,
             (0, 0), 20 * cos(pi / 48), faces=49),
    right('l_equal', 'Two wings of one width: the ridges meet on the diagonal of the corner.', L_EQUAL, 45,
          2 * hipped(60, 20) - hipped(20, 20), faces=7),
    right('l_widths', 'Wings of different widths: the lower ridge runs into the higher roof.', L_WIDTHS, 30, faces=7),
    right('tee', 'Two corners that point inwards on the way to one ridge.', TEE, 45, faces=9),
    right('u_shape', 'A steep roof over three wings.', U, 80, faces=9),
    right('cross_flat', 'Four corners that point inwards, a flat roof, one peak of four valleys.', CROSS, 10, faces=13),
    right('courtyard', 'A yard off the middle: the roof runs around it with ridges at different heights.', YARD, 30,
          faces=9),
    right('two_rooms', 'The passage closes first, and the front falls apart into two.', ROOMS, 45),
    right('comb', 'Parallel sides on one line, each with a face of its own.', COMB, 45),
    gabled('very_thin', 'A strip of 1000 x 0.1 mm: a ridge of almost the whole length.', 1000, 0.1, 45),
    right('tiny_notch', 'A notch of 0.01 mm in a plate of 10 m.', NOTCH, 45),
    right('far_away', 'Two wings far from the origin.', FAR, 45, 2 * hipped(60, 20) - hipped(20, 20), faces=7),
    right('steep_rectangle', 'A slope of 80 degrees.', RECTANGLE, 80, hipped(40, 30), faces=5),
    right('flat_rectangle', 'A slope of 10 degrees.', RECTANGLE, 10, hipped(40, 30), faces=5),
    angled('notched_gable', 'A corner that points inwards between slanted sides: a straight valley.',
           B([(0, 0), (60, 0), (60, 40), (30, 25), (0, 40)]), 30, [[0, 1, 2, 4], [0, 1, 3, 4]],
           # On each side the highest point is as far from the floor's side, the end and the side of the notch.
           deep=80 / (3 + sqrt(5)), faces=6),
    touching('dart', 'A corner that points inwards, and all four faces meet in one point.', B(DART), 45, (30, DART_Y),
             (2 * DART_Y - 30) / sqrt(5), pieces=[[0, 2, 3], [1, 2, 3]], faces=5),
    Case('slope_zero', 'A roof that does not rise is no body.', dict(rows=RECTANGLE, slope=0), occt=no_height,
         refused=True),
    Case('touching_hole', 'A hole with a corner on the border.',
         dict(rows=B(rectangle(0, 0, 40, 30), [(20, 0), (14, 9), (26, 9)]), slope=45), occt=touching_hole,
         refused=True),
]
