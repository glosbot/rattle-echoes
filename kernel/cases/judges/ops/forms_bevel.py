# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: faces inside faces, loops of edges that slide, edges that become strips. The new net is worked out
here a second time."""
from math import cos, hypot, sin, tau

import numpy as np

from ops.forms import BLOCK, HOUSE, ROOF, TOP, WAVE, block, given, rejected, torus
from ops.forms_divide import ALL, FLAT, Work, add
from ops.forms_help import EVER, NONE


def normal(points):
    """Newell's sum: the direction of the area of a face."""
    pairs = zip(points, points[1:] + points[:1])
    total = sum(np.cross(a, b) for a, b in pairs)
    return total / np.linalg.norm(total)


def inset(p):
    w = Work(p)
    chosen = sorted({int(f) for f in p.chosen})
    owner = {s: f for f in chosen for s in w.sides(f)}
    border = {a: b for a, b in owner if (b, a) not in owner}
    before = {b: a for a, b in border.items()}
    middle = lambda f: sum(w.points[i] for i in w.faces[f]) / len(w.faces[f])
    old = [np.array(q) for q in w.points]
    inner = {}
    for p_, q in border.items():
        here = old[p_]
        if p.way == 'share':
            near = [middle(f) for f in chosen if p_ in w.faces[f]]
            inner[p_] = here + p.by * (sum(near) / len(near) - here)
        else:
            # The place in the plane of the two directions inwards that is `by` away from both sides
            inwards = []
            for a, b in ((before[p_], p_), (p_, q)):
                along = (old[b] - old[a]) / np.linalg.norm(old[b] - old[a])
                into = np.cross(normal([old[i] for i in w.faces[owner[a, b]]]), along)
                inwards.append(into / np.linalg.norm(into))
            inner[p_] = here + np.linalg.lstsq(np.array(inwards), np.array([p.by, p.by]), rcond=1e-9)[0]
    number = {a: w.add(q) for a, q in inner.items()}
    for e in list(w.edges):
        a, b = sorted(e)
        if (a, b) in owner and (b, a) in owner:
            w.edges[frozenset((number.get(a, a), number.get(b, b)))] = w.edges.pop(e)
    for f in chosen:
        w.faces[f] = [number.get(i, i) for i in w.faces[f]]
    w.faces += [[a, b, number[b], number[a]] for a, b in border.items()]
    return w.net()


def beside_chain(w, chain, closed):
    """For each point of a chain the faces around it on the left and on the right, and the ends of the edges there that are
    not of the chain."""
    n = len(chain)
    steps = [(chain[i], chain[(i + 1) % n]) for i in range(n if closed else n - 1)]
    of_chain = {frozenset(s) for s in steps}
    found = []
    for p in chain:
        around = [f for f in range(len(w.faces)) if p in w.faces[f]]
        ends = lambda f: {frozenset(s) for s in w.sides(f) if p in s}
        sides = []
        for turned in (False, True):
            group = {f for f in around for s in steps if p in s and (s[::-1] if turned else s) in w.sides(f)}
            while True:
                more = {f for f in around if f not in group for g in group if (ends(f) & ends(g)) - of_chain}
                if not more:
                    break
                group |= more
            others = {q for f in group for e in ends(f) - of_chain for q in e if q != p}
            sides.append((group, others))
        found.append(sides)
    return found


def slide(p):
    w = Work(p)
    chain = [int(i) for i in p.chain]
    old = [np.array(q) for q in w.points]
    for i, ((left, on_left), (right, on_right)) in enumerate(beside_chain(w, chain, p.closed)):
        here = chain[i]
        to = on_left if p.share > 0 else on_right
        if not p.closed and i in (0, len(chain) - 1) and len(to) > 1:
            # An end inside the cage: of the three other edges the one that shares a face with the chain's edge
            to = {q for q in to if not (q in on_left and q in on_right)}
            next_ = chain[1] if i == 0 else chain[-2]
            a, b = (here, next_) if i == 0 else (next_, here)
            face = next(f for f in range(len(w.faces)) if ((a, b) if p.share > 0 else (b, a)) in w.sides(f))
            to = {q for s in w.sides(face) if here in s for q in s if q not in (here, next_)}
        assert len(to) == 1, (here, to)
        w.points[here] = old[here] + abs(p.share) * (old[to.pop()] - old[here])
    return w.net()


