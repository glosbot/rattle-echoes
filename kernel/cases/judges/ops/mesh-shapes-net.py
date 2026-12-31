# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Change the triangles of a mesh: fewer, even, smoother; and the distance between two meshes."""
from math import acos, cos, hypot, pi, sin, sqrt

from OCP import gp

from judge import Case
import occt as o

# Our side reads `points` and `tris` (a coarse mesh with flat sides) and what is asked for. It first cuts every triangle
# into four, `halves` times, so that there is something to do; `op` is what follows. Flat sides have to come back exactly:
# the judges build the clean solid from parameters of their own. `fewest` is the number of triangles that no mesh of this
# solid can go below: twice the corners less four for each skin without a hole, and four more for each hole through it.
#
# A mesh is compared as a body with one flat face for all triangles in one plane, `flat` mm near to it.

SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
CANNOT = 'OpenSCAD has no word for the distance of two bodies'


def box(size, at=(0, 0, 0)):
    points = [[float(at[k] + (size[k] if i >> k & 1 else 0)) for k in range(3)] for i in range(8)]
    return points, [t for a, b, c, d in SIDES for t in ([a, b, c], [a, c, d])]


def cross(a, b, c):
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])


def ears(way):
    """The triangles of an outline that turns to the left, by cutting ears off."""
    left, found = list(range(len(way))), []
    while len(left) > 3:
        for i, b in enumerate(left):
            a, c = left[i - 1], left[(i + 1) % len(left)]
            corner = [way[j] for j in (a, b, c)]
            free = all(min(cross(corner[k], corner[(k + 1) % 3], way[j]) for k in range(3)) < 0
                       for j in left if j not in (a, b, c))
            if cross(*corner) > 0 and free:
                found.append([a, b, c])
                left.pop(i)
                break
        else:
            raise ValueError('no ear')
    return found + [left]


def prism(way, h):
    n = len(way)
    points = [[float(p[0]), float(p[1]), float(z)] for z in (0, h) for p in way]
    triangles = [t for a, b, c in ears(way) for t in ([a, c, b], [n + a, n + b, n + c])]
    for i in range(n):
        j = (i + 1) % n
        triangles += [[i, j, n + j], [i, n + j, n + i]]
    return points, triangles


def tube(outer, inner, h):
    """Between two outlines with as many corners, each beside its partner."""
    n = len(outer)
    points = [[float(p[0]), float(p[1]), float(z)] for way in (outer, inner) for z in (0, h) for p in way]
    triangles = []
    for i in range(n):
        j = (i + 1) % n
        for a, b, c, d in ([i, j, n + j, n + i], [2 * n + j, 2 * n + i, 3 * n + i, 3 * n + j],
                           [j, i, 2 * n + i, 2 * n + j], [n + i, n + j, 3 * n + j, 3 * n + i]):
            triangles += [[a, b, c], [a, c, d]]
    return points, triangles


def heap(*meshes):
    points, triangles = [], []
    for p, t in meshes:
        triangles += [[i + len(points) for i in tri] for tri in t]
        points += p
    return points, triangles


def over(mesh):
    return mesh[0], [[a, c, b] for a, b, c in mesh[1]]


def around(r, n):
    return [[r * cos(2 * pi * i / n), r * sin(2 * pi * i / n)] for i in range(n)]


def area(way):
    return sum(a[0] * b[1] - a[1] * b[0] for a, b in zip(way, way[1:] + way[:1])) / 2


def turn(mesh, row):
    """Turned by a matrix of whole numbers over their divisor, and moved."""
    m, d, at = row[:9], row[9], row[10:13]
    return [[sum(m[3 * i + k] * p[k] for k in range(3)) / d + at[i] for i in range(3)] for p in mesh[0]], mesh[1]


def turn_shape(shape, row):
    m, d, at = row[:9], row[9], row[10:13]
    change = gp.gp_Trsf()
    change.SetValues(*[x for i in range(3) for x in (*[m[3 * i + k] / d for k in range(3)], at[i])])
    return o.placed(shape, change)


TURN = '''module t(r) { d = r[9]; multmatrix([[r[0] / d, r[1] / d, r[2] / d, r[10]],
  [r[3] / d, r[4] / d, r[5] / d, r[11]], [r[6] / d, r[7] / d, r[8] / d, r[12]]]) children(); }
'''
THIRDS = [2, -1, 2, 2, 2, -1, -1, 2, 2, 3, 5, -4, 7]
L = [[0, 0], [20, 0], [20, 8], [8, 8], [8, 18], [0, 18]]
WEDGE = [[0, 0], [24, 0], [24, 6]]


