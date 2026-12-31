# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Edits of a cage that weld, cut open, erase and delete: the smooth surface of the edited net."""
import numpy as np

import occt
from judge import Case
from ops.forms import BLOCK, block, hollow, sheet, torus
from ops.forms_help import EVER, NONE, case, shape
from ops.forms_help.edit import Mesh, all_sharp, best_shift, given, key, mesh, raise_to, refuse


def welded(m, groups, at):
    """The points of each group become one; corners that follow themselves fall away, and faces with fewer than three."""
    to, places, taken = {}, {}, set()
    for group in groups:
        group = [int(i) for i in group]
        if taken & set(group) or len(set(group)) < len(group):
            refuse('a point is named twice')
        taken |= set(group)
        kept = min(group)
        places[kept] = m.points[group[0]] if at == 'first' else sum(m.points[i] for i in group) / len(group)
        to.update({i: kept for i in group})
    new = lambda i: to.get(i, i)
    points = [places.get(i, p) for i, p in enumerate(m.points)]
    faces = []
    for face in m.faces:
        own = [new(i) for i in face]
        own = [p for k, p in enumerate(own) if p != own[k - 1]]
        if len(own) >= 3:
            if len(set(own)) < len(own):
                refuse('a face has a corner twice')
            faces.append(own)
    if len({frozenset(f) for f in faces}) < len(faces):
        refuse('two faces lie on each other')
    edges, corners = {}, {}
    for e, s in m.edges.items():
        ends = {new(i) for i in e}
        if len(ends) == 2:
            raise_to(edges, frozenset(ends), s)
    for i, s in m.corners.items():
        raise_to(corners, new(i), s)
    return Mesh(points, faces, edges, corners)


def near(m, distance):
    """All points that hang together through steps of at most the distance, into their middle."""
    n = len(m.points)
    spots = np.array(m.points)
    close = np.linalg.norm(spots[:, None] - spots[None], axis=2) <= distance
    mark = np.arange(n)
    for _ in range(n):
        mark = np.array([mark[close[i]].min() for i in range(n)])
    groups = [np.flatnonzero(mark == k).tolist() for k in np.unique(mark)]
    return welded(m, [g for g in groups if len(g) > 1], 'middle')


def lifted(m, faces, by):
    """The points of some faces moved. The two sides of a cut lie on each other until one of them is moved away, and a
    judge that sews faces together would close the cut again."""
    for p in {p for f in faces for p in m.faces[int(f)]}:
        m.points[p] = m.points[p] + np.array(by, dtype=float)
    return m


def unwelded(m, pick):
    beside = m.edge_faces()
    cut = {key(*e) for e in pick}
    if any(len(beside[e]) != 2 for e in cut):
        refuse('the edge is open already')
    faces = [list(f) for f in m.faces]
    points, edges, corners = list(m.points), {}, dict(m.corners)
    for p in sorted({p for e in cut for p in e}):
        own = [f for f in range(len(faces)) if p in m.faces[f]]
        group = {f: f for f in own}
        root = lambda f: f if group[f] == f else root(group[f])
        for e, fs in beside.items():
            if p in e and e not in cut and len(fs) == 2:
                group[root(fs[0])] = root(fs[1])
        for k, r in enumerate(sorted({root(f) for f in own})):
            if k == 0:
                continue
            copy = len(points)
            points.append(m.points[p])
            if p in m.corners:
                corners[copy] = m.corners[p]
            for f in own:
                if root(f) == r:
                    faces[f][m.faces[f].index(p)] = copy
    for e, fs in beside.items():
        a, b = tuple(e)
        sides = [key(faces[f][m.faces[f].index(a)], faces[f][m.faces[f].index(b)]) for f in fs]
        if e in cut and sides[0] == sides[1]:
            refuse('the cut leaves the edge whole')
        if e in m.edges:
            edges.update({side: m.edges[e] for side in sides})
    return Mesh(points, faces, edges, corners)


def rims_joined(m, a, b, at):
    rims = m.rims()
    a, b = rims[int(a)], rims[int(b)]
    if len(a) != len(b) or set(a) & set(b):
        refuse('the rims do not fit')
    k = best_shift(m, a, b)
    return welded(m, [[p, b[(k - i) % len(b)]] for i, p in enumerate(a)], at)


def edges_joined(m, pick, at):
    beside = m.edge_faces()
    walked = []
    for a, b in pick:
        fs = beside[key(a, b)]
        if len(fs) != 1:
            refuse('the edge does not lie at a rim')
        walked.append((int(a), int(b)) if (int(a), int(b)) in m.sides(fs[0]) else (int(b), int(a)))
    (u, v), (x, y) = walked
    return welded(m, [g for g in ([u, y], [v, x]) if g[0] != g[1]], at)


