# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Making parts of a cage regular: flat, straight, cylindrical, round, smooth, evenly spaced, a rim along a curve."""
import math

import numpy as np

from ops.forms import BLOCK, HOUSE, ROOF, block, prism, sheet, torus
from ops.forms_help import EVER, NONE, case
from ops.forms_pull import ALL_SHARP, around, given, joined, moved_net, parts, rejected, unit


def normal_of(at):
    """The middle of some places and the direction in which they spread least."""
    middle = at.mean(axis=0)
    return middle, np.linalg.svd(at - middle)[2]


def flatten(p):
    def change(points):
        at = np.array([points[i] for i in p.chosen])
        if p.onto == 'fit':
            origin, axes = normal_of(at)
            n = axes[2]
        else:
            origin, n = np.array(p.origin), unit(np.array(p.normal))
        for i in p.chosen:
            points[i] = points[i] - n * ((points[i] - origin) @ n)
    return moved_net(p, change)


def straighten(p):
    def change(points):
        at = np.array([points[i] for i in p.chosen])
        if p.line == 'fit':
            origin, axes = normal_of(at)
            d = axes[0]
        else:
            origin, d = np.array(p.origin), unit(np.array(p.direction))
        t = {i: (points[i] - origin) @ d for i in p.chosen}
        if p.even:
            order = sorted(p.chosen, key=lambda i: (t[i], i))
            t = dict(zip(order, np.linspace(t[order[0]], t[order[-1]], len(order))))
        for i in p.chosen:
            points[i] = origin + d * t[i]
    return moved_net(p, change)


def cylindrify(p):
    def change(points):
        o, z = np.array(p.origin), unit(np.array(p.axis))
        out = {i: (points[i] - o) - z * ((points[i] - o) @ z) for i in p.chosen}
        r = p.radius or sum(np.linalg.norm(v) for v in out.values()) / len(out)
        for i in p.chosen:
            points[i] = points[i] - out[i] + unit(out[i]) * r
    return moved_net(p, change)


def round_loop(p):
    def change(points):
        at = np.array([points[i] for i in p.chosen])
        middle, axes = normal_of(at)
        x, y = axes[0], axes[1]
        u, v = (at - middle) @ x, (at - middle) @ y
        a, b, c = np.linalg.lstsq(np.column_stack([2 * u, 2 * v, np.ones_like(u)]), u * u + v * v, rcond=None)[0]
        radius = math.sqrt(c + a * a + b * b)
        n = len(p.chosen)
        turn = math.copysign(2 * math.pi / n, sum(u * np.roll(v, -1) - v * np.roll(u, -1)))
        # The mean direction of what is left of each angle after its step
        rest = sum(complex(uu - a, vv - b) / abs(complex(uu - a, vv - b)) * complex(math.cos(turn * k), -math.sin(turn * k))
                   for k, (uu, vv) in enumerate(zip(u, v)))
        for k, i in enumerate(p.chosen):
            angle = math.atan2(rest.imag, rest.real) + turn * k
            points[i] = middle + x * (a + radius * math.cos(angle)) + y * (b + radius * math.sin(angle))
    return moved_net(p, change)


def smoothen(p):
    def change(points):
        near, rim = around(p.faces)
        step = np.zeros((len(points), len(points)))
        for i in p.chosen:
            own = rim.get(i, near[i])
            step[i, i] = -1
            for j in own:
                step[i, j] += 1 / len(own)
        one = np.eye(len(points)) + p.strength * step
        if p.keep:
            back = 1 / (0.1 - 1 / p.strength)
            one = (np.eye(len(points)) + back * step) @ one
        new = np.linalg.matrix_power(one, p.rounds) @ np.array(points)
        points[:] = list(new)
    return moved_net(p, change)


def even_spacing(p):
    def change(points):
        at = np.array([points[i] for i in p.chain])
        way = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
        want = np.linspace(0, way[-1], len(p.chain))
        new = np.column_stack([np.interp(want, way, at[:, k]) for k in range(3)])
        for i, q in zip(p.chain[1:-1], new[1:-1]):
            points[i] = q
    return moved_net(p, change)


