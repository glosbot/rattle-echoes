# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Growing out of a cage: faces extruded together or each for itself, and new rows at a rim."""
import math

import numpy as np

from ops.forms import BLOCK, block, prism, sheet
from ops.forms_help import EVER, NONE, case
from ops.forms_symmetry import grid_box
from ops.forms_pull import ALL_SHARP, TOP, around, given, joined, made, newell, parts, rejected, unit


def normal_way(points, faces, fan, i, distance):
    """The shortest way of point `i` that keeps the planes of the faces at the distance, weighted by their angles,
    by least squares; a direction with less than a thousandth of the largest weight is left out."""
    rows, right = [], []
    for f in fan:
        face = faces[f]
        k = face.index(i)
        a, b = unit(points[face[k - 1]] - points[i]), unit(points[face[(k + 1) % len(face)]] - points[i])
        w = math.sqrt(math.acos(np.clip(a @ b, -1, 1)))
        rows.append(w * unit(newell([points[j] for j in face])))
        right.append(w * distance)
    return np.linalg.lstsq(np.array(rows), np.array(right), rcond=math.sqrt(1e-3))[0]


def extrude(p):
    points, faces, edges, corners = parts(p)
    chosen = sorted(set(p.chosen))
    together = p.how == 'faces'
    sides = {}
    for k, f in enumerate(faces):
        for a, b in zip(f, f[1:] + f[:1]):
            sides.setdefault(frozenset((a, b)), []).append(k)
    inside = lambda e: together and len(sides[e]) == 2 and all(f in chosen for f in sides[e])
    rim_points = set(around(faces)[1])
    # Every corner of a chosen face, joined with those of the faces that move with it
    group = {(f, i): (f, i) for f in chosen for i in faces[f]}

    def top_of(x):
        while group[x] != x:
            x = group[x]
        return x
    for e, own in sides.items():
        if inside(e):
            for i in e:
                group[top_of((own[0], i))] = top_of((own[1], i))
    fans = {}
    for f, i in list(group):
        fans.setdefault(top_of((f, i)), []).append((f, i))
    new = [x.copy() for x in points]
    column = {}
    for members in fans.values():
        i = members[0][1]
        fan = [f for f, _ in members]
        step = np.array(p.way) if p.kind == 'along' else normal_way(points, faces, fan, i, p.way[0])
        if together and i not in rim_points and len(fan) == sum(i in f for f in faces):
            new[i] = points[i] + step
            continue
        own = [i]
        for k in range(1, p.steps + 1):
            own.append(len(new))
            new.append(points[i] + step * k / p.steps)
        for f in fan:
            column[f, i] = own
    top = lambda f, i: column[f, i][-1] if (f, i) in column else i
    result = [list(f) for f in faces]
    for f in chosen:
        result[f] = [top(f, i) for i in faces[f]]
    creases = []
    for a, b, s in edges:
        e = frozenset((a, b))
        if inside(e):
            creases.append([top(sides[e][0], a), top(sides[e][0], b), s])
        else:
            creases.append([a, b, s])
    for f in chosen:
        face = faces[f]
        for a, b in zip(face, face[1:] + face[:1]):
            if inside(frozenset((a, b))):
                continue
            left, right = column[f, a], column[f, b]
            result += [[left[k], right[k], right[k + 1], left[k + 1]] for k in range(p.steps)]
            for on, pair in ((p.foot, (a, b)), (p.rim, (top(f, a), top(f, b)))):
                if on:
                    creases = [c for c in creases if {c[0], c[1]} != set(pair)] + [[*pair, EVER]]
    return made(new, result, creases, corners)


def grown(p):
    points, faces, edges, corners = parts(p)
    ways = {}
    result = [list(f) for f in faces]
    creases = list(edges)

    def column(i):
        if i not in ways:
            ways[i] = [i]
            for k in range(1, p.steps + 1):
                ways[i].append(len(points))
                points.append(points[i] + np.array(p.way) * k / p.steps)
        return ways[i]
    for pair in p.chosen:
        own, = [f for f in faces if any({a, b} == set(pair) for a, b in zip(f, f[1:] + f[:1]))]
        a, b = next((a, b) for a, b in zip(own, own[1:] + own[:1]) if {a, b} == set(pair))
        left, right = column(a), column(b)
        result += [[right[k], left[k], left[k + 1], right[k + 1]] for k in range(p.steps)]
        for on, edge in ((p.foot, (a, b)), (p.rim, (left[-1], right[-1]))):
            if on:
                creases.append([*edge, EVER])
    return made(points, result, creases, corners)


def args(chosen, way, kind='along', steps=1, foot=False, rim=False, how='faces'):
    way = [float(x) for x in np.atleast_1d(way)]
    return dict(how=how, chosen=chosen, kind=kind, way=way, steps=steps, foot=int(foot), rim=int(rim))


BOX = block(30, 20, 12)
CUBE = block(20, 20, 20)
WAVE = sheet(3, 3, 10, lambda i, j: 3 * math.sin(i * 1.1) * math.cos(j * 0.8))
FLAT = sheet(3, 3, 10, lambda i, j: 0)
OPEN_BOX = (BOX, [BLOCK[0]] + BLOCK[2:])
# A block whose sides have three by three faces. A whole side pushed into a block would lie on the walls around it
TILED = grid_box([0, 9, 21, 30], [0, 8, 16, 24], [0, 8, 16])
MIDDLE = next(k for k, f in enumerate(TILED[1]) if sorted(TILED[0][i] for i in f) == [[9, 8, 16], [9, 16, 16], [21, 8, 16],
                                                                                     [21, 16, 16]])