def bevel(p):
    w = Work(p)
    chain = [int(i) for i in p.chain]
    n = len(chain)
    old = [np.array(q) for q in w.points]
    faces = [list(f) for f in w.faces]
    edge_faces = lambda a: sum(a in f for f in faces)
    rim = {a for f in range(len(faces)) for a, b in w.sides(f)
           if not any((b, a) in w.sides(g) for g in range(len(faces)))}
    rim |= {b for f in range(len(faces)) for a, b in w.sides(f)
            if not any((b, a) in w.sides(g) for g in range(len(faces)))}
    beside = beside_chain(w, chain, p.closed)
    sharp_before = dict(w.edges)
    pairs = []
    for i, ((left, on_left), (right, on_right)) in enumerate(beside):
        here = chain[i]
        if not p.closed and i in (0, n - 1) and here not in rim:
            assert edge_faces(here) == 4
            pairs.append((here, here))
            continue
        (a,), (b,) = on_left, on_right
        new = w.add(old[here] + p.width * (old[b] - old[here]))
        w.points[here] = old[here] + p.width * (old[a] - old[here])
        pairs.append((here, new))
        for f in right:
            w.faces[f] = [new if q == here else q for q in w.faces[f]]
        e = frozenset((here, b))
        if e in w.edges:
            w.edges[frozenset((new, b))] = w.edges.pop(e)
        if here in w.corners:
            w.corners[new] = w.corners[here]
    for i in range(n if p.closed else n - 1):
        (a, b), (c, d) = pairs[i], pairs[(i + 1) % n]
        ring = [b, d, c, a]
        w.faces.append([q for k, q in enumerate(ring) if q != ring[k - 1]])
        sharp = sharp_before.get(frozenset((chain[i], chain[(i + 1) % n])))
        if sharp is not None:
            w.edges.pop(frozenset((chain[i], chain[(i + 1) % n])), None)
            w.edges[frozenset((a, c))] = sharp
            w.edges[frozenset((b, d))] = sharp
    return w.net()


def tower(levels, n=4):
    """Rings of n points at half widths and heights, walls of four corners, lids of n."""
    points = [[r * cos((i + 0.5) * tau / n) * 2 ** 0.5, r * sin((i + 0.5) * tau / n) * 2 ** 0.5, z]
              for r, z in levels for i in range(n)]
    if n == 4:
        points = [[r * x, r * y, z] for r, z in levels for x, y in ((1, 1), (-1, 1), (-1, -1), (1, -1))]
    faces = [list(range(n - 1, -1, -1)), list(range(n * (len(levels) - 1), n * len(levels)))]
    for k in range(len(levels) - 1):
        faces += [[k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i] for i in range(n)]
    return points, faces


def all_edges(cage):
    pairs = {tuple(sorted((a, b))) for f in cage[1] for a, b in zip(f, f[1:] + f[:1])}
    return [[a, b, EVER] for a, b in sorted(pairs)]


def frustums(widths, heights):
    """Volume and area of square frustums on each other, from their half widths and heights."""
    volume, area = 0.0, 4 * widths[0] ** 2 + 4 * widths[-1] ** 2
    for a, b, h in zip(widths, widths[1:], np.diff(heights)):
        volume += h / 3 * (4 * a * a + 4 * b * b + 4 * a * b)
        area += 4 * (a + b) * hypot(h, b - a)
    return {'volume': float(volume), 'area': float(area)}


STEPS = [(10, 0), (14, 8), (8, 20)]         # a square tower, wider in the middle
TOWER = tower(STEPS)
MID = [4, 5, 6, 7]
TORUS = torus(6, 4, 30, 10)
TUBE_LOOP = [4 * i + 1 for i in range(6)]   # once round the ring, along the upper side of the tube
AROUND = [8 + j for j in range(4)]         # once round the tube
GRID = ([[10 * i, 10 * j, 0] for i in range(5) for j in range(5)],
        [[5 * i + j, 5 * i + 5 + j, 5 * i + 6 + j, 5 * i + 1 + j] for i in range(4) for j in range(4)])
