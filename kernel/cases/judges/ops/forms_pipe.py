# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: the skin of quads around a network of straight links, as a smooth body."""
from itertools import combinations

import numpy as np

import occt
from judge import Case
from ops.forms_help import case, net, table


def unit(v):
    return v / np.linalg.norm(v)


def square(u, along, half):
    """The corners of a square around the direction `along`, two sides along `u`."""
    v = np.cross(along, u)
    return [half * (u + v), half * (v - u), -half * (u + v), half * (u - v)]


def turned_like(v, a, b):
    """v turned by the smallest rotation that takes the direction a to the direction b."""
    axis = np.cross(a, b)
    s, c = np.linalg.norm(axis), np.dot(a, b)
    if s < 1e-12:
        return v
    k = axis / s
    return v * c + np.cross(k, v) * s + k * np.dot(k, v) * (1 - c)


class Skin:
    def __init__(self):
        self.points, self.faces = [], []

    def add(self, places):
        first = len(self.points)
        self.points += [np.array(q, dtype=float) for q in places]
        return list(range(first, len(self.points)))


def hull(local):
    """The faces of the convex hull: for each direction out of three points that has all others behind it, the points
    that lie in that plane, in their order around it."""
    found = {}
    for i, j, k in combinations(range(len(local)), 3):
        normal = np.cross(local[j] - local[i], local[k] - local[i])
        if np.linalg.norm(normal) < 1e-9:
            continue
        normal = unit(normal)
        for n in (normal, -normal):
            height = local @ n
            if height.max() - np.dot(n, local[i]) < 1e-9:
                on = tuple(np.nonzero(height > height.max() - 1e-9)[0])
                found[on] = n
    faces = []
    for on, n in found.items():
        middle = local[list(on)].mean(axis=0)
        x = unit(local[on[0]] - middle)
        y = np.cross(n, x)
        faces.append(sorted(on, key=lambda q: np.arctan2(np.dot(local[q] - middle, y), np.dot(local[q] - middle, x))))
    return faces


