# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: the cages to begin with, block, sheet, cylinder, balls and ring, as smooth bodies."""
from math import cos, pi, sin, tan

import numpy as np
from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain

import occt
from judge import Case
from ops.forms_help import EVER, case, net, place, shape

X, Y, Z = np.eye(3)


def frame(p):
    x, y = np.array(p.x, dtype=float), np.array(p.y, dtype=float)
    return np.array(p.origin, dtype=float), x, y, np.cross(x, y)


def turn(i, n):
    return cos(2 * pi * i / n), sin(2 * pi * i / n)


class Mesh:
    """Points that are shared when they are in one place."""

    def __init__(self):
        self.points, self.faces, self.known = [], [], {}

    def at(self, p):
        key = tuple(np.round(p, 7))
        if key not in self.known:
            self.known[key] = len(self.points)
            self.points.append(np.array(p, dtype=float))
        return self.known[key]

    def face(self, places, out):
        """A face through these places, turned so that it looks towards `out`."""
        normal = sum(np.cross(a - places[0], b - places[0]) for a, b in zip(places[1:], places[2:]))
        if np.dot(normal, out) < 0:
            places = places[::-1]
        self.faces.append([self.at(q) for q in places])


def block(p):
    low, high, n = np.array(p.low, dtype=float), np.array(p.high, dtype=float), [int(d) for d in p.divide]
    step, mesh = (high - low) / n, Mesh()
    for axis in range(3):
        u, v = [a for a in range(3) if a != axis]
        for side in (0, n[axis]):
            for i in range(n[u]):
                for j in range(n[v]):
                    corners = []
                    for a, b in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        at = np.zeros(3)
                        at[axis], at[u], at[v] = side, i + a, j + b
                        corners.append(low + step * at)
                    mesh.face(corners, np.eye(3)[axis] * (1 if side else -1))
    return mesh.points, mesh.faces, [], []


def flat(p):
    o, x, y, z = frame(p)
    n, m = int(p.divide[0]), int(p.divide[1])
    a, b = p.size
    mesh = Mesh()
    place_of = lambda i, j: o + a * (i / n - 0.5) * x + b * (j / m - 0.5) * y
    for i in range(n):
        for j in range(m):
            mesh.face([place_of(i, j), place_of(i + 1, j), place_of(i + 1, j + 1), place_of(i, j + 1)], z)
    corners = [[mesh.at(place_of(i, j)), EVER] for i in (0, n) for j in (0, m)]
    return mesh.points, mesh.faces, [], corners


def lid(mesh, rim, middle, out, phase=0):
    """A lid: one face for 3 or 4 points, else triangles around the middle, or quads over two steps for an even number."""
    n = len(rim)
    if n <= 4:
        mesh.face(rim, out)
    elif n % 2 == 0 and n >= 6:
        for i in range(phase, n + phase, 2):
            mesh.face([middle, rim[i % n], rim[(i + 1) % n], rim[(i + 2) % n]], out)
    else:
        for i in range(n):
            mesh.face([middle, rim[i], rim[(i + 1) % n]], out)


def cylinder(p):
    o, x, y, z = frame(p)
    n, m = int(p.around), int(p.along)
    at = lambda i, k: o + p.radius * (turn(i, n)[0] * x + turn(i, n)[1] * y) + p.height * k / m * z
    mesh = Mesh()
    for k in range(m):
        for i in range(n):
            out = at(i, 0) + at(i + 1, 0) - 2 * o
            mesh.face([at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)], out)
    edges = []
    if p.ends != 'open':
        for k, out in ((0, -z), (m, z)):
            rim = [at(i, k) for i in range(n)]
            lid(mesh, rim, o + p.height * k / m * z, out)
            if p.ends == 'sharp':
                edges += [[mesh.at(rim[i]), mesh.at(rim[(i + 1) % n]), EVER] for i in range(n)]
    return mesh.points, mesh.faces, edges, []