def grid(way):
    """OpenSCAD moves the corners of an outline to a grid; whole parts of 1/1024 mm lie on it."""
    return [[round(x * 1024) / 1024 for x in p] for p in way]


STAR = grid([[(12 if i % 2 == 0 else 5) * cos(pi * i / 5), (12 if i % 2 == 0 else 5) * sin(pi * i / 5)] for i in range(10)])
SQUARE, HOLE = [[0, 0], [24, 0], [24, 18], [0, 18]], [[8, 6], [16, 6], [16, 12], [8, 12]]
ROUND = grid(around(10, 48))
OUTER, INNER = grid(around(10, 24)), grid(around(6, 24))
THREES = [[0, 0], [21, 0], [21, 9], [9, 9], [9, 18], [0, 18]]         # whole numbers also when turned
GEM = [[12, 0, 0], [-12, 0, 0], [0, 9, 0], [0, -9, 0], [0, 0, 15], [0, 0, -15]]
GEM_SIDES = [[x, y, z] if (x == 0) ^ (y == 2) ^ (z == 4) == 1 else [y, x, z] for x in (0, 1) for y in (2, 3) for z in (4, 5)]


def straight(way, h):
    return o.extrude(o.polygon(way), h)


def sewn(points, triangles):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.ShapeFix import ShapeFix_Solid
    from OCP.TopAbs import TopAbs_SHELL
    sewing = BRepBuilderAPI_Sewing(1e-5)
    for tri in triangles:
        sewing.Add(o.polygon([points[int(i)] for i in tri]))
    sewing.Perform()
    found = [ShapeFix_Solid().SolidFromShell(s) for s in o.parts(sewing.SewedShape(), TopAbs_SHELL)]
    return found[0] if len(found) == 1 else o.compound(found)


class Solid:
    """A mesh, how each judge builds the same solid, and what is known by hand."""

    def __init__(self, mesh, given, occt, scad, volume, faces, holes=0, skins=1, **known):
        self.mesh, self.given, self.occt, self.scad = mesh, given, occt, scad
        self.known = dict(volume=volume, faces=faces, **known)
        self.fewest = 2 * len(mesh[0]) - 4 * skins + 4 * holes


def block(size, at=(0, 0, 0)):
    return Solid(box(size, at), dict(size=list(size), at=list(at)), lambda p: o.box(p.size, p.at),
                 'translate(at) cube(size);', size[0] * size[1] * size[2], 6, bodies=1)


def straight_solid(way, h):
    return Solid(prism(way, h), dict(way=way, h=h), lambda p: straight(p.way, p.h),
                 'linear_extrude(h) polygon(way);', area(way) * h, len(way) + 2, bodies=1)


def tube_solid(outer, inner, h):
    return Solid(tube(outer, inner, h), dict(outer=outer, inner=inner, h=h),
                 lambda p: o.cut(straight(p.outer, p.h), o.moved(straight(p.inner, p.h + 2), (0, 0, -1))),
                 'difference() { linear_extrude(h) polygon(outer);'
                 ' translate([0, 0, -1]) linear_extrude(h + 2) polygon(inner); }',
                 (area(outer) - area(inner)) * h, len(outer) + len(inner) + 2, holes=1, bodies=1)