def places(p, count, closed):
    """Places at even lengths on the curve: a circle or an arc of it, or straight pieces from place to place."""
    if p.curve == 'circle':
        start, end = (math.radians(a) for a in p.angles)
        steps = count if closed else count - 1
        return [np.array(p.centre) + p.radius * np.array([math.cos(a), math.sin(a), 0])
                for a in (start + (end - start) * k / steps for k in range(count))]
    at = np.array(p.way)
    way = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
    want = [way[-1] * k / (count if closed else count - 1) for k in range(count)]
    return list(np.column_stack([np.interp(want, way, at[:, k]) for k in range(3)]))


def match_rim(p):
    """The places of the border are linear in the points of the rim: (a + 4b + c) / 6, or the point itself where the
    surface goes through it, as at a corner and where a sharp edge from inside ends. These equations, solved."""
    def change(points):
        closed = p.rim[0] == p.rim[-1]
        chain = p.rim[:-1] if closed else p.rim
        rim = around(p.faces)[1]
        held = {c[0] for c in p.corners if len(c) == 2}
        held |= {i for e in p.edges if len(e) == 3 and e[2] >= EVER and e[1] not in rim.get(e[0], []) for i in e[:2]}
        rows, right = [], []
        for i, target in zip(chain, places(p, len(chain), closed)):
            row = np.zeros(len(points))
            if i in held:
                row[i] = 1
            else:
                row[i] = 4 / 6
                for j in rim[i]:
                    row[j] += 1 / 6
            rows.append(row)
            right.append(target)
        rows = np.array(rows)
        others = [i for i in range(len(points)) if i not in chain]
        known = rows[:, others] @ np.array([points[i] for i in others])
        for i, q in zip(chain, np.linalg.solve(rows[:, chain], np.array(right) - known)):
            points[i] = q
    return moved_net(p, change)


def warped(points, by):
    """A block whose top corners stand high and low by turns."""
    return points[:4] + [[x, y, z + by * s] for (x, y, z), s in zip(points[4:], (1, -1, -1, 1))]


BOX = block(30, 20, 12)
CUBE = block(20, 20, 20)
RING = torus(8, 4, 30, 10)
OUTER = [4 * i for i in range(8)]
SHEET = sheet(3, 3, 10, lambda i, j: 4 * math.sin(i * 1.3 + j) * math.cos(j * 0.9))
FLAT = sheet(3, 3, 10, lambda i, j: 0)
RIM = [0, 1, 2, 3, 7, 11, 15, 14, 13, 12, 8, 4, 0]
SIDE = [0, 1, 2, 3]
# A prism with six sides whose top and bottom are not regular
UNEVEN = [[x * s, y * s, z] for (x, y, z), s in zip(prism(6, 12, 15)[0], 2 * [1.0, 0.85, 1.1, 0.95, 1.15, 0.9])]
PRISM = prism(6, 12, 15)[1]
PRISM_SHARP = [[i, (i + 1) % 6, EVER] for i in range(6)] + [[6 + i, 6 + (i + 1) % 6, EVER] for i in range(6)] \
    + [[i, 6 + i, EVER] for i in range(6)]
TOP_LOOP = [6, 7, 8, 9, 10, 11]


def regular_prism(n, r, h):
    side = 2 * r * math.sin(math.pi / n)
    base = n * r * r * math.sin(2 * math.pi / n) / 2
    return {'volume': base * h, 'area': 2 * base + n * side * h, 'faces': n + 2, 'edges': 3 * n}


def box(a, b, c):
    return {'volume': a * b * c, 'area': 2 * (a * b + b * c + c * a), 'faces': 6, 'edges': 12}


def flat_on(chosen, onto, origin=(0, 0, 0), normal=(0, 0, 1)):
    return dict(how='flatten', chosen=chosen, onto=onto, origin=[float(x) for x in origin],
                normal=[float(x) for x in normal])


def lined(chosen, line, even=0, origin=(0, 0, 0), direction=(1, 0, 0)):
    return dict(how='straighten', chosen=chosen, line=line, even=even, origin=[float(x) for x in origin],
                direction=[float(x) for x in direction])


def upright(chosen, radius, origin=(0, 0, 0), axis=(0, 0, 1)):
    """A radius of 0: the mean of the distances."""
    return dict(how='cylindrify', chosen=chosen, radius=float(radius), origin=[float(x) for x in origin],
                axis=[float(x) for x in axis])


