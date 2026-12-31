# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lattice bars: round bars with a ball at every end, all joined, also as the cells of a strut lattice."""
import itertools
from math import acos, pi, sqrt

from judge import Case
from occt import Refused, box, check, common, cone, cylinder, join, sphere

# A bar is (x0, y0, z0, x1, y1, z1, r0, r1): a truncated cone from point to point with its flat end discs, and a ball of
# the radius r0 at the first and r1 at the second end. A lattice is `kind`, `cell`, `count`, `radius`: the cells stand
# from the origin, a bar that two cells share counts once, and nothing is cut off (give `box` = [x0,y0,z0,x1,y1,z1] for
# that). The judges are given bars in which pieces of one straight line have become one bar: the same set of points.


# The bars of a cell, in half cells.
def cell_bars(kind):
    corners = list(itertools.product((0, 2), repeat=3))
    middles = [tuple(1 if a != axis else side for a in range(3)) for axis in range(3) for side in (0, 2)]
    if kind == 'cubic':
        return [(a, b) for a, b in itertools.combinations(corners, 2) if sum(x != y for x, y in zip(a, b)) == 1]
    if kind == 'body_centred':
        return [(c, (1, 1, 1)) for c in corners]
    faces = [(c, m) for m in middles for c in corners if sum((x - y) ** 2 for x, y in zip(c, m)) == 2]
    if kind == 'face_centred':
        return faces
    if kind == 'octet':
        # Two face middles are sqrt(2) half cells apart when the faces are neighbours, 2 when they are opposite.
        return faces + [(a, b) for a, b in itertools.combinations(middles, 2)
                        if sum((x - y) ** 2 for x, y in zip(a, b)) == 2]
    raise ValueError('no kind %s' % kind)


def lattice_bars(kind, cell, first, last, radius):
    """All bars of the cells with numbers from `first` to `last - 1` on each axis, each once, as bars in millimetres."""
    found = {}
    for number in itertools.product(*(range(a, b) for a, b in zip(first, last))):
        for a, b in cell_bars(kind):
            ends = sorted(tuple(2 * n + x for n, x in zip(number, end)) for end in (a, b))
            found[tuple(ends)] = [*(x * c / 2 for end in ends for x, c in zip(end, cell)), radius, radius]
    return [found[k] for k in sorted(found)]


def sub(a, b):
    return [x - y for x, y in zip(a, b)]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def straightened(bars):
    """Bars of one radius that lie on one line and touch or overlap become one bar: the union stays the same."""
    lines, others = {}, []
    for b in bars:
        p, q, r0, r1 = b[:3], b[3:6], b[6], b[7]
        d = sub(q, p)
        length = sqrt(dot(d, d))
        if r0 != r1:
            others.append(list(b))
            continue
        d = [x / length for x in d]
        if next(x for x in d if abs(x) > 1e-9) < 0:
            d = [-x for x in d]
        foot = [x - dot(p, d) * y for x, y in zip(p, d)]
        key = (*(round(x, 6) + 0.0 for x in (*d, *foot)), r0)
        lines.setdefault(key, (d, foot, []))[2].append(sorted((dot(p, d), dot(q, d))))
    out = []
    for key, (d, foot, spans) in sorted(lines.items()):
        spans.sort()
        joined = [spans[0]]
        for a, b in spans[1:]:
            if a <= joined[-1][1] + 1e-6:
                joined[-1][1] = max(joined[-1][1], b)
            else:
                joined.append([a, b])
        for a, b in joined:
            ends = [round(f + t * x, 9) + 0.0 for t in (a, b) for f, x in zip(foot, d)]
            out.append([*ends, key[-1], key[-1]])
    return out + others


def end_balls(bars):
    """The balls that are needed: one at each end point, the largest, and none that lies wholly inside a bar."""
    at = {}
    for b in bars:
        for p, r in ((b[:3], b[6]), (b[3:6], b[7])):
            key = tuple(round(x, 6) for x in p)
            at[key] = p, max(r, at.get(key, (p, 0))[1])

    def covered(p, r):
        for b in bars:
            if b[6] != b[7] or b[6] < r - 1e-9:
                continue
            d = sub(b[3:6], b[:3])
            t = dot(sub(p, b[:3]), d) / dot(d, d)
            off = sub(sub(p, b[:3]), [t * x for x in d])
            # Strictly between the ends by the radius of the ball, on the axis.
            margin = r / sqrt(dot(d, d))
            if margin <= t + 1e-9 and t <= 1 - margin + 1e-9 and dot(off, off) < 1e-12 and r <= b[6] - 1e-9:
                return True
            if margin - 1e-9 <= t <= 1 - margin + 1e-9 and dot(off, off) < 1e-12 and abs(r - b[6]) < 1e-9:
                return True
        return False
    return [(p, r) for p, r in (at[k] for k in sorted(at)) if not covered(p, r)]