SOLIDS = {
    'block': block([16, 12, 9]),
    'sheet': block([80, 60, 1]),
    'tiny': block([0.1, 0.08, 0.05]),
    'far': block([16, 12, 9], [30000, -20000, 10000]),
    'angle': straight_solid(L, 6),
    'wedge': straight_solid(WEDGE, 10),
    'star': straight_solid(STAR, 5),
    'round': straight_solid(ROUND, 12),
    'frame': tube_solid(SQUARE, HOLE, 5),
    'pipe': tube_solid(OUTER, INNER, 12),
    'turned': Solid(turn(prism(THREES, 6), THIRDS), dict(way=THREES, h=6, row=THIRDS),
                    lambda p: turn_shape(straight(p.way, p.h), p.row),
                    TURN + 't(row) linear_extrude(h) polygon(way);', area(THREES) * 6, 8, bodies=1),
    'gem': Solid(turn((GEM, GEM_SIDES), THIRDS), dict(row=THIRDS, corners=GEM, sides=GEM_SIDES),
                 lambda p: turn_shape(sewn(p.corners, p.sides), p.row),
                 TURN + 't(row) hull() polyhedron(corners, [for (s = sides) [s[0], s[2], s[1]]]);',
                 8 * 12 * 9 * 15 / 6, 8, bodies=1),
    'hollow': Solid(heap(box([18, 14, 12]), over(box([8, 6, 5], [5, 4, 3]))), {},
                    lambda p: o.cut(o.box([18, 14, 12]), o.box([8, 6, 5], [5, 4, 3])),
                    'difference() { cube([18, 14, 12]); translate([5, 4, 3]) cube([8, 6, 5]); }',
                    18 * 14 * 12 - 8 * 6 * 5, 12, skins=2, bodies=1, cavities=1),
    'two': Solid(heap(box([10, 8, 6]), prism([[x + 14, y] for x, y in WEDGE], 4)), dict(way=[[x + 14, y] for x, y in WEDGE]),
                 lambda p: o.compound([o.box([10, 8, 6]), straight(p.way, 4)]),
                 'cube([10, 8, 6]); linear_extrude(4) polygon(way);', 480 + 72 * 4, 11, skins=2, bodies=2),
}


def case(name, why, solid, flat=1e-6, **asked):
    s = SOLIDS[solid]
    return Case(name, why, dict(points=s.mesh[0], tris=s.mesh[1], fewest=s.fewest, flat=flat, **asked, **s.given),
                occt=s.occt, scad=s.scad, formula=lambda p, known=s.known: dict(known))


def fewer(name, why, solid, halves=3, within=0.01, sharp=40, **more):
    return case('reduce_' + name, why, solid, op='reduce', halves=halves, within=within, sharp=sharp, **more)


def even(name, why, solid, length, least, halves=0, within=0.01, sharp=40, **more):
    """`least`: no angle of a triangle may be smaller, in degrees."""
    return case('even_' + name, why, solid, op='even', halves=halves, within=within, sharp=sharp, length=length,
                least=least, **more)


def smooth(name, why, solid, way, rounds, high=0.0, halves=3, sharp=40, **more):
    """`high`: how far the points within flat sides stand out and in, by turns, before."""
    return case('smooth_' + name, why, solid, op='smooth', halves=halves, manner=way, rounds=rounds, high=high, sharp=sharp,
                **more)


def noise(i):
    """Between -1 and 1, the same everywhere."""
    x = (i * 7919 + 104729) % 100003
    return 2 * ((x * x) % 100003) / 100002 - 1


def noisy_ball(r, rows, high, at=(0, 0, 0)):
    points = [[0, 0, -r]]
    n = 2 * rows
    for i in range(1, rows):
        a = pi * i / rows
        points += [[r * sin(a) * cos(2 * pi * j / n), r * sin(a) * sin(2 * pi * j / n), -r * cos(a)] for j in range(n)]
    points.append([0, 0, r])
    triangles, top = [], len(points) - 1
    for j in range(n):
        k = (j + 1) % n
        triangles += [[0, 1 + k, 1 + j], [top, top - n + j, top - n + k]]
        for i in range(rows - 2):
            a, b = 1 + i * n, 1 + (i + 1) * n
            triangles += [[a + j, a + k, b + k], [a + j, b + k, b + j]]
    points = [[round(x + high * noise(3 * i + k) + at[k], 6) for k, x in enumerate(p)] for i, p in enumerate(points)]
    return points, triangles


def even_ball(r, halves, high):
    """Twenty equal triangles, each cut into four again and again, their corners on the ball."""
    g = (1 + sqrt(5)) / 2
    points = [p for a in (-1, 1) for b in (-g, g) for p in ([0, a, b], [a, b, 0], [b, 0, a])]
    near = [[j for j in range(12) if abs(sum((x - y) ** 2 for x, y in zip(points[i], points[j])) - 4) < 1e-9]
            for i in range(12)]
    triangles = []
    for i, j, k in ((i, j, k) for i in range(12) for j in near[i] for k in near[j] if i < j < k and k in near[i]):
        a, b, c = points[i], points[j], points[k]
        out = (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]))
        triangles.append([i, j, k] if out > 0 else [i, k, j])
    for _ in range(halves):
        middles, finer = {}, []

        def middle(a, b):
            if (min(a, b), max(a, b)) not in middles:
                middles[min(a, b), max(a, b)] = len(points)
                points.append([(x + y) / 2 for x, y in zip(points[a], points[b])])
            return middles[min(a, b), max(a, b)]
        for a, b, c in triangles:
            d, e, f = middle(a, b), middle(b, c), middle(c, a)
            finer += [[a, d, f], [d, b, e], [f, e, c], [d, e, f]]
        triangles = finer
        points = [[x / hypot(*p) for x in p] for p in points]
    return [[round(r * x + high * noise(3 * i + k), 6) for k, x in enumerate(p)] for i, p in enumerate(points)], triangles


