# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Join, cut and intersect meshes that are not clean: they cross themselves, overlap, touch or lie in each other."""
from math import cos, radians, sin

from OCP import gp

from judge import Case
import occt as o

# Our side reads only the meshes: `count` of them, the points `p1`, `p2`, ... and the triangles `t1`, `t2`, ..., which
# look outwards. `op` is what is done with them (join, cut: the first without the others, common), `inside` what counts as
# the inside (positive, odd) and `near` the distance for points in one plane when the result becomes a body.
# The judges build the true solid from solids of their own, and do not read the triangles except where they sew them.

SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]


def box(low, size):
    points = [[float(low[k] + (size[k] if i >> k & 1 else 0)) for k in range(3)] for i in range(8)]
    return points, [t for a, b, c, d in SIDES for t in ([a, b, c], [a, c, d])]


def prism(outline, z, h):
    """Walls along a closed way, which may cross itself, and on each end a fan from the middle of its corners."""
    n = len(outline)
    mid = [sum(p[k] for p in outline) / n for k in (0, 1)]
    points = [[*p, float(at)] for at in (z, z + h) for p in outline] + [[*mid, float(z)], [*mid, float(z + h)]]
    triangles = []
    for i in range(n):
        j = (i + 1) % n
        triangles += [[2 * n, j, i], [2 * n + 1, n + i, n + j], [i, j, n + j], [i, n + j, n + i]]
    return points, triangles


def tetrahedron(corners):
    a, b, c, d = [[float(x) for x in p] for p in corners]
    u, v, w = ([p[k] - a[k] for k in range(3)] for p in (b, c, d))
    if (u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0])
            + u[2] * (v[0] * w[1] - v[1] * w[0])) < 0:
        b, c = c, b
    return [a, b, c, d], [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]]


def heap(*meshes):
    points, triangles = [], []
    for p, t in meshes:
        triangles += [[i + len(points) for i in tri] for tri in t]
        points += p
    return points, triangles


def inwards(mesh):
    return mesh[0], [[a, c, b] for a, b, c in mesh[1]]


def flap(mesh, number):
    """One triangle twice more, once each way: the mesh stays closed."""
    a, b, c = mesh[1][number]
    return mesh[0], mesh[1] + [[a, b, c], [a, c, b]]


def given(op, meshes, inside='positive', near=1e-6, **more):
    found = dict(op=op, inside=inside, near=near, count=len(meshes))
    for i, (points, triangles) in enumerate(meshes, 1):
        found['p%d' % i], found['t%d' % i] = points, triangles
    found.update(more)
    return found


