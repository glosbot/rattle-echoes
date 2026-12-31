# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Moves of parts of a cage: by a matrix, softly, along normals, through places, and finer cages."""
import math

import numpy as np
from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain

import occt
from judge import Case
from ops.forms import BLOCK, HOUSE, ROOF, block, refused, sheet, star, torus
from ops.forms_help import EVER, NONE, Net, case, net, place, refined, shape, table


# ---- shared by the files forms_pull, forms_extend and forms_straighten

def given(points, faces, edges=NONE, corners=NONE, **args):
    return dict(points=table(points), faces=[list(f) for f in faces], edges=edges, corners=corners, **args)


def parts(p):
    """The cage of the parameters as lists that may be changed."""
    return ([np.array(x, dtype=float) for x in p.points], [list(f) for f in p.faces],
            [list(e) for e in p.edges if len(e) == 3], [list(c) for c in p.corners if len(c) == 2])


def made(points, faces, edges, corners):
    return net(points, faces, edges or NONE, corners or NONE)


def moved_net(p, change):
    """The cage of the parameters after `change(points)` has put points elsewhere."""
    points, faces, edges, corners = parts(p)
    change(points)
    return made(points, faces, edges, corners)


def around(faces):
    """The neighbours of each point, and those along the rim."""
    count = {}
    for f in faces:
        for a, b in zip(f, f[1:] + f[:1]):
            count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    near, rim = {}, {}
    for pair, n in count.items():
        for a, b in (tuple(pair), tuple(pair)[::-1]):
            near.setdefault(a, []).append(b)
            if n == 1:
                rim.setdefault(a, []).append(b)
    return near, rim


def rejected(name, why, points, faces, edges=NONE, corners=NONE, **args):
    return Case(name, why, given(points, faces, edges, corners, **args), occt=refused, refused=True)


def joined(name, why, given_, make, **more):
    """A case of an open cage with flat parts. Flat neighbours count as one face, and only then are the pieces of their
    border that run smoothly into each other one curve: `shape` joins them before."""
    def answer(p):
        work = ShapeUpgrade_UnifySameDomain(occt.merged(shape(make(p))), True, False, True)
        work.SetAngularTolerance(1e-3)
        work.SetLinearTolerance(1e-6)
        work.Build()
        return work.Shape()
    return Case(name, why, given_, occt=answer, no_scad='OpenSCAD has no open skins', **more)


# ---- the moves

def matrix(x=(1, 0, 0), y=(0, 1, 0), z=(0, 0, 1), origin=(0, 0, 0)):
    """Where the three directions and the origin go."""
    return [[float(v) for v in row] for row in (x, y, z, origin)]


def through_matrix(m, q):
    m = np.array(m)
    return m[3] + sum(q[i] * m[i] for i in range(3))


def mirrors(m):
    return np.linalg.det(np.array(m[:3])) < 0


def pieces(faces, count):
    """The pieces of a cage: points that hang together through faces."""
    label = list(range(count))
    for _ in range(count):
        for f in faces:
            low = min(label[i] for i in f)
            for i in f:
                label[i] = low
    return label


def move(p):
    points, faces, edges, corners = parts(p)
    if p.how == 'points':
        chosen = set(p.chosen)
    elif p.how == 'faces':
        chosen = {i for f in p.chosen for i in faces[f]}
    else:
        chosen = {i for e in p.chosen for i in e}
    for i in chosen:
        points[i] = through_matrix(p.matrix, points[i])
    if mirrors(p.matrix):
        label = pieces(faces, len(points))
        for k, f in enumerate(faces):
            if all(i in chosen for i in range(len(points)) if label[i] == label[f[0]]):
                faces[k] = f[::-1]
    return made(points, faces, edges, corners)


WEIGHT = {'linear': lambda t: 1 - t, 'smooth': lambda t: 2 * t ** 3 - 3 * t ** 2 + 1,
          'round': lambda t: math.sqrt(1 - t * t)}


def soft(p):
    def change(points):
        old = [x.copy() for x in points]
        far = np.array([[np.linalg.norm(a - old[c]) for c in p.chosen] for a in old]).min(axis=1)
        for i, d in enumerate(far):
            if d < p.reach:
                points[i] = old[i] + WEIGHT[p.falloff](d / p.reach) * (through_matrix(p.matrix, old[i]) - old[i])
    return moved_net(p, change)


def newell(corners):
    return sum(np.cross(a, b) for a, b in zip(corners, corners[1:] + corners[:1]))


def unit(v):
    return v / np.linalg.norm(v)