def noisy_ring(big, small, n, m, high):
    points, triangles = [], []
    for i in range(n):
        for j in range(m):
            a, b = 2 * pi * i / n, 2 * pi * j / m
            p = [(big + small * cos(b)) * cos(a), (big + small * cos(b)) * sin(a), small * sin(b)]
            points.append([round(x + high * noise(3 * (i * m + j) + k), 6) for k, x in enumerate(p)])
            c, d = (i + 1) % n * m, (j + 1) % m
            triangles += [[i * m + j, c + j, c + d], [i * m + j, c + d, i * m + d]]
    return points, triangles


def rough(mesh):
    """The root of the mean square of the angles between neighbours, in radians."""
    ups, sides = [], {}
    for number, t in enumerate(mesh[1]):
        a, b, c = (mesh[0][i] for i in t)
        u, v = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
        ups.append([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]])
        for k in range(3):
            sides.setdefault(tuple(sorted((t[k], t[(k + 1) % 3]))), []).append(number)
    total = 0
    for one, two in sides.values():
        a, b = ups[one], ups[two]
        total += acos(min(1, sum(x * y for x, y in zip(a, b)) / hypot(*a) / hypot(*b))) ** 2
    return sqrt(total / len(sides))


def kept(name, why, shape, high, way, rounds):
    """The volume of a noisy mesh, which the smooth one has to have as well. `calm`: it may be a tenth rougher than the
    mesh was before the noise. `shape` makes the mesh with noise of this height."""
    mesh, calm = shape(high), 1.1 * rough(shape(0))
    def volume(p):
        found = o.measure(sewn(p.points, p.tris))
        return {'volume': found['volume']}

    def by_hand(p):
        total = 0
        for t in p.tris:
            (a, b, c), (d, e, f), (g, h, i) = (p.points[k] for k in t)
            total += (a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)) / 6
        return {'volume': total}
    return Case('smooth_' + name, why,
                dict(points=mesh[0], tris=mesh[1], op='volume', halves=0, manner=way, rounds=rounds, sharp=180, calm=calm),
                occt=volume, scad='polyhedron(points, [for (t = tris) [t[0], t[2], t[1]]]);',
                scad_is=lambda m: {'volume': m.volume}, formula=by_hand)


def far_from(points, triangles, shape, fine):
    """The largest distance from a shape of a grid of points on triangles."""
    found = 0
    for t in triangles:
        a, b, c = (points[i] for i in t)
        grid = [[(a[k] * i + b[k] * j + c[k] * (fine - i - j)) / fine for k in range(3)]
                for i in range(fine + 1) for j in range(fine + 1 - i)]
        found = max(found, max(o.distances(shape, grid)))
    return found


def skin(points, triangles):
    return o.compound([o.polygon([points[i] for i in t]) for t in triangles])


def apart(name, why, a, b, there, back, fine=8):
    """Two meshes; the grid of the judge meets the place that lies farthest away."""
    def occt(p):
        one, two = (p.points, p.tris), (p.points2, p.tris2)
        return {'there': far_from(*one, skin(*two), p.fine), 'back': far_from(*two, skin(*one), p.fine)}
    return Case('apart_' + name, why, dict(points=a[0], tris=a[1], points2=b[0], tris2=b[1], op='apart', fine=fine),
                occt=occt, no_scad=CANNOT, formula=lambda p: {'there': there, 'back': back})


def tent(high, size=16):
    """A block whose top is a tent with its tip in the middle."""
    points, triangles = box([size, size, 10])
    tip = len(points)
    points = points + [[size / 2, size / 2, 10.0 + high]]
    a, b, c, d = SIDES[1]
    top = [[a, b, c], [a, c, d]]
    return points, [t for t in triangles if t not in top] + [[p, q, tip] for p, q in ((a, b), (b, c), (c, d), (d, a))]


def sheet(z, size=12):
    return [[0.0, 0.0, z], [size, 0.0, z], [size, size, z], [0.0, size, z]], [[0, 1, 2], [0, 2, 3]]