SQUARE = ([[0, 0, 0], [20, 0, 0], [20, 15, 0], [0, 15, 0]], [[0, 1, 2, 3]])
UP = [[4, 5], [5, 7], [7, 6], [6, 4]]

CASES = [
    case('along', 'extrude_faces along a vector: a new block grows out of the top, all of it smooth.',
         given(BOX, BLOCK, **args([1], (0, 0, 10))), extrude),
    case('creased', 'extrude_faces with a sharp foot and a sharp rim.',
         given(BOX, BLOCK, **args([1], (0, 0, 10), foot=True, rim=True)), extrude),
    case('two_together', 'extrude_faces: two faces around a sharp edge move as one, slanted and in three steps.',
         given(BOX, BLOCK, [[4, 5, EVER], [5, 7, 2], [0, 4, 1]], **args([1, 2], (4, -8, 9), steps=3, foot=True)),
         extrude),
    case('normal_out', 'extrude_faces along the normal: one face of a block.',
         given(BOX, BLOCK, [[*e, EVER] for e in TOP], **args([1], 8.0, 'normal', rim=True)), extrude),
    case('normal_in', 'extrude_faces along the normal inwards: a pocket with sharp mouth and floor in the middle of the top.',
         given(*TILED, **args([MIDDLE], -8.0, 'normal', foot=True, rim=True)), extrude),
    case('normal_mitre', 'extrude_faces along normals: two faces at a right angle share a mitre.',
         given(BOX, BLOCK, **args([1, 2], 5.0, 'normal', steps=2, rim=True)), extrude),
    case('normal_prism', 'extrude_faces along normals: three walls of a prism with six sides, soft mitres.',
         given(*prism(6, 12, 15), **args([2, 3, 4], 6.0, 'normal', foot=True)), extrude),
    case('each', 'extrude_each: top and front of a block, each with its own tube and a crease between them.',
         given(BOX, BLOCK, **args([1, 2], 7.0, 'normal', foot=True, how='each')), extrude),
    case('each_along', 'extrude_each: top and back along one slanted vector that leads out of both, two steps.',
         given(BOX, BLOCK, **args([1, 3], (5, 8, 7), steps=2, rim=True, how='each')), extrude),
    case('inner_point', 'extrude_faces: four faces of an open sheet, the point between them only moves.',
         given(*WAVE, **args([0, 1, 3, 4], (0, 0, 8), rim=True)), extrude, open_=True),
    case('point_only', 'extrude_faces: two faces that meet in a point only get a tube each.',
         given(*WAVE, **args([0, 4], 6.0, 'normal', foot=True)), extrude, open_=True),
    case('at_the_rim', 'extrude_faces: a face at the corner of an open sheet lifts its rim too.',
         given(*WAVE, **args([0], (0, 0, 7), steps=2)), extrude, open_=True),
    case('tiny_on_large', 'extrude_faces by 0.01 mm on a face of two metres: a thin step.',
         given(block(2000, 1500, 900), BLOCK, **args([1], (0, 0, 0.01), foot=True, rim=True)), extrude),
    case('far_away', 'extrude_faces 100 m from the origin.',
         given(block(8, 6, 5, (1e5, -1e5, 5e4)), BLOCK, **args([1], (0, 0, 4), rim=True)), extrude,
         no_scad='OpenSCAD hands its bodies on in single numbers, which are 0.008 mm apart there'),
    joined('rim_edges', 'extrude_edges: three edges of one side of an open sheet grow a flange, two steps, sharp foot.',
         given(*WAVE, **args([[0, 4], [8, 4], [12, 8]], (-6, 0, 9), steps=2, foot=True, how='edges')), grown),
    case('collar', 'extrude_edges: the whole rim of an open box grows upwards with a sharp rim.',
         given(*OPEN_BOX, **args(UP, (0, 0, 9), rim=True, how='edges')), grown, open_=True),
    case('flange', 'extrude_edges: a wall on a square with sharp corners; its new corners stay round.',
         given(*SQUARE, NONE, [[0, EVER], [1, EVER], [2, EVER], [3, EVER]],
               **args([[1, 0]], (0, 0, 10), foot=True, how='edges')), grown, open_=True),
    rejected('no_way', 'extrude_faces by a vector of no length.', CUBE, BLOCK, **args([1], (0, 0, 0))),
    rejected('side_pushed_in', 'extrude_faces of a whole side into the block: its tube lies on the walls around it.', BOX, BLOCK,
             **args([1], -5.0, 'normal', foot=True, rim=True)),
    rejected('floor_pushed_in', 'extrude_each of floor and top along one vector: the floor goes into the block.', BOX, BLOCK,
             **args([0, 1], (5, 0, 7), steps=2, rim=True, how='each')),
    rejected('no_distance', 'extrude_faces along the normals by 0.', CUBE, BLOCK, **args([1], 0.0, 'normal')),
    rejected('no_steps', 'extrude_faces in 0 steps.', CUBE, BLOCK, **args([1], (0, 0, 5), steps=0)),
    rejected('whole_piece', 'extrude_faces of all faces of a closed body.', CUBE, BLOCK,
             **args([0, 1, 2, 3, 4, 5], 3.0, 'normal')),
    rejected('face_not_there', 'extrude_each of a face that is not there.', CUBE, BLOCK,
             **args([9], (0, 0, 5), how='each')),
    rejected('inner_edge', 'extrude_edges of an edge between two faces.', *WAVE,
             **args([[5, 6]], (0, 0, 5), how='edges')),
    rejected('not_an_edge', 'extrude_edges of a diagonal.', *WAVE, **args([[0, 5]], (0, 0, 5), how='edges')),
    rejected('no_edges', 'extrude_edges of nothing.', *WAVE, **args([], (0, 0, 5), how='edges')),
]
