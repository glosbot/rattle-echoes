# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repair a mesh: join points and seams, close holes, turn triangles, remove doubles, crumbs and self-crossings."""
from math import cos, pi, radians, sin

from OCP import gp

from judge import Case
import occt as o

# Our side reads only `points`, `tris` (the broken mesh, triangles looking outwards unless broken) and what the repair
# is asked to do: `near`, `gap`, `holes`, `inside`, `thin`, `crumbs`; `flat` is the distance for points in one plane
# when the result becomes a body. The judges build the clean solid that must come out, from parameters of their own.

SIDES = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]


def box(low, size):
    points = [[float(low[k] + (size[k] if i >> k & 1 else 0)) for k in range(3)] for i in range(8)]
    return points, [t for a, b, c, d in SIDES for t in ([a, b, c], [a, c, d])]


def turned_box(row):
    """Centre, size, a matrix of whole numbers and its divisor: the corners are whole numbers."""
    centre, size, m, d = row[:3], row[3:6], row[6:15], row[15]
    points, triangles = box([-s / 2 for s in size], size)
    return [[c + sum(m[3 * i + k] * p[k] for k in range(3)) / d for i, c in enumerate(centre)] for p in points], triangles


def prism(outline, z, h, cap):
    """Walls along a way that turns to the left, and both ends out of the triangles `cap` of its corners."""
    n = len(outline)
    points = [[*p, float(at)] for at in (z, z + h) for p in outline]
    triangles = []
    for a, b, c in cap:
        triangles += [[a, c, b], [n + a, n + b, n + c]]
    for i in range(n):
        j = (i + 1) % n
        triangles += [[i, j, n + j], [i, n + j, n + i]]
    return points, triangles


def heap(*meshes):
    points, triangles = [], []
    for p, t in meshes:
        triangles += [[i + len(points) for i in tri] for tri in t]
        points += p
    return points, triangles


def soup(mesh):
    """Every triangle with three points of its own, as in an STL file."""
    points = [list(mesh[0][i]) for t in mesh[1] for i in t]
    return points, [[3 * k, 3 * k + 1, 3 * k + 2] for k in range(len(mesh[1]))]


def jitter(mesh, by):
    """Each point a little beside its place, no farther than `by`, the same on every run."""
    moved = [[x + by / 2 * (((7 * i + 3 * k) % 5 - 2) / 2) for k, x in enumerate(p)] for i, p in enumerate(mesh[0])]
    return moved, mesh[1]


def turn_over(mesh, numbers):
    return mesh[0], [[a, c, b] if i in numbers else [a, b, c] for i, (a, b, c) in enumerate(mesh[1])]


def without(mesh, numbers):
    return mesh[0], [t for i, t in enumerate(mesh[1]) if i not in numbers]


def doubled(mesh, same, other):
    """Some triangles once more, the same way or turned."""
    extra = [list(mesh[1][i]) for i in same] + [[mesh[1][i][0], mesh[1][i][2], mesh[1][i][1]] for i in other]
    return mesh[0], mesh[1] + extra


def broken(mesh, near=1e-5, gap=1e-3, holes='flat', inside='positive', thin=1e-6, crumbs=0.0, flat=1e-6, **more):
    return dict(points=mesh[0], tris=mesh[1], near=near, gap=gap, holes=holes, inside=inside, thin=thin,
                crumbs=crumbs, flat=flat, **more)


