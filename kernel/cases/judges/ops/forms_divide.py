# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: more points and faces in a cage. The new net is worked out here a second time."""
from types import SimpleNamespace

import numpy as np

from ops.forms import BLOCK, HOUSE, ROOF, TIPS, TOP, WAVE, block, given, prism, rejected, torus
from ops.forms_help import EVER, NONE, case, net

ALL = [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]
FLAT = {'volume': 7200, 'area': 2400}


class Work:
    """A net that is changed: points as arrays, faces as lists, sharp edges by the set of their ends."""

    def __init__(self, p):
        self.points = [np.array(q, dtype=float) for q in p.points]
        self.faces = [[int(i) for i in f] for f in p.faces]
        self.edges = {frozenset((int(e[0]), int(e[1]))): e[2] for e in p.edges if len(e) == 3}
        self.corners = {int(c[0]): c[1] for c in p.corners if len(c) == 2}

    def add(self, place):
        self.points.append(place)
        return len(self.points) - 1

    def sides(self, face):
        f = self.faces[face]
        return list(zip(f, f[1:] + f[:1]))

    def on_edges(self, plan):
        """`plan`: {(a, b): shares from a}. Returns {(a, b): the points from a to b, both ends with them}."""
        rows = {}
        for (a, b), shares in plan.items():
            inner = [self.add(self.points[a] * (1 - t) + self.points[b] * t) for t in sorted(shares)]
            rows[a, b] = [a, *inner, b]
            sharp = self.edges.pop(frozenset((a, b)), None)
            if sharp is not None:
                for x, y in zip(rows[a, b], rows[a, b][1:]):
                    self.edges[frozenset((x, y))] = sharp
        between = {}
        for (a, b), row in rows.items():
            between[a, b], between[b, a] = row[1:-1], row[-2:0:-1]
        for f in range(len(self.faces)):
            self.faces[f] = [q for a, b in self.sides(f) for q in (a, *between.get((a, b), []))]
        return rows

    def cut(self, face, a, b):
        f = self.faces[face]
        i = f.index(a)
        f = f[i:] + f[:i]
        j = f.index(b)
        self.faces[face] = f[:j + 1]
        self.faces.append(f[j:] + f[:1])

    def net(self):
        return net(np.array(self.points), self.faces, [[*sorted(e), s] for e, s in self.edges.items()],
                   [[i, s] for i, s in self.corners.items()])


def point(p):
    w = Work(p)
    a, b = sorted(int(i) for i in p.at)
    w.on_edges({(a, b): [p.share]})
    return w.net()


def strip(w, start):
    """The faces of the ring of an edge, each with its two ring edges, both walked from the same side of the strip."""
    a, b = sorted(start)
    waiting, done, found = [(a, b)], set(), []
    while waiting:
        a, b = waiting.pop()
        for f, face in enumerate(w.faces):
            if f in done or len(face) != 4 or a not in face or b not in face:
                continue
            sides = w.sides(f)
            if (a, b) not in sides and (b, a) not in sides:
                continue
            done.add(f)
            beyond = lambda x, other: next(y for s in sides if x in s for y in s if y not in (x, other))
            over = beyond(a, b), beyond(b, a)
            found.append((f, (a, b), over))
            waiting.append(over)
    return found


def loop(p):
    w = Work(p)
    found = strip(w, [int(i) for i in p.start])
    ahead = {f: (a, b) in w.sides(f) for f, (a, b), _ in found}
    plan = {}
    for _, one, two in found:
        for a, b in (one, two):
            if (a, b) not in plan and (b, a) not in plan:
                plan[a, b] = list(p.shares)
    rows = w.on_edges(plan)
    row = lambda a, b: rows[a, b] if (a, b) in rows else rows[b, a][::-1]
    for f, one, two in found:
        low, high = row(*one), row(*two)
        quads = [[low[k], low[k + 1], high[k + 1], high[k]] for k in range(len(low) - 1)]
        if not ahead[f]:
            quads = [q[::-1] for q in quads]
        w.faces[f] = quads[0]
        w.faces += quads[1:]
    return w.net()


def one_cut(p):
    w = Work(p)
    w.cut(int(p.face), int(p.a), int(p.b))
    return w.net()


def long_cut(p):
    w = Work(p)
    wanted = {}
    for a, b, t in p.places:
        a, b, t = (int(a), int(b), t) if a < b else (int(b), int(a), t)
        if 0 < t < 1:
            wanted.setdefault((a, b), set()).add(t)
    rows = w.on_edges(wanted)
    at = []
    for a, b, t in p.places:
        a, b = sorted((int(a), int(b)))
        at.append(a if t == 0 else b if t == 1 else rows[a, b][1 + sorted(wanted[a, b]).index(t)])
    for a, b in zip(at, at[1:] + (at[:1] if p.closed else [])):
        face = next(f for f, c in enumerate(w.faces) if a in c and b in c and (c.index(a) - c.index(b)) % len(c)
                    not in (1, len(c) - 1))
        w.cut(face, a, b)
    return w.net()