def surface_normal(whole, point):
    """The normal of the smooth surface at a smooth point: the faces around it are refined again and again, with the
    point kept at 0 and its neighbours kept at the same size, until they lie flat in the tangent plane."""
    name, part = point, whole
    for _ in range(40):
        keep = [part.faces[f] for f in part.at[name]]
        part = Net({q: part.points[q] for f in keep for q in f}, keep, part.edges, part.corners,
                   {e for e in part.rim if any(e <= set(f) for f in keep)})
        part = refined(part, [name])
        name = ('p', name)
        keep = [part.faces[f] for f in part.at[name]]
        centre = part.points[name]
        size = max(np.linalg.norm(part.points[q] - centre) for f in keep for q in f)
        points = {q: (part.points[q] - centre) / size for f in keep for q in f}
        part = Net(points, keep, part.edges, part.corners, {e for e in part.rim if any(e <= set(f) for f in keep)})
    total = 0
    for f in part.faces:
        k = f.index(name)
        a, far, b = (part.points[f[(k + i) % 4]] for i in (1, 2, 3))
        total = total + np.cross(a, far) + np.cross(far, b)
    return unit(total)


def normals(p):
    points, faces, edges, corners = parts(p)
    whole = made(points, faces, edges, corners)
    finite = [e[2] for e in edges + corners if e[-1] < EVER]
    steps = max([math.ceil(s) for s in finite] + [0 if all(len(f) == 4 for f in faces) else 1])
    fine, names = whole, {i: i for i in range(len(points))}
    for _ in range(steps):
        fine = refined(fine)
        names = {i: ('p', n) for i, n in names.items()}
    result = [x.copy() for x in points]
    for i in p.chosen:
        here = names[i]
        sharp = [q for q in fine.ends[here] if fine.sharpness(frozenset((here, q))) > 0]
        inner = [q for q in sharp if frozenset((here, q)) not in fine.rim]
        kept = fine.corners.get(here, 0) > 0 or len(sharp) > 2 or len(inner) > 1 or (inner and len(sharp) == 2)
        # Where only one face lies between two edges of the rim, the surface has no normal
        if kept or (len(sharp) == 2 and len(fine.at[here]) == 1):
            total = 0
            for f in faces:
                if i in f:
                    k = f.index(i)
                    a, b = unit(points[f[k - 1]] - points[i]), unit(points[f[(k + 1) % len(f)]] - points[i])
                    total = total + math.acos(np.clip(a @ b, -1, 1)) * unit(newell([points[j] for j in f]))
            n = unit(total)
        else:
            n = surface_normal(fine, here)
        result[i] = points[i] + p.distance * n
    return made(result, faces, edges, corners)


def solved(p, targets):
    """The cage in which the points that `targets` names are put so that the surface goes through the places. The places
    on the surface are sums of the points of the cage: with the parts of each point as coordinates, `place` tells them."""
    points, faces, edges, corners = parts(p)
    count = len(points)
    whole = made(points, faces, edges, corners)
    unit_net = Net(dict(enumerate(np.eye(count))), whole.faces, whole.edges, whole.corners)
    chosen = sorted(targets)
    share = np.array([place(unit_net, i) for i in chosen])
    at = np.array(points)
    free = [i for i in range(count) if i not in targets]
    right = np.array([targets[i] for i in chosen]) - share[:, free] @ at[free]
    at[chosen] = np.linalg.solve(share[:, chosen], right)
    return made(list(at), faces, edges, corners)


def pulled(p):
    return solved(p, {int(i): np.array(to) for i, to in zip(p.chosen, p.places)})


def goes_through(p):
    return solved(p, {i: np.array(x, dtype=float) for i, x in enumerate(p.points)})


def finer(p):
    """The net after the steps of refinement, as numbered lists."""
    whole = made(*parts(p))
    for _ in range(p.steps):
        whole = refined(whole)
    number = {q: i for i, q in enumerate(whole.points)}
    edges = [[*(number[q] for q in pair), min(s, EVER)] for pair, s in whole.edges.items()]
    corners = [[number[q], min(s, EVER)] for q, s in whole.corners.items()]
    return made(list(whole.points.values()), [[number[q] for q in f] for f in whole.faces], edges, corners)


# ---- the cases

CUBE = block(20, 20, 20)
BOX = block(30, 20, 12)
ALL_SHARP = [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]
SHEET = sheet(4, 3, 10, lambda i, j: 4 * math.sin(i * 1.3) * math.cos(j * 0.9))
RING = torus(8, 4, 30, 10)
SPIN = matrix((math.cos(0.5), math.sin(0.5), 0), (-math.sin(0.5), math.cos(0.5), 0), origin=(3, 0, 6))
TWO = (block(10, 10, 10) + block(8, 8, 8, (20, 0, 0)), BLOCK + [[i + 8 for i in f] for f in BLOCK])
RIDGE = [[8, 9, EVER], [0, 1, EVER], [1, 2, EVER], [2, 3, EVER], [0, 3, EVER]]
TOP = [[4, 5], [5, 7], [6, 7], [4, 6]]


