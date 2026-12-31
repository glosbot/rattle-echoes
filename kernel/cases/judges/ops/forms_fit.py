# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: cages from triangle meshes, cages fitted or pulled onto a shape, and surfaces that cross themselves.

Where the answer is one net it is worked out here: the quads that were cut into triangles, or the cage whose surface goes
through the nearest places of a mesh (the places of a net read as a matrix, solved at once). A fit is no one net: there
the answer is 1 when the surface lies within a bound of the exact shape, which is known by construction.
"""
import numpy as np
from OCP.BRepAlgoAPI import BRepAlgoAPI_Check

import occt
from judge import Case
from ops.forms import BLOCK, block, given, refused, star, torus
from ops.forms_help import EVER, NONE, case, net, place, shape, table
from ops.forms_symmetry import grid_box


def cut(faces):
    """Every face with four corners as two triangles, the diagonals turning about from face to face."""
    found = []
    for k, f in enumerate(faces):
        if len(f) == 3:
            found.append(list(f))
        else:
            a, b, c, d = f[k % 2:] + f[:k % 2]
            found += [[a, b, c], [a, c, d]]
    return found


def normal(points, triangle):
    a, b, c = (np.array(points[i], dtype=float) for i in triangle)
    n = np.cross(b - a, c - a)
    return n / np.linalg.norm(n)


def joined(p):
    """The net of the quads that the triangles were cut from: an edge at which two of them turn by more than the sharp
    angle is sharp for ever."""
    points, quads = p.points, [[int(i) for i in f] for f in p.quads]
    beside = {}
    for t in [[int(i) for i in f] for f in p.triangles]:
        for a, b in zip(t, t[1:] + t[:1]):
            beside.setdefault(frozenset((a, b)), []).append(t)
    edges = [[*sorted(pair), EVER] for pair, own in beside.items() if len(own) == 2
             and np.degrees(np.arccos(np.clip(normal(points, own[0]) @ normal(points, own[1]), -1, 1))) > p.sharp]
    return net(points, quads, sorted(edges) or NONE, NONE)


def mesh_of(points, quads, sharp=45.0):
    return dict(how='quads', points=table(points), quads=[list(f) for f in quads], triangles=cut(quads),
                sharp=float(sharp))


def nearest(points, triangles, q):
    """The nearest place of a mesh: inside a triangle where the foot lies in it, else on one of its sides."""
    corners = np.array(points, dtype=float)[np.array(triangles, dtype=int)]
    a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
    n = np.cross(b - a, c - a)
    n /= np.linalg.norm(n, axis=1)[:, None]
    foot = q - n * np.sum((q - a) * n, axis=1)[:, None]
    inside = np.ones(len(a), bool)
    for u, v in ((a, b), (b, c), (c, a)):
        inside &= np.sum(np.cross(v - u, foot - u) * n, axis=1) >= 0
    found = [foot[inside]]
    for u, v in ((a, b), (b, c), (c, a)):
        t = np.clip(np.sum((q - u) * (v - u), axis=1) / np.sum((v - u) ** 2, axis=1), 0, 1)
        found.append(u + t[:, None] * (v - u))
    found = np.vstack(found)
    return found[np.argmin(np.linalg.norm(found - q, axis=1))]


def matrix_of(start):
    unit = net(start.points_list, start.faces_list, start.edges_list, start.corners_list)
    unit.points = dict(enumerate(np.eye(len(start.points_list))))
    return np.array([place(unit, i) for i in range(len(start.points_list))])


def pulled(p):
    """The cage whose surface goes, at each of its points, through the nearest place of the mesh to where it was."""
    class S:
        points_list, faces_list = p.points, [[int(i) for i in f] for f in p.faces]
        edges_list, corners_list = p.edges, p.corners
    matrix = matrix_of(S)
    old = matrix @ np.array(p.points, dtype=float)
    to = np.array([nearest(p.mesh_points, p.mesh_triangles, q) for q in old])
    return net(np.linalg.solve(matrix, to), S.faces_list, p.edges, p.corners)


def askew(mesh, by):
    """A mesh turned a little and moved, so that no place of a cage has two nearest places of it."""
    a, b = 0.11, 0.07
    turn = np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]])
    lean = np.array([[1, 0, 0], [0, np.cos(b), -np.sin(b)], [0, np.sin(b), np.cos(b)]])
    centre = np.mean(np.array(mesh[0]), axis=0)
    return [turn @ lean @ (np.array(q) - centre) + centre + np.array(by) for q in mesh[0]], mesh[1]


def pull(points, faces, mesh, edges=NONE, corners=NONE):
    return dict(given(points, faces, edges, corners), how='pulled', mesh_points=table(mesh[0]),
                mesh_triangles=[list(t) for t in mesh[1]])


def ball(radius, n=8, at=(0, 0, 0), axes=(1, 1, 1)):
    """A cube of n by n squares on each side, put onto the sphere and stretched: points and triangles."""
    steps = [float(np.tan(t * np.pi / 4)) for t in np.linspace(-1, 1, n + 1)]
    points, faces = grid_box(steps, steps, steps)
    points = [np.array(at) + radius * np.array(axes) * np.array(q) / np.linalg.norm(q) for q in points]
    return points, cut(faces)


def round_ring(n, m, major, minor):
    points, faces = torus(n, m, major, minor)
    return points, cut(faces)


def cube(size, at=(0, 0, 0), n=2):
    """The skin of a cube around `at` with n by n faces on each side."""
    steps = [size * (i / n - 0.5) for i in range(n + 1)]
    points, faces = grid_box(steps, steps, steps)
    return [[at[k] + q[k] for k in range(3)] for q in points], faces


def limit_cloud(points, faces, steps, edges=NONE, corners=NONE):
    """Places on the surface of a net: those of its points after some steps of refinement."""
    from ops.forms_help import refined
    now = net(points, faces, edges, corners)
    for _ in range(steps):
        now = refined(now)
    return [place(now, q) for q in now.points]


def box_formula(a, b, c):
    return lambda p: {'volume': a * b * c, 'area': 2 * (a * b + b * c + c * a), 'bodies': 1}


def all_edges(faces):
    return sorted({(min(a, b), max(a, b)) for f in faces for a, b in zip(f, f[1:] + f[:1])})


def sharp_box_edges(points, faces):
    """The edges of a box with divided sides that lie on edges of the box: two coordinates at their ends."""
    ends = np.array(points)
    low, high = ends.min(axis=0), ends.max(axis=0)
    on = lambda i: {(k, v) for k in range(3) for v in (low[k], high[k]) if abs(ends[i][k] - v) < 1e-9}
    return [[a, b, EVER] for a, b in all_edges(faces) if len(on(a) & on(b)) >= 2]


def numbers(name, why, params, values):
    """A case whose answer is a number that is known by construction."""
    return Case(name, why, params, occt=lambda p: dict(values), no_scad='OpenSCAD neither fits nor checks a surface')


def fitted(name, why, points, faces, kind, sizes, bound, mesh=None, cloud=None, rounds=40, at=(0, 0, 0)):
    params = dict(given(points, faces), how='fit' if mesh else 'fit_points', shape=kind, size=[float(x) for x in sizes],
                  at=[float(x) for x in at], bound=float(bound), rounds=rounds)
    if mesh:
        params.update(mesh_points=table(mesh[0]), mesh_triangles=[list(t) for t in mesh[1]])
    else:
        params.update(cloud=table(cloud))
    return numbers(name, why, params, {'within': 1, 'covers': 1})


def crossed(name, why, points, faces, truth, edges=NONE):
    """OpenCascade looks for faces of the smooth body that meet; what it says has to be what the net was built to do."""
    def check(p):
        found = int(not BRepAlgoAPI_Check(shape(net(p.points, p.faces, p.edges, p.corners))).IsValid())
        if found != truth:
            raise occt.Refused('OpenCascade finds %d, the net was built for %d' % (found, truth))
        return {'crossing': found}
    return Case(name, why, dict(given(points, faces, edges), how='crossing'), occt=check,
                no_scad='OpenSCAD has no check of skins')


def rejected(name, why, params):
    return Case(name, why, params, occt=refused, refused=True)


def two(one, other):
    n = len(one[0])
    return one[0] + other[0], one[1] + [[i + n for i in f] for f in other[1]]


def strip(places):
    points = [[x, y, z] for x, z in places for y in (0, 10)]
    return points, [[2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1] for i in range(len(places) - 1)]


def sheet(xs, ys, height):
    points = [[x, y, height(x, y)] for x in xs for y in ys]
    m = len(ys)
    return points, [[i * m + j, (i + 1) * m + j, (i + 1) * m + j + 1, i * m + j + 1] for i in range(len(xs) - 1)
                    for j in range(m - 1)]


def turned_prism(n, rows, r, h):
    points = [[r * np.cos(2 * np.pi * i / n), r * np.sin(2 * np.pi * i / n), h * k / rows] for k in range(rows + 1)
              for i in range(n)]
    faces = [[k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i] for k in range(rows)
             for i in range(n)]
    return points, faces


BOX = grid_box([0, 15, 30], [0, 10, 20], [0, 6, 12])
TETRA = [[0, 0, 0], [30, 0, 0], [0, 30, 0], [0, 0, 30]], [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]
SHEET = sheet([0, 10, 20, 30, 40], [0, 10, 20, 30], lambda x, y: 4 * np.sin(x / 9) * np.cos(y / 11))
LONG = sheet([0, 60, 120, 180], [0, 2, 4], lambda x, y: x * x / 4000)
FOLD = [[0, 0, 0], [10, 0, 0], [10, 0, 10], [0, 10, 0], [10, 10, 0], [10, 10, 10]], [[0, 1, 4, 3], [1, 2, 5, 4]]
SHARPS = [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]


def tetra_case():
    params = dict(how='quads', points=table(TETRA[0]), quads=TETRA[1], triangles=TETRA[1], sharp=45.0)
    return case('tetrahedron', 'quads_of of four triangles at angles above the sharp one: no pair is joined.', params,
                joined, formula=lambda p: {'volume': 4500, 'area': 1350 + 450 * np.sqrt(3), 'faces': 4, 'edges': 6})


def mesh_case(name, why, mesh, sharp=45.0, **more):
    return case(name, why, mesh_of(*mesh, sharp), joined, **more)


RING = torus(8, 6, 30, 10)
START = cube(17.0)
SHELL = pull(*cube(24.0), ball(10.0))

CASES = [
    mesh_case('box_quads', 'quads_of of a box whose sides are cut into triangles: the squares and twelve sharp edges.',
              BOX, formula=box_formula(30, 20, 12)),
    mesh_case('ring_quads', 'quads_of of a ring of triangles: no edge turns by 45 degrees, so none is sharp.',
              (RING[0], RING[1])),
    mesh_case('wavy_quads', 'quads_of of an open wavy sheet.', SHEET, open_=True),
    mesh_case('long_quads', 'quads_of joins long thin triangles across the diagonal that was cut.', LONG, open_=True),
    mesh_case('fold_quads', 'quads_of keeps a fold of 90 degrees as a sharp edge.', FOLD, open_=True),
    mesh_case('tube_smooth', 'quads_of of an open tube of 12 sides with 30 degrees between them: smooth.',
              turned_prism(12, 2, 15, 20), open_=True),
    mesh_case('tube_sharp', 'quads_of with a sharp angle of 20 degrees keeps every side of the tube sharp.',
              turned_prism(12, 2, 15, 20), 20.0, open_=True),
    mesh_case('far_quads', 'quads_of of a box of 0.6 mm that lies 100 mm from the origin.',
              grid_box([100, 100.3, 100.6], [-100, -99.8, -99.6], [50, 50.2, 50.4]),
              formula=box_formula(0.6, 0.4, 0.4)),
    tetra_case(),
    case('pulled_ball', 'pulled_onto a ball of triangles: the surface goes through the nearest places at every point.',
         SHELL, pulled),
    case('pulled_inside', 'pulled_onto a ball from a cage inside of it.', pull(*cube(8.0, n=3), askew(ball(10.0, 6), (0.53, -0.31, 0.17))), pulled),
    case('pulled_ellipsoid', 'pulled_onto an ellipsoid of triangles that does not sit at the origin.',
         pull(*cube(26.0, (5, -3, 2)), askew(ball(1.0, 10, (5, -3, 2), (16, 11, 8)), (0.53, -0.31, 0.17))), pulled, fn=(16, 32, 64)),
    case('pulled_ring', 'pulled_onto a ring of triangles from a ring with another tube.',
         pull(*torus(8, 6, 15.5, 6.5), askew(round_ring(32, 16, 15, 5), (0.41, -0.29, 0.36))), pulled, fn=(16, 32, 64)),
    case('pulled_box', 'pulled_onto a box from outside with all edges sharp: the box, exactly.',
         pull(block(14, 14, 14, (-7, -7, -7)), BLOCK,
              (block(10, 10, 10, (-5, -5, -5)), cut(BLOCK)), SHARPS), pulled, formula=box_formula(10, 10, 10)),
    case('pulled_sheet', 'pulled_onto moves an open sheet onto a slanted and twisted one.',
         pull(*sheet([2, 8, 14, 20], [3, 9, 15], lambda x, y: 0.2 * x + 4),
              (sheet([-20, -5, 10, 25, 40], [-20, -5, 10, 25, 40], lambda x, y: 0.2 * x + 4 + x * y / 300)[0],
               cut(sheet([-20, -5, 10, 25, 40], [-20, -5, 10, 25, 40], lambda x, y: 0.0)[1]))), pulled,
         open_=True),
    case('fitted_box', 'fit of a box with all edges sharp onto a box of triangles from a larger start: the box itself.',
         dict(given(block(13, 9, 16, (-6, -5, -8)), BLOCK, SHARPS), how='fit_body',
              mesh_points=table(block(10, 8, 12, (-5, -4, -6))), mesh_triangles=cut(BLOCK)),
         lambda p: net(p.mesh_points, BLOCK, p.edges), formula=box_formula(10, 8, 12)),
    fitted('fit_ball', 'fit of 24 faces onto a ball of radius 10: the surface stays within 0.05 mm of it.',
           *cube(17.0), 'ball', [10], 0.05, mesh=ball(10.0, 16)),
    fitted('fit_ellipsoid', 'fit of 96 faces onto an ellipsoid of 14, 10 and 8 mm: within 0.1 mm.',
           *cube(17.0, n=4), 'ellipsoid', [14, 10, 8], 0.1, mesh=ball(1.0, 16, axes=(14, 10, 8))),
    fitted('fit_ring', 'fit of a ring of 48 faces onto a ring with another size: within 0.1 mm.',
           *torus(8, 6, 28, 12), 'ring', [30, 10], 0.1, mesh=round_ring(96, 32, 30, 10), rounds=400),
    fitted('fit_far', 'fit of 24 faces onto a ball of 2 mm a metre from the origin: within 0.01 mm.',
           *cube(3.4, (1000, -1000, 500)), 'ball', [2], 0.01, mesh=ball(2.0, 16, (1000, -1000, 500)),
           at=(1000, -1000, 500)),
    fitted('cloud_ball', 'fit_points of 24 faces onto a cloud on a ball of radius 10: within 0.05 mm.',
           *cube(17.0), 'ball', [10], 0.05, cloud=ball(10.0, 16)[0]),
    fitted('cloud_ring', 'fit_points of a ring onto a cloud on a ring: within 0.1 mm.',
           *torus(8, 6, 28, 12), 'ring', [30, 10], 0.1, cloud=round_ring(64, 24, 30, 10)[0], rounds=1000),
    case('cloud_cage', 'fit_points onto places on the surface of a known cube cage: up to 1000 rounds find that surface again.',
         dict(given(block(13, 13, 13, (-6, -6.5, -7)), BLOCK), how='cloud_body', rounds=1000,
              cloud=table(limit_cloud(block(10, 10, 10, (-5, -5, -5)), BLOCK, 3))),
         lambda p: net(block(10, 10, 10, (-5, -5, -5)), BLOCK, NONE, NONE)),
    crossed('clean_cube', 'crossing finds nothing on a cube.', block(10, 10, 10), BLOCK, 0),
    crossed('clean_star', 'crossing finds nothing on a cage with special points.', *star(5), 0),
    crossed('apart', 'crossing finds nothing on two cages beside each other.',
            *two((block(10, 10, 10), BLOCK), (block(10, 10, 10, (12, 1, 2)), BLOCK)), 0),
    crossed('through', 'crossing finds two cages that go through each other.',
            *two((block(10, 10, 10), BLOCK), (block(10, 10, 10, (5, 1, 2)), BLOCK)), 1),
    crossed('inside', 'crossing finds nothing when a small cage lies wholly inside a large one.',
            *two((block(30, 30, 30), BLOCK), (block(5, 5, 5, (12, 11, 13)), BLOCK)), 0),
    crossed('thick_ring', 'crossing finds a ring whose tube is thicker than the hole is wide.', *torus(8, 6, 10, 16), 1),
    crossed('loop', 'crossing finds an open strip that goes back through its own beginning.',
            *strip([(0, 0), (20, 0), (40, 0), (40, 20), (20, 20), (20, -20), (20, -40)]), 1),
    crossed('wave', 'crossing finds nothing on a strip that waves.', *strip([(0, 0), (10, 8), (20, -8), (30, 0)]), 0),
    rejected('mesh_two_ways', 'quads_of of two triangles that look to different sides.',
             dict(how='quads', points=table(TETRA[0]), quads=NONE, triangles=[[0, 1, 2], [0, 1, 3]], sharp=45.0)),
    rejected('mesh_bad_angle', 'quads_of with a sharp angle below 0.',
             dict(how='quads', points=table(TETRA[0]), quads=NONE, triangles=TETRA[1], sharp=-1.0)),
    rejected('cloud_of_none', 'fit_points without a point.',
             dict(given(block(10, 10, 10), BLOCK), how='fit_points', shape='none', size=[1], at=[0, 0, 0], bound=1.0,
                  rounds=40, cloud=NONE)),
    rejected('pulled_empty', 'pulled_onto a target that names a point which is not there.',
             pull(block(10, 10, 10), BLOCK, (block(10, 10, 10), [[0, 1, 99]]))),
    rejected('crossing_no_cage', 'crossing of a net that is no skin.',
             dict(given([*block(9, 9, 9), [4, 4, 4]], [*BLOCK, [0, 1, 8]]), how='crossing')),
]