def rows_and_columns(p):
    w = Work(p)
    chosen = sorted({int(f) for f in p.chosen})
    count = {}                                  # parts of each edge of a chosen face
    for first in chosen:
        if any(frozenset(s) in count for s in w.sides(first)):
            continue
        waiting = [(first, 0, p.parts[0])]      # a face, one of its sides and the parts of that side
        seen = set()
        while waiting:
            f, k, n = waiting.pop()
            if f in seen:
                continue
            seen.add(f)
            other = p.parts[0] + p.parts[1] - n
            for j, s in enumerate(w.sides(f)):
                e, here = frozenset(s), n if (j - k) % 2 == 0 else other
                assert count.setdefault(e, here) == here
                for g in chosen:
                    for i, t in enumerate(w.sides(g)):
                        if g not in seen and frozenset(t) == e:
                            waiting.append((g, i, here))
    faces = {f: list(w.faces[f]) for f in chosen}
    corners = [np.array(q) for q in w.points]
    rows = w.on_edges({tuple(sorted(e)): [i / n for i in range(1, int(n))] for e, n in count.items()})
    row = lambda a, b: rows[a, b] if (a, b) in rows else rows[b, a][::-1]
    for f, (a, b, c, d) in faces.items():
        bottom, top, left, right = row(a, b), row(d, c), row(a, d), row(b, c)
        m, n = len(bottom) - 1, len(left) - 1
        grid = {}
        for i in range(m + 1):
            for j in range(n + 1):
                u, v = i / m, j / n
                if j in (0, n):
                    grid[i, j] = (bottom if j == 0 else top)[i]
                elif i in (0, m):
                    grid[i, j] = (left if i == 0 else right)[j]
                else:
                    grid[i, j] = w.add((1 - u) * (1 - v) * corners[a] + u * (1 - v) * corners[b] + u * v * corners[c]
                                       + (1 - u) * v * corners[d])
        quads = [[grid[i, j], grid[i + 1, j], grid[i + 1, j + 1], grid[i, j + 1]] for j in range(n) for i in range(m)]
        w.faces[f] = quads[0]
        w.faces += quads[1:]
    return w.net()


def all_flat(p):
    w = Work(p)
    old = [list(f) for f in w.faces]
    middles = [sum(w.points[i] for i in f) / len(f) for f in old]
    ends = {tuple(sorted(s)) for f in range(len(old)) for s in w.sides(f)}
    rows = w.on_edges({e: [0.5] for e in sorted(ends)})
    for f, face in enumerate(old):
        half = [rows[tuple(sorted((a, b)))][1] for a, b in zip(face, face[1:] + face[:1])]
        middle = w.add(middles[f])
        quads = [[c, half[i], middle, half[i - 1]] for i, c in enumerate(face)]
        w.faces[f] = quads[0]
        w.faces += quads[1:]
    return w.net()


def add(name, why, how, make, cage, edges=NONE, corners=NONE, extra={}, **more):
    params = dict(given(*cage, edges, corners), how=how, **extra)
    # More faces need fewer steps of refinement, or OpenSCAD takes hours
    if len(make(SimpleNamespace(**params)).faces) > 10:
        more.setdefault('fn', (8, 16, 32))
    return case(name, why, params, make, **more)


def wrong(name, why, how, cage, extra, edges=NONE):
    made = rejected(name, why, *cage, edges)
    made.given.update(how=how, **extra)
    return made