def solids_of(bars):
    rods = []
    for b in bars:
        p, d = b[:3], sub(b[3:6], b[:3])
        length = sqrt(dot(d, d))
        up = [x / length for x in d]
        rods.append(cylinder(b[6], length, p, up) if b[6] == b[7] else cone(b[6], b[7], length, p, up))
    balls = [sphere(r, p) for p, r in end_balls(bars)]
    return rods + balls


def fuse(shapes):
    """All in one operation: joining one after the other gives wrong bodies where many meet in one point."""
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Fuse
    from OCP.TopTools import TopTools_ListOfShape
    if len(shapes) == 1:
        return shapes[0]
    one, others = TopTools_ListOfShape(), TopTools_ListOfShape()
    one.Append(shapes[0])
    for s in shapes[1:]:
        others.Append(s)
    maker = BRepAlgoAPI_Fuse()
    maker.SetArguments(one)
    maker.SetTools(others)
    maker.Build()
    if not maker.IsDone() or maker.Shape().IsNull():
        raise Refused('join: OpenCascade does not finish')
    return maker.Shape()


def joined(bars):
    return fuse(solids_of(straightened(bars)))


def chain_of(bars):
    return join(*solids_of(bars))


def clip(shape, limits):
    low, high = limits[:3], limits[3:]
    return common(shape, box(sub(high, low), low))


# OpenSCAD: a bar is one outline turned about its axis, so its cone and its two balls leave no crumbs between them.
SCAD_BAR = '''
module bar(b) {
    p = [b[0], b[1], b[2]];
    d = [b[3], b[4], b[5]] - p;
    l = norm(d);
    big = l + 2 * (b[6] + b[7]);
    translate(p) rotate([0, acos(d[2] / l), atan2(d[1], d[0])]) rotate_extrude()
        intersection() {
            union() {
                polygon([[0, 0], [b[6], 0], [b[7], l], [0, l]]);
                circle(b[6]);
                translate([0, l]) circle(b[7]);
            }
            translate([0, -big]) square([big, 2 * big + l]);
        }
}
'''


def scad_of(bars=None, limits=False):
    """The text: the parameter `bars`, or bars written out; with `limits` cut to the parameter `box`."""
    if bars is None:
        body = 'for (b = bars) bar(b);'
    else:
        body = 'for (b = %s) bar(b);' % [[float(x) for x in b] for b in straightened(bars)]
    if limits:
        body = ('intersection() { union() { %s } translate([box[0], box[1], box[2]]) '
                'cube([box[3] - box[0], box[4] - box[1], box[5] - box[2]]); }' % body)
    return SCAD_BAR + body


# Formulas

def capsule(length, r):
    return pi * r * r * length + 4 / 3 * pi * r ** 3


def capsule_area(length, r):
    return 2 * pi * r * length + 4 * pi * r * r


def cone_bar(length, r0, r1):
    """Volume and area of a bar with two radii, r0 > r1: the ball of the wide end stands out of the cone."""
    k = (r0 - r1) / length
    z = 2 * r0 * k / (1 + k * k)        # where the sphere of the wide end goes into the cone
    rho = r0 - k * z
    volume = pi * length * (r0 * r0 + r0 * r1 + r1 * r1) / 3 + 2 / 3 * pi * (r0 ** 3 + r1 ** 3) + pi * r0 * k * z * z / 3
    area = 2 * pi * r0 * (r0 + z) + pi * (rho + r1) * sqrt((length - z) ** 2 + (rho - r1) ** 2) + 2 * pi * r1 * r1
    return volume, area


def parallel_pair(length, r, d):
    """Two equal parallel bars side by side, d < 2 r apart: what they share is a lens along the way and two half lenses
    of balls at the ends."""
    lens = 2 * r * r * acos(d / (2 * r)) - d / 2 * sqrt(4 * r * r - d * d)
    balls = pi * (4 * r + d) * (2 * r - d) ** 2 / 12
    return 2 * capsule(length, r) - length * lens - balls


def parallel_area(length, r, d):
    """Each bar loses an arc of its cylinder and at each end half a cap of its ball."""
    return 2 * capsule_area(length, r) - 2 * (2 * acos(d / (2 * r)) * r * length + 2 * pi * r * (r - d / 2))