def without_spurs(face):
    """A side that leads out and straight back falls away, with its far end."""
    k = 0
    while k < len(face) and len(face) > 2:
        if face[k - 1] == face[(k + 1) % len(face)]:
            drop = {k, (k + 1) % len(face)}
            face, k = [p for i, p in enumerate(face) if i not in drop], 0
        else:
            k += 1
    return face


def erased(m, pick, dissolve):
    """One edge after another: the two faces beside it are spliced, or the side out and back is cut off."""
    if any(len(m.edge_faces()[key(*e)]) != 2 for e in pick):
        refuse('the edge lies at a rim')
    faces = [list(f) for f in m.faces]
    gone = [key(*e) for e in pick]
    for e in gone:
        a, b = tuple(e)
        own = [k for k, f in enumerate(faces) if any(key(x, y) == e for x, y in zip(f, f[1:] + f[:1]))]
        if len(own) == 1:
            faces[own[0]] = without_spurs(faces[own[0]])
            continue
        if not own:
            continue
        first, second = (faces[k] for k in own)
        if (a, b) not in zip(first, first[1:] + first[:1]):
            a, b = b, a
        i, j = first.index(b), second.index(a)
        merged = first[i:] + first[:i]                      # b ... a
        merged += (second[j:] + second[:j])[1:-1]           # after a ... before b
        faces[own[0]] = without_spurs(merged)
        del faces[own[1]]
    if any(len(set(f)) < len(f) for f in faces):
        refuse('the faces do not make a disc with one border')
    edges = {e: s for e, s in m.edges.items() if e not in gone}
    result = Mesh(m.points, faces, edges, m.corners)
    if dissolve:
        for p in sorted({p for e in gone for p in e}):
            ends = [next(iter(e - {p})) for e in result.edge_faces() if p in e]
            around = [f for f in result.faces if p in f]
            if len(ends) != 2 or p in result.corners or any(len(f) < 4 for f in around):
                continue
            if key(*ends) in result.edge_faces():
                continue
            for f in around:
                f.remove(p)
            sharp = [result.edges.pop(key(p, q)) for q in ends if key(p, q) in result.edges]
            if sharp:
                result.edges[key(*ends)] = max(sharp)
    return result


def points_erased(m, which):
    which = {int(i) for i in which}
    beside = m.edge_faces()
    inner = [tuple(e) for e, fs in beside.items() if len(fs) == 2 and e & which]
    rim = {p for e, fs in beside.items() if len(fs) == 1 for p in e} & which
    result = erased(m, inner, False) if inner else m
    for p in rim:
        for f in result.faces:
            if p in f:
                if len(f) < 4:
                    refuse('a face would keep two corners')
                f.remove(p)
    return result


def deleted(m, which):
    which = {int(i) for i in which}
    faces = [f for k, f in enumerate(m.faces) if k not in which]
    if not faces:
        refuse('no face would be left')
    return Mesh(m.points, faces, m.edges, m.corners)


def edited(p):
    m = mesh(p)
    how = {'weld_points': lambda: welded(m, p.groups, p.at), 'weld_near': lambda: near(m, p.distance),
           'unweld_edges': lambda: lifted(unwelded(m, p.pick), p.moved, p.lift),
           'merge_rims': lambda: rims_joined(m, *p.rims, p.at),
           'merge_edges': lambda: edges_joined(m, p.pick, p.at),
           'erase_edges': lambda: erased(m, p.pick, p.dissolve), 'erase_points': lambda: points_erased(m, p.which),
           'delete_faces': lambda: deleted(m, p.which)}[p.how]
    return how().net()


def rejected(name, why, points, faces, **more):
    return Case(name, why, given(points, faces, **more), occt=lambda p: shape(edited(p)), refused=True)


def edit(name, why, points, faces, edges=NONE, corners=NONE, open_=False, formula=None, fn=None, **more):
    extra = {} if formula is None else {'formula': formula}
    if fn:
        extra['fn'] = fn
    return case(name, why, given(points, faces, edges, corners, **more), edited, open_=open_, **extra)


def soup(points, faces, offset):
    """Each face gets points of its own; `offset(corner, copy)` moves the copies of one corner apart."""
    own, out, seen = [], [], {}
    for face in faces:
        row = []
        for i in face:
            k = seen[i] = seen.get(i, -1) + 1
            own.append([x + d for x, d in zip(points[i], offset(i, k))])
            row.append(len(own) - 1)
        out.append(row)
    return own, out


def halved():
    """A block whose top is divided into two faces by the edge 8-9."""
    faces = [BLOCK[0], [4, 8, 9, 6], [8, 5, 7, 9], [0, 1, 5, 8, 4], [2, 6, 9, 7, 3], BLOCK[4], BLOCK[5]]
    return block(30, 20, 12) + [[14, 0, 12], [14, 20, 12]], faces


