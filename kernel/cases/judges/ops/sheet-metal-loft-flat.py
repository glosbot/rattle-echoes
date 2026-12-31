# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The flat pattern of a lofted flange, as a plate of the sheet's thickness.

The judges unroll it themselves. They take the layer that keeps its length (K = 0.44 from the inner side) as lines from
one level to the other, very many where it is round, and lay one triangle after the other into the plane: the first line
from the origin along +y, the rest towards -x. A facet ends where its plane meets that of its neighbour. A cone, a tube
and a pyramid also have their areas by hand.
"""
import math

import numpy as np

from judge import Case

from ops import sheet_metal_help_three as help3
from ops.sheet_metal_help_three.loft_solid import flat_face, numbers, ruled, solid_of

K = 0.44
PER_TURN, FINER = 768, 16       # points around a turn that are kept, and how many times more are unrolled


def neutral_parts(p):
    """For each part of the surface the lines of the neutral layer, as pairs of points in space, one after the other."""
    parts, closed = help3.layout(p)
    h, over = p['height'], help3.over_of(p, K)
    found = []
    if p['facets'] > 0:
        for part in parts:
            _, theta, a, b = part
            found.append([help3.ruling(a[k], b[k], theta, h, over) for k in (0, 1)])
        # where two facets meet, both end on the line in which their planes cross
        flat = [(help3.normal(a[0], b[0], theta, h), a[0]) for _, theta, a, b in parts]
        welded = closed and p['gap'] == 0
        for i in range(len(parts) if welded else len(parts) - 1):
            j = (i + 1) % len(parts)
            (n, a), (m, b) = flat[i], flat[j]
            if np.linalg.norm(np.cross(n, m)) < 1e-9:
                continue
            line = []
            for z in (0.0, h):
                rows = np.array([n[:2], m[:2]])
                right = [float(n[:2] @ a) + over - n[2] * z, float(m[:2] @ b) + over - m[2] * z]
                line.append(np.array([*np.linalg.solve(rows, right), z]))
            found[i][1] = found[j][0] = tuple(line)
        return found
    for part in parts:
        if part[0] == 'flat':
            _, theta, a, b = part
            found.append([help3.ruling(a[k], b[k], theta, h, over) for k in (0, 1)])
            continue
        _, t0, t1, fa, fb = part
        steps = FINER * max(4, 4 * math.ceil(PER_TURN * (t1 - t0) / (2 * math.pi) / 4 - 1e-9))
        angles = [t0 + (t1 - t0) * i / steps for i in range(steps + 1)]
        found.append([help3.ruling(fa(t), fb(t), t, h, over) for t in angles])
    return found


def laid(point, a3, b3, a2, b2):
    """A point of space beside the line a3 b3 laid into the plane beside a2 b2, on its left."""
    way = (b3 - a3) / np.linalg.norm(b3 - a3)
    along = float((point - a3) @ way)
    beside = np.linalg.norm(point - a3 - way * along)
    e = (b2 - a2) / np.linalg.norm(b2 - a2)
    return a2 + e * along + np.array([-e[1], e[0]]) * beside


def developed(p):
    """For each part its lower and its upper border in the plane, as lists of points."""
    pieces = neutral_parts(p)
    before = pieces[0][0]
    low = np.array([0.0, 0.0])
    high = np.array([0.0, np.linalg.norm(before[1] - before[0])])
    found = []
    for lines in pieces:
        lows, highs = [low], [high]
        for line in lines[1:]:
            a, b = before
            next_low = laid(line[0], a, b, low, high)
            # the upper end: beyond the diagonal from the new lower end to the old upper one
            next_high = laid(line[1], line[0], b, next_low, high)
            before, low, high = line, next_low, next_high
            lows.append(low)
            highs.append(high)
        if len(lines) > 2:
            lows, highs = lows[::FINER], highs[::FINER]
        found.append((lows, highs))
    return found


def same(points):
    return all(np.linalg.norm(q - points[0]) < 1e-7 for q in points)


def segment(points, t):
    """A border curve at both levels of the plate, with its directions at the two ends."""
    at = lambda z: [np.array([q[0], q[1], z]) for q in points]
    n = len(points) - 1
    tangents = None
    if n > 1:
        ahead = lambda i, j, k: np.array([*(-1.5 * points[i] + 2 * points[j] - 0.5 * points[k]), 0.0]) * n
        ends = [ahead(0, 1, 2), -ahead(n, n - 1, n - 2)]
        tangents = [ends, ends]
    return at(0.0), at(t), tangents


def occt_flat(p):
    """The plate as walls ruled from its lower border to its upper one, and two lids: OpenCascade sums a prism on a
    spline wrongly by a few parts in 100000."""
    p = dict(vars(p))
    pieces = developed(p)
    borders = [lows for lows, _ in pieces] + [[pieces[-1][0][-1], pieces[-1][1][-1]]]
    borders += [highs[::-1] for _, highs in pieces[::-1]] + [[pieces[0][1][0], pieces[0][0][0]]]
    built = [ruled(segment(points, p['t'])) for points in borders if not same(points)]
    lids = [flat_face([edges[k] for _, edges in built]) for k in (0, 1)]
    return solid_of([face for face, _ in built] + lids)


def outline(pieces, step):
    """The border with every `step`-th point of its curves, and always those farthest to each side."""
    every = [q for lows, _ in pieces for q in lows] + [q for _, highs in pieces[::-1] for q in highs[::-1]]
    far = [f(range(len(every)), key=lambda i: every[i][k]) for f in (min, max) for k in (0, 1)]
    chosen, at = [], 0
    for points, back in [(lows, False) for lows, _ in pieces] + [(highs, True) for _, highs in pieces[::-1]]:
        curve = points[::-1] if back else points
        n = len(curve) - 1
        kept = {0, n} | {i - at for i in far if 0 <= i - at <= n}
        if n > 1:
            kept |= set(range(0, n + 1, step))
        chosen += [curve[i] for i in sorted(kept)]
        at += n + 1
    chosen = [q for i, q in enumerate(chosen) if np.linalg.norm(q - chosen[i - 1]) > 1e-7]

    def beside(a, q, b):
        return abs((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / max(np.linalg.norm(b - a), 1e-9)
    n = len(chosen)                 # a point within a straight line would make two sides of one
    return [q for i, q in enumerate(chosen) if beside(chosen[i - 1], q, chosen[(i + 1) % n]) > 1e-8]


def prism(points):
    n = len(points)
    corners = [[float(q[0]), float(q[1]), z] for z in (0, 1) for q in points]
    faces = [list(range(n)), [n + i for i in range(n)][::-1]]
    faces += [[(i + 1) % n, i, n + i, n + (i + 1) % n] for i in range(n)]
    return 'scale([1, 1, t]) polyhedron(%s, %s);' % (numbers(corners), numbers(faces))


def turns_left(points):
    return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) > 0


def scad_flat(p):
    pieces = developed(p)

    def body(step):
        points = outline(pieces, step)
        return prism(points if turns_left(points) else points[::-1])
    if all(len(lows) == 2 for lows, _ in pieces):
        return body(1)
    text = ''.join('if ($fn == %d) %s\nelse ' % (fn, body(PER_TURN // fn)) for fn in (48, 96, 192))
    return text + body(1)


def cone(r0, r1, h, t, outside, share=1.0):
    """The sector of a ring into which a cone unrolls."""
    slant = math.hypot(h, r0 - r1)
    own = lambda r: r + (K if outside else K - 1) * t * slant / h
    return {'volume': math.pi * (own(r0) + own(r1)) * slant * share * t, 'bodies': 1, 'faces': None}


def pyramid(a, b, h, t):
    """Four trapezoids of a square pyramid in facets, on its neutral layer."""
    slant = math.hypot(h, a - b)
    wide = K * t * slant / h
    return {'volume': 4 * (2 * (a + wide) + 2 * (b + wide)) / 2 * slant * t, 'bodies': 1}


def circle(r, x=0, y=0):
    return [0, x, y, r]


def rect(a, b, rho=0, x=0, y=0):
    return [1, a, b, rho, x, y]


def sizes_only(m):
    """What of OpenSCAD's answer counts where its faces do not: it rounds every corner to a multiple of 1/1048576 mm,
    so corners in the middle of a straight side leave it."""
    return {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}


def flat(name, why, formula=None, rounded=False, **given):
    p = dict(lower=circle(40), upper=circle(20), height=50.0, t=2.0, outside=1, gap=0.0, facets=0.0)
    p.update(given)
    hand = None if formula is None else lambda q: formula
    return Case(name, why, p, occt=occt_flat, scad=scad_flat(p), formula=hand, scad_is=sizes_only if rounded else None)


def volume_of(found):
    return {k: v for k, v in found.items() if v is not None}


SLANT = math.hypot(30, 20)
CASES = [
    flat('cone_sector', 'A cone is a sector of a ring: its lines meet in one point, and its angle is less than a turn.',
         formula=volume_of(cone(40, 20, 50, 2, True))),
    flat('cone_inside', 'With the sheet inside of the circles the layer lies inside of them too.',
         formula=volume_of(cone(40, 20, 50, 2, False)), outside=0),
    flat('cone_widening', 'Wider above: the lines of the sector part the other way.', lower=circle(20),
         upper=circle(45), height=40.0, formula=volume_of(cone(20, 45, 40, 2, True))),
    flat('tube', 'A tube is a rectangle of the length of its neutral circle.', lower=circle(25), upper=circle(25),
         height=30.0, formula={'volume': 2 * math.pi * 25.88 * 30 * 2, 'bodies': 1}),
    flat('tube_gap', rounded=True, why='A tube with an open seam is that much shorter.', lower=circle(20), upper=circle(20),
         height=30.0, t=1.0, gap=3.0,
         formula={'volume': 2 * math.pi * 20.44 * (1 - 2 * math.asin(1.5 / 40) / math.pi) * 30, 'bodies': 1}),
    flat('cone_oblique', 'An oblique cone has no sector: its border is a curve without a name.', lower=circle(35),
         upper=circle(15, 14, -8), height=45.0),
    flat('tube_oblique', 'An elliptic cylinder: two waves.', lower=circle(20), upper=circle(20, 18, 9), height=40.0,
         t=1.5),
    flat('pyramid_facets', 'A pyramid is four trapezoids side by side, the first one cut at its middle.',
         lower=rect(30, 30), upper=rect(15, 15), height=40.0, facets=45.0, formula=pyramid(30, 15, 40, 2)),
    flat('rectangles_facets', 'Rectangles of other proportions: trapezoids that are askew.', lower=rect(40, 20),
         upper=rect(18, 28, x=4, y=-3), height=35.0, t=1.5, facets=45.0),
    flat('cone_facets', 'A pyramid of twelve sides.', facets=30.0),
    flat('square_to_circle_facets', 'Triangles in fans, with mitred creases between them.', lower=rect(30, 30),
         upper=circle(20), height=45.0, t=1.5, facets=30.0, gap=1.0),
    flat('square_to_circle_bent', 'Flat triangles and parts of cones in turn.', lower=rect(30, 30), upper=circle(20),
         height=45.0, t=1.5, gap=1.0),
    flat('rounded_to_circle', 'Every part is curved or askew.', lower=rect(36, 26, 8), upper=circle(16, 5, 2),
         height=40.0),
    flat('rectangles_bent_inside', 'Rounded rectangles with the sheet inside.', lower=rect(36, 26, 8),
         upper=rect(22, 18, 7, x=5, y=2), height=40.0, outside=0),
    flat('angle_open', rounded=True, why='Two sides with a rolled edge: a flat piece, a part of a cone, a flat piece.',
         lower=[2, 0, 0, 40, 0, 40, 30], upper=[2, 5, 4, 33, 4, 33, 22], height=25.0),
    flat('u_open_facets', rounded=True, why='An open U in facets.', lower=[3, 60, 40, 10], upper=[3, 60, 30, 6], height=30.0, t=1.5,
         facets=30.0),
    flat('u_open_bent', 'The same U rolled.', lower=[3, 60, 40, 10], upper=[3, 60, 30, 6], height=30.0, t=1.5),
]