def ball(p):
    o, x, y, z = frame(p)
    n, m = int(p.around), int(p.along)

    def at(i, k):
        lat = pi * k / m - pi / 2
        return o + p.radius * (cos(lat) * (turn(i, n)[0] * x + turn(i, n)[1] * y) + sin(lat) * z)
    mesh = Mesh()
    for k in range(1, m - 1):
        for i in range(n):
            quad = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)]
            mesh.face(quad, sum(quad) / 4 - o)
    # With one ring only, the upper quads begin one step further, so that each point joins both poles or three faces
    for ring, pole, phase in ((1, 0, 0), (m - 1, m, 1 if m == 2 else 0)):
        rim = [at(i, ring) for i in range(n)]
        if n % 2 == 0 and n >= 6:
            for i in range(phase, n + phase, 2):
                quad = [at(0, pole), rim[i % n], rim[(i + 1) % n], rim[(i + 2) % n]]
                mesh.face(quad, sum(quad) / 4 - o)
        else:
            for i in range(n):
                three = [at(0, pole), rim[i], rim[(i + 1) % n]]
                mesh.face(three, sum(three) / 3 - o)
    return mesh.points, mesh.faces, [], []


def quad_ball(p):
    """The faces of a cube, each cut at equal angles as seen from the centre, its points moved onto the sphere."""
    centre, n = np.array(p.centre, dtype=float), int(p.divide)
    cuts = [-1.0] + [tan(pi / 4 * (2 * i / n - 1)) for i in range(1, n)] + [1.0]
    mesh = Mesh()
    for axis in range(3):
        u, v = [a for a in range(3) if a != axis]
        for side in (-1.0, 1.0):
            for i in range(n):
                for j in range(n):
                    corners = []
                    for a, b in ((0, 0), (1, 0), (1, 1), (0, 1)):
                        q = np.zeros(3)
                        q[axis], q[u], q[v] = side, cuts[i + a], cuts[j + b]
                        corners.append(centre + p.radius * q / np.linalg.norm(q))
                    mesh.face(corners, sum(corners) / 4 - centre)
    return mesh.points, mesh.faces, [], []


def torus(p):
    o, x, y, z = frame(p)
    n, m = int(p.around), int(p.tube)

    def at(i, j):
        out = turn(i, n)[0] * x + turn(i, n)[1] * y
        return o + (p.major + p.minor * turn(j, m)[0]) * out + p.minor * turn(j, m)[1] * z
    mesh = Mesh()
    for i in range(n):
        for j in range(m):
            # Around the axis and then around the tube: this way every face looks away from the tube
            quad = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]
            mesh.faces.append([mesh.at(q) for q in quad])
    return mesh.points, mesh.faces, [], []


def moved_through(points, faces, edges, corners):
    """The points of the cage whose surface goes through `points`: the places are linear in the points, so the matrix of
    that map is made and the system solved."""
    unit = np.eye(len(points))
    probe = net(points, faces, edges or None, corners or None)
    probe.points = dict(enumerate(unit))
    ends = probe.ends
    quads = all(len(f) == 4 for f in faces)
    rows = []
    for v in range(len(points)):
        if quads and not edges and not corners and not probe.rim:
            n = len(probe.at[v])
            far = sum(unit[faces[f][(faces[f].index(v) + 2) % 4]] for f in probe.at[v])
            rows.append((n * n * unit[v] + 4 * sum(unit[q] for q in ends[v]) + far) / (n * (n + 5)))
        else:
            rows.append(place(probe, v))
    return np.linalg.solve(np.array(rows), np.array(points))


SHAPES = {'cuboid': block, 'sheet': flat, 'cylinder': cylinder, 'ball': ball, 'quad_ball': quad_ball, 'ring': torus}


def cage(p):
    points, faces, edges, corners = SHAPES[p.how](p)
    if getattr(p, 'meets', 'cage') == 'surface':
        points = moved_through(points, faces, edges, corners)
    return net(points, faces, edges or None, corners or None)