def junction(skin, node, half, outs):
    """A square at each link, pushed out until it lies beyond the others by a tenth of its half side, and the hull of all
    of them without the squares. Returns the square of each link."""
    squares = []
    for i, d in enumerate(outs):
        # Two sides of the square lie along the other link that is nearest to a right angle
        others = [o for j, o in enumerate(outs) if j != i and abs(np.dot(d, o)) < 1 - 1e-6]
        least = min(abs(np.dot(d, o)) for o in others)
        other = next(o for o in others if abs(np.dot(d, o)) < least + 1e-9)
        squares.append(square(unit(other - d * np.dot(d, other)), d, half))
    push = [1.1 * half] * len(outs)
    for _ in range(1000):
        need = [max([push[i]] + [float(np.dot(outs[i], outs[j] * push[j] + c)) + 0.1 * half
                                 for j in range(len(outs)) if j != i for c in squares[j]]) for i in range(len(outs))]
        if max(abs(a - b) for a, b in zip(need, push)) < 1e-13 * half:
            break
        push = need
    local = np.array([d * a + c for d, a, s in zip(outs, push, squares) for c in s])
    ids = skin.add(node + local)
    holes = 0
    for face in hull(local):
        if len(face) == 4 and len({q // 4 for q in face}) == 1:
            holes += 1
            continue
        skin.faces.append([ids[q] for q in face])
    assert holes == len(outs), 'a square is not a face of the hull'
    return [ids[4 * i:4 * i + 4] for i in range(len(outs))]


def band(skin, a, b, d):
    """The four faces between two rings around a link of direction d: corners that lie the same way from the link are
    joined."""
    def side(q, ring):
        v = skin.points[q] - sum(skin.points[i] for i in ring) / 4
        return unit(v - d * np.dot(v, d))
    b = [max(b, key=lambda q: np.dot(side(q, b), side(i, a))) for i in a]
    assert len(set(b)) == 4
    skin.faces += [[a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]] for i in range(4)]


def paths(count, links, degree):
    """The runs of links between nodes that are not plain bends, and the loops of plain bends."""
    left, found = set(range(len(links))), []

    def walk(start, link):
        nodes, at = [start], start
        while True:
            left.discard(link)
            at = links[link][0] + links[link][1] - at
            nodes.append(at)
            following = [k for k in left if at in links[k]]
            if degree[at] != 2 or not following:
                return nodes
            link = following[0]
    for node in range(count):
        if degree[node] != 2:
            for k, link in enumerate(links):
                if node in link and k in left:
                    found.append(walk(node, k))
    while left:
        k = min(left)
        found.append(walk(min(links[k]), k))
    return found


def cage(p):
    places = [np.array(q[:3], dtype=float) for q in p.nodes]
    radius = [q[3] for q in p.nodes]
    links = [[int(a), int(b)] for a, b in p.links]
    along = int(p.along)
    degree = [sum(n in link for link in links) for n in range(len(places))]
    skin, fixed = Skin(), {}
    for n in range(len(places)):
        if degree[n] < 3:
            continue
        ends = [link[0] + link[1] - n for link in links if n in link]
        outs = [unit(places[e] - places[n]) for e in ends]
        for e, ring in zip(ends, junction(skin, places[n], radius[n], outs)):
            fixed[n, e] = ring
    for nodes in paths(len(places), links, degree):
        loop = nodes[0] == nodes[-1] and degree[nodes[0]] == 2
        count = len(nodes) - 1
        d = [unit(places[nodes[k + 1]] - places[nodes[k]]) for k in range(count)]
        start = None if loop else fixed.get((nodes[0], nodes[1]))
        end = None if loop else fixed.get((nodes[-1], nodes[-2]))
        # The side direction of the first link: from a junction, else in the plane of the first bend
        if start:
            a, b = skin.points[start[0]], skin.points[start[1]]
            u = unit(a - b)
        elif end:
            a, b = skin.points[end[0]], skin.points[end[1]]
            u = unit(a - b)
            for k in range(count - 1, 0, -1):
                u = turned_like(u, d[k], d[k - 1])
        else:
            bends = [np.cross(d[k], d[(k + 1) % count]) for k in range(count if loop else count - 1)]
            bends = [b for b in bends if np.linalg.norm(b) > 1e-9]
            hint = bends[0] if bends else np.array([1.0, 0, 0] if abs(d[0][0]) < 0.9 else [0, 1.0, 0])
            u = unit(hint - d[0] * np.dot(hint, d[0]))
        sides = [u]
        for k in range(1, count):
            sides.append(turned_like(sides[-1], d[k - 1], d[k]))
        rings = []
        for k in range(count if loop else count + 1):
            node = nodes[k]
            if loop or 0 < k < count:
                # The mitre: the square of the link that arrives, carried on along it onto the plane that halves the bend
                into = (k - 1) % count
                halving = unit(d[into] + d[k % count])
                rings.append(skin.add([places[node] + c - d[into] * np.dot(c, halving) / np.dot(d[into], halving)
                                       for c in square(sides[into], d[into], radius[node])]))
            else:
                ring = start if k == 0 else end
                if ring is None:
                    side = sides[0 if k == 0 else -1]
                    ring = skin.add([places[node] + c for c in square(side, d[0 if k == 0 else -1], radius[node])])
                    skin.faces.append(list(ring))
                rings.append(ring)
        for k in range(count):
            a, b = rings[k], rings[(k + 1) % len(rings)]
            # The corners of the two ends that lie the same way from the link
            joined = [max(b, key=lambda q: np.dot(across(skin, q, b, d[k]), across(skin, i, a, d[k]))) for i in a]
            assert len(set(joined)) == 4
            last = a
            for step in range(1, along):
                part = step / along
                ring = skin.add([(1 - part) * skin.points[i] + part * skin.points[j] for i, j in zip(a, joined)])
                band(skin, last, ring, d[k])
                last = ring
            band(skin, last, joined, d[k])
    return net(skin.points, outward(skin.points, skin.faces))


def across(skin, q, ring, d):
    v = skin.points[q] - sum(skin.points[i] for i in ring) / 4
    return unit(v - d * np.dot(v, d))


def outward(points, faces):
    """The faces turned so that neighbours agree and each part holds a volume above 0."""
    faces = [list(f) for f in faces]
    sides = {}
    for n, f in enumerate(faces):
        for a, b in zip(f, f[1:] + f[:1]):
            sides.setdefault(frozenset((a, b)), []).append(n)
    assert all(len(own) == 2 for own in sides.values()), 'the skin is not closed'
    done = set()
    for first in range(len(faces)):
        if first in done:
            continue
        part, queue = [first], [first]
        done.add(first)
        while queue:
            f = faces[queue.pop()]
            for a, b in zip(f, f[1:] + f[:1]):
                for m in sides[frozenset((a, b))]:
                    if m in done:
                        continue
                    if (a, b) in zip(faces[m], faces[m][1:] + faces[m][:1]):
                        faces[m] = faces[m][::-1]
                    done.add(m)
                    part.append(m)
                    queue.append(m)
        base = points[faces[first][0]]
        volume = 0.0
        for n in part:
            q = [points[i] - base for i in faces[n]]
            middle = sum(q) / len(q)
            volume += sum(np.dot(middle, np.cross(a, b)) for a, b in zip(q, q[1:] + q[:1]))
        if volume < 0:
            for n in part:
                faces[n] = faces[n][::-1]
    return faces


def make(name, why, nodes, links, along=1, fn=(8, 16, 32), **more):
    given = dict(nodes=[[float(a) for a in n] for n in nodes], links=[list(k) for k in links], along=along)
    return case(name, why, given, cage, fn=fn, **more)


def refused(p):
    raise occt.Refused('no skin goes around this')


def rejected(name, why, nodes, links, along=1):
    given = dict(nodes=[[float(a) for a in n] for n in nodes], links=[list(k) for k in links], along=along)
    return Case(name, why, given, occt=refused, refused=True)


def chain(n, closed=False):
    return [[i, i + 1] for i in range(n - 1)] + ([[n - 1, 0]] if closed else [])


BAR = [(0, 0, 0, 3), (20, 0, 0, 3)]

CASES = [
    make('pipe_taper', 'pipe along one link with two radii: a square lid at each end.',
         [(0, 0, 0, 5), (25, 0, 0, 2)], chain(2), fn=(16, 32, 64)),
    make('pipe_divided', 'pipe along one link in 3 faces along it.', [(0, 0, 0, 4), (0, 0, 30, 3)], chain(2), 3),
    make('pipe_bend', 'pipe with a right angle: one square ring in the plane that halves it.',
         [(0, 0, 0, 3), (20, 0, 0, 3), (20, 18, 0, 3)], chain(3), fn=(16, 32, 64)),
    make('pipe_zigzag', 'pipe with two bends at slant angles and three radii.',
         [(0, 0, 0, 3), (18, 0, 0, 2.5), (26, 14, 0, 2.5), (44, 16, 0, 1.5)], chain(4), fn=(16, 32, 64)),
    make('pipe_space', 'pipe along x, then y, then z, carried without twist.',
         [(0, 0, 0, 2.5), (16, 0, 0, 2.5), (16, 16, 0, 2.5), (16, 16, 16, 2.5)], chain(4), fn=(16, 32, 64)),
    make('pipe_square_loop', 'pipe around a square: a frame with a hole and no lids.',
         [(0, 0, 0, 3), (24, 0, 0, 3), (24, 24, 0, 3), (0, 24, 0, 3)], chain(4, True)),
    make('pipe_triangle_loop', 'pipe around a triangle with bends of 120 degrees.',
         [(0, 0, 0, 2), (30, 0, 0, 2), (15, 26, 0, 2)], chain(3, True)),
    make('pipe_tee', 'pipe with a junction of three links in a plane: a T.',
         [(0, 0, 0, 3), (-18, 0, 0, 3), (18, 0, 0, 3), (0, 18, 0, 3)], [[0, 1], [0, 2], [0, 3]]),
    make('pipe_corner', 'pipe with a junction of three links along x, y and z: the hull of three squares.',
         [(0, 0, 0, 3), (18, 0, 0, 2), (0, 18, 0, 2), (0, 0, 18, 2)], [[0, 1], [0, 2], [0, 3]]),
    make('pipe_wye', 'pipe with three links at 120 degrees: the squares are pushed further out.',
         [(0, 0, 0, 3), (0, 20, 0, 2), (-17.32, -10, 0, 2), (17.32, -10, 0, 2)], [[0, 1], [0, 2], [0, 3]], fn=(16, 32, 64)),
    make('pipe_cross', 'pipe with four links in a plane.',
         [(0, 0, 0, 3), (16, 0, 0, 2), (0, 16, 0, 2), (-16, 0, 0, 2), (0, -16, 0, 2)],
         [[0, 1], [0, 2], [0, 3], [0, 4]]),
    make('pipe_two_junctions', 'pipe in the shape of an H: two junctions joined by a link.',
         [(0, 0, 0, 2), (24, 0, 0, 3), (0, 15, 0, 2), (0, -15, 0, 2), (24, 15, 0, 2), (24, -15, 0, 2)],
         [[0, 1], [0, 2], [0, 3], [1, 4], [1, 5]]),
    make('pipe_lollipop', 'pipe with a loop that hangs on a stalk: a path from a junction back to it.',
         [(0, 0, 0, 2), (-20, 0, 0, 2), (15, 12, 0, 2), (15, -12, 0, 2)], [[0, 1], [0, 2], [2, 3], [3, 0]]),
    make('pipe_far', 'pipe of small size a metre away, two parts that do not hang together.',
         [(1000, 500, -700, 0.5), (1006, 500, -700, 0.4), (1000, 504, -700, 0.5), (1006, 504, -700, 0.5)],
         [[0, 1], [2, 3]], fn=(16, 32, 64)),
    rejected('pipe_no_links', 'pipe around a network without links.', BAR, []),
    rejected('pipe_to_itself', 'pipe with a link from a node to itself.', BAR, [[0, 0]]),
    rejected('pipe_twice', 'pipe with one link given twice.', BAR, [[0, 1], [1, 0]]),
    rejected('pipe_missing_node', 'pipe with a link to a node that is not there.', BAR, [[0, 2]]),
    rejected('pipe_lonely_node', 'pipe with a node that has no link.', BAR + [(5, 5, 5, 1)], [[0, 1]]),
    rejected('pipe_no_radius', 'pipe with a radius of 0.', [(0, 0, 0, 3), (20, 0, 0, 0)], [[0, 1]]),
    rejected('pipe_too_short', 'pipe with a link shorter than its bends need.',
             [(0, 0, 0, 3), (20, 0, 0, 3), (20, 2, 0, 3), (0, 2, 0, 3)], chain(4)),
    rejected('pipe_folded', 'pipe that turns back by more than 150 degrees.',
             [(0, 0, 0, 1), (20, 0, 0, 1), (1, 3, 0, 1)], chain(3)),
    rejected('pipe_along_none', 'pipe with no face along its links.', BAR, [[0, 1]], 0),
]