def quartered():
    """A block whose top is divided into four faces around the point 12; its walls have the new points too.

    They lie beside the middle of the edges. Where 12 is erased they keep two edges, which are one edge of the body, and
    its kink is looked for in the middle: in such a point itself the surface has no normal."""
    points = block(30, 20, 12) + [[13, 0, 12], [13, 20, 12], [0, 8, 12], [30, 8, 12], [13, 8, 14]]
    faces = [BLOCK[0], [4, 8, 12, 10], [8, 5, 11, 12], [12, 11, 7, 9], [10, 12, 9, 6], [0, 1, 5, 8, 4],
             [2, 6, 9, 7, 3], [0, 4, 10, 6, 2], [1, 3, 7, 11, 5]]
    return points, faces


def two_boxes():
    """A box without its lid and one without its floor above it; the points of the upper one come in another order."""
    lower, upper = block(20, 16, 8), block(20, 16, 8, (1, 2, 14))
    turn = [6, 2, 7, 3, 4, 0, 5, 1]                     # the new number of each corner of the upper box
    moved = [None] * 8
    for i, p in enumerate(upper):
        moved[turn[i]] = p
    faces = [f for f in BLOCK if f != BLOCK[1]] + [[8 + turn[i] for i in f] for f in BLOCK if f != BLOCK[0]]
    return lower + moved, faces


def fan():
    """Three faces around a point, with a gap between the first side and the last."""
    ring = [[12 * np.cos(a), 12 * np.sin(a), 0.0] for a in np.radians([0, 50, 100, 150, 200, 250, 300])]
    return [[0, 0, 8], *ring], [[0, 1, 2, 3], [0, 3, 4, 5], [0, 5, 6, 7]]


B = block(30, 20, 12)
SHARP_B = all_sharp(BLOCK)
WAVE = sheet(4, 3, 10, lambda i, j: 4 * np.sin(i * 1.3) * np.cos(j * 0.9))
JITTER = soup(B, BLOCK, lambda i, k: [(k - 1) * 0.003, (i % 3 - 1) * 0.002, k * 0.001])
CHAIN = soup(block(16, 16, 16), BLOCK, lambda i, k: [k * 0.5, 0, 0])
FAR = soup(block(8, 6, 5, (1e3, -1e3, 5e2)), BLOCK, lambda i, k: [0, k * 0.002, 0])
RING = torus(8, 6, 30, 10)


# A side of the box is met between the points of the refined net, where their three answers lead past it by 0.001 mm
FINE = (32, 64, 128)


def prism_values(volume, sides, faces, edges):
    return lambda p: {'volume': volume, 'area': sides, 'faces': faces, 'edges': edges}