def rectangle(p):
    """The sheet as OpenCascade builds it, with what lies in one plane or on one line made one: a rectangle has four
    edges, and sewing alone leaves its sides in pieces."""
    one = ShapeUpgrade_UnifySameDomain(shape(cage(p)), True, True, True)
    one.Build()
    return one.Shape()


def make(name, why, how, fn=(8, 16, 32), **given):
    given = dict(how=how, **given)
    if how == 'sheet':
        return Case(name, why, given, occt=rectangle, no_scad='OpenSCAD has no open skins',
                    formula=lambda p: {'area': p.size[0] * p.size[1], 'faces': 1, 'edges': 4})
    return case(name, why, given, cage, fn=fn, open_=given.get('ends') == 'open')


def framed(origin=(0, 0, 0), x=(1, 0, 0), y=(0, 1, 0)):
    return dict(origin=[float(a) for a in origin], x=[float(a) for a in x], y=[float(a) for a in y])


TILT = framed((5, -3, 2), (0.6, 0.8, 0), (-0.48, 0.36, 0.8))


def block_case(name, why, low, high, divide, **more):
    return make(name, why, 'cuboid', low=[float(a) for a in low], high=[float(a) for a in high], divide=divide, **more)


def cyl(name, why, f, radius, height, around, along, ends, meets, **more):
    return make(name, why, 'cylinder', radius=float(radius), height=float(height), around=around, along=along,
                ends=ends, meets=meets, **f, **more)


def sphere(name, why, f, radius, around, along, meets, **more):
    return make(name, why, 'ball', radius=float(radius), around=around, along=along, meets=meets, **f, **more)


def qball(name, why, centre, radius, divide, meets, **more):
    return make(name, why, 'quad_ball', centre=[float(a) for a in centre], radius=float(radius), divide=divide,
                meets=meets, **more)


def round_(name, why, f, major, minor, around, tube, meets, **more):
    return make(name, why, 'ring', major=float(major), minor=float(minor), around=around, tube=tube, meets=meets,
                **f, **more)


def refused(p):
    raise occt.Refused('such a shape is not there')


def rejected(name, why, how, **given):
    return Case(name, why, dict(how=how, **given), occt=refused, refused=True)


