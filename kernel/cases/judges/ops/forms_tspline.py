# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: cages with T-junctions, against the sum of T-splines worked out here point by point.

All cages are rings, so no rim takes part. A place of the ring is counted in fine steps (`unit` of them make 1), `faces` are
the rectangles [u0, v0, u1, v1] and `points` the rows [u, v, x, y, z]. A point counts as the product of two cubic splines whose
knots are the next two lines that a ray meets on each side (Sederberg, Zheng, Bakenov and Nasri, 2003)."""
from math import cos, sin, tau

import numpy as np

import occt
from judge import Case
from ops import forms_help
from ops.forms_help import net, table


def basis(knots, t):
    if len(knots) == 2:
        return 1.0 if knots[0] <= t < knots[1] else 0.0
    left, right = knots[-2] - knots[0], knots[-1] - knots[1]
    return ((t - knots[0]) / left * basis(knots[:-1], t) if left else 0) + (
        (knots[-1] - t) / right * basis(knots[1:], t) if right else 0)


def poles(knots):
    """The control values of the spline over these whole knots on the fine even knots, by the values that it takes there."""
    low, high = knots[0], knots[-1]
    own = range(low + 1, high)
    rows = [[{0: 4 / 6, 1: 1 / 6}.get(abs(i - t), 0) for i in own] for t in range(low, high + 1)]
    found, *_ = np.linalg.lstsq(np.array(rows), np.array([basis(knots, t) for t in range(low, high + 1)]), rcond=None)
    return dict(zip(own, found))


def lines(faces, size, along, across_at):
    """Where a line in direction `along` (0 for u, 1 for v) at a place across it meets the other lines, sorted."""
    n, found = size[1 - along], set()
    for f in faces:
        low, high = f[1 - along], f[3 - along]
        if any(low <= across_at + k * n <= high for k in (-1, 0, 1)):
            found |= {f[along] % size[along], f[along + 2] % size[along]}
    return sorted(found)


def knots(found, at, n):
    """Two lines before, the place itself, two behind."""
    all_ = sorted({x + k * n for x in found for k in range(-2, 3)})
    i = all_.index(at)
    return all_[i - 2:i + 3]


def fine(p):
    n, m = p.size
    places, sums = np.zeros((n, m, 3)), np.zeros((n, m))
    for u, v, *place in p.points:
        u, v = int(u), int(v)
        first = poles(knots(lines(p.faces, p.size, 0, v), u, n))
        second = poles(knots(lines(p.faces, p.size, 1, u), v, m))
        for i, a in first.items():
            for j, b in second.items():
                places[i % n, j % m] += a * b * np.array(place)
                sums[i % n, j % m] += a * b
    if abs(sums - 1).max() > 1e-9:
        raise occt.Refused('the shares of the points do not add up to one')
    at = lambda i, j: i % n * m + j % m
    return net(places.reshape(-1, 3), [[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]
                                       for i in range(n) for j in range(m)])


def cells(n, m, unit, cut=()):
    """The faces of a ring of n by m; those in `cut` (u, v, way) are divided across u ('u'), across v ('v') or both."""
    ways, faces = {(u, v): way for u, v, way in cut}, []
    for i in range(n):
        for j in range(m):
            way, h = ways.get((i, j), ''), unit // 2
            us = [0, h, unit] if 'u' in way else [0, unit]
            vs = [0, h, unit] if 'v' in way else [0, unit]
            faces += [[i * unit + a, j * unit + c, i * unit + b, j * unit + d]
                      for a, b in zip(us, us[1:]) for c, d in zip(vs, vs[1:])]
    return faces


def ring(faces, size, major, minor, pulled=None, at=(0, 0, 0)):
    """The points of these faces on a ring; `pulled` makes the tube thicker at some places."""
    n, m = size
    places = sorted({(u % n, v % m) for f in faces for u in f[::2] for v in f[1::2]})
    rows = []
    for u, v in places:
        r = minor * (pulled or {}).get((u, v), 1)
        a, b = u * tau / n, v * tau / m
        rows.append([u, v, at[0] + (major + r * cos(b)) * cos(a), at[1] + (major + r * cos(b)) * sin(a), at[2] + r * sin(b)])
    return table(rows)


def given(n, m, unit, faces, radii=(30, 10), pulled=None, at=(0, 0, 0), **more):
    size = [n * unit, m * unit]
    return dict(how='sum', size=size, unit=unit, faces=faces, points=ring(faces, size, *radii, pulled, at), **more)


def row(j, first, last, way='v'):
    return [(i, j, way) for i in range(first, last)]


def halved(n, m, faces, way, radii=(30, 10)):
    """A plain ring that our kernel divides, and which has to stay what it is."""
    more = given(n, m, 2, cells(n, m, 2), radii)
    # The same ring with all lines, and points that keep the surface: those that a step of refinement gives
    return {**more, 'how': 'divide', 'chosen': faces, 'way': way, 'unit': 2}


def refuse(_):
    raise occt.Refused('faces that lie over each other')


def case(name, why, params, make, fn=(4, 8, 16), **more):
    """The fine nets are twice as fine as the cages, so OpenSCAD needs a step less."""
    return forms_help.case(name, why, params, make, fn=fn, **more)


CUT = cells(8, 6, 2, row(2, 1, 5))
DOWN = cells(8, 6, 2, [(3, j, 'u') for j in range(1, 4)])
CROSS = cells(8, 6, 2, [(i, 2, 'uv' if i == 3 else 'v') for i in range(1, 6)] + [(3, j, 'u') for j in (0, 1, 3, 4)])
BOTH = cells(9, 6, 2, row(2, 0, 3) + row(3, 5, 8))
FINER = [f for f in cells(6, 5, 4, row(2, 1, 5)) if not (8 <= f[0] < 16 and f[1] == 8)] + [
    [u, v, u + 4, v + 1] for u in (8, 12) for v in (8, 9)]

# Where the highest place of a round top decides about the box
FINE = (8, 16, 32)

CASES = [
    case('one_line', 'One line of points that begins and ends inside of the net.', given(8, 6, 2, CUT), fine),
    case('one_line_pulled', 'The same line with two of its points pulled out: only a narrow part of the skin follows.',
         given(8, 6, 2, CUT, pulled={(6, 5): 1.5, (8, 5): 1.4}), fine),
    case('across', 'A short line around the tube, its middle pulled in.', given(8, 6, 2, DOWN, pulled={(7, 6): 0.6}), fine, fn=FINE),
    case('cross', 'Two lines that cross, all four ends inside, and the crossing pulled out.',
         given(8, 6, 2, CROSS, pulled={(7, 5): 1.3}), fine, fn=FINE, wider={'box': 0.0012},
         wider_why='what OpenSCAD finds for the round tops from three nets is 0.0011 mm beside OpenCascade; ours is nearer'),
    case('two_lines', 'Two lines far from each other, one over the seam of the numbers.',
         given(9, 6, 2, BOTH, pulled={(2, 5): 1.3, (12, 7): 0.8}), fine),
    case('quarters', 'A line in a line: steps of 1, a half and a quarter beside each other.',
         given(6, 5, 4, FINER, pulled={(12, 9): 1.2}), fine, fn=(4, 8, 16)),
    case('whole_line', 'A line all around has no junction, only narrower faces.',
         given(8, 6, 2, cells(8, 6, 2, row(2, 0, 8)), pulled={(4, 5): 1.3}), fine),
    case('slim', 'A ring with a tube of 1 mm around 100 mm.', given(8, 6, 2, CUT, (100, 1), {(6, 5): 1.5}), fine),
    case('small', 'A ring of 3 mm.', given(8, 6, 2, CUT, (1.1, 0.4), {(6, 5): 1.5}), fine),
    case('far', 'A ring a metre away.', given(8, 6, 2, CUT, pulled={(6, 5): 1.5}, at=(1000, -500, 300)), fine,
         fn=FINE),
    case('divide_both', 'Our `divided` puts points into one face both ways, and the skin stays as it is.',
         halved(8, 6, [14], 'both'), fine),
    case('divide_first', 'Three faces beside each other divided one way.', halved(9, 7, [15, 22, 29], 'first'), fine),
    case('divide_second', 'The other way, two faces apart from each other.', halved(8, 6, [8, 33], 'second'), fine),
    Case('too_near', 'Two short lines that cross in a corner: the shares of the points do not add up to one.',
         given(8, 6, 2, cells(8, 6, 2, [(3, 2, 'v'), (4, 3, 'u')])), occt=fine, refused=True),
    Case('not_covered', 'A face is missing between its neighbours, and one side has a step that the other has not.',
         given(8, 6, 2, [[0, 0, 2, 3], *cells(8, 6, 2)[1:]]), occt=refuse, refused=True),
]