CASES = [
    edit('weld_ridge_sharp', 'weld_points into the middle: the top of a sharp block closes to a ridge, a prism.', B,
         BLOCK, SHARP_B, how='weld_points', groups=[[4, 6], [5, 7]], at='middle',
         formula=prism_values(3600, 600 + 60 * np.hypot(10, 12) + 240, 5, 9)),
    edit('weld_ridge_first', 'weld_points into the first of each group: a slanted roof; where two edges become one the sharper stays.',
         B, BLOCK, [[0, 1, 2], [4, 5, 1], [6, 7, 2.5]], how='weld_points', groups=[[4, 6], [5, 7]], at='first'),
    edit('weld_apex', 'weld_points of four points into one: the sharper of the point sharpnesses stays.', B, BLOCK,
         [[0, 1, EVER], [1, 3, EVER], [2, 3, EVER], [0, 2, EVER]], [[4, 1], [6, 2.5]], how='weld_points', groups=[[4, 5, 6, 7]], at='middle', fn=FINE),
    edit('near_loose_faces', 'weld_near: six loose faces a few thousandths apart become one block with a sharp edge.',
         *JITTER, [[0, 1, 2]], how='weld_near', distance=0.01),
    edit('near_chain', 'weld_near at the limit: copies exactly the distance apart are welded through the one between.',
         *CHAIN, how='weld_near', distance=0.5),
    edit('near_far_away', 'weld_near of a small block a metre from the origin.', *FAR, how='weld_near', distance=0.01),
    edit('unweld_lid', 'unweld_edges around the top of a sharp block: an open box and a loose lid, the copies of the '
         'sharp points stay sharp.', B, BLOCK, SHARP_B, [[i, EVER] for i in (4, 5, 6, 7)], open_=True,
         how='unweld_edges', pick=[[4, 5], [5, 7], [7, 6], [6, 4]], moved=[1], lift=[0, 0, 6],
         formula=lambda p: {'area': 2400}),
    edit('unweld_ring', 'unweld_edges along a whole ring of a torus: a bent tube with two rims.', *RING, open_=True,
         how='unweld_edges', pick=[[j, (j + 1) % 6] for j in range(6)], moved=list(range(6)), lift=[0, 4, 0]),
    edit('unweld_slit', 'unweld_edges of two edges inside a sheet: a slit whose ends stay together.', *WAVE,
         [[5, 9, 2]], open_=True, how='unweld_edges', pick=[[5, 9], [9, 13]], moved=[3], lift=[0, 0, 3]),
    edit('rims_middle', 'merge_rims into the middle: two half boxes with their points in different orders close up.',
         *two_boxes(), how='merge_rims', rims=[0, 1], at='middle'),
    edit('rims_first', 'merge_rims onto the first rim, with a sharp edge on each half.', *two_boxes(),
         [[4, 5, 2], [0, 1, EVER]], how='merge_rims', rims=[0, 1], at='first'),
    edit('edges_two_sheets', 'merge_edges of two loose faces: one sheet of two.',
         [[0, 0, 0], [10, 0, 0], [10, 10, 2], [0, 10, 0], [12, 0, 1], [22, 0, 5], [22, 11, 0], [12, 12, 0]],
         [[0, 1, 2, 3], [4, 5, 6, 7]], [[1, 2, 1]], open_=True, how='merge_edges', pick=[[1, 2], [4, 7]], at='middle'),
    edit('edges_zipped', 'merge_edges of two edges with a common end: three faces close to a cap.', *fan(), open_=True,
         how='merge_edges', pick=[[0, 1], [7, 0]], at='middle'),
    edit('erase_dissolved', 'erase_edges with dissolve: the divided top of a block is one face again, and the edge that '
         'comes back is as sharp as the sharper half.', *halved(), [[4, 8, 2], [5, 8, 1]], how='erase_edges',
         pick=[[8, 9]], dissolve=1),
    edit('erase_kept_points', 'erase_edges without dissolve: the top keeps six corners.', *halved(), how='erase_edges',
         pick=[[8, 9]], dissolve=0),
    edit('erase_block_edge', 'erase_edges of an edge of a block: a bent face with six corners.', B, BLOCK,
         [[6, 7, EVER]], how='erase_edges', pick=[[4, 5]], dissolve=1),
    edit('erase_middle_point', 'erase_points in the middle of four faces: one face of eight corners.', *quartered(),
         how='erase_points', which=[12], fn=FINE),
    edit('erase_corner', 'erase_points at a corner of a block: three faces become one with six corners.', B, BLOCK,
         how='erase_points', which=[7], fn=FINE),
    edit('erase_rim_point', 'erase_points at the rim of a sheet cuts the point off.', *WAVE, open_=True,
         how='erase_points', which=[8]),
    edit('delete_lid', 'delete_faces of the top of a block with a sharp rim: an open box.', B, BLOCK,
         [[4, 5, EVER], [5, 7, EVER], [6, 7, EVER], [4, 6, EVER]], open_=True, how='delete_faces', which=[1]),
    edit('delete_cavity', 'delete_faces of the whole inner skin: the cavity and its points are gone.', *hollow(),
         how='delete_faces', which=[6, 7, 8, 9, 10, 11]),
    edit('delete_window', 'delete_faces of two faces of a torus: an open skin with one rim.', *RING, open_=True,
         how='delete_faces', which=[0, 1]),
    rejected('point_twice', 'weld_points with a point in two groups.', B, BLOCK, how='weld_points',
             groups=[[4, 6], [6, 7]], at='first'),
    rejected('flat_block', 'weld_points of the top onto the floor: two faces would lie on each other.', B, BLOCK,
             how='weld_points', groups=[[0, 4], [1, 5], [2, 6], [3, 7]], at='first'),
    rejected('erase_rim_edge', 'erase_edges of an edge of a rim.', *WAVE, how='erase_edges', pick=[[0, 1]], dissolve=0),
    rejected('rims_unequal', 'merge_rims of rims with four and with eight points.', WAVE[0][:8] + B,
             [[0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6]] + [[i + 8 for i in f] for f in BLOCK[1:]], how='merge_rims',
             rims=[0, 1], at='middle'),
    rejected('cut_one_edge', 'unweld_edges of one edge alone inside: it stays whole.', *WAVE, how='unweld_edges',
             pick=[[5, 9]], moved=[0], lift=[0, 0, 0]),
    rejected('delete_all', 'delete_faces of every face.', B, BLOCK, how='delete_faces', which=[0, 1, 2, 3, 4, 5]),
    rejected('erase_ring', 'erase_edges between all faces of a strip around a torus: their union is no disc.', *RING,
             how='erase_edges', pick=[[6 * i, 6 * i + 1] for i in range(8)], dissolve=0),
]