def cubic_volume(cell, count, r):
    """A cubic lattice that is not cut off. Every bar gives pi r^2 times its length. At a corner of the net the union is
    looked at octant by octant of the cube of side 2 r: with m bars along the three sides of an octant it holds
    r^3 times pi/6 (ball alone), pi/4, pi/2 - 2/3, or 3 pi/4 - sqrt(2); every arm of length r was counted as pi r^3."""
    share = (pi / 6, pi / 4, pi / 2 - 2 / 3, 3 * pi / 4 - sqrt(2))
    total = 0.0
    for axis in range(3):
        others = [count[a] + 1 for a in range(3) if a != axis]
        total += pi * r * r * cell[axis] * count[axis] * others[0] * others[1]
    for node in itertools.product(*(range(n + 1) for n in count)):
        arms = [(i > 0, i < n) for i, n in zip(node, count)]       # towards -, towards +
        inside = sum(share[sum(arms[a][side[a]] for a in range(3))] for side in itertools.product((0, 1), repeat=3))
        total += r ** 3 * (inside - pi * sum(map(sum, arms)))
    return total


def bars_case(name, why, bars, formula=None, **more):
    limits = more.pop('box', None)
    given = dict(bars=bars) if limits is None else dict(bars=bars, box=limits)
    if more.pop('one_by_one', False):
        # Joined in one operation, OpenCascade leaves three crossing bodies here (the formula shows it).
        occt = lambda p: chain_of(p.bars)
    else:
        occt = (lambda p: joined(p.bars)) if limits is None else (lambda p: clip(joined(p.bars), p.box))
    scad = more.pop('scad', scad_of(limits=limits is not None))
    return Case(name, why, given, occt=occt, scad=scad, formula=formula, **more)


def lattice_case(name, why, kind, cell, count, radius, formula=None, limits=None, **more):
    given = dict(kind=kind, cell=cell, count=count, radius=radius)
    if limits is not None:
        given['box'] = limits
    bars = lattice_bars(kind, cell, (0, 0, 0), count, radius)

    def occt(p):
        shape = joined(lattice_bars(p.kind, p.cell, (0, 0, 0), p.count, p.radius))
        return clip(shape, p.box) if limits is not None else shape
    body = 'for (b = %s) bar(b);' % [[float(x) for x in b] for b in straightened(bars)]
    if limits is not None:
        body = ('intersection() { union() { %s } translate([box[0], box[1], box[2]]) '
                'cube([box[3] - box[0], box[4] - box[1], box[5] - box[2]]); }' % body)
    scad = more.pop('scad', SCAD_BAR + body)
    return Case(name, why, given, occt=occt, scad=scad, formula=formula, **more)


SLOW = 'NOT RUN: OpenSCAD 2021.01 takes more than two minutes'
NOT_RUN = dict(scad=None, no_scad=SLOW)        # these are judged by OpenCascade alone