CUBE = (block(20, 20, 20), BLOCK)
BOX = (block(30, 20, 12), BLOCK)
SMALL = (block(12, 8, 5), BLOCK)
TETRA = ([[0, 0, 0], [30, 0, 0], [0, 30, 0], [0, 0, 30]], [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
HEX = prism(6, 12, 15)
SHARP_TOP = [[*e, EVER] for e in TOP]
# Three faces around a corner of a box, so that rows cannot agree with two different numbers
CORNER = (block(20, 20, 20), BLOCK)

CASES = [
    add('point_on_cube', 'insert_point: one point on an edge of a cube makes pentagons beside it.', 'point', point, CUBE,
        extra=dict(at=[4, 5], share=0.3)),
    add('point_on_sharp_edge', 'insert_point: the edge is named backwards and both its halves stay sharp.', 'point', point,
        BOX, SHARP_TOP, extra=dict(at=[5, 4], share=0.75)),
    add('point_at_the_end', 'insert_point: a point almost at the end of an edge, a very short piece.', 'point', point, BOX,
        extra=dict(at=[0, 1], share=0.001)),
    add('loops_around_a_cube', 'insert_loop: two loops around the ring of the four upright edges of a box.', 'loop', loop,
        BOX, [[4, 5, 2], [0, 4, EVER]], extra=dict(start=[0, 4], shares=[0.2, 0.7])),
    add('loop_across_a_sheet', 'insert_loop: the ring of an open sheet ends at its two rims.', 'loop', loop, WAVE,
        corners=TIPS, extra=dict(start=[0, 4], shares=[0.25]), open_=True),
    add('loop_to_the_gables', 'insert_loop: the ring ends at two faces of five corners, which get the points.', 'loop', loop,
        (HOUSE, ROOF), [[8, 9, EVER], [0, 1, EVER]], extra=dict(start=[0, 1], shares=[0.4]), fn=(16, 32, 64)),
    add('close_loops', 'insert_loop: two loops a thousandth of the edge apart, a ring of very thin faces.', 'loop', loop,
        BOX, extra=dict(start=[0, 1], shares=[0.5, 0.501])),
    add('cube_face_cut', 'cut_face: the top of a cube into two triangles along a diagonal.', 'cut', one_cut, CUBE,
        extra=dict(face=1, a=4, b=7)),
    add('lid_cut', 'cut_face: a lid of six corners into two faces of four, and the edge of its rim stays sharp.', 'cut',
        one_cut, HEX, [[6, 7, EVER], [9, 10, EVER]], extra=dict(face=1, a=6, b=9)),
    add('cut_round_a_corner', 'cut_faces: a closed cut through three faces around a corner of a box.', 'cuts', long_cut, BOX,
        extra=dict(places=[[5, 7, 0.5], [6, 7, 0.4], [3, 7, 0.6]], closed=1)),
    add('cut_through_points', 'cut_faces: an open cut over two faces from a point over an edge to a point.', 'cuts',
        long_cut, BOX, SHARP_TOP, extra=dict(places=[[4, 5, 0.0], [5, 7, 0.3], [2, 6, 1.0]], closed=0)),
    add('face_in_rows', 'divide_faces: the top of a box into three by two, the faces beside get the points.', 'divide',
        rows_and_columns, BOX, extra=dict(chosen=[1], parts=[3, 2]), fn=(16, 32, 64)),
    add('turned_neighbour', 'divide_faces: two faces of a box, the second takes its direction from the first.', 'divide',
        rows_and_columns, SMALL, extra=dict(chosen=[3, 1], parts=[2, 3]), fn=(16, 32, 64)),
    add('sheet_patch', 'divide_faces: a patch of an open sheet, two faces apart from each other as well.', 'divide',
        rows_and_columns, WAVE, extra=dict(chosen=[0, 1, 11], parts=[2, 3]), open_=True),
    add('sharp_box_divided', 'divide_faces: all edges sharp, the box stays what it was.', 'divide', rows_and_columns, BOX, ALL,
        extra=dict(chosen=[0, 1, 2], parts=[2, 2]), formula=lambda p: FLAT),
    add('cube_divided', 'divide_all_flat: every face of a cube into four, the skin changes.', 'flat', all_flat, CUBE),
    add('tetrahedron_divided', 'divide_all_flat: triangles into three faces of four, with a sharp edge and a sharp point.',
        'flat', all_flat, TETRA, [[1, 2, EVER]], [[3, EVER]]),
    add('prism_divided', 'divide_all_flat: lids of six corners, the sharp rim of one stays in halves.', 'flat', all_flat, HEX,
        [[i + 6, (i + 1) % 6 + 6, 2] for i in range(6)]),
    add('sharp_box_all', 'divide_all_flat: all edges sharp, the box itself.', 'flat', all_flat, BOX, ALL,
        formula=lambda p: FLAT),
    add('far_ring', 'divide_all_flat: a small ring of faces a metre away from the origin.', 'flat', all_flat,
        ([[x + 1000, y - 1000, z + 500] for x, y, z in torus(4, 3, 8, 3)[0]], torus(4, 3, 8, 3)[1])),
    wrong('point_at_share_zero', 'insert_point: a share of 0 is the old point.', 'point', BOX, dict(at=[0, 1], share=0.0)),
    wrong('cut_next_corners', 'cut_face: two corners next to each other.', 'cut', BOX, dict(face=1, a=4, b=5)),
    wrong('cut_not_across', 'cut_faces: two places that lie on no common face.', 'cuts', BOX,
          dict(places=[[0, 1, 0.5], [6, 7, 0.5]], closed=0)),
    wrong('loops_falling', 'insert_loop: the shares do not rise.', 'loop', BOX, dict(start=[0, 1], shares=[0.6, 0.3])),
    wrong('divide_triangle', 'divide_faces: a face of three corners.', 'divide', TETRA, dict(chosen=[0], parts=[2, 2])),
    wrong('divide_by_one', 'divide_faces: one by one is no division.', 'divide', BOX, dict(chosen=[0], parts=[1, 1])),
    wrong('rows_disagree', 'divide_faces: three faces around a corner, two different numbers.', 'divide', CORNER,
          dict(chosen=[1, 3, 5], parts=[2, 3])),
]