def crossing(p):
    """`judge.py` asks OpenCascade whether this shape crosses itself or its faces meet where they should not."""
    return sewn(p.points, p.tris)


def crowded(p):
    """The same question about the loose triangles, sewn: a third one at a side makes them no proper skin."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    sewing = BRepBuilderAPI_Sewing(1e-5)
    for tri in p.tris:
        sewing.Add(o.polygon([p.points[int(i)] for i in tri]))
    sewing.Perform()
    return sewing.SewedShape()


def rule(p):
    raise o.Refused('a rule of our own')


def refused(name, why, mesh, occt=rule, **asked):
    return Case(name, why, dict(points=mesh[0], tris=mesh[1], fewest=0, flat=1e-6, halves=0, sharp=40, **asked), occt=occt,
                no_scad='only OpenCascade can refuse' if occt is not rule else 'nobody else takes this word', refused=True)


CROSSED = heap(box([10, 10, 10]), box([10, 10, 10], [5, 4, 3]))
THREE = (box([16, 12, 9])[0] + [[8.0, -5.0, 4.0]], box([16, 12, 9])[1] + [[0, 1, 8]])

CASES = [
    fewer('block', 'A box of 768 triangles goes back to 12.', 'block'),
    fewer('angle', 'An L with an inner edge.', 'angle'),
    fewer('wedge', 'A sharp angle of 14 degrees: no point may slide around it.', 'wedge'),
    fewer('star', 'Five inner and five outer edges.', 'star', within=0.05),
    fewer('round', 'Sides that bend by 7.5 degrees are not kept as edges: the distance alone has to keep them.', 'round',
          halves=2, within=1e-5),
    fewer('frame', 'A hole through it stays a hole.', 'frame'),
    fewer('pipe', 'Bends of 15 degrees, outside and inside.', 'pipe', halves=2, within=1e-5),
    fewer('turned', 'No side lies along an axis, so every number is rounded.', 'turned'),
    fewer('gem', 'Eight slanted sides, four at each corner.', 'gem'),
    fewer('sheet', 'Both sides are nearer to each other than triangles are long.', 'sheet', halves=4, within=0.2),
    fewer('hollow', 'A hollow inside stays where it is.', 'hollow'),
    fewer('two', 'Two parts stay two.', 'two'),
    fewer('tiny', 'A box of a tenth of a millimetre.', 'tiny', within=1e-4),
    fewer('far', 'Thirty metres away from the middle.', 'far', flat=1e-5),
    fewer('nothing_to_do', 'The fewest triangles already.', 'angle', halves=0),
    refused('reduce_crossing', 'Two boxes through each other.', CROSSED, crossing, op='reduce', within=0.01),
    refused('reduce_three_at_a_side', 'A third triangle at a side.', THREE, crowded, op='reduce', within=0.01),
    refused('reduce_no_distance', 'A distance of 0.', box([16, 12, 9]), op='reduce', within=0),

    even('block', 'Twelve long triangles become a net of 2 mm.', 'block', 2, 25),
    even('angle', 'An inner edge.', 'angle', 1.5, 25),
    even('wedge', 'A corner of 14 degrees cannot have better triangles.', 'wedge', 1.5, 10),
    even('star', 'Pointed and inner corners.', 'star', 1.2, 20),
    even('round', 'Edges of 7.5 degrees are kept when they are asked for.', 'round', 1.3, 20, sharp=5),
    even('frame', 'A hole through it.', 'frame', 2, 25),
    even('pipe', 'Needles of a pipe, as other programs write them.', 'pipe', 1.5, 20, sharp=5),
    even('turned', 'No side lies along an axis.', 'turned', 1.5, 25),
    even('gem', 'Four slanted sides at each corner.', 'gem', 2, 25),
    even('hollow', 'A skin inside.', 'hollow', 2, 25),
    even('two', 'Two parts.', 'two', 1.5, 10),
    even('coarser', 'A net finer than asked becomes coarser.', 'block', 3, 20, halves=4),
    even('tiny', 'A box of a tenth of a millimetre.', 'tiny', 0.015, 20, within=1e-4),
    even('far', 'Thirty metres away from the middle.', 'far', 2, 25, flat=1e-5),
    refused('even_crossing', 'Two boxes through each other.', CROSSED, crossing, op='even', within=0.01, length=2, least=0),
    refused('even_no_length', 'Sides of length 0.', box([16, 12, 9]), op='even', within=0.01, length=0, least=0),

    smooth('stays_gentle', 'What is flat and sharp stays exactly.', 'angle', 'gentle', 20),
    smooth('stays_strong', 'The same with the strong way, on a pipe whose edges are kept.', 'pipe', 'strong', 20, halves=2,
           sharp=5),
    smooth('stays_flats', 'The same with the way for flat sides, turned.', 'turned', 'flats', 10),
    smooth('bumps_block', 'Bumps of 0.1 mm on all sides of a box go.', 'block', 'strong', 600, high=0.1),
    smooth('bumps_angle', 'Bumps beside an inner edge.', 'angle', 'strong', 600, high=0.05),
    smooth('bumps_frame', 'Bumps around a hole.', 'frame', 'strong', 600, high=0.05),
    smooth('bumps_gem', 'Bumps on slanted sides.', 'gem', 'strong', 600, high=0.1),
    smooth('bumps_hollow', 'Bumps on a skin outside and one inside.', 'hollow', 'strong', 600, high=0.05),
    smooth('bumps_two', 'Bumps on two parts: each keeps its own volume.', 'two', 'strong', 600, high=0.03),
    smooth('bumps_tiny', 'Bumps on a box of a tenth of a millimetre.', 'tiny', 'strong', 600, high=5e-4),
    kept('volume_ball', 'A noisy ball becomes smooth and keeps its volume.', lambda h: noisy_ball(10, 14, h), 0.2, 'gentle', 15),
    kept('volume_ball_strong', 'The strong way draws a ball together; its volume comes back.', lambda h: even_ball(10, 3, h),
         0.2, 'strong', 60),
    kept('volume_ring', 'A noisy ring.', lambda h: noisy_ring(12, 4, 36, 16, h), 0.4, 'gentle', 15),
    kept('volume_two', 'Two noisy balls of different sizes.',
         lambda h: heap(noisy_ball(6, 10, h), noisy_ball(3, 10, h / 2, (12, 0, 0))), 0.2, 'gentle', 15),
    refused('smooth_three_at_a_side', 'A third triangle at a side.', THREE, crowded, op='smooth', manner='gentle', rounds=5,
            high=0.0),
    refused('smooth_crossing', 'Two boxes through each other.', CROSSED, crossing, op='smooth', manner='gentle', rounds=5,
            high=0.0),

    apart('same', 'A mesh and itself.', box([16, 12, 9]), box([16, 12, 9]), 0, 0),
    apart('moved', 'A box moved by 3, 4 and 0: a corner lies farthest away, not the difference of the sides.',
          box([16, 12, 8]), box([16, 12, 8], [3, 4, 0]), 5, 5),
    apart('moved_away', 'A box beside another one.', box([4, 4, 4]), box([4, 4, 4], [10, 0, 0]), 10, 10),
    apart('gaps', 'A box in a larger one with gaps of 1, 2 and 3 mm: the middle of a side lies farther away than its corners.',
          box([16, 16, 16]), box([18, 20, 22], [-1, -2, -3]), 3, sqrt(14)),
    apart('tent', 'The tip of a tent over a flat top, and the middle below it.', box([16, 16, 10]), tent(6),
          6 * 8 / hypot(6, 8), 6),
    apart('part_gone', 'A part that is not there: one way it is far, the other way nothing.',
          heap(box([6, 6, 6]), box([2, 2, 2], [20, 0, 0])), box([6, 6, 6]), 16, 0),
    apart('sheets', 'Two open meshes, one above the other and larger.', sheet(0.0), sheet(3.0, 16), 3, sqrt(9 + 32)),
    apart('tiny', 'Boxes of a tenth of a millimetre, 0.01 mm apart.', box([0.1, 0.1, 0.1]), box([0.1, 0.1, 0.1], [0.01, 0, 0]),
          0.01, 0.01),
    apart('tiny_on_large', 'A dent of 0.02 mm in a side of 400 mm.', box([400, 400, 10]),
          (box([400, 400, 10])[0] + [[200.0, 200.0, 9.98]], tent(-0.02, 400)[1]), 0.02, 0.02),
    apart('far', 'Thirty metres away from the middle.', box([16, 12, 9], [30000, 0, 0]), box([16, 12, 9], [30000, 0, 2]), 2, 2),
    refused('apart_no_mesh', 'A mesh without triangles is near to nothing.', ([[0.0, 0.0, 0.0]], [[0, 0, 0]]),
            op='apart_empty'),
]