def sewn(points, triangles):
    """The solid that OpenCascade sews out of loose triangles."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Sewing
    from OCP.ShapeFix import ShapeFix_Solid
    from OCP.TopAbs import TopAbs_SHELL
    sewing = BRepBuilderAPI_Sewing(1e-5)
    for tri in triangles:
        sewing.Add(o.polygon([points[int(i)] for i in tri]))
    sewing.Perform()
    found = [ShapeFix_Solid().SolidFromShell(s) for s in o.parts(sewing.SewedShape(), TopAbs_SHELL)]
    return found[0] if len(found) == 1 else o.compound(found)


def tilted(row):
    centre, size, m, d = row[:3], row[3:6], row[6:15], row[15]
    change = gp.gp_Trsf()
    change.SetValues(*[x for i in range(3) for x in (*[m[3 * i + k] / d for k in range(3)], centre[i])])
    return o.placed(o.box(size, [-s / 2 for s in size]), change)


TILTS = '''module t(r) { d = r[15];
  multmatrix([[r[6] / d, r[7] / d, r[8] / d, r[0]], [r[9] / d, r[10] / d, r[11] / d, r[1]],
              [r[12] / d, r[13] / d, r[14] / d, r[2]]]) cube([r[3], r[4], r[5]], center = true); }
'''
PRISM = '''module prism(way, z0, z1) { n = len(way);
  polyhedron(concat([for (p = way) [p[0], p[1], z0]], [for (p = way) [p[0], p[1], z1]]),
             concat([[for (i = [0 : n - 1]) i], [for (i = [n - 1 : -1 : 0]) n + i]],
                    [for (i = [0 : n - 1]) [i, n + i, n + (i + 1) % n, (i + 1) % n]])); }
'''


def straight(outline, h, z=0):
    return o.moved(o.extrude(o.polygon(outline), h), (0, 0, z))


THIRDS = [2, -1, 2, 2, 2, -1, -1, 2, 2, 3]
SEVENTHS = [2, 3, 6, 3, -6, 2, 6, 2, -3, 7]
ONE = [0, 0, 0, 12, 18, 24, *THIRDS]
TWO = [[0, 0, 0, 24, 18, 12, *THIRDS], [6, 3, 2, 14, 14, 14, *SEVENTHS]]
L = [[0, 0], [20, 0], [20, 8], [8, 8], [8, 18], [0, 18]]
L_CAP = [[3, 4, 5], [3, 5, 0], [3, 0, 1], [3, 1, 2]]
L_VOLUME = (20 * 8 + 8 * 10) * 6
SIZE = [16, 12, 9]


def ring_of(radius, n):
    return [[radius * cos(radians(360 * i / n)), radius * sin(radians(360 * i / n))] for i in range(n)]


OUTER, INNER, AROUND = ring_of(10, 12), ring_of(7, 12), 12 * sin(2 * pi / 12) / 2


def pipe(outer, inner, h):
    """Both walls of a tube, without the rings at its ends; the inner one looks to the axis."""
    n = len(outer)
    walls = [prism(outer, 0, h, []), prism(inner, 0, h, [])]
    return heap(walls[0], turn_over(walls[1], set(range(2 * n))))


def clean_box(size=SIZE, at=(0, 0, 0)):
    return dict(occt=lambda p: o.box(size, at), scad='translate(%s) cube(%s);' % (list(at), list(size)),
                formula=lambda p: {'volume': size[0] * size[1] * size[2], 'bodies': 1, 'faces': 6})


def tilted_case(name, why, mesh, sew=False, **more):
    occt = (lambda p: sewn(p.points, p.tris)) if sew else (lambda p: tilted(p.row))
    return Case(name, why, broken(mesh, row=ONE, **more), occt=occt, scad=TILTS + 't(row);',
                formula=lambda p: {'volume': 12 * 18 * 24, 'bodies': 1, 'faces': 6})


def l_case(name, why, mesh, **more):
    return Case(name, why, broken(mesh, way=L, **more), occt=lambda p: straight(p.way, 6),
                scad=PRISM + 'prism(way, 0, 6);',
                formula=lambda p: {'volume': L_VOLUME, 'bodies': 1, 'faces': 8})


def split_box(shift):
    """A box of 20 x 10 x 6 in two open halves. The left one has a corner more in the middle of each side of the seam,
    and the right one stands `shift` farther along x."""
    ends = [[0, 0], [10, 0], [10, 6], [0, 6]]                       # y, z around the seam
    points, triangles = [], []

    def face(corners):
        base = len(points)
        points.extend([[float(x) for x in c] for c in corners])
        triangles.extend([base, base + i, base + i + 1] for i in range(1, len(corners) - 1))
    for i in range(4):
        (a, b), (c, d) = ends[i], ends[(i + 1) % 4]
        middle = [10, (a + c) / 2, (b + d) / 2]
        face([[0, a, b], [10, a, b], middle, [10, c, d], [0, c, d]])
        face([[10 + shift, a, b], [20, a, b], [20, c, d], [10 + shift, c, d]])
    face([[0, *p] for p in ends[::-1]])
    face([[20, *p] for p in ends])
    return points, triangles


def with_sliver():
    """A box with a point beside one upper edge, 1e-8 mm into the top: a triangle with hardly a height, and one with
    two corners in one place."""
    points, triangles = box([0, 0, 0], SIZE)
    a, b, c, d = SIDES[1]                                           # the top, from above counter-clockwise
    top = [[a, b, c], [a, c, d]]
    m = len(points)
    points = points + [[SIZE[0] / 2, 1e-8, float(SIZE[2])]]
    kept = [t for t in triangles if t not in top]
    return points, kept + [[a, b, m], [a, m, c], [m, b, c], [a, c, d], [a, a, b]]


CRUMB = ([[40, 0, 0], [40.1, 0, 0], [40, 0.1, 0], [40, 0, 0.1]], [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]])
CRUMB2 = ([[c + 5 for c in p] for p in CRUMB[0]], CRUMB[1])
MESS = doubled(without(turn_over(soup(box([0, 0, 0], SIZE)), {1, 6, 9}), {4}), [2], [7])

CASES = [
    tilted_case('loose_triangles', 'Every triangle of a turned box has points of its own.', soup(turned_box(ONE)),
                sew=True),
    tilted_case('points_beside', 'Loose triangles whose points are up to 1e-6 mm beside their places.',
                jitter(soup(turned_box(ONE)), 1e-6), flat=1e-5),
    tilted_case('turned_triangles', 'Five triangles look inwards; OpenCascade sews the same ones.',
                turn_over(turned_box(ONE), {0, 3, 4, 8, 11}), sew=True),
    l_case('missing_triangle', 'One triangle of the top of an L is gone.', without(prism(L, 0, 6, L_CAP), {1})),
    l_case('inside_out', 'Every triangle looks inwards.', turn_over(prism(L, 0, 6, L_CAP), set(range(20)))),
    Case('missing_side', 'A whole side of a box is gone: a flat hole with four corners.',
         broken(without(box([0, 0, 0], SIZE), {6, 7})), **clean_box()),
    Case('two_holes', 'Two opposite sides are gone: two flat holes.',
         broken(without(box([0, 0, 0], SIZE), {0, 1, 2, 3})), **clean_box()),
    Case('open_pipe', 'A pipe of twelve sides without the rings at its ends: each end becomes a ring, not two lids.',
         broken(pipe(OUTER, INNER, 15), outer=OUTER, inner=INNER),
         occt=lambda p: o.cut(straight(p.outer, 15), straight(p.inner, 17, -1)),
         scad=PRISM + 'difference() { prism(outer, 0, 15); prism(inner, -1, 16); }',
         formula=lambda p: {'volume': AROUND * (100 - 49) * 15, 'bodies': 1, 'faces': 26}),
    Case('doubled_triangles', 'Triangles that are there twice, some of them turned.',
         broken(doubled(box([0, 0, 0], SIZE), [0, 5, 5], [2, 9])), **clean_box()),
    Case('crumbs', 'Two specks beside a box go.',
         broken(heap(box([0, 0, 0], SIZE), CRUMB, CRUMB2), crumbs=0.01), **clean_box()),
    Case('crossing_parts', 'Two turned boxes that cross each other become one skin.',
         broken(heap(*map(turned_box, TWO)), tilts=TWO), occt=lambda p: o.join(*map(tilted, p.tilts)),
         scad=TILTS + 'union() { t(tilts[0]); t(tilts[1]); }'),
    Case('part_within', 'A box inside another one, looking the same way, has a skin that goes.',
         broken(soup(heap(box([0, 0, 0], SIZE), box([3, 3, 3], [4, 4, 4])))), **clean_box()),
    Case('hollow_stays', 'A box inside another one that looks inwards is a hollow and stays one.',
         broken(soup(heap(box([0, 0, 0], SIZE), turn_over(box([3, 3, 3], [4, 4, 4]), set(range(12)))))),
         occt=lambda p: o.cut(o.box(SIZE), o.box([4, 4, 4], [3, 3, 3])),
         scad='difference() { cube([16, 12, 9]); translate([3, 3, 3]) cube(4); }',
         formula=lambda p: {'volume': 16 * 12 * 9 - 64, 'cavities': 1, 'faces': 12}),
    Case('seam_between_halves', 'Two halves whose seam has corners on one side only, 2e-7 mm apart.',
         broken(split_box(2e-7), flat=1e-6), **clean_box([20, 10, 6])),
    Case('thin_triangles', 'A triangle with a height of 1e-8 mm and one with two equal corners.',
         broken(with_sliver()), **clean_box()),
    Case('several_faults', 'Loose triangles, some turned, one missing and two doubled, all at once.',
         broken(MESS), **clean_box()),
]
