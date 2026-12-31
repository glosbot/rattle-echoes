# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The convex hull of flat bodies and of points, against `hull()` of OpenSCAD."""
import math

from judge import Case

NO_OCCT = 'OpenCascade has no convex hull'


def case(name, why, word, rows, scad):
    return Case(name, why, dict(shape=word, rows=[list(map(float, r)) for r in rows]), scad=scad, no_occt=NO_OCCT)


BOXES = 'hull() for (b = rows) translate([b[0], b[1], b[2]]) cube([b[3] - b[0], b[4] - b[1], b[5] - b[2]]);'
PRISM = ('hull() linear_extrude(rows[0][0]) polygon([for (i = [1:len(rows) - 1]) [rows[i][0], rows[i][1]]]);')

def star(n, big, small):
    return [(r * math.cos(math.pi * i / n), r * math.sin(math.pi * i / n))
            for i in range(2 * n) for r in [big if i % 2 == 0 else small]]


def cloud(count, seed, scale):
    found, x = [], seed
    for _ in range(count):
        row = []
        for _ in range(3):
            x = (x * 48271) % 2147483647
            row.append(round(x / 2147483647 * scale, 3))
        found.append(row)
    return found


def clouded(rows):
    """A hull of points: cubes of 1 nm would be rounded away, so each point is a corner of a polyhedron with faces that
    do not matter to hull()."""
    n = len(rows)
    faces = [[0, i, i + 1] for i in range(1, n - 1)]
    return 'hull() polyhedron(points=rows, faces=%s);' % faces


CASES = [
    case('two_blocks', 'Two blocks apart: the hull spans them.', 'boxes',
         [(0, 0, 0, 10, 10, 10), (20, 5, 3, 30, 25, 8)], BOXES),
    case('table', 'A top on a leg: the hull fills the room under the ledge.', 'boxes',
         [(0, 0, 20, 30, 30, 25), (10, 10, 0, 20, 20, 20.5)], BOXES),
    case('cross', 'Three bars through one block: an octahedron-like hull.', 'boxes',
         [(-10, -1, -1, 10, 1, 1), (-1, -10, -1, 1, 10, 1), (-1, -1, -10, 1, 1, 10)], BOXES),
    case('stairs', 'Steps: many points on the planes of the hull.', 'boxes',
         [(0, 0, 0, 10, 10, 2), (2, 0, 1, 10, 10, 4), (4, 0, 3, 10, 10, 6), (6, 0, 5, 10, 10, 8)], BOXES),
    case('thin_plate', 'A plate of 0.01 mm with a post.', 'boxes',
         [(0, 0, 0, 100, 80, 0.01), (45, 35, 0.005, 55, 45, 20)], BOXES),
    case('flush', 'Blocks that share sides: coplanar faces of the hull.', 'boxes',
         [(0, 0, 0, 10, 10, 5), (0, 0, 4, 10, 4, 12), (0, 6, 4, 10, 10, 12)], BOXES),
    case('l_prism', 'A prism of an L: the hull closes the corner.', 'prism',
         [(20,)] + [(0, 0), (40, 0), (40, 5), (5, 5), (5, 30), (0, 30)], PRISM),
    case('star_prism', 'A prism of a star: its hull is a prism of a pentagon.', 'prism',
         [(8,)] + star(5, 10, 4), PRISM),
    case('comb', 'A prism with teeth: the hull is flat across their ends.', 'prism',
         [(3,)] + [(0, 0), (30, 0), (30, 10), (25, 10), (25, 2), (20, 2), (20, 10), (15, 10), (15, 2), (10, 2),
                   (10, 10), (5, 10), (5, 2), (0, 2)], PRISM),
    case('tetrahedron', 'Four points.', 'points', [(0, 0, 0), (10, 0, 0), (0, 10, 0), (0, 0, 10)],
         clouded([(0, 0, 0)] * 4)),
    case('cloud', 'Fourteen points anywhere.', 'points', cloud(14, 3, 20.0), clouded(cloud(14, 3, 20.0))),
    case('flat_cloud', 'Points in a slab.', 'points', [(x, y, z / 2) for x, y, z in cloud(12, 11, 10.0)],
         clouded(cloud(12, 11, 10.0))),
]