def soften(chosen, strength, rounds, keep):
    return dict(how='smoothen', chosen=chosen, strength=strength, rounds=rounds, keep=keep)


def circled(rim, centre, radius, start=0.0, end=360.0):
    return dict(how='match_rim', rim=rim, curve='circle', centre=[float(x) for x in centre], radius=float(radius),
                angles=[start, end])


def followed(rim, *way):
    return dict(how='match_rim', rim=rim, curve='way', way=[[float(x) for x in q] for q in way])


CASES = [
    case('flat_plane', 'flatten onto a slanted plane: the top of a block with sharp rim.',
         given(BOX, BLOCK, [[4, 5, EVER], [5, 7, 2]], **flat_on([4, 5, 6, 7], 'plane', (0, 0, 14), (1, 2, 5))), flatten,
         fn=(32, 64, 128)),
    case('flat_fit', 'flatten onto the fitted plane: a warped top with soft edges.',
         given(warped(BOX, 3), BLOCK, [[4, 5, 1], [6, 7, 1.5]], **flat_on([4, 5, 6, 7], 'fit')), flatten),
    case('flat_fit_sharp', 'flatten onto the fitted plane, all edges sharp: the block again, with a formula.',
         given(warped(BOX, 3), BLOCK, ALL_SHARP, **flat_on([4, 5, 6, 7], 'fit')), flatten,
         formula=lambda p: box(30, 20, 12)),
    case('flat_far', 'flatten onto the fitted plane 100 m from the origin.',
         given(warped(block(8, 6, 5, (1e5, -1e5, 5e4)), 1), BLOCK, **flat_on([4, 5, 6, 7], 'fit')), flatten,
         no_scad='OpenSCAD hands its bodies on in single numbers, which are 0.008 mm apart there'),
    case('straight_line', 'straighten onto a given line without spacing: a wavy side of an open sheet.',
         given(*SHEET, **lined(SIDE, 'through', origin=(2, 0, 1), direction=(0, 9, 0))), straighten, open_=True),
    case('straight_even', 'straighten onto the fitted line with even spacing: points given in a mixed order.',
         given([[x, y + (0, 4, -3, 0)[int(y / 10)] if x == 0 else y, z] for x, y, z in SHEET[0]], SHEET[1],
               **lined([3, 1, 0, 2], 'fit', 1)), straighten, open_=True),
    case('straight_closed', 'straighten two corners of a block onto a line with even spacing: they stay apart.',
         given(BOX, BLOCK, **lined([4, 5, 7], 'through', 1, (0, -4, 16), (1, 1, 0))), straighten),
    case('cylinder_radius', 'cylindrify the outer points of a ring to a radius.',
         given(*RING, **upright(OUTER, 46)), cylindrify),
    case('cylinder_mean', 'cylindrify to the mean distance, about a slanted axis far from the middle.',
         given(*RING, **upright([0, 1, 3, 4, 5, 8, 9], 0, (4, -3, 2), (0.2, 0.1, 1))), cylindrify,
         fn=(16, 32, 64)),
    case('cylinder_prism', 'cylindrify all corners of an uneven sharp prism: the regular prism, with a formula.',
         given([[x * s, y * s, z] for (x, y, z), s in zip(prism(4, 12, 15)[0], 2 * [1.0, 0.7, 1.2, 0.9])], prism(4, 12, 15)[1],
               [e for i in range(4) for e in ([i, (i + 1) % 4, EVER], [4 + i, 4 + (i + 1) % 4, EVER], [i, 4 + i, EVER])],
               **upright(list(range(8)), 14)), cylindrify,
         formula=lambda p: regular_prism(4, 14, 15)),
    case('round_top', 'round_loop: the uneven lid of a prism becomes a regular hexagon on its own circle.',
         given(UNEVEN, PRISM, PRISM_SHARP, **dict(how='round_loop', chosen=TOP_LOOP)), round_loop),
    case('round_tilted', 'round_loop: a warped loop given against the sense of the face.',
         given(warped(BOX, 3), BLOCK, [[4, 5, 2]], how='round_loop', chosen=[4, 6, 7, 5]), round_loop),
    case('smooth_one', 'smoothen one round all the way: every corner of a block goes to the mean of its neighbours.',
         given(BOX, BLOCK, ALL_SHARP, **soften(list(range(8)), 1.0, 1, 0)), smoothen,
         formula=lambda p: box(10, 20 / 3, 4)),
    case('smooth_rounds', 'smoothen part of a ring in three rounds.',
         given(*RING, **soften([0, 1, 4, 5, 9], 0.6, 3, 0)), smoothen,
         fn=(16, 32, 64)),
    case('smooth_keep', 'smoothen keeping the volume: two steps in each of four rounds.',
         given(HOUSE, ROOF, [[8, 9, EVER]], **soften(list(range(10)), 0.7, 4, 1)), smoothen),
    case('smooth_open', 'smoothen an open sheet: points of the rim look along the rim only.',
         given(*SHEET, **soften(list(range(16)), 0.5, 2, 0)), smoothen, open_=True),
    case('even_loop', 'even_spacing of a closed chain around an uneven lid, its first point stays.',
         given(UNEVEN, PRISM, PRISM_SHARP[:12], how='even_spacing', chain=[*TOP_LOOP, 6]), even_spacing),
    case('even_open', 'even_spacing of an open chain around a corner, which it cuts.',
         given(*SHEET, how='even_spacing', chain=[1, 2, 3, 7, 11]), even_spacing, open_=True),
    case('rim_circle', 'match_rim: the whole rim of a square sheet goes through places of a circle.',
         given(*FLAT, **circled([0, 4, 8, 12, 13, 14, 15, 11, 7, 3, 2, 1, 0], (15, 15, 3), 20, 225.0, 585.0)), match_rim, open_=True),
    joined('rim_arc', 'match_rim: one side with sharp corners onto an arc of a circle.',
         given(*FLAT, NONE, [[0, EVER], [3, EVER]], **circled(SIDE, (-20, 15, 0), 25, -37.0, 37.0)), match_rim),
    case('rim_way', 'match_rim onto two straight pieces, the ends resting on their neighbours outside the chain.',
         given(*SHEET, **followed(SIDE, (-5, 0, 0), (-9, 15, 4), (-5, 30, 0))),
         match_rim, open_=True),
    joined('rim_inner', 'match_rim: two points of a side whose neighbours outside stay where they are.',
         given(*FLAT, **followed([4, 8], (9, -5, 2), (21, -5, 2))), match_rim),
    joined('rim_sharp_inside', 'match_rim where a sharp edge from inside ends at the rim: there the border is the point.',
         given(*FLAT, [[1, 5, EVER], [5, 9, EVER]], **followed(SIDE, (-5, 0, 0), (-8, 10, 0), (-2, 30, 0))), match_rim),
    rejected('plane_of_a_line', 'flatten onto a plane fitted to points on one line.', *FLAT,
             **flat_on([0, 1, 2], 'fit')),
    rejected('no_normal', 'flatten onto a plane without a normal.', CUBE, BLOCK,
             **flat_on([4, 5], 'plane', normal=(0, 0, 0))),
    rejected('line_of_a_square', 'straighten onto the fitted line of the corners of a square.', CUBE, BLOCK,
             **lined([4, 5, 6, 7], 'fit')),
    rejected('on_the_axis', 'cylindrify a point that lies on the axis.', CUBE, BLOCK, **upright([0], 5)),
    rejected('loop_twice', 'round_loop with a point named twice.', CUBE, BLOCK, how='round_loop', chosen=[4, 5, 7, 4]),
    rejected('loop_crossed', 'round_loop with points that are not in their order around it.', CUBE, BLOCK,
             how='round_loop', chosen=[4, 7, 5, 6]),
    rejected('strength_over_one', 'smoothen with a strength above 1.', CUBE, BLOCK, **soften([0], 1.5, 1, 0)),
    rejected('chain_short', 'even_spacing of two points.', CUBE, BLOCK, how='even_spacing', chain=[0, 1]),
    rejected('rim_inside', 'match_rim of an edge that is not at the rim.', *FLAT, **followed([5, 6], (0, 0, 0), (9, 0, 0))),
    rejected('open_curve', 'match_rim of a closed rim on an open curve.', *FLAT, **followed(RIM, (0, 0, 0), (9, 0, 0))),
    rejected('soft_rim_point', 'match_rim with a rim point of finite sharpness.', *FLAT, NONE, [[1, 2]],
             **followed([0, 1], (0, 0, 0), (9, 0, 0))),
]
