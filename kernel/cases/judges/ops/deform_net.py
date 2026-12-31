# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Pulled by a net of control points: a point of a box follows them with the shares of Bernstein in each direction
(Sederberg and Parry 1986).

The net fills the box from `at` with the size `size` and has `counts` points in a row along x, y and z, at even distances.
Each row of `pulls` names a point of the net and the way by which it is pulled. A net at rest changes nothing, so a point p
goes to p plus the sum of the shares of the pulled points times their ways. The lists of the part are those of
`deform_help`; with the net they count in the frame of the case.
"""
import math

import numpy as np

from judge import Case
from occt import Refused, merged
from ops.deform_help import mapped, placed, solid
from ops.deform_help.course import FAR, FAR_WHY, SLANTED

pi = math.pi


def shares(count, i, t):
    return math.comb(count - 1, i) * t ** i * (1 - t) ** (count - 1 - i)


def the_map(p):
    at_, size, counts, pulls = np.array(p.at, float), np.array(p.size, float), p.counts, p.pulls

    def at(q, k):
        t = (q - at_) / size
        found = q.copy()
        for pull in pulls:
            weight = 1
            for d in range(3):
                weight = weight * shares(counts[d], int(pull[d]), t[..., d])
            found = found + weight[..., None] * np.array(pull[3:], float)
        return found
    return mapped.Map(at)


def build(p):
    if not min(p.size) > 0:
        raise Refused('a net needs a box with three sizes above 0')
    if not all(2 <= c <= 10 for c in p.counts):
        raise Refused('a net has from 2 to 10 points in a row')
    if not all(0 <= pull[d] < p.counts[d] for pull in p.pulls for d in range(3)):
        raise Refused('the net has no such point')
    from occt import measure
    box = measure(solid(p))['box']
    if any(box[d] < p.at[d] - 1e-3 or box[d + 3] > p.at[d] + p.size[d] + 1e-3 for d in range(3)):
        raise Refused('the body sticks out of the box of the net')
    m = the_map(p)
    grid = np.stack(np.meshgrid(*(np.linspace(box[d], box[d + 3], 21) for d in range(3)), indexing='ij'), axis=-1)
    if mapped.growth(m, grid, 0).min() <= 0:
        raise Refused('the net folds the body or turns it inside out')
    return mapped.solid(p, m)


def scad(given):
    function = '''function choose(n, k) = k == 0 ? 1 : choose(n - 1, k - 1) * n / k;
function share(n, i, t) = choose(n - 1, i) * pow(t, i) * pow(1 - t, n - 1 - i);
function add(v, k = 0) = k == len(v) ? [0, 0, 0] : v[k] + add(v, k + 1);
function f(p) = p + add([for (q = pulls) share(counts[0], q[0], (p[0] - at[0]) / size[0])
  * share(counts[1], q[1], (p[1] - at[1]) / size[1]) * share(counts[2], q[2], (p[2] - at[2]) / size[2]) * [q[3], q[4], q[5]]]);'''
    return mapped.scad(given, function, '[]')


def net(name, why, part, counts, pulls, at=(0, 0, 0), size=(40, 20, 10), frame=None, volume=None, **more):
    given = dict(part, at=list(at), size=list(size), counts=counts, pulls=pulls, **(frame or {}))
    if 'no_scad' not in more:
        more['scad'] = scad(given)
    more.setdefault('fn', (16, 32, 64) if 'no_cones' in part else (32, 64, 128))
    more['formula'] = lambda p: {'volume': volume if volume is not None else mapped.volume(p, the_map(p))}
    return Case(name, why, given, occt=lambda p: placed(merged(build(p)), p), **more)


def refused(name, why, part, counts, pulls, at=(0, 0, 0), size=(40, 20, 10)):
    given = dict(part, at=list(at), size=list(size), counts=counts, pulls=pulls)
    return Case(name, why, given, occt=lambda p: placed(build(p), p), refused=True)


def every(counts, way):
    """A pull for every point of a net at rest in the box of the block: `way` of its place."""
    size = (40, 20, 10)
    return [[i, j, k, *way([size[0] * i / (counts[0] - 1), size[1] * j / (counts[1] - 1), size[2] * k / (counts[2] - 1)])]
            for i in range(counts[0]) for j in range(counts[1]) for k in range(counts[2])]


BLOCK = dict(boxes=[[0, 0, 0, 40, 20, 10]])
DRILLED = dict(BLOCK, no_cones=[[9, 6, -1, 0, 0, 1, 3, 3, 14]])
CROWN = [[1, 1, 1, 0, 0, 8]]
CASES = [
    net('one_corner', 'One corner pulled up: the top and two walls become saddles.', BLOCK, [2, 2, 2], [[1, 1, 1, 0, 0, 6]]),
    net('wall_bulged', 'A middle row pulled out of an end wall.', BLOCK, [2, 2, 3], [[1, 0, 1, 6, 0, 0], [1, 1, 1, 6, 0, 0]]),
    net('crown', 'The middle of the top pulled up.', BLOCK, [3, 3, 2], CROWN),
    net('waist', 'Narrower in the middle of the height.', dict(boxes=[[0, 0, 0, 10, 10, 30]]), [2, 2, 3],
        [[0, 0, 1, 3, 3, 0], [1, 0, 1, -3, 3, 0], [0, 1, 1, 3, -3, 0], [1, 1, 1, -3, -3, 0]], size=(10, 10, 30)),
    net('all_alike', 'All points moved by one shear: the faces stay planes.', BLOCK, [3, 2, 3],
        every([3, 2, 3], lambda p: [0.5 * p[2], 0.1 * p[0], 2.0]), volume=8000),
    net('roomy_box', 'A net that reaches far beyond the body.', BLOCK, [3, 3, 3], [[1, 1, 2, 0, 0, 15]], at=(-10, -10, -10),
        size=(60, 40, 30)),
    net('drilled', 'A round hole that the net bends, beside the top of the crown.', DRILLED, [3, 3, 2], CROWN, fn=(32, 64, 128)),
    net('wave', 'Six points in a row, up and down in turn.', BLOCK, [6, 2, 2],
        [[i, j, k, 0, 0, 1 if i % 2 else -1] for i in range(1, 5) for j in range(2) for k in range(2)]),
    net('ten_points', 'The most points that a row can have: degree 9.', BLOCK, [10, 2, 2],
        [[4, j, 1, 0, 0, 3] for j in range(2)]),
    net('slanted', 'A net that stands aslant.', BLOCK, [3, 3, 2], CROWN, frame=SLANTED),
    net('far_away', 'Ten metres from the origin.', BLOCK, [3, 3, 2], CROWN, frame=FAR, no_scad=FAR_WHY),
    net('a_hair', 'A pull of a tenth of a millimetre.', BLOCK, [3, 3, 2], [[1, 1, 1, 0, 0, 0.1]]),
    net('thin_plate', 'A plate of half a millimetre bent into a roof.', dict(boxes=[[0, 0, 0, 40, 20, 0.5]]), [3, 2, 2],
        [[1, j, k, 0, 0, 8] for j in range(2) for k in range(2)], size=(40, 20, 0.5), fn=(48, 96, 192)),
    net('ball', 'A ball pulled long on one side.', dict(balls=[[10, 10, 10, 6]]), [3, 2, 2],
        [[2, j, k, 8, 0, 0] for j in range(2) for k in range(2)], size=(20, 20, 20), fn=(64, 128, 256)),
    net('bent_rod', 'A round rod whose middle goes aside.', dict(cones=[[0, 0, 0, 0, 0, 1, 3, 3, 30]]), [2, 2, 3],
        [[i, j, 1, 8, 0, 0] for i in range(2) for j in range(2)], at=(-5, -5, 0), size=(10, 10, 30)),
    net('far_pull', 'One side pulled to five times the length.', BLOCK, [2, 2, 2],
        [[1, j, k, 160, 0, 0] for j in range(2) for k in range(2)], volume=40000),
    refused('folds', 'A corner pulled through the body.', BLOCK, [3, 2, 2], [[0, 0, 0, 90, 0, 0]]),
    refused('inside_out', 'The two ends change their places.', BLOCK, [2, 2, 2],
            every([2, 2, 2], lambda p: [40 - 2 * p[0], 0, 0])),
    refused('sticks_out', 'The body reaches beyond the box of the net.', BLOCK, [2, 2, 2], CROWN, size=(20, 20, 10)),
    refused('one_point', 'A row of one point.', BLOCK, [1, 2, 2], [[0, 0, 0, 0, 0, 1]]),
    refused('too_many_points', 'A row of eleven points.', BLOCK, [11, 2, 2], [[0, 0, 0, 0, 0, 1]]),
    refused('flat_box', 'A box without a height.', BLOCK, [2, 2, 2], [[0, 0, 0, 0, 0, 1]], size=(40, 20, 0)),
    refused('no_such_point', 'A pull on a point beyond the net.', BLOCK, [2, 2, 2], [[2, 0, 0, 0, 0, 1]]),
]
