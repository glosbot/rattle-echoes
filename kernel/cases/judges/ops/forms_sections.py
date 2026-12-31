# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sculpted bodies: cages from outlines, pulled, turned, lofted and swept, as smooth bodies."""
from math import cos, pi, radians, sin

import numpy as np

import occt
from judge import Case
from ops.forms_help import case, net, table


def unit(v):
    return v / np.linalg.norm(v)


def outward(points, faces):
    """The faces turned so that they agree with their neighbours and each closed part holds a volume above 0. An open
    part keeps the direction of its first face."""
    faces = [list(f) for f in faces]
    sides = {}
    for n, f in enumerate(faces):
        for a, b in zip(f, f[1:] + f[:1]):
            sides.setdefault(frozenset((a, b)), []).append(n)
    done = set()
    for first in range(len(faces)):
        if first in done:
            continue
        part, queue, rim = [first], [first], False
        done.add(first)
        while queue:
            n = queue.pop()
            f = faces[n]
            for a, b in zip(f, f[1:] + f[:1]):
                own = sides[frozenset((a, b))]
                rim |= len(own) == 1
                for m in own:
                    if m in done:
                        continue
                    g = faces[m]
                    if (a, b) in zip(g, g[1:] + g[:1]):
                        faces[m] = g[::-1]
                    done.add(m)
                    part.append(m)
                    queue.append(m)
        if rim:
            continue
        base = np.array(points[faces[first][0]])
        volume = 0.0
        for n in part:
            q = [np.array(points[i]) - base for i in faces[n]]
            middle = sum(q) / len(q)
            volume += sum(np.dot(middle, np.cross(a, b)) for a, b in zip(q, q[1:] + q[:1]))
        if volume < 0:
            for n in part:
                faces[n] = faces[n][::-1]
    return faces


def finished(points, faces):
    """The net of these faces, without the points that no face uses."""
    used = sorted({i for f in faces for i in f})
    new = {old: k for k, old in enumerate(used)}
    points = [points[i] for i in used]
    return net(points, outward(points, [[new[i] for i in f] for f in faces]))


