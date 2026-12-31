# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Holes of a cage closed, and two ends joined by a tube of faces: the smooth surface of the new net."""
import numpy as np

from judge import Case
from ops.forms import BLOCK, block, prism, sheet, torus
from ops.forms_help import EVER, NONE, case, shape
from ops.forms_help.edit import Mesh, best_shift, given, key, mesh, refuse


def filled(m, rim, fill):
    rims = m.rims()
    ring = rims[int(rim)][::-1]                         # a new face walks against the faces beside it
    n = len(ring)
    faces, points = [list(f) for f in m.faces], list(m.points)
    if fill == 'face':
        if any(set(f) == set(ring) for f in faces):
            refuse('the new face would lie on the one face with this rim')
        faces.append(ring)
    elif fill == 'fan':
        points.append(np.mean([m.points[i] for i in ring], axis=0))
        faces += [[a, b, len(points) - 1] for a, b in zip(ring, ring[1:] + ring[:1])]
    else:
        if n % 2 or n < 4:
            refuse('strips need an even number of points')
        have = m.edge_faces()
        ways = {}
        for start in range(n):
            left = [ring[(start + i) % n] for i in range(n // 2)]
            right = [ring[(start - 1 - i) % n] for i in range(n // 2)]
            rungs = list(zip(left, right))[1:-1]
            if any(key(a, b) in have for a, b in rungs):
                continue
            strips = [[left[i], left[i + 1], right[i + 1], right[i]] for i in range(n // 2 - 1)]
            length = sum(float(np.linalg.norm(m.points[a] - m.points[b]) ** 2) for a, b in rungs)
            ways[frozenset(frozenset(f) for f in strips)] = (length, start, strips)
        best = sorted(ways.values())
        if not best:
            refuse('every way uses an edge of the cage')
        if len(best) > 1 and best[1][0] - best[0][0] < 1e-9:
            refuse('the case is no good: two ways are equally short')
        faces += best[0][2]
    return Mesh(points, faces, m.edges, m.corners)


def border(m, kind, which):
    """An end of a bridge in the order in which the faces of the tube walk it."""
    if kind == 'rim':
        return m.rims()[int(which[0])][::-1]
    chosen = [int(f) for f in which]
    walked = {s for f in chosen for s in m.sides(f)}
    next_ = {}
    for a, b in walked:
        if (b, a) not in walked:
            if a in next_:
                refuse('the border passes a point twice')
            next_[a] = b
    chain = [min(next_)]
    while next_[chain[-1]] != chain[0]:
        chain.append(next_[chain[-1]])
    if len(chain) != len(next_):
        refuse('the border is not one chain')
    return chain


def bridged(m, a, a_at, b, b_at, rows, twist):
    if rows < 1:
        refuse('a bridge has rows')
    gone_a = {int(f) for f in a_at} if a == 'faces' else set()
    gone_b = {int(f) for f in b_at} if b == 'faces' else set()
    if gone_a & gone_b:
        refuse('the ends share a face')
    first, second = border(m, a, a_at), border(m, b, b_at)
    n = len(first)
    if len(second) != n:
        refuse('the ends have different numbers of points')
    if set(first) & set(second):
        refuse('the ends share a point')
    turn = best_shift(m, first, second) + twist         # a twist moves each partner on along the second end
    far = [second[(turn - i) % n] for i in range(n)]
    points = list(m.points)
    faces = [list(f) for k, f in enumerate(m.faces) if k not in gone_a | gone_b]
    levels = [first]
    for r in range(1, rows):
        levels.append(list(range(len(points), len(points) + n)))
        points += [m.points[p] + (m.points[q] - m.points[p]) * (r / rows) for p, q in zip(first, far)]
    levels.append(far)
    for low, high in zip(levels, levels[1:]):
        faces += [[low[i], low[(i + 1) % n], high[(i + 1) % n], high[i]] for i in range(n)]
    return Mesh(points, faces, m.edges, m.corners)


def edited(p):
    m = mesh(p)
    if p.how == 'fill_hole':
        return filled(m, p.rim, p.fill).net()
    return bridged(m, p.a, p.a_at, p.b, p.b_at, p.rows, p.twist).net()


def fill(name, why, points, faces, how, edges=NONE, corners=NONE, rim=0, open_=False, fn=None):
    return case(name, why, given(points, faces, edges, corners, how='fill_hole', fill=how, rim=rim), edited, fn=fn,
                open_=open_)


def bridge(name, why, points, faces, a, a_at, b, b_at, rows=1, twist=0, edges=NONE, fn=None):
    extra = dict(how='bridge', a=a, a_at=a_at, b=b, b_at=b_at, rows=rows, twist=twist)
    return case(name, why, given(points, faces, edges, **extra), edited, fn=fn)


def rejected(name, why, points, faces, **more):
    return Case(name, why, given(points, faces, **more), occt=lambda p: shape(edited(p)), refused=True)


def together(*nets):
    points, faces = [], []
    for p, f in nets:
        faces += [[i + len(points) for i in face] for face in f]
        points += [list(x) for x in p]
    return points, faces


def lidless(outline, height, lean=0.0):
    """A prism over an outline without its top; `lean` lifts the top points unevenly."""
    n = len(outline)
    points = [[x, y, 0] for x, y in outline] + [[x, y, height + lean * i] for i, (x, y) in enumerate(outline)]
    faces = [list(range(n - 1, -1, -1))] + [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]
    return points, faces


def cells(filled_, step, height):
    """A plate of square cells: each with a top and a floor, and walls where no cell is beside it."""
    points, number = [], {}

    def at(x, y, z):
        if (x, y, z) not in number:
            number[x, y, z] = len(points)
            points.append([step * x, step * y, height * z])
        return number[x, y, z]
    faces, named = [], {}
    for x, y in filled_:
        square = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)]
        faces.append([at(*c, 1) for c in square])
        faces.append([at(*c, 0) for c in square[::-1]])
        for side, (dx, dy) in enumerate([(0, -1), (1, 0), (0, 1), (-1, 0)]):
            if (x + dx, y + dy) not in filled_:
                a, b = square[side], square[(side + 1) % 4]
                named[x, y, side] = len(faces)
                faces.append([at(*a, 0), at(*b, 0), at(*b, 1), at(*a, 1)])
    return points, faces, named


B = block(30, 20, 12)
BOX = B, [f for f in BLOCK if f != BLOCK[1]]
LONG = [(0, 0), (11, -2), (23, 0), (31, 5), (29, 13), (17, 16), (7, 15), (-2, 7)]
SIX = [(0, 0), (16, -2), (27, 3), (25, 12), (11, 15), (-1, 9)]
HEXAGON = prism(6, 12, 9)
TUBE = HEXAGON[0], [f for i, f in enumerate(HEXAGON[1]) if i != 1]
WAVE = sheet(3, 3, 10, lambda i, j: 3 * np.sin(i * 1.7) * np.cos(j))
RING = torus(8, 6, 30, 10)
WINDOW = RING[0], [f for i, f in enumerate(RING[1]) if i not in (0, 1)]
LOW = block(20, 16, 8), [f for f in BLOCK if f != BLOCK[1]]
HIGH = block(14, 18, 8, (5, 2, 20)), [f for f in BLOCK if f != BLOCK[0]]
RIMS = together(LOW, HIGH)
# A second block turned by 12 degrees above the first, so that one turn of the tube is the shortest
TURNED = [[10 + (x - 10) * np.cos(0.21) - (y - 10) * np.sin(0.21),
           10 + (x - 10) * np.sin(0.21) + (y - 10) * np.cos(0.21), z] for x, y, z in block(20, 20, 10, (0, 0, 28))]
BLOCKS = together((block(20, 20, 10), BLOCK), (TURNED, BLOCK))
APART = together((block(20, 16, 10), BLOCK), (block(12, 14, 9, (6, 3, 24)), BLOCK))
CLOSE = together((block(20, 16, 10), BLOCK), (block(18, 14, 9, (1, 1, 10.01)), BLOCK))
FAR = together((block(9, 8, 5, (1e3, -1e3, 5e2)), BLOCK), (block(7, 7, 5, (1e3 + 2, -1e3 + 1, 5e2 + 11)), BLOCK))


def halves(z, edge):
    """A block whose face at the height `edge` (0 the floor, 1 the top) is divided into two."""
    points = block(20, 16, 8, (0, 0, z)) + [[10, 0, z + 8 * edge], [10, 16, z + 8 * edge]]
    if edge:
        faces = [BLOCK[0], [4, 8, 9, 6], [8, 5, 7, 9], [0, 1, 5, 8, 4], [2, 6, 9, 7, 3], BLOCK[4], BLOCK[5]]
    else:
        faces = [[0, 2, 9, 8], [8, 9, 3, 1], BLOCK[1], [0, 8, 1, 5, 4], [2, 6, 7, 3, 9], BLOCK[4], BLOCK[5]]
    return points, faces


HALVES = together(halves(0, 1), halves(22, 0))
U = cells([(0, 0), (1, 0), (2, 0), (0, 1), (0, 2), (2, 1), (2, 2)], 10, 8)
ARMS = [U[2][0, 2, 1]], [U[2][2, 2, 3]]                 # the walls of the two arms that face each other
MIXED = together(LOW, (block(18, 14, 8, (1, 1, 19)), BLOCK))

# A side of the box is met between the points of the refined net, where their three answers can lead past it by some
# thousandths: finer refinements
FINER, FINE = (16, 32, 64), (32, 64, 128)

CASES = [
    fill('face_smooth', 'fill_hole with one face over a box without a lid: the smooth block again.', *BOX, 'face'),
    fill('face_sharp', 'fill_hole with one face on a sharp rim of six points: a flat cap.', *TUBE, 'face',
         [[6 + i, 6 + (i + 1) % 6, EVER] for i in range(6)]),
    fill('fan', 'fill_hole with a fan of triangles around the middle of a leaning rim.', *lidless(SIX, 9, 0.7), 'fan',
         [[0, 1, 2]]),
    fill('strips_eight', 'fill_hole with strips over a long rim of eight points.', *lidless(LONG, 10), 'strips', fn=FINE),
    fill('strips_six', 'fill_hole with strips over a rim of six points that keeps its sharp edges.', *lidless(SIX, 9, 0.4),
         'strips', [[6 + i, 6 + (i + 1) % 6, 2] for i in range(6)], fn=FINE),
    fill('strips_four', 'fill_hole with strips on a rim of four points, the fewest: one face.', *BOX, 'strips',
         [[4, 5, EVER]]),
    fill('sheet_window', 'fill_hole of the inner rim of a sheet: the outer rim stays open.', WAVE[0],
         [f for i, f in enumerate(WAVE[1]) if i != 4], 'face', rim=1, open_=True),
    fill('torus_window', 'fill_hole with a fan in a torus without two faces.', *WINDOW, 'fan', fn=FINER),
    bridge('rims', 'bridge between the rims of two half boxes of different sizes.', *RIMS, 'rim', [0], 'rim', [1]),
    bridge('rims_rows', 'bridge between two rims in three rows of faces, with the sharpness of both borders kept.', *RIMS,
           'rim', [0], 'rim', [1], rows=3, edges=[[4, 5, EVER], [8 + 0, 8 + 1, 2]]),
    bridge('patches', 'bridge between a face of each of two blocks: one body with a neck.', *APART, 'faces', [1], 'faces',
           [6], rows=2, fn=FINER),
    bridge('twist_on', 'bridge with a twist of one point.', *BLOCKS, 'faces', [1], 'faces', [6], rows=2, twist=1, fn=FINER),
    bridge('twist_back', 'bridge with a twist of minus one point, in one row.', *BLOCKS, 'faces', [1], 'faces', [6],
           twist=-1),
    bridge('two_faces', 'bridge between two patches of two faces each, with six points around.', *HALVES, 'faces', [1, 2],
           'faces', [7, 8], rows=2),
    bridge('handle', 'bridge within one body, between the arms of a U: a handle that closes a ring.', U[0], U[1], 'faces',
           ARMS[0], 'faces', ARMS[1], rows=2),
    bridge('rim_to_face', 'bridge from the rim of a half box to a face of a block.', *MIXED, 'rim', [0], 'faces', [5]),
    bridge('nearly_touching', 'bridge over a gap of a hundredth of a millimetre.', *CLOSE, 'faces', [1], 'faces', [6]),
    bridge('far_away', 'bridge between two small blocks a metre from the origin.', *FAR, 'faces', [1], 'faces', [6]),
    rejected('lone_face', 'fill_hole with a face on the rim of one lone face.', B[:4], [[0, 1, 3, 2]], how='fill_hole',
             fill='face', rim=0),
    rejected('odd_strips', 'fill_hole with strips on a rim of five points.', *lidless(SIX[:5], 9), how='fill_hole',
             fill='strips', rim=0),
    rejected('other_counts', 'bridge between a face with four corners and a rim of six.',
             *together((B, BLOCK), TUBE), how='bridge', a='faces', a_at=[1], b='rim', b_at=[0], rows=1, twist=0),
    rejected('same_face', 'bridge from a face to itself.', B, BLOCK, how='bridge', a='faces', a_at=[1], b='faces',
             b_at=[1], rows=1, twist=0),
    rejected('shared_points', 'bridge between two faces of a block that meet.', B, BLOCK, how='bridge', a='faces',
             a_at=[1], b='faces', b_at=[2], rows=1, twist=0),
    rejected('no_rows', 'bridge with no rows of faces.', *APART, how='bridge', a='faces', a_at=[1], b='faces', b_at=[6],
             rows=0, twist=0),
]
