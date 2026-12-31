# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: a whole cage from a half or a sector, and moves that keep a cage symmetric.

The edited net is worked out here a second time: faces are clipped as polygons of coordinates, copies are welded by
their places, and the partners of a point are found by looking through all points.
"""
from math import cos, pi, sin

import numpy as np

from judge import Case
from ops.forms import BLOCK, HOUSE, ROOF, block, given, refused, torus
from ops.forms_help import EVER, NONE, case, net, table

NEAR = 1e-6


def rows(values, width):
    return {tuple(int(x) for x in r[:width - 1]): r[width - 1] for r in values if len(r) == width}


def out(points, faces, creases, corners):
    edges = [[a, b, s] for (a, b), s in sorted(creases.items())] or NONE
    return net(points, faces, edges, [[i, s] for i, s in sorted(corners.items())] or NONE)


def unit(v):
    v = np.array(v, dtype=float)
    return v / np.linalg.norm(v)


def welded(places):
    """Numbers for places: places nearer than NEAR get the same number."""
    found, number = [], []
    for q in places:
        for i, f in enumerate(found):
            if np.linalg.norm(q - f) <= NEAR:
                number.append(i)
                break
        else:
            number.append(len(found))
            found.append(q)
    return found, number


def mirrored(p):
    points = np.array(p.points, dtype=float)
    normal, origin = unit(p.normal), np.array(p.origin, dtype=float)
    height = (points - origin) @ normal
    height[np.abs(height) <= NEAR] = 0
    creases = {tuple(sorted(k)): s for k, s in rows(p.edges, 3).items()}
    flat = lambda q: q - normal * np.dot(q - origin, normal)
    place = {('p', i): flat(q) if height[i] == 0 else q for i, q in enumerate(points)}
    on = {('p', i) for i in range(len(points)) if height[i] == 0}
    half, sharp = [], {}
    for face in p.faces:
        kept = []
        for a, b in zip(face, face[1:] + face[:1]):
            a, b = int(a), int(b)
            if height[a] >= 0:
                kept.append(('p', a))
            if height[a] * height[b] < 0:
                cut = ('c', min(a, b), max(a, b))
                t = height[a] / (height[a] - height[b])
                place[cut] = flat(points[a] + t * (points[b] - points[a]))
                on.add(cut)
                kept.append(cut)
        if len(kept) >= 3 and not all(k in on for k in kept):
            half.append(kept)
    used = {k for f in half for k in f}
    for (a, b), s in creases.items():
        ends = [('p', a), ('p', b)]
        if height[a] * height[b] < 0:
            ends = [('p', a if height[a] > 0 else b), ('c', a, b)]
        if all(e in used for e in ends):
            sharp[frozenset(ends)] = s
    tips = {('p', i): s for (i,), s in rows(p.corners, 2).items() if ('p', i) in used}
    order = sorted(used, key=lambda k: (k[0] != 'p', k[1:]))
    mirror = lambda q: q - 2 * np.dot(q - origin, normal) * normal
    there = lambda q: mirror(place[q])
    keys = order + [('m', k) for k in order]
    found, number = welded([place[k] for k in order] + [there(k) for k in order])
    at = dict(zip(keys, number))
    faces = [[at[k] for k in f] for f in half] + [[at['m', k] for k in f][::-1] for f in half]
    edges, corners = {}, {}
    for pair, s in sharp.items():
        a, b = pair
        edges[tuple(sorted((at[a], at[b])))] = s
        edges[tuple(sorted((at['m', a], at['m', b])))] = s
    for k, s in tips.items():
        corners[at[k]] = corners[at['m', k]] = s
    return out(found, faces, edges, corners)


def rotation(axis, angle):
    n = unit(axis)
    cross = np.array([[0, -n[2], n[1]], [n[2], 0, -n[0]], [-n[1], n[0], 0]])
    return np.eye(3) * cos(angle) + sin(angle) * cross + (1 - cos(angle)) * np.outer(n, n)


def turned(p):
    points, origin = np.array(p.points, dtype=float), np.array(p.origin, dtype=float)
    count = int(p.count)
    all_ = [origin + rotation(p.normal, 2 * pi * k / count) @ (q - origin) for k in range(count) for q in points]
    found, number = welded(all_)
    at = lambda k, i: number[k * len(points) + i]
    faces = [[at(k, int(i)) for i in f] for k in range(count) for f in p.faces]
    seen = {}
    for f in faces:
        seen.setdefault(frozenset(f), []).append(f)
    faces = [f for f in faces if len(seen[frozenset(f)]) != 2]
    used = sorted({i for f in faces for i in f})
    new = {old: i for i, old in enumerate(used)}
    faces = [[new[i] for i in f] for f in faces]
    sides = {frozenset((a, b)) for f in faces for a, b in zip(f, f[1:] + f[:1])}
    edges, corners = {}, {}
    for k in range(count):
        for (a, b), s in rows(p.edges, 3).items():
            x, y = new.get(at(k, a)), new.get(at(k, b))
            if x is not None and y is not None and frozenset((x, y)) in sides:
                key = tuple(sorted((x, y)))
                edges[key] = max(edges.get(key, s), s)
        for (i,), s in rows(p.corners, 2).items():
            if at(k, i) in new:
                corners[new[at(k, i)]] = max(corners.get(new[at(k, i)], s), s)
    return out([found[i] for i in used], faces, edges, corners)


def partner(points, place, tolerance):
    found = [i for i, q in enumerate(points) if np.linalg.norm(q - place) <= tolerance]
    assert len(found) == 1, 'no single partner'
    return found[0]


def made_symmetric(p):
    points = np.array(p.points, dtype=float)
    normal, origin = unit(p.normal), np.array(p.origin, dtype=float)
    mirror = lambda q: q - 2 * np.dot(q - origin, normal) * normal
    other = [partner(points, mirror(q), p.tolerance) for q in points]
    height = (points - origin) @ normal
    new = points.copy()
    for i, j in enumerate(other):
        if i == j:
            new[i] = points[i] - height[i] * normal
        elif height[i] < 0:
            new[i] = mirror(points[j])
    edges, corners = {}, {}
    for (a, b), s in rows(p.edges, 3).items():
        if height[a] + height[b] >= -NEAR:
            edges[a, b] = edges[tuple(sorted((other[a], other[b])))] = s
        elif sorted((other[a], other[b])) == [a, b]:
            edges[a, b] = s
    for (i,), s in rows(p.corners, 2).items():
        if height[i] >= -NEAR:
            corners[i] = corners[other[i]] = s
    return out(new, [[int(i) for i in f] for f in p.faces], edges, corners)


def followed(p):
    """Moves the chosen points by `shift` and after that scales them by `scale` about the origin of the symmetry."""
    points = np.array(p.points, dtype=float)
    normal, origin = unit(p.normal), np.array(p.origin, dtype=float)
    change = lambda q: origin + p.scale * (q + np.array(p.shift, dtype=float) - origin)
    if int(p.count) == 0:
        mirror = np.eye(3) - 2 * np.outer(normal, normal)
        maps = [np.eye(3), mirror]
    else:
        maps = [rotation(p.normal, 2 * pi * k / int(p.count)) for k in range(int(p.count))]
    apply = lambda m, q: origin + m @ (q - origin)
    images = [[partner(points, apply(m, q), p.tolerance) for q in points] for m in maps]
    chosen = sorted({int(i) for i in p.chosen})
    if int(p.count) == 0:
        chosen.sort(key=lambda i: (np.dot(points[i] - origin, normal) < -NEAR, i))
    new, done = points.copy(), set()
    for i in chosen:
        if i in done:
            continue
        to = change(points[i])
        if images[1][i] == i:
            along = np.dot(to - origin, normal) * normal
            # on the mirror plane the part across it falls out, on the axis only the part along it stays
            to = to - along if int(p.count) == 0 else origin + along
        for m, image in zip(maps, images):
            if image[i] not in done:
                done.add(image[i])
                new[image[i]] = apply(m, to)
    edges = {tuple(sorted(k)): s for k, s in rows(p.edges, 3).items()}
    return out(new, [[int(i) for i in f] for f in p.faces], edges, {i: s for (i,), s in rows(p.corners, 2).items()})


def cage(points, faces, how, edges=NONE, corners=NONE, origin=(0, 0, 0), normal=(1, 0, 0), **more):
    return dict(given(points, faces, edges, corners), how=how, origin=[float(x) for x in origin],
                normal=[float(x) for x in normal], **more)


def half(points, faces, **more):
    return cage(points, faces, 'mirrored', **more)


def round_(points, faces, count, normal=(0, 0, 1), **more):
    return cage(points, faces, 'turned', normal=normal, count=count, **more)


def sym(points, faces, **more):
    return cage(points, faces, 'symmetric', tolerance=more.pop('tolerance', 3.0), **more)


def move(points, faces, chosen, shift, count=0, scale=1.0, **more):
    return cage(points, faces, 'follow', chosen=list(chosen), shift=[float(x) for x in shift], count=count,
                scale=float(scale), tolerance=1e-6, **more)


def wedge(count, r=20, h=10, reach=1.0, lift=0.0):
    """A sector of a flat round body: axis, rim and side walls. With count copies the walls fall away."""
    a = 2 * pi / count
    flat = [(0, 0), (r, 0), (r * reach * cos(a / 2), r * reach * sin(a / 2)), (r * cos(a), r * sin(a))]
    points = [[x, y, 0] for x, y in flat] + [[x, y, h] for x, y in flat]
    points[4][2] += lift
    return points, [[0, 3, 2, 1], [4, 5, 6, 7], [1, 2, 6, 5], [2, 3, 7, 6], [0, 1, 5, 4], [3, 0, 4, 7]]


def torus_sector(n, k, m=6, major=30, minor=10):
    """The first k of n rows of the faces of a ring."""
    points = torus(n, m, major, minor)[0][:(k + 1) * m]
    at = lambda i, j: i * m + j % m
    return points, [[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)] for i in range(k) for j in range(m)]


def strip(count, r0=10, r1=25):
    """An open sector of a wavy disc: two faces with four corners."""
    a = 2 * pi / count
    points = [[r * cos(t * a / 2), r * sin(t * a / 2), z] for t, z in ((0, 0), (1, 5), (2, 0)) for r in (r0, r1)]
    return points, [[0, 1, 3, 2], [2, 3, 5, 4]]


def grid_box(xs, ys, zs):
    """A box whose sides are divided: the points of its skin and its faces."""
    at, points, faces = {}, [], []

    def number(i, j, k):
        if (i, j, k) not in at:
            at[i, j, k] = len(points)
            points.append([xs[i], ys[j], zs[k]])
        return at[i, j, k]
    size = [len(xs) - 1, len(ys) - 1, len(zs) - 1]
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        for side in (0, size[axis]):
            for i in range(size[u]):
                for j in range(size[v]):
                    four = []
                    for di, dj in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        p = [0, 0, 0]
                        p[axis], p[u], p[v] = side, i + di, j + dj
                        four.append(number(*p))
                    faces.append(four if side else four[::-1])
    return points, faces


# more refinements where the box of the coarser ones is too rough for OpenSCAD
FINE, FINER = (16, 32, 64), (32, 64, 128)
ALL12 = [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]
TOP = [[4, 5, EVER], [5, 7, EVER], [6, 7, EVER], [4, 6, EVER]]
OFF = [[-6 + 20 * (i & 1) + 1.5 * (i >> 1 & 1), 12 * (i >> 1 & 1), 8 * (i >> 2)] for i in range(8)]     # a cube with a slanted side
# a box with a bulge, and the other half a little wrong
CROOK = grid_box([-12, 0, 12], [0, 10, 18], [0, 9])
CROOKED = [[x, y, z] if x >= 0 else [x - 0.8, y + 0.5 * (y > 0), z + 0.4] for x, y, z in CROOK[0]]
CROOKED = [[0.3, y, z] if x == 0 else [x, y, z] for x, y, z in CROOKED]
EVEN = grid_box([-12, 0, 12], [0, 10, 18], [0, 9])


def number_at(points, place):
    return next(i for i, q in enumerate(points) if np.allclose(q, place))


def edge_of(points, a, b, s=EVER):
    return [*sorted((number_at(points, a), number_at(points, b))), s]


def saddle():
    xs = [0, 8, 16, 24]
    points = [[x, y, (x - 4) ** 2 / 40 - (y - 10) ** 2 / 30] for x in xs for y in (0, 10, 20)]
    faces = [[i * 3 + j, (i + 1) * 3 + j, (i + 1) * 3 + j + 1, i * 3 + j + 1] for i in range(3) for j in range(2)]
    return points, faces


def rejected(name, why, params):
    return Case(name, why, params, occt=refused, refused=True)


U_FACE = [[-5, 0, 0], [5, 0, 0], [5, 4, 0], [-2, 4, 0], [-2, 8, 0], [5, 8, 0], [5, 12, 0], [-5, 12, 0]]

CASES = [
    case('half_block', 'mirrored_half of a box that the plane cuts beside its middle: four faces are cut.',
         half(block(30, 20, 12, (-8, 0, 0)), BLOCK), mirrored),
    case('half_house', 'mirrored_half of the house with its sharp ridge crossing the plane: the cut ridge stays sharp.',
         half(HOUSE, ROOF, origin=(9, 0, 0), edges=[[8, 9, EVER], [0, 1, EVER]]), mirrored),
    case('half_slant', 'mirrored_half at a slanted plane that cuts through five faces of a box.',
         half(block(30, 20, 12), BLOCK, origin=(12, 8, 5), normal=(2, 1, 1)), mirrored, fn=FINER),
    case('half_wall', 'mirrored_half of a half whose face in the plane is left out, with a sharp edge in the plane.',
         half(block(14, 20, 12), BLOCK, edges=[[4, 6, EVER], [2, 6, 2]]), mirrored),
    case('half_on_points', 'mirrored_half where the plane runs through points of the net, two of them a hair beside it.',
         half([[x + (3e-7 if i in (4, 7) else 0), y, z] for i, (x, y, z) in enumerate(CROOK[0])], CROOK[1],
              edges=[edge_of(CROOK[0], (0, 0, 9), (12, 0, 9)), edge_of(CROOK[0], (12, 0, 9), (12, 10, 9), 1.5)]), mirrored),
    case('half_sheet', 'mirrored_half of an open saddle: cut faces and a rim on both sides.',
         half(*saddle(), origin=(5, 0, 0)), mirrored, open_=True),
    case('half_tips', 'mirrored_half keeps a sharp point and mirrors it.',
         half(OFF, BLOCK, corners=[[7, EVER], [5, 2]]), mirrored),
    case('half_sharp_box', 'mirrored_half of a box with all edges sharp: the box of twice the kept width, exactly.',
         half(block(30, 20, 12, (-11, 0, 0)), BLOCK, edges=ALL12), mirrored,
         formula=lambda p: {'volume': 38 * 240, 'area': 2 * (38 * 20 + 38 * 12 + 240), 'faces': 6, 'edges': 12}),
    case('half_far', 'mirrored_half of a small cage a metre from the origin.',
         half(block(8, 6, 5, (1e3 - 3, -1e3, 5e2)), BLOCK, origin=(1e3, 0, 0)), mirrored),
    case('turn_ring', 'turned_copies of a quarter of a ring: the whole ring with no special point.',
         round_(*torus_sector(8, 2), count=4), turned),
    case('turn_wedge', 'turned_copies of a wedge with its side walls, which fall away back to back.',
         round_(*wedge(5), count=5), turned),
    case('turn_two', 'turned_copies twice: the smallest count.', round_(*wedge(2, reach=1.2), count=2), turned),
    case('turn_sharp', 'turned_copies of a wedge with sharp rims, sharp walls on one side only and a sharp point.',
         round_(*wedge(6, reach=1.3), count=6, edges=[[1, 2, EVER], [2, 3, EVER], [5, 6, 1.5], [6, 7, 1.5], [0, 1, 2],
                                                      [1, 5, 1]], corners=[[2, 2]]), turned),
    case('turn_sharper', 'turned_copies where two copies meet with different sharpness: the sharper one counts.',
         round_(*torus_sector(6, 2), count=3, edges=[[0, 1, 1], [12, 13, EVER]]), turned, fn=FINE),
    case('turn_tilted', 'turned_copies about a slanted axis beside the origin.',
         round_([[float(x) for x in rotation((1, 1, 0), 0.6) @ q + (5, -3, 2)] for q in np.array(wedge(3)[0], float)],
                wedge(3)[1], count=3, origin=(5, -3, 2), normal=[float(x) for x in rotation((1, 1, 0), 0.6)[:, 2]]), turned),
    case('turn_sheet', 'turned_copies of an open strip: a wavy open disc with a hole.', round_(*strip(5), count=5), turned,
         open_=True),
    case('symmetric_box', 'symmetric pulls the other half of a crooked box onto the mirror image of the kept half.',
         sym(CROOKED, CROOK[1], edges=[edge_of(CROOK[0], (12, 0, 9), (12, 10, 9)),
                                       edge_of(CROOK[0], (-12, 10, 9), (-12, 18, 9))],
             corners=[[number_at(CROOK[0], (12, 18, 9)), 2], [number_at(CROOK[0], (-12, 0, 0)), EVER]]), made_symmetric),
    case('symmetric_swapped', 'symmetric with the other side of the plane as the truth.',
         sym(CROOKED, CROOK[1], normal=(-1, 0, 0), edges=[edge_of(CROOK[0], (-12, 10, 9), (-12, 18, 9))]), made_symmetric),
    case('follow_mirror', 'follow of a mirror symmetry: a moved point and its partner go mirrored.',
         move(*EVEN, [number_at(EVEN[0], (12, 18, 9))], (4, 3, 5)), followed, fn=FINE),
    case('follow_plane', 'follow moves a point on the mirror plane only along the plane, and both partners chosen take '
         'the way of the positive one.',
         move(*EVEN, [number_at(EVEN[0], (0, 10, 9)), number_at(EVEN[0], (-12, 10, 9)), number_at(EVEN[0], (12, 10, 9))],
              (5, -2, 6)), followed, fn=FINE),
    case('follow_turn', 'follow of a four-fold turn: one corner moves and three go with it.',
         move(*grid_box([-10, 0, 10], [-10, 0, 10], [0, 8]), [number_at(grid_box([-10, 0, 10], [-10, 0, 10], [0, 8])[0],
                                                                       (10, 10, 8))], (4, 1, 3), count=4,
              normal=(0, 0, 1)), followed, fn=FINE),
    case('follow_axis', 'follow moves a point on the axis of a turn only along it, and scales the others with it.',
         move(*grid_box([-10, 0, 10], [-10, 0, 10], [0, 8]), [number_at(grid_box([-10, 0, 10], [-10, 0, 10], [0, 8])[0],
                                                                       (0, 0, 8))], (3, 2, 5), count=4,
              scale=1.2, normal=(0, 0, 1)), followed),
    rejected('crosses_twice', 'mirrored_half of a face that the plane crosses twice.',
             half(U_FACE, [list(range(8))])),
    rejected('nothing_left', 'mirrored_half with all of the cage behind the plane.',
             half(block(5, 5, 5, (-9, 0, 0)), BLOCK)),
    rejected('only_an_edge', 'mirrored_half of a box that touches the plane along an edge: the halves cannot be joined.',
             half([[0, 0, 0], [5, 0, -5], [0, 8, 0], [5, 8, -5], [5, 0, 5], [10, 0, 0], [5, 8, 5], [10, 8, 0]], BLOCK)),
    rejected('one_copy', 'turned_copies with a count of 1.', round_(*wedge(4), count=1)),
    rejected('no_meeting', 'turned_copies of a sector whose borders do not meet.', round_(*wedge(5), count=4)),
    rejected('not_symmetric', 'symmetric of a cage that has a point without a partner within the tolerance.',
             sym(CROOKED, CROOK[1], tolerance=0.1)),
]