HILLS = ([[10 * i, 10 * j, 5 * sin(i * 1.2) * cos(j * 0.8)] for i in range(5) for j in range(5)], GRID[1])
RIDGE = [2, 7, 12, 17, 22]                  # the middle row of GRID, from rim to rim
INNER = [7, 12, 17]                         # the same, ending inside
# A roof of two flat sheets that meet in a ridge along y
ROOFED = ([[x, y, z] for x, z in ((-12, 0), (0, 9), (12, 0)) for y in (0, 30)], [[0, 2, 3, 1], [2, 4, 5, 3]])
RIDGE_ROOF = [2, 3]


def wrong(name, why, how, cage, extra, edges=NONE):
    made = rejected(name, why, *cage, edges)
    made.given.update(how=how, **extra)
    return made


def chain(points, closed, **more):
    return dict(chain=points, closed=closed, **more)


def bevelled_roof(p):
    """The roof with its ridge cut off flat: both slopes get shorter by the same share."""
    slope, width = hypot(12, 9), p.width
    return {'area': float(30 * (2 * slope * (1 - width) + 2 * 12 * width))}


BOX = (block(30, 20, 12), BLOCK)
SHARP_TOP = [[*e, EVER] for e in TOP]

CASES = [
    add('inset_top', 'inset: the top of a box by a distance.', 'inset', inset, BOX, extra=dict(chosen=[1], way='distance', by=3.0)),
    add('inset_copy', 'inset: a smaller copy of the top of a box, sharp rim on the old border.', 'inset', inset, BOX, SHARP_TOP,
        extra=dict(chosen=[1], way='share', by=0.4)),
    add('inset_over_an_edge', 'inset: two faces of a box with the sharp edge between them, which goes inwards.', 'inset', inset,
        BOX, [[4, 5, EVER], [0, 4, 2]], extra=dict(chosen=[1, 2], way='distance', by=2.5), fn=(16, 32, 64)),
    add('inset_gable', 'inset: a face of five corners by a distance.', 'inset', inset, (HOUSE, ROOF), [[8, 9, EVER]],
        extra=dict(chosen=[3], way='distance', by=1.5)),
    add('inset_thin_ring', 'inset: almost nothing, a ring of very thin faces.', 'inset', inset, BOX,
        extra=dict(chosen=[1], way='distance', by=0.01)),
    add('inset_patch', 'inset: a patch of three faces of an open sheet with hills.', 'inset', inset, HILLS,
        extra=dict(chosen=[5, 6, 9], way='share', by=0.3), open_=True),
    add('inset_whole_sheet', 'inset: all faces of a sheet, the ring runs along the rim.', 'inset', inset, WAVE, corners=[[0, EVER]],
        extra=dict(chosen=list(range(12)), way='distance', by=2.0), open_=True),
    add('inset_band', 'inset: a band of faces round a ring body has two borders.', 'inset', inset, torus(6, 5, 20, 7),
        extra=dict(chosen=[0, 5, 10, 15, 20, 25], way='distance', by=1.0)),
    add('inset_on_sharp_box', 'inset: all edges of a box sharp, the new ones lie flat in its top.', 'inset', inset, BOX, ALL,
        extra=dict(chosen=[1], way='distance', by=4.0), formula=lambda p: FLAT),
    add('slide_loop_up', 'slide_edges: the middle ring of a tower towards the top.', 'slide', slide, TOWER,
        extra=chain(MID, 1, share=0.5)),
    add('slide_loop_down', 'slide_edges: the same ring named the other way round goes the other way for the same share.',
        'slide', slide, TOWER, [[4, 5, EVER], [5, 6, EVER], [6, 7, EVER], [4, 7, EVER]], extra=chain(MID[::-1], 1, share=0.7)),
    add('slide_sharp_tower', 'slide_edges: all edges sharp, frustums whose middle ring moved down.', 'slide', slide, TOWER,
        all_edges(TOWER), extra=chain(MID, 1, share=-0.25),
        formula=lambda p: frustums([10, 14 - 0.25 * 4, 8], [0, 6, 20])),
    add('slide_across_a_sheet', 'slide_edges: a line from rim to rim of an open sheet with hills.', 'slide', slide, HILLS,
        extra=chain(RIDGE, 0, share=0.6), open_=True),
    add('slide_inside', 'slide_edges: a short chain that ends at two points of four edges inside the sheet.', 'slide', slide,
        HILLS, extra=chain(INNER, 0, share=-0.4), open_=True),
    add('slide_almost_there', 'slide_edges: almost onto the next ring round the tube of a ring body.', 'slide', slide, TORUS,
        extra=chain(TUBE_LOOP, 1, share=0.999), fn=(16, 32, 64)),
    add('bevel_loop', 'bevel_edges: the middle ring of a tower becomes a band.', 'bevel', bevel, TOWER,
        extra=chain(MID, 1, width=0.3)),
    add('bevel_sharp_loop', 'bevel_edges: a sharp ring gives its sharpness to both sides of the band.', 'bevel', bevel, TOWER,
        [[4, 5, EVER], [5, 6, EVER], [6, 7, EVER], [4, 7, EVER]], extra=chain(MID, 1, width=0.25)),
    add('bevel_around_the_tube', 'bevel_edges: a ring round the tube of a ring body, with two sharp points.', 'bevel', bevel,
        TORUS, corners=[[8, EVER], [11, 2]], extra=chain(AROUND, 1, width=0.45), fn=(16, 32, 64)),
    add('bevel_to_the_rim', 'bevel_edges: a sharp line from rim to rim of a sheet, the band ends at both rims.', 'bevel', bevel,
        HILLS, [[a, b, 3] for a, b in zip(RIDGE, RIDGE[1:])], extra=chain(RIDGE, 0, width=0.35), open_=True),
    add('bevel_ends_inside', 'bevel_edges: a chain that ends inside keeps its end points and ends in triangles.', 'bevel', bevel,
        HILLS, extra=chain(INNER, 0, width=0.4), open_=True),
    add('bevel_from_rim_inwards', 'bevel_edges: from the rim to a point inside.', 'bevel', bevel, HILLS,
        extra=chain([22, 17, 12], 0, width=0.2), open_=True),
    add('bevel_roof', 'bevel_edges: the sharp ridge of two flat slopes is cut off flat.', 'bevel', bevel, ROOFED,
        [[a, b, EVER] for a, b in ((2, 3), (0, 1), (4, 5), (0, 2), (2, 4), (1, 3), (3, 5))],
        corners=[[i, EVER] for i in range(6)], extra=chain(RIDGE_ROOF, 0, width=0.25), open_=True,
        formula=bevelled_roof),
    wrong('inset_too_large', 'inset: farther than the face is wide.', 'inset', BOX, dict(chosen=[1], way='distance', by=16.0)),
    wrong('inset_all_round', 'inset: all faces of a closed cage have no border.', 'inset', BOX,
          dict(chosen=list(range(6)), way='distance', by=1.0)),
    wrong('inset_share_one', 'inset: a share of one would be a point.', 'inset', BOX, dict(chosen=[1], way='share', by=1.0)),
    wrong('slide_too_far', 'slide_edges: a share of one reaches the next point.', 'slide', TOWER, chain(MID, 1, share=1.0)),
    wrong('slide_at_a_corner', 'slide_edges: at a point of three edges there is no one edge across.', 'slide', BOX,
          chain([4, 5, 7, 6], 1, share=0.5)),
    wrong('bevel_rim', 'bevel_edges: an edge of a rim.', 'bevel', GRID, chain([0, 5, 10], 0, width=0.3)),
    wrong('bevel_one_edge_inside', 'bevel_edges: one edge with both ends inside.', 'bevel', GRID, chain([7, 12], 0, width=0.3)),
    wrong('bevel_no_width', 'bevel_edges: a width of nothing.', 'bevel', TOWER, chain(MID, 1, width=0.0)),
]