CASES = [
    bars_case('single_bar', 'One bar with a ball at each end, the flat end discs inside the balls must not stay.',
              [[0, 0, 0, 0, 0, 20, 3, 3]],
              lambda p: {'volume': capsule(20, 3), 'area': capsule_area(20, 3), 'bodies': 1}),
    bars_case('two_radii', 'A bar with two radii: the ball of the wide end stands out of the cone, the narrow one not.',
              [[1, 2, 3, 1, 2, 15, 4, 1.5]],
              lambda p: {'volume': cone_bar(12, 4, 1.5)[0], 'area': cone_bar(12, 4, 1.5)[1], 'bodies': 1}),
    bars_case('crossed_bars', 'Two bars cross at right angles: the Steinmetz body is counted once.',
              [[-10, 0, 0, 10, 0, 0, 2, 2], [0, -10, 0, 0, 10, 0, 2, 2]],
              lambda p: {'volume': 2 * capsule(20, 2) - 16 / 3 * 8, 'bodies': 1}),
    bars_case('three_bars_at_a_point', 'Three bars cross at one point, where six arms meet in one corner.',
              [[-9, 0, 0, 9, 0, 0, 2, 2], [0, -9, 0, 0, 9, 0, 2, 2], [0, 0, -9, 0, 0, 9, 2, 2]],
              lambda p: {'volume': 3 * capsule(18, 2) - 8 * sqrt(2) * 8, 'bodies': 1}),
    bars_case('parallel_bars_overlap', 'Two parallel bars overlap along their whole length, a long shallow seam.',
              # The axes r * sqrt(2) apart: the seam then lies on a corner of the facets at every fineness.
              [[0, 0, 0, 16, 0, 0, 2.5, 2.5], [0, 2.5 * sqrt(2), 0, 16, 2.5 * sqrt(2), 0, 2.5, 2.5]],
              lambda p: {'volume': parallel_pair(16, 2.5, 2.5 * sqrt(2)),
                         'area': parallel_area(16, 2.5, 2.5 * sqrt(2)), 'bodies': 1},
              one_by_one=True),
    bars_case('two_bars_apart', 'Two bars that do not touch stay two bodies.',
              [[0, 0, 0, 10, 0, 0, 2, 2], [0, 7, 1, 10, 7, 6, 2, 2]],
              lambda p: {'volume': capsule(10, 2) + capsule(sqrt(125), 2), 'bodies': 2}),
    bars_case('tiny_bar', 'A bar a hundred times thinner than usual may not fall through a tolerance.',
              [[0, 0, 0, 1, 0, 0, 0.05, 0.05]],
              lambda p: {'volume': capsule(1, 0.05), 'area': capsule_area(1, 0.05), 'bodies': 1},
              # OpenSCAD works in 2D on a coarse grid, too coarse for this: it draws twenty times larger and scales.
              scad=SCAD_BAR + 'scale(0.05) for (b = bars) bar(20 * b);'),
    bars_case('bar_far_away', 'A bar far from the origin loses digits where coordinates are subtracted.',
              [[5000, 3000, -2000, 5012, 3000, -2000, 2, 2]],
              lambda p: {'volume': capsule(12, 2), 'area': capsule_area(12, 2), 'centre': [5006, 3000, -2000],
                         'bodies': 1}),
    bars_case('thick_and_thin', 'A thin bar goes right through a thick one: two small closed curves on a large face.',
              [[-12, 0, 0, 12, 0, 0, 5, 5], [0, -9, 1.5, 0, 9, 1.5, 0.6, 0.6]]),
    bars_case('slanted_bars', 'Three slanted bars with different radii, which meet at one common end with one ball.',
              [[0, 0, 0, 10, 4, 3, 2, 1], [0, 0, 0, -3, 9, 5, 2, 1.2], [0, 0, 0, 2, -3, 11, 2, 0.8]],
              fn=(24, 48, 96)),
    bars_case('bar_cut_by_a_box', 'A bar cut off at both ends by a box keeps flat round ends.',
              [[0, 0, 0, 20, 0, 0, 3, 3]], lambda p: {'volume': pi * 9 * 10, 'area': 2 * pi * 9 + 2 * pi * 3 * 10,
                                                      'bodies': 1, 'faces': 3},
              box=[5, -5, -5, 15, 5, 5]),
    lattice_case('cubic_cell', 'The twelve edges of one cell, three arms at each corner.',
                 'cubic', [10, 10, 10], [1, 1, 1], 1,
                 lambda p: {'volume': cubic_volume(p.cell, p.count, p.radius), 'bodies': 1, 'cavities': 0},
                 fn=(16, 32, 64)),
    lattice_case('cubic_cell_cut', 'One cubic cell cut to its own box, the known volume of a lattice cell.',
                 'cubic', [10, 10, 10], [1, 1, 1], 1,
                 lambda p: {'volume': 3 * pi * 10 - 8 * sqrt(2), 'bodies': 1}, limits=[0, 0, 0, 10, 10, 10],
                 fn=(16, 32, 64)),
    lattice_case('body_centred_cell', 'Eight bars from the corners to the middle, all at one point, slanted.',
                 'body_centred', [10, 10, 10], [1, 1, 1], 1, fn=(16, 32, 64)),
    lattice_case('cubic_uneven', 'A cubic net with three different sides, checked by its formula.',
                 'cubic', [12, 8, 6], [2, 1, 1], 1.2,
                 lambda p: {'volume': cubic_volume(p.cell, p.count, p.radius), 'bodies': 1}, fn=(16, 32, 64)),
    lattice_case('face_centred_cell', 'The diagonals of the six faces: nothing in the middle, an open frame.',
                 'face_centred', [10, 10, 10], [1, 1, 1], 1, **NOT_RUN),
    lattice_case('octet_cell', 'One octet cell: many bars meet at the face middles at sharp angles.',
                 'octet', [10, 10, 10], [1, 1, 1], 1, **NOT_RUN),
    lattice_case('body_centred_uneven_cell', 'Cells with three different sides: the angles differ on every face.',
                 'body_centred', [14, 10, 7], [2, 1, 1], 0.9, scad=None,
                 no_scad='NOT RUN: the facets of OpenSCAD on these slanted bars do not converge (volume, box, inertia)'),
    lattice_case('cubic_block', 'Three by three by three cubic cells, shared bars only once.',
                 'cubic', [10, 10, 10], [3, 3, 3], 1,
                 lambda p: {'volume': cubic_volume(p.cell, p.count, p.radius), 'bodies': 1}, **NOT_RUN),
    lattice_case('body_centred_block', 'Three by three by three cells with slanted bars through the middle of each.',
                 'body_centred', [10, 10, 10], [3, 3, 3], 1, **NOT_RUN),
    lattice_case('face_centred_block', 'Three by three by three cells of face diagonals, shared faces once.',
                 'face_centred', [10, 10, 10], [3, 3, 3], 1, **NOT_RUN),
    lattice_case('octet_block', 'Three by three by three octet cells, the densest of the four nets.',
                 'octet', [10, 10, 10], [3, 3, 3], 1, **NOT_RUN),
]