def frustum(a, b, h, s):
    """A block whose top is scaled by `s` about its middle."""
    volume = h / 6 * (a * b + s * a * s * b + 4 * ((1 + s) / 2) ** 2 * a * b)
    slant = lambda out: math.hypot(h, out * (1 - s) / 2)
    area = a * b * (1 + s * s) + (a + s * a) * slant(b) + (b + s * b) * slant(a)
    return {'volume': volume, 'area': area, 'faces': 6, 'edges': 12}


def alternating(points, by):
    """A block with its corners moved apart by turns: what no smooth surface of the cage can follow."""
    return [[x + by * (-1) ** bin(i).count('1') for x in q] for i, q in enumerate(points)]


CASES = [
    case('points', 'move_points: two corners of the top slide aside and up, the others stay.',
         given(BOX, BLOCK, how='points', chosen=[5, 7], matrix=matrix(origin=(9, 0, 6))), move,
         fn=(32, 64, 128)),
    case('faces', 'move_faces: the top with its sharp rim is made smaller about its middle and lifted.',
         given(BOX, BLOCK, [[*e, EVER] for e in TOP], how='faces', chosen=[1],
               matrix=matrix((0.5, 0, 0), (0, 0.5, 0), origin=(7.5, 5, 6))), move),
    case('faces_sharp', 'move_faces: all edges sharp, the top scaled to half: a frustum with a formula.',
         given(BOX, BLOCK, ALL_SHARP, how='faces', chosen=[1],
               matrix=matrix((0.5, 0, 0), (0, 0.5, 0), origin=(7.5, 5, 0))), move,
         formula=lambda p: frustum(30, 20, 12, 0.5)),
    case('mirrored', 'move_faces: all faces of a house mirrored, so that they have to be turned to look outwards.',
         given(HOUSE, ROOF, RIDGE, how='faces', chosen=list(range(7)), matrix=matrix((-1, 0, 0), origin=(50, 0, 0))), move),
    case('mirrored_piece', 'move_points: one of two bodies mirrored, only its faces are turned.',
         given(*TWO, how='points', chosen=list(range(8, 16)), matrix=matrix((-1, 0, 0), origin=(48, 0, 0))), move),
    case('edges', 'move_edges: an edge named in both directions and its neighbour move once, among soft edges.',
         given(BOX, BLOCK, [[4, 5, 1], [5, 7, 2.5]], how='edges', chosen=[[5, 7], [7, 5], [7, 6]],
               matrix=matrix(origin=(2, 3, 7))), move),
    case('soft_linear', 'pull_soft with Linear: one point of a ring pulled outwards, its neighbours go along.',
         given(*RING, chosen=[0], matrix=matrix(origin=(15, 0, 4)), reach=28.0, falloff='linear'), soft,
         fn=(16, 32, 64)),
    case('soft_smooth', 'pull_soft with Smooth: two points of a ring, each neighbour follows the nearer one.',
         given(*RING, chosen=[0, 9], matrix=matrix(origin=(0, 0, 9)), reach=30.0, falloff='smooth'), soft),
    case('soft_round', 'pull_soft with Round: a turning and lifting pull on an open sheet.',
         given(*SHEET, chosen=[9], matrix=SPIN, reach=22.0, falloff='round'), soft, open_=True),
    case('soft_touching', 'pull_soft: the reach is exactly the length of an edge, so points at it stay.',
         given(CUBE, BLOCK, chosen=[7], matrix=matrix(origin=(8, 8, 8)), reach=20.0, falloff='linear'), soft),
    case('soft_far', 'pull_soft far from the origin, with a point sharp.',
         given(block(8, 6, 5, (1e5, -1e5, 5e4)), BLOCK, NONE, [[0, EVER]], chosen=[7],
               matrix=matrix(origin=(3, 2, 4)), reach=12.0, falloff='smooth'), soft,
         no_scad='OpenSCAD hands its bodies on in single numbers, which are 0.008 mm apart there'),
    case('normals_sharp', 'along_normals: all edges sharp, each corner goes along its diagonal: a larger block.',
         given(BOX, BLOCK, ALL_SHARP, chosen=list(range(8)), distance=3.0), normals,
         formula=lambda p: (lambda s: {'volume': s[0] * s[1] * s[2],
                                       'area': 2 * (s[0] * s[1] + s[1] * s[2] + s[2] * s[0])})(
             [c + 6 / math.sqrt(3) for c in (30, 20, 12)])),
    case('normals_smooth', 'along_normals: a smooth block grows along the normals of its surface, not of its faces.',
         given(BOX, BLOCK, chosen=list(range(8)), distance=3.0), normals),
    case('normals_dart', 'along_normals: a single sharp edge, its ends have one normal each, and a finite one.',
         given(BOX, BLOCK, [[4, 5, EVER], [1, 3, 1.5]], chosen=[4, 5, 1, 3, 6], distance=4.0), normals,
         fn=(32, 64, 128)),
    case('normals_star', 'along_normals inwards: the middle of a star with five faces and the points around it.',
         given(*star(5), chosen=[0, 1, 2, 3, 4, 5, 6, 7], distance=-2.0), normals,
         fn=(16, 32, 64)),
    case('normals_house', 'along_normals: points on a sharp ridge and sharp floor take the mean of their faces.',
         given(HOUSE, ROOF, RIDGE, chosen=[4, 7, 8, 9, 0], distance=-1.5), normals),
    case('normals_open', 'along_normals on an open sheet: inner points, points of the rim and a corner of it.',
         given(*SHEET, chosen=[0, 1, 2, 4, 5, 6, 9, 18], distance=3.0), normals, open_=True),
    case('pull_point', 'pull_surface: the surface point of one corner of a smooth block is pulled to a place.',
         given(block(12, 8, 5), BLOCK, chosen=[7], places=[[13.0, 9.0, 6.5]]), pulled),
    case('pull_house', 'pull_surface: two points beside a sharp ridge, with soft and sharp edges.',
         given(HOUSE, ROOF, [[8, 9, EVER], [6, 7, 2]], chosen=[8, 6], places=[[2.0, 7.0, 19.0], [20.0, 15.0, 9.0]]),
         pulled),
    case('pull_open', 'pull_surface on an open sheet: a point inside, one of the rim and a corner.',
         given(*SHEET, chosen=[9, 2, 0], places=[[21.0, 11.0, 8.0], [1.0, 20.0, 3.0], [0.0, 0.0, -2.0]]), pulled,
         open_=True),
    case('pull_sharp', 'pull_surface: all sharp, the surface is the cage, the top goes up by 4.',
         given(BOX, BLOCK, ALL_SHARP, chosen=[4, 5, 6, 7],
               places=[[0.0, 0.0, 16.0], [30.0, 0.0, 16.0], [0.0, 20.0, 16.0], [30.0, 20.0, 16.0]]), pulled,
         formula=lambda p: {'volume': 9600, 'area': 2800, 'faces': 6, 'edges': 12}),
    case('through_block', 'Cage::through: a cage whose surface goes through the eight corners of a block.',
         given(BOX, BLOCK, how='through'), goes_through),
    case('through_house', 'Cage::through with faces of five corners and a sharp ridge.',
         given(HOUSE, ROOF, RIDGE, how='through'), goes_through,
         fn=(32, 64, 128)),
    case('through_sheet', 'Cage::through on an open sheet: rim and corners are met too.',
         given(*SHEET, how='through'), goes_through, open_=True),
    case('refined_block', 'Cage::refined: one step of a block with sharpness 1, 2.5 and 0.4, the same surface.',
         given(BOX, BLOCK, [[4, 5, 1], [5, 7, 2.5], [4, 6, 0.4]], [[0, 2.0]], steps=1), finer),
    case('refined_house', 'Cage::refined: five corners become faces with four.', given(HOUSE, ROOF, RIDGE, steps=1),
         finer),
    case('refined_open', 'Cage::refined on an open cage of two faces, two steps.',
         given(*sheet(2, 1, 15, lambda i, j: 3 * i * j), steps=2), finer, open_=True),
    rejected('no_points', 'move_points with no point chosen.', CUBE, BLOCK, how='points', chosen=[], matrix=matrix()),
    rejected('face_not_there', 'move_faces with a face that is not in the cage.', CUBE, BLOCK, how='faces', chosen=[6],
             matrix=matrix()),
    rejected('edge_not_there', 'move_edges with a diagonal that is no edge.', CUBE, BLOCK, how='edges', chosen=[[0, 3]],
             matrix=matrix()),
    rejected('matrix_not_finite', 'move_points with a matrix that is not a number.', CUBE, BLOCK, how='points',
             chosen=[1], matrix=matrix(origin=(math.inf, 0, 0))),
    rejected('reach_zero', 'pull_soft with a reach of 0.', CUBE, BLOCK, chosen=[1], matrix=matrix(), reach=0.0,
             falloff='linear'),
    rejected('distance_zero', 'along_normals by 0.', CUBE, BLOCK, chosen=[1], distance=0.0),
    rejected('two_places', 'pull_surface with two places for one point.', CUBE, BLOCK, chosen=[1, 1],
             places=[[1.0, 1.0, 1.0], [2.0, 2.0, 2.0]]),
    rejected('through_by_turns', 'Cage::through: corners moved apart by turns, which no smooth block follows.',
             alternating(CUBE, 3), BLOCK, how='through'),
]