def lid(points, rim):
    """The faces of a lid on the points `rim`: a ladder of quads with the shortest rungs when the rim is convex and of an
    even number of at least 6 points, else one face."""
    n = len(rim)
    at = [points[i] for i in rim]
    normal = sum(np.cross(a - at[0], b - at[0]) for a, b in zip(at, at[1:] + at[:1]))
    bends = [np.dot(np.cross(at[i] - at[i - 1], at[(i + 1) % n] - at[i]), normal) for i in range(n)]
    if n < 6 or n % 2 or min(bends) < -1e-9:
        return [list(rim)]
    def rungs(turn):
        return sum(np.linalg.norm(at[(turn + k) % n] - at[(turn - 1 - k) % n]) for k in range(1, n // 2 - 1))
    lengths = [rungs(t) for t in range(n // 2)]
    turn = lengths.index(min(lengths))
    # The nets of the cases have one shortest way only, or all ways are alike
    assert sorted(lengths)[1] - min(lengths) > 1e-3, 'two ladders are equally short'
    i = lambda k: rim[(turn + k) % n]
    return [[i(k), i(k + 1), i(-2 - k), i(-1 - k)] for k in range(n // 2 - 1)]


def rings_joined(rows, closed, loops):
    """Quads between each ring of numbers and the next."""
    faces = []
    for k in range(len(rows) - (0 if loops else 1)):
        a, b = rows[k], rows[(k + 1) % len(rows)]
        for i in range(len(a) - (0 if closed else 1)):
            j = (i + 1) % len(a)
            faces.append([a[i], a[j], b[j], b[i]])
    return faces


def stack(sections, closed, loops, lids):
    points = [np.array(q, dtype=float) for s in sections for q in s]
    n = len(sections[0])
    rows = [[k * n + i for i in range(n)] for k in range(len(sections))]
    faces = rings_joined(rows, closed, loops)
    if lids and not loops:
        faces += lid(points, rows[0][::-1]) + lid(points, rows[-1])
    return finished(points, faces)


def extruded(p):
    way, m = np.array(p.way, dtype=float), int(p.divide)
    outline = [np.array(q, dtype=float) for q in p.outline]
    return stack([[q + way * k / m for q in outline] for k in range(m + 1)], p.closed, False, p.lids)


def lofted(p):
    n = int(p.n)
    sections = [p.points[k:k + n] for k in range(0, len(p.points), n)]
    return stack(sections, p.closed, p.loops, p.lids)


def rotated(v, axis, angle):
    """Rodrigues' rotation."""
    return v * cos(angle) + np.cross(axis, v) * sin(angle) + axis * np.dot(axis, v) * (1 - cos(angle))


def turned(p):
    origin, z = np.array(p.origin, dtype=float), unit(np.array(p.axis, dtype=float))
    outline = [np.array(q, dtype=float) for q in p.outline]
    n, m, angle = len(outline), int(p.around), radians(p.degrees)
    whole = p.degrees >= 360
    pole = [np.linalg.norm(np.cross(q - origin, z)) < 1e-9 for q in outline]
    stations = m if whole else m + 1
    points, ids = [], [[0] * n for _ in range(stations)]
    for k in range(stations):
        for i, q in enumerate(outline):
            if pole[i] and k:
                ids[k][i] = ids[0][i]
                continue
            ids[k][i] = len(points)
            points.append(origin + rotated(q - origin, z, angle * k / m))
    faces, capped = [], set()

    def fan(i, middle):
        """The faces between a point on the axis and ring i of a whole turn: quads over two steps of the ring for an even
        number of at least 6 steps, beginning one step later when the ring has such quads already, else triangles."""
        ring = [ids[k][i] for k in range(m)]
        start = int(i in capped)
        capped.add(i)
        if m >= 6 and m % 2 == 0:
            return [[middle, ring[k % m], ring[(k + 1) % m], ring[(k + 2) % m]] for k in range(start, m + start, 2)]
        return [[middle, ring[k], ring[(k + 1) % m]] for k in range(m)]
    for i in range(n if p.closed else n - 1):
        j = (i + 1) % n
        if pole[i] and pole[j]:
            continue
        if whole and (pole[i] or pole[j]):
            faces += fan(j, ids[0][i]) if pole[i] else fan(i, ids[0][j])
            continue
        for k in range(m):
            a, b = ids[k], ids[(k + 1) % stations]
            face = []
            for v in (a[i], a[j], b[j], b[i]):
                if v not in face:
                    face.append(v)
            faces.append(face)
    if p.lids and whole and not p.closed:
        for i in (0, n - 1):
            if pole[i]:
                continue
            if m > 4:
                points.append(origin + z * np.dot(outline[i] - origin, z))
                faces += fan(i, len(points) - 1)
            else:
                faces.append([ids[k][i] for k in range(m)])
    if p.lids and not whole:
        for k in (0, m):
            faces += lid(points, [ids[k][i] for i in range(n)][::-1 if k == 0 else 1])
    return finished(points, faces)


def swept(p):
    """Sections at right angles to the path, their directions carried by the double reflection of Wang, Jüttler, Zheng
    and Liu (2008); what a closed path leaves of a turn is spread by length."""
    path = [np.array(q, dtype=float) for q in p.path]
    m = len(path)
    way = [unit(path[(i + 1) % m] - path[i]) for i in range(m)]
    tangent = []
    for i in range(m):
        beside = ([way[i - 1]] if i or p.loops else []) + ([way[i]] if i < m - 1 or p.loops else [])
        tangent.append(unit(sum(beside)))
    hint = np.array([0.0, 1, 0] if abs(tangent[0][0]) > 0.8765 else [1.0, 0, 0])
    normal = [unit(hint - tangent[0] * np.dot(hint, tangent[0]))]

    def mirrored(v, across):
        return v - 2 * np.dot(v, across) / np.dot(across, across) * across

    def carried(r, i, j):
        first = path[j] - path[i]
        r, t = mirrored(r, first), mirrored(tangent[i], first)
        second = tangent[j] - t
        return mirrored(r, second) if np.dot(second, second) > 1e-20 else r
    for i in range(1, m):
        normal.append(carried(normal[-1], i - 1, i))
    spread = [0.0] * m
    if p.loops:
        back = carried(normal[-1], m - 1, 0)
        left = np.arctan2(np.dot(np.cross(back, normal[0]), tangent[0]), np.dot(back, normal[0]))
        lengths = [np.linalg.norm(path[(i + 1) % m] - path[i]) for i in range(m)]
        spread = [left * sum(lengths[:i]) / sum(lengths) for i in range(m)]
    sections = []
    for i in range(m):
        scale, twist = p.stations[i] if p.stations else (1.0, 0.0)
        x = rotated(normal[i], tangent[i], spread[i] + radians(twist))
        y = np.cross(tangent[i], x)
        sections.append([path[i] + scale * (a * x + b * y) for a, b in p.outline])
    return stack(sections, p.closed, p.loops, p.lids)


SHAPES = {'extruded': extruded, 'turned': turned, 'lofted': lofted, 'swept': swept}


def cage(p):
    return SHAPES[p.how](p)


def pts(rows):
    return [[float(a) for a in r] for r in rows]


def make(name, why, how, open_=False, fn=(8, 16, 32), wider=None, wider_why=None, **given):
    more = dict(wider=wider, wider_why=wider_why) if wider else {}
    return case(name, why, dict(how=how, **given), cage, fn=fn, open_=open_, **more)


def pull(name, why, outline, closed, way, divide, lids, **more):
    return make(name, why, 'extruded', outline=pts(outline), closed=closed, way=[float(a) for a in way], divide=divide,
                lids=lids, **more)


def spin(name, why, outline, closed, degrees, around, lids, origin=(0, 0, 0), axis=(0, 0, 1), **more):
    return make(name, why, 'turned', outline=pts(outline), closed=closed, degrees=float(degrees), around=around,
                lids=lids, origin=[float(a) for a in origin], axis=[float(a) for a in axis], **more)


def loft(name, why, sections, closed, loops, lids, **more):
    return make(name, why, 'lofted', points=pts([q for s in sections for q in s]), n=len(sections[0]), closed=closed,
                loops=loops, lids=lids, **more)


def sweep(name, why, outline, closed, path, loops, stations, lids, **more):
    given = dict(outline=pts(outline), closed=closed, path=pts(path), loops=loops, lids=lids)
    if stations:
        given['stations'] = pts(stations)
    else:
        given['stations'] = []
    return make(name, why, 'swept', **given, **more)


def at(z, corners, dx=0, dy=0):
    return [(x + dx, y + dy, z) for x, y in corners]


def square(a):
    return [(-a, -a), (a, -a), (a, a), (-a, a)]


RECT = [(0, 0), (30, 0), (30, 18), (0, 18)]
HEX = [(-16, -5), (-8, -10), (10, -10), (16, -2), (8, 9), (-10, 8)]
ELL = [(0, 0), (24, 0), (24, 10), (10, 10), (10, 22), (0, 22)]
ARCH = [(-12, 0, 0), (-7, 0, 9), (7, 0, 9), (12, 0, 0)]


def refused(p):
    raise occt.Refused('no cage comes of this')


def rejected(name, why, how, **given):
    return Case(name, why, dict(how=how, **given), occt=refused, refused=True)


def bad_sweep(name, why, outline, closed, path, stations, lids):
    return rejected(name, why, 'swept', outline=pts(outline), closed=closed, path=pts(path), loops=False, lids=lids,
                    stations=pts(stations) if stations else [])


CASES = [
    pull('extruded_box', 'extruded rectangle in two steps with lids of one face.', at(0, RECT), True, (0, 0, 12), 2,
         True),
    pull('extruded_slanted_hexagon', 'extruded convex hexagon, slanted way: each lid is a ladder of two quads.',
         at(0, HEX), True, (6, 3, 14), 1, True, fn=(16, 32, 64)),
    pull('extruded_ell', 'extruded L that is not convex: each lid is one face with six corners.', at(0, ELL), True,
         (0, 0, 8), 1, True, fn=(16, 32, 64)),
    pull('extruded_backwards', 'extruded triangle run clockwise, far from the origin: the cage still looks outwards.',
         at(500, [(400, 300), (403, 312), (415, 301)]), True, (0, 0, -9), 1, True, fn=(16, 32, 64)),
    pull('extruded_ribbon', 'extruded open outline: an open sheet.', [(0, 0, 0), (10, 6, 0), (20, -2, 0), (30, 4, 0)],
         False, (0, 2, 15), 2, False, open_=True),
    pull('extruded_tube', 'extruded closed outline without lids: a tube with two rims.', at(0, HEX), True, (0, 0, 20),
         1, False, open_=True),
    spin('turned_band', 'turned closed outline off the axis, a whole turn: a ring of rectangular section.',
         [(12, 0, 0), (20, 0, 0), (20, 0, 9), (12, 0, 9)], True, 360, 6, False),
    spin('turned_drum', 'turned open outline from axis to axis with 8 steps: quads over two steps at both poles.',
         [(0, 0, 0), (12, 0, 0), (12, 0, 14), (0, 0, 14)], False, 360, 8, False),
    spin('turned_spindle', 'turned open outline with 5 steps: triangles at both ends on a tilted axis.',
         [(5, -3, 2), (9, -3, 6), (5, -3, 18)], False, 360, 5, False, origin=(5, -3, 2), axis=(0, 0, 1)),
    spin('turned_cup_capped', 'turned open outline not reaching the axis, with lids: discs close both ends.',
         [(10, 0, 0), (13, 0, 8), (7, 0, 14)], False, 360, 6, True),
    spin('turned_frustum_four', 'turned segment with 4 steps and lids of one face.', [(10, 0, 0), (5, 0, 12)], False,
         360, 4, True, fn=(16, 32, 64)),
    spin('turned_quarter', 'turned rectangle with an edge on the axis, a quarter turn with lids.',
         [(0, 0, 0), (15, 0, 0), (15, 0, 10), (0, 0, 10)], True, 90, 2, True,
          fn=(16, 32, 64)),
    spin('turned_elbow', 'turned hexagon off the axis by 270 degrees: lids of ladders.',
         [(16, 0, -4), (20, 0, -5), (25, 0, -2), (24, 0, 4), (19, 0, 5), (15, 0, 1)], True, 270, 3, True,
          fn=(16, 32, 64)),
    spin('turned_fan', 'turned open segment by a part turn without lids: an open sheet about a tilted axis.',
         [(8, 0, 0), (14, 0, 10)], False, 200, 4, False, axis=(0, 0.6, 0.8), open_=True),
    loft('lofted_squares', 'lofted three squares of different sizes, shifted, with lids.',
         [at(0, square(10)), at(9, square(5), 3), at(20, square(8), 1, 2)], True, False, True,
          fn=(16, 32, 64)),
    loft('lofted_hexagons', 'lofted a hexagon into a smaller and turned one: each lid its own ladder.',
         [at(0, HEX), at(15, [(0.6 * x - 0.2 * y, 0.2 * x + 0.6 * y) for x, y in HEX])], True, False, True,
          fn=(16, 32, 64)),
    loft('lofted_loop', 'lofted four squares joined back to the first: a skin with a hole.',
         [[(c * r, s * r, h) for r, h in ((14, -3), (22, -3), (22, 3), (14, 3))]
          for c, s in ((1, 0), (0, 1), (-1, 0), (0, -1))], True, True, False),
    loft('lofted_saddle', 'lofted open sections: an open sheet through three chains.',
         [[(0, 0, 0), (10, 0, 5), (20, 0, 0)], [(0, 12, 6), (10, 12, 2), (20, 12, 6)],
          [(0, 24, 0), (10, 24, 5), (20, 24, 0)]], False, False, False, open_=True),
    sweep('swept_arch', 'swept square along a bent path in a plane, with lids.', square(3), True, ARCH, False, [], True),
    sweep('swept_twisted', 'swept rectangle along a path in space with a scale and a twist at each point.',
          [(-3, -2), (3, -2), (3, 2), (-3, 2)], True, [(0, 0, 0), (0, 2, 12), (9, 5, 20), (16, 14, 24)], False,
          [(1.0, 0.0), (1.4, 25.0), (0.7, 55.0), (1.1, 90.0)], True,
          fn=(16, 32, 64)),
    sweep('swept_loop', 'swept square around a closed path in a plane.', square(2.5), True,
          [(20, 0, 0), (10, 17, 0), (-10, 17, 0), (-20, 0, 0), (-10, -17, 0), (10, -17, 0)], True, [], False),
    sweep('swept_loop_in_space', 'swept square around a closed path that leaves its plane: the turn left after one '
          'round is spread by length.', square(2), True, [(20, 0, 0), (0, 20, 8), (-20, 0, -4), (-4, -16, 10)], True,
          [], True,
          fn=(32, 64, 128)),
    sweep('swept_hexagon', 'swept elongated hexagon along the x axis: the section begins towards y, lids of ladders.',
          [(-6, -2), (-3, -4), (4, -4), (6, -1), (3, 4), (-4, 3)], True, [(0, 0, 0), (12, 0, 0), (22, 4, 0)], False, [],
          True,
          fn=(16, 32, 64)),
    sweep('swept_ribbon', 'swept open outline: an open sheet along a path in space.', [(-6, 0), (0, 2), (6, 0)], False,
          [(0, 0, 0), (0, 0, 10), (5, 4, 18)], False, [], False, open_=True),
    rejected('extruded_open_lids', 'extruded open outline with lids.', 'extruded', outline=pts(at(0, RECT)),
             closed=False, way=[0, 0, 5], divide=1, lids=True),
    rejected('extruded_in_plane', 'extruded closed outline by a way in its own plane.', 'extruded',
             outline=pts(at(0, RECT)), closed=True, way=[5, 1, 0], divide=1, lids=True),
    rejected('turned_across_axis', 'turned outline that goes through the axis to the other side.', 'turned',
             outline=pts([(-5, 0, 0), (5, 0, 0), (5, 0, 6)]), closed=True, degrees=360.0, around=8, lids=False,
             origin=[0, 0, 0], axis=[0, 0, 1]),
    rejected('turned_two_steps', 'turned whole turn in 2 steps.', 'turned', outline=pts([(5, 0, 0), (8, 0, 4)]),
             closed=False, degrees=360.0, around=2, lids=False, origin=[0, 0, 0], axis=[0, 0, 1]),
    rejected('turned_too_far', 'turned by more than a whole turn.', 'turned', outline=pts([(5, 0, 0), (8, 0, 4)]),
             closed=False, degrees=400.0, around=8, lids=False, origin=[0, 0, 0], axis=[0, 0, 1]),
    rejected('turned_open_part_lids', 'turned open outline by a part turn with lids.', 'turned',
             outline=pts([(5, 0, 0), (8, 0, 4)]), closed=False, degrees=90.0, around=2, lids=True, origin=[0, 0, 0],
             axis=[0, 0, 1]),
    rejected('lofted_one', 'lofted with one section only.', 'lofted', points=pts(at(0, RECT)), n=4, closed=True,
             loops=False, lids=True),
    rejected('lofted_same_place', 'lofted sections with a point in one place with its partner.', 'lofted',
             points=pts(at(0, square(5)) + [(-5, -5, 0)] + at(8, square(5))[1:]), n=4, closed=True, loops=False,
             lids=True),
    bad_sweep('swept_folded', 'swept along a path that folds back onto itself.', square(1), True,
              [(0, 0, 0), (0, 0, 10), (0, 0, 4)], [], True),
    bad_sweep('swept_no_scale', 'swept with a station of scale 0.', square(1), True, [(0, 0, 0), (0, 0, 10)],
              [(1.0, 0.0), (0.0, 0.0)], True),
    bad_sweep('swept_stations_missing', 'swept with one station for two points.', square(1), True,
              [(0, 0, 0), (0, 0, 10)], [(1.0, 0.0)], True),
]
