# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: a cage with thickness, and a cage whose smooth surface runs at a distance from another one.

Worked out here a second time: the way of a point is the shortest least-squares answer to "each plane of its faces
moves by the distance", weighted by the angle of the face there and solved with singular values. For the offset the
places of the net are read as a matrix (the net with unit vectors for points) and the new points are solved at once;
the normals come from the neighbours of a point after many refinements.
"""
import numpy as np

from judge import Case
from ops.forms import BLOCK, TIPS, WAVE, block, given, prism, refused, sheet, star, torus
from ops.forms_help import EVER, NONE, Net, case, near, net, place, refined, table


def normal_of(points, face):
    first = points[face[0]]
    total = sum(np.cross(points[a] - first, points[b] - first) for a, b in zip(face[1:], face[2:]))
    return total / np.linalg.norm(total)


def ways(points, faces, distance):
    found = []
    for i in range(len(points)):
        planes, weights = [], []
        for f in faces:
            if i in f:
                k = f.index(i)
                a, b = points[f[(k + 1) % len(f)]] - points[i], points[f[k - 1]] - points[i]
                weights.append(np.arccos(np.clip(a @ b / np.linalg.norm(a) / np.linalg.norm(b), -1, 1)))
                planes.append(normal_of(points, f))
        root = np.sqrt(weights)
        u, s, vt = np.linalg.svd(np.array(planes) * root[:, None], full_matrices=False)
        keep = s * s > 1e-3 * s[0] * s[0]
        found.append(distance * (vt[keep].T @ ((u[:, keep].T @ root) / s[keep])))
    return np.array(found)


def whole(points, faces, edges, corners):
    return net(points, faces, [list(e) for e in edges] or NONE, [list(c) for c in corners] or NONE)


def parts(p):
    points = np.array(p.points, dtype=float)
    faces = [[int(i) for i in f] for f in p.faces]
    edges = [(int(e[0]), int(e[1]), e[2]) for e in p.edges if len(e) == 3]
    corners = [(int(c[0]), c[1]) for c in p.corners if len(c) == 2]
    return points, faces, edges, corners


def thickened(p):
    points, faces, edges, corners = parts(p)
    n, d = len(points), p.distance
    both = np.vstack([points, points + ways(points, faces, d)])
    layer = [[i + n for i in f] for f in faces]
    # the layer that lies inside looks the other way
    new = [f[::-1] for f in faces] + layer if d > 0 else faces + [f[::-1] for f in layer]
    edges = edges + [(a + n, b + n, s) for a, b, s in edges]
    corners = corners + [(i + n, s) for i, s in corners]
    if p.wall != 'open':
        directed = {(a, b) for f in faces for a, b in zip(f, f[1:] + f[:1])}
        for a, b in sorted(directed):
            if (b, a) not in directed:
                new.append([a, b, b + n, a + n] if d > 0 else [b, a, a + n, b + n])
                if p.wall == 'sharp':
                    edges += [(a, b, EVER), (a + n, b + n, EVER)]
    return whole(both, new, edges, corners)


def ring_normal(start, point, face):
    """The normal of the surface in a point: the net around it is refined until it is flat there."""
    now, name = near(start, [face])[0], point
    keep = [now.faces[f] for f in now.at[name]]
    now = Net({q: now.points[q] for f in keep for q in f}, keep, now.edges, now.corners, now.rim)
    for _ in range(40):
        now = Net({q: v - now.points[name] for q, v in now.points.items()}, now.faces, now.edges, now.corners, now.rim)
        now = refined(now, [name])
        name = ('p', name)
        keep = [now.faces[f] for f in now.at[name]]
        now = Net({q: now.points[q] for f in keep for q in f}, keep, now.edges, now.corners, now.rim)
    total = np.zeros(3)
    for f in now.faces:
        k = f.index(name)
        total += np.cross(now.points[f[(k + 1) % 4]] - now.points[name], now.points[f[k - 1]] - now.points[name])
    return total / np.linalg.norm(total)


def offset(p):
    points, faces, edges, corners = parts(p)
    n, d = len(points), p.distance
    start = whole(points, faces, edges, corners)
    unit = whole(points, faces, edges, corners)
    unit.points = dict(enumerate(np.eye(n)))
    matrix = np.array([place(unit, i) for i in range(n)])
    flat = ways(points, faces, d)
    places = matrix @ points
    targets = np.empty((n, 3))
    for i in range(n):
        sharp = sum(1 for a, b, s in edges if i in (a, b)) + sum(9 for c, s in corners if c == i)
        # corners and sharp edges have no one normal there: the planes of the faces say the way
        way = flat[i] if sharp >= 2 else d * ring_normal(start, i, start.at[i][0])
        targets[i] = places[i] + way
    return whole(np.linalg.solve(matrix, targets), faces, edges, corners)


def thick(points, faces, distance, wall='smooth', edges=NONE, corners=NONE):
    return dict(given(points, faces, edges, corners), how='thicken', distance=float(distance), wall=wall)


def away(points, faces, distance, edges=NONE, corners=NONE):
    return dict(given(points, faces, edges, corners), how='offset', distance=float(distance))


def rejected(name, why, params):
    return Case(name, why, params, occt=refused, refused=True)


ALL12 = [[a, a | 1 << k, EVER] for a in range(8) for k in range(3) if not a >> k & 1]
TOP = [[4, 5, EVER], [5, 7, EVER], [6, 7, EVER], [4, 6, EVER]]
# a box without its top, the rim at z = c
BOWL = [f for f in BLOCK if f != [4, 5, 7, 6]]
PLATE = sheet(2, 2, 10, lambda i, j: 0)
HILL = sheet(2, 2, 12, lambda i, j: 6 if (i, j) == (1, 1) else 0)
PYRAMID = [[0, 0, 0], [20, 0, 0], [20, 20, 0], [0, 20, 0], [10, 10, 14]], [[0, 3, 2, 1], [0, 1, 4], [1, 2, 4], [2, 3, 4],
                                                                          [3, 0, 4]]


def box_shell(a, b, c, t):
    """A box with a box inside it, t from every side."""
    return lambda p: {'volume': a * b * c - (a - 2 * t) * (b - 2 * t) * (c - 2 * t),
                      'area': 2 * (a * b + b * c + c * a) + 2 * ((a - 2 * t) * (b - 2 * t) + (b - 2 * t) * (c - 2 * t)
                                                                + (c - 2 * t) * (a - 2 * t)),
                      'bodies': 1, 'cavities': 1, 'faces': 12, 'edges': 24}


CASES = [
    case('hollow_cube', 'thicken inwards of a closed cube: a hollow body of two shells, the inner one turned around.',
         thick(block(30, 30, 30), BLOCK, -5), thickened),
    case('hollow_outwards', 'thicken outwards of a closed cage: the old skin becomes the inner one.',
         thick(block(24, 18, 14), BLOCK, 3), thickened),
    case('hollow_star', 'thicken of a closed cage with special points of five faces.', thick(*star(5), -2), thickened),
    case('hollow_ring', 'thicken of a ring: two shells with no special point.', thick(*torus(8, 6, 30, 10), 2.5),
         thickened),
    case('hollow_sharp_box', 'thicken of a box with all edges sharp: a box with a box as cavity, exactly.',
         thick(block(30, 20, 12), BLOCK, -2, edges=ALL12), thickened, formula=box_shell(30, 20, 12, 2)),
    case('hollow_thin', 'thicken by a ten thousandth of the size: a skin of 0.003 mm.', thick(block(30, 30, 30), BLOCK,
         -0.003, edges=ALL12), thickened, formula=box_shell(30, 30, 30, 0.003),
         no_scad='OpenSCAD hands its corners on in single numbers: the inertia of a skin this thin drowns in them'),
    case('hollow_creases', 'thicken copies sharp edges, half-sharp edges and sharp points to the layer.',
         thick(block(30, 20, 14), BLOCK, -2.5, edges=[*TOP, [0, 1, 1.5]], corners=[[3, 3]]), thickened),
    case('bowl_sharp', 'thicken of a smooth box without its top, with a sharp wall: two rims in the plane of the top.',
         thick(block(30, 20, 12), BOWL, -2, 'sharp'), thickened),
    case('plate_smooth', 'thicken of a flat open sheet with a smooth wall: a round rim.', thick(*PLATE, 4), thickened),
    case('plate_sharp', 'thicken of a flat open sheet with a sharp wall: two sharp rims.', thick(*PLATE, 4, 'sharp'),
         thickened),
    case('hill_inwards', 'thicken downwards of an open sheet with a bump, smooth wall.', thick(*HILL, -2), thickened),
    case('wave_sharp', 'thicken of a wavy open sheet, where faces meet at many angles, with sharp walls.',
         thick(*WAVE, 1.5, 'sharp', corners=TIPS), thickened),
    case('wave_open', 'thicken with no wall: two separate open skins beside each other.', thick(*WAVE, -1.5, 'open'),
         thickened, open_=True),
    case('tube_wall', 'thicken of a cage open at both ends: a rim wall at each of two rims.',
         thick(prism(8, 15, 20)[0], prism(8, 15, 20)[1][2:], 2, 'sharp'), thickened),
    case('pyramid_apex', 'thicken where four faces meet in a point, more than the planes allow.',
         thick(*PYRAMID, -2), thickened),
    case('offset_cube', 'surface_offset outwards of a cube: each surface point moves along the normal of the surface.',
         away(block(20, 20, 20), BLOCK, 2), offset),
    case('offset_in', 'surface_offset inwards of a box with three different sides.', away(block(30, 20, 12), BLOCK, -1.5),
         offset),
    case('offset_ring', 'surface_offset of a ring, whose surface has no special point.', away(*torus(8, 6, 30, 10), 2),
         offset),
    case('offset_star', 'surface_offset with special points of five faces.', away(*star(5), 1.5), offset),
    case('offset_sharp_box', 'surface_offset of a box with all edges sharp: the larger box, exactly.',
         away(block(30, 20, 12), BLOCK, 3, ALL12), offset,
         formula=lambda p: {'volume': 36 * 26 * 18, 'area': 2 * (36 * 26 + 26 * 18 + 18 * 36), 'faces': 6, 'edges': 12}),
    case('offset_sharp_top', 'surface_offset with a sharp rim: there the planes of the faces say the way.',
         away(block(30, 20, 14), BLOCK, 2, TOP), offset),
    case('offset_tiny', 'surface_offset by a ten thousandth of the size.', away(block(30, 20, 12), BLOCK, 0.003), offset),
    rejected('nothing', 'thicken by 0.', thick(block(10, 10, 10), BLOCK, 0)),
    rejected('through', 'thicken inwards by more than half the size: the faces turn over.',
             thick(block(10, 10, 10), BLOCK, -6, edges=ALL12)),
    rejected('hollow_crossed', 'thicken at a point sharp for ever between smooth edges, a needle: its second skin sticks out of the first.',
             thick(block(30, 20, 14), BLOCK, -2.5, edges=[*TOP, [0, 1, 1.5]], corners=[[3, EVER]])),
    rejected('offset_nothing', 'surface_offset by 0.', away(block(10, 10, 10), BLOCK, 0)),
    rejected('offset_through', 'surface_offset inwards by more than the size.', away(block(10, 10, 10), BLOCK, -12)),
]