def sewn(points, triangles):
    """The solids that OpenCascade sews out of loose triangles."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.ShapeFix import ShapeFix_Solid
    from OCP.TopAbs import TopAbs_SHELL
    sewing = BRepBuilderAPI_Sewing(1e-6)
    for tri in triangles:
        sewing.Add(o.polygon([points[int(i)] for i in tri]))
    sewing.Perform()
    found = [ShapeFix_Solid().SolidFromShell(s) for s in o.parts(sewing.SewedShape(), TopAbs_SHELL)]
    return found[0] if len(found) == 1 else o.compound(found)


def corners(row):
    """A box turned by a matrix of whole numbers divided by `row[15]`: rows of centre, size, matrix and that divisor.

    With sizes that the divisor fits into, the corners are whole numbers: no judge has to round them.
    """
    centre, size, m, d = row[:3], row[3:6], row[6:15], row[15]
    points, _ = box([-s / 2 for s in size], size)
    return [[c + sum(m[3 * i + k] * p[k] for k in range(3)) / d for i, c in enumerate(centre)] for p in points]


def turned_box(row):
    return corners(row), box([0, 0, 0], [1, 1, 1])[1]


def tilted(row):
    centre, size, m, d = row[:3], row[3:6], row[6:15], row[15]
    shape = o.box(size, [-s / 2 for s in size])
    change = gp.gp_Trsf()
    change.SetValues(*[x for i in range(3) for x in (*[m[3 * i + k] / d for k in range(3)], centre[i])])
    return o.placed(shape, change)


# `boxes`: rows of corner and size. `tilts`: rows as `corners` reads them.
BOXES = 'module b(r) { translate([r[0], r[1], r[2]]) cube([r[3], r[4], r[5]]); }\n'
TILTS = '''module t(r) { d = r[15];
  multmatrix([[r[6] / d, r[7] / d, r[8] / d, r[0]], [r[9] / d, r[10] / d, r[11] / d, r[1]],
              [r[12] / d, r[13] / d, r[14] / d, r[2]]]) cube([r[3], r[4], r[5]], center = true); }
'''
# A prism between two heights over a way that turns to the left, as a solid of its own corners.
PRISM = '''module prism(way, z0, z1) { n = len(way);
  polyhedron(concat([for (p = way) [p[0], p[1], z0]], [for (p = way) [p[0], p[1], z1]]),
             concat([[for (i = [0 : n - 1]) i], [for (i = [n - 1 : -1 : 0]) n + i]],
                    [for (i = [0 : n - 1]) [i, n + i, n + (i + 1) % n, (i + 1) % n]])); }
'''
JOIN_BOXES = BOXES + 'union() for (r = boxes) b(r);'


def low(row):
    return o.box(row[3:], row[:3])


def of_boxes(op, rows):
    """One case of axis boxes: `rows` holds for each mesh the list of its boxes."""
    return given(op, [heap(*[box(r[:3], r[3:]) for r in part]) for part in rows],
                 boxes=[r for part in rows for r in part])


def join_case(name, why, rows, **more):
    return Case(name, why, of_boxes('join', [rows]), occt=lambda p: o.join(*map(low, p.boxes)), scad=JOIN_BOXES, **more)


# Where two bodies touch along a line, each judge keeps one edge there for both, ours has one for each. So the edges
# differ by design (as for `touch` in boolean-trials-more.py). Such a case counts no edges, and its faces by hand.
LINE = 'bodies that touch along a line share that edge for the judges and not for us'


def all_but_counts(m):
    return {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}


STAR = [[20 * cos(radians(90 + 144 * k)), 20 * sin(radians(90 + 144 * k))] for k in range(5)]
INNER = 20 * cos(radians(72)) / cos(radians(36))
TEN = [[(20 if k % 2 == 0 else INNER) * cos(radians(90 + 36 * k)),
        (20 if k % 2 == 0 else INNER) * sin(radians(90 + 36 * k))] for k in range(10)]
CORE = TEN[1::2]
STAR_AREA = 5 * 20 * INNER * sin(radians(36))
CORE_AREA = 2.5 * INNER ** 2 * sin(radians(72))


def straight(outline, h, z=0):
    return o.moved(o.extrude(o.polygon(outline), h), (0, 0, z))


GRID = [[float(i), float(j), ((i * j) % 3) * 0.25 + k, 1.25, 1.25, 1.25]
        for i in range(4) for j in range(4) for k in range(2)]
THIRDS = [2, -1, 2, 2, 2, -1, -1, 2, 2, 3]
SEVENTHS = [2, 3, 6, 3, -6, 2, 6, 2, -3, 7]
TILTS2 = [[0, 0, 0, 24, 18, 12, *THIRDS], [6, 3, 2, 14, 14, 14, *SEVENTHS]]
THREE = [[0, 0, 0, 12, 12, 12, *THIRDS], [0, 0, 0, 14, 14, 14, *SEVENTHS]]
TETRA = [[[0, 0, 0], [12, 0, 1], [2, 11, 0], [3, 2, 10]], [[5, -3, -2], [9, 9, 3], [-4, 5, 4], [6, 4, 11]]]


def tetra_case(name, why, op):
    meshes = [tetrahedron(t) for t in TETRA]
    kind = {'join': o.join, 'cut': o.cut, 'common': o.common}[op]
    scad = '%s() { polyhedron(p1, [for (f = t1) [f[0], f[2], f[1]]]); polyhedron(p2, [for (f = t2) [f[0], f[2], f[1]]]); }'
    scad = scad % {'join': 'union', 'cut': 'difference', 'common': 'intersection'}[op]
    return Case(name, why, given(op, meshes), occt=lambda p: kind(sewn(p.p1, p.t1), sewn(p.p2, p.t2)), scad=scad)


THIN = 2.0 ** -13
TINY = 2.0 ** -6
OVER = [[0, 0, 0, 10, 10, 10], [6, 4, 3, 10, 10, 10]]
def shifted(by):
    return [[*[x + b for x, b in zip(r, by)], *r[3:]] for r in TILTS2]


def far_case(name, why, by, **more):
    rows = shifted(by)
    return Case(name, why, given('cut', [turned_box(r) for r in rows], tilts=rows),
                occt=lambda p: o.cut(*map(tilted, p.tilts)), **more)

CASES = [
    join_case('overlap_in_one_mesh', 'Two boxes that cross each other in one mesh become one body.', OVER,
              formula=lambda p: {'volume': 2000 - 4 * 6 * 7, 'bodies': 1}),
    join_case('part_inside', 'A box right inside another one in the same mesh vanishes.',
              [[0, 0, 0, 20, 20, 20], [5, 6, 7, 4, 5, 6]],
              formula=lambda p: {'volume': 8000, 'faces': 6, 'bodies': 1, 'cavities': 0}),
    Case('hollow_part', 'A box inside another one that looks inwards is a hollow, and stays one.',
         given('join', [heap(box([0, 0, 0], [20, 20, 20]), inwards(box([5, 6, 7], [4, 5, 6])))]),
         occt=lambda p: o.cut(o.box([20, 20, 20]), o.box([4, 5, 6], [5, 6, 7])),
         scad='difference() { cube(20); translate([5, 6, 7]) cube([4, 5, 6]); }',
         formula=lambda p: {'volume': 8000 - 120, 'cavities': 1, 'faces': 12}),
    Case('doubled_triangle', 'A side triangle that is there three times, once inside out, changes nothing.',
         given('cut', [flap(box([0, 0, 0], [12, 10, 8]), 3), box([4, 3, 5], [4, 4, 5])]),
         occt=lambda p: o.cut(o.box([12, 10, 8]), o.box([4, 4, 5], [4, 3, 5])),
         scad='difference() { cube([12, 10, 8]); translate([4, 3, 5]) cube([4, 4, 5]); }',
         formula=lambda p: {'volume': 960 - 48}),
    join_case('same_box_twice', 'A box that is in the mesh twice is one box.', [[1, 2, 3, 7, 6, 5]] * 2,
              formula=lambda p: {'volume': 210, 'area': 214, 'faces': 6}),
    join_case('sides_in_one_plane', 'Sides that lie in one plane and cover each other in part.',
              [[0, 0, 0, 10, 10, 5], [5, 5, 0, 10, 10, 5]],
              formula=lambda p: {'volume': 875, 'faces': 10, 'bodies': 1}),
    join_case('touch_face', 'Two boxes that share a part of a face become one.',
              [[0, 0, 0, 10, 10, 10], [10, 2, 3, 5, 4, 4]],
              formula=lambda p: {'volume': 1080, 'bodies': 1, 'faces': 11}),
    join_case('touch_edge', 'Two boxes that touch along one edge only stay two.',
              [[0, 0, 0, 10, 10, 10], [10, 10, 2, 5, 5, 5]], pieces=LINE, scad_is=all_but_counts,
              formula=lambda p: {'volume': 1125, 'bodies': 2, 'faces': 12}),
    join_case('touch_corner', 'Two boxes that touch in one corner only stay two.',
              [[0, 0, 0, 10, 10, 10], [10, 10, 10, 5, 5, 5]],
              formula=lambda p: {'volume': 1125, 'bodies': 2, 'faces': 12}),
    Case('tilted_cut', 'Two boxes turned at odd angles, one cut from the other.',
         given('cut', [turned_box(r) for r in TILTS2], tilts=TILTS2),
         occt=lambda p: o.cut(*map(tilted, p.tilts)), scad=TILTS + 'difference() { t(tilts[0]); t(tilts[1]); }'),
    Case('tilted_common', 'Two boxes turned at odd angles, what they share.',
         given('common', [turned_box(r) for r in TILTS2], tilts=TILTS2),
         occt=lambda p: o.common(*map(tilted, p.tilts)), scad=TILTS + 'intersection() { t(tilts[0]); t(tilts[1]); }'),
    Case('star_solid', 'A prism over a five point star whose walls cross each other: what it goes around is inside.',
         given('join', [prism(STAR, 0, 6)], ten=TEN, high=6), occt=lambda p: straight(p.ten, p.high),
         scad=PRISM + 'prism(ten, 0, high);', formula=lambda p: {'volume': STAR_AREA * 6, 'bodies': 1}),
    Case('star_odd', 'The same star counted odd: the middle that it goes around twice is empty, five tips stay.',
         given('join', [prism(STAR, 0, 6)], inside='odd', ten=TEN, core=CORE, high=6),
         occt=lambda p: o.cut(straight(p.ten, p.high), straight(p.core, p.high + 2, -1)),
         scad=PRISM + 'difference() { prism(ten, 0, high); prism(core, -1, high + 1); }',
         pieces=LINE, scad_is=all_but_counts,
         formula=lambda p: {'volume': (STAR_AREA - CORE_AREA) * 6, 'bodies': 5, 'faces': 25}),
    join_case('heap_of_boxes', '32 small boxes in one heap, each cutting into its neighbours.', GRID),
    Case('takes_everything', 'A tool that covers all of the mesh: nothing is left.',
         given('cut', [heap(*[box(r[:3], r[3:]) for r in OVER]), box([-1, -1, -1], [20, 20, 20])]),
         occt=lambda p: o.cut(o.join(o.box([10, 10, 10]), o.box([10, 10, 10], [6, 4, 3])),
                              o.box([20, 20, 20], [-1, -1, -1])),
         scad='''difference() { union() { cube(10); translate([6, 4, 3]) cube(10); }
                 translate([-1, -1, -1]) cube(20); }'''),
    Case('nothing_shared', 'Two meshes apart from each other have nothing in common.',
         given('common', [box([0, 0, 0], [5, 5, 5]), box([6, 0, 0], [5, 5, 5])]),
         occt=lambda p: o.common(o.box([5, 5, 5]), o.box([5, 5, 5], [6, 0, 0])),
         scad='intersection() { cube(5); translate([6, 0, 0]) cube(5); }'),
    Case('hair_thin_wall', 'A cut that leaves a wall of 1/8192 mm.',
         given('cut', [box([0, 0, 0], [10, 8, 6]), box([THIN, -1, 1], [12, 10, 4])], near=1e-7, wall=THIN),
         occt=lambda p: o.cut(o.box([10, 8, 6]), o.box([12, 10, 4], [p.wall, -1, 1])),
         scad='difference() { cube([10, 8, 6]); translate([wall, -1, 1]) cube([12, 10, 4]); }',
         formula=lambda p: {'volume': 480 - (10 - THIN) * 32, 'bodies': 1}),
    Case('tiny_on_huge', 'A cube of 1/64 mm that stands half in the side of one of 1000 mm.',
         given('join', [box([0, 0, 0], [1000, 1000, 1000]), box([1000 - TINY / 2, 500, 500], [TINY] * 3)],
               near=1e-7, small=TINY),
         occt=lambda p: o.join(o.box([1000] * 3), o.box([p.small] * 3, [1000 - p.small / 2, 500, 500])),
         scad='union() { cube(1000); translate([1000 - small / 2, 500, 500]) cube(small); }',
         formula=lambda p: {'faces': 11, 'bodies': 1}),
    far_case('far_away', 'Turned boxes 30 metres from the origin keep their digits.', [3e4, -3e4, 3e4],
             scad=TILTS + 'difference() { t(tilts[0]); t(tilts[1]); }'),
    far_case('very_far_away', 'The same 100 metres from the origin.', [1e5, -1e5, 1e5],
             no_scad='the judge measures OpenSCAD only inside a cube of 65536 mm around the origin'),
    Case('two_tools', 'A heap of two crossing boxes without two tools that cross each other.',
         given('cut', [heap(box([0, 0, 0], [20, 10, 8]), box([8, 6, 0], [6, 14, 8])),
                       box([2, 2, -1], [10, 10, 10]), box([9, 4, 3], [13, 4, 9])]),
         occt=lambda p: o.cut(o.join(o.box([20, 10, 8]), o.box([6, 14, 8], [8, 6, 0])),
                              o.box([10, 10, 10], [2, 2, -1]), o.box([13, 4, 9], [9, 4, 3])),
         scad='''difference() { union() { cube([20, 10, 8]); translate([8, 6, 0]) cube([6, 14, 8]); }
                 translate([2, 2, -1]) cube(10); translate([9, 4, 3]) cube([13, 4, 9]); }'''),
    Case('common_of_three', 'What three meshes share, two of them turned.',
         given('common', [box([-6, -6, -6], [12, 12, 12])] + [turned_box(r) for r in THREE], tilts=THREE),
         occt=lambda p: o.common(o.box([12] * 3, [-6] * 3), *map(tilted, p.tilts)),
         scad=TILTS + 'intersection() { cube(12, center = true); t(tilts[0]); t(tilts[1]); }'),
    tetra_case('sewn_join', 'Two tetrahedra that run through each other, joined; OpenCascade sews them.', 'join'),
    tetra_case('sewn_cut', 'One tetrahedron without the other; OpenCascade sews them.', 'cut'),
    tetra_case('sewn_common', 'What two tetrahedra share; OpenCascade sews them.', 'common'),
]