CASES = [
    block_case('block_one', 'cuboid with one face per side: the smallest block.', (0, 0, 0), (30, 20, 12), [1, 1, 1],
               fn=(16, 32, 64)),
    block_case('block_divided', 'cuboid with 3, 2 and 1 faces along its sides, points shared between the sides.',
               (-15, -10, -4), (15, 10, 4), [3, 2, 1]),
    block_case('block_far', 'cuboid of small size a metre away, two faces along z.', (1000, -1000, 500),
               (1006, -996, 503), [1, 1, 2]),
    make('sheet_one', 'sheet of one face in a tilted frame: the four sharp corners keep it an exact rectangle.', 'sheet',
         size=[30.0, 18.0], divide=[1, 1], **TILT),
    make('sheet_divided', 'sheet with 4 by 3 faces, its border stays straight and its corners sharp.', 'sheet',
         size=[40.0, 24.0], divide=[4, 3], **framed()),
    cyl('cylinder_square_lids', 'cylinder with 4 faces around: each lid is one face.', framed(), 10, 16, 4, 1, 'soft',
        'cage', fn=(16, 32, 64)),
    cyl('cylinder_sharp', 'cylinder with sharp rims and lids of quads over two steps.', framed(), 10, 14, 8, 1, 'sharp',
        'cage'),
    cyl('cylinder_sharp_through', 'cylinder with sharp rims whose surface goes through the places of the true shape.',
        TILT, 10, 14, 8, 1, 'sharp', 'surface'),
    cyl('cylinder_three', 'cylinder with 3 faces around, sharp rims, one face for each lid.', framed(), 8, 10, 3, 2,
        'sharp', 'cage'),
    cyl('cylinder_triangle_lids', 'cylinder with 5 faces around: lids of triangles, smooth all over.', framed(), 9, 12,
        5, 1, 'soft', 'surface'),
    cyl('cylinder_open', 'cylinder without lids, two faces along, a tube with two rims.', framed(), 10, 20, 6, 2, 'open',
        'cage'),
    cyl('cylinder_open_through', 'cylinder without lids whose surface and rims go through the true places.', TILT, 10,
        12, 6, 1, 'open', 'surface'),
    sphere('ball_eight', 'ball with poles of quads over two steps.', framed(), 12, 8, 4, 'cage'),
    sphere('ball_eight_through', 'ball with the surface through the places of the sphere.', TILT, 12, 8, 4, 'surface',
           fn=(16, 32, 64)),
    sphere('ball_odd', 'ball with 5 faces around: triangles at the poles.', framed(), 10, 5, 3, 'cage'),
    sphere('ball_one_ring', 'ball with one ring only: the two poles take turns on it.', framed(), 10, 6, 2, 'cage',
           fn=(16, 32, 64)),
    qball('quad_ball_one', 'quad_ball of one face per side, a cube on the sphere.', (0, 0, 0), 10, 1, 'cage',
          fn=(16, 32, 64)),
    qball('quad_ball_two', 'quad_ball of four faces per side with points on the sphere.', (3, -2, 7), 15, 2, 'cage'),
    qball('quad_ball_two_through', 'quad_ball whose surface goes through the places on the sphere.', (0, 0, 0), 15, 2,
          'surface'),
    qball('quad_ball_one_through', 'quad_ball of six faces pushed out until its surface meets the eight places.',
          (100, 0, 0), 1, 1, 'surface', fn=(16, 32, 64)),
    round_('ring_eight', 'ring of 8 by 4 faces in a tilted frame.', TILT, 20, 6, 8, 4, 'cage'),
    round_('ring_through', 'ring whose surface goes through the places of the torus.', framed(), 20, 6, 8, 4, 'surface'),
    round_('ring_three', 'ring of 3 by 3 faces, the fewest there can be.', framed(), 12, 5, 3, 3, 'cage'),
    round_('ring_thin', 'ring with a tube of a hundredth of its radius.', framed(), 100, 1, 6, 3, 'cage'),
    rejected('block_inside_out', 'cuboid whose low corner is not below the high one.', 'cuboid', low=[0, 0, 0],
             high=[10, -5, 5], divide=[1, 1, 1]),
    rejected('block_no_division', 'cuboid with a division of 0.', 'cuboid', low=[0, 0, 0], high=[9, 9, 9],
             divide=[1, 0, 1]),
    rejected('sheet_no_size', 'sheet with a size of 0.', 'sheet', size=[0.0, 5.0], divide=[1, 1], **framed()),
    rejected('sheet_crooked_frame', 'sheet in a frame whose axes are not at right angles.', 'sheet', size=[5.0, 5.0],
             divide=[1, 1], **framed(y=(0.6, 0.8, 0))),
    rejected('cylinder_two_around', 'cylinder with 2 faces around.', 'cylinder', radius=5.0, height=5.0, around=2,
             along=1, ends='open', meets='cage', **framed()),
    rejected('cylinder_flat', 'cylinder of height 0.', 'cylinder', radius=5.0, height=0.0, around=8, along=1,
             ends='soft', meets='cage', **framed()),
    rejected('ball_one_along', 'ball with one face from pole to pole.', 'ball', radius=5.0, around=8, along=1,
             meets='cage', **framed()),
    rejected('quad_ball_negative', 'quad_ball with a radius below 0.', 'quad_ball', centre=[0, 0, 0], radius=-1.0,
             divide=2, meets='cage'),
    rejected('ring_too_thick', 'ring whose tube is as thick as the ring.', 'ring', major=5.0, minor=5.0, around=8,
             tube=4, meets='cage', **framed()),
]
