# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sketch, copies: rows, grids and rings of holes, polygons, offsets and mirrored outlines, as plates of 1 mm."""
from math import cos, pi, radians, sin

from judge import Case
from occt import Refused, box, cut, cylinder, disc, extrude, join, measure, mirrored, polygon

# The place of every hole of a grid, a ring and so on is what the solver has to find. `turn` is the moment of inertia
# about the axis through the centre: it changes when a hole is somewhere else. `out` are the copies that are left out.


def told(shape):
    m = measure(shape)
    return {'area': m['volume'], 'x': m['centre'][0], 'y': m['centre'][1], 'turn': m['inertia'][2]}


def plate(size, at=(0, 0)):
    return box((size[0], size[1], 1), (at[0], at[1], 0))


def hole(r, x, y):
    return cylinder(r, 1, (x, y, 0))


def grid(p):
    """Holes from `first` on, `count` along x and y, turned by `angle` around the first one."""
    a, holes = radians(p.angle), []
    for i in range(p.count[0]):
        for k in range(p.count[1]):
            if i + k * p.count[0] not in p.out:
                x, y = i * p.step[0], k * p.step[1]
                holes.append(hole(p.r, p.first[0] + x * cos(a) - y * sin(a), p.first[1] + x * sin(a) + y * cos(a)))
    return told(cut(plate(p.size), *holes))


GRID = '''difference() { cube([size[0], size[1], 1]);
  for (i = [0:count[0] - 1], k = [0:count[1] - 1]) if (len(search(i + k * count[0], out)) == 0)
    translate([first[0], first[1], -1]) rotate(angle) translate([i * step[0], k * step[1], 0]) cylinder(r = r, h = 3); }'''


def ring(p):
    """Holes around `centre`, the first one at `first` degrees, each `step` degrees further."""
    x, y = p.centre
    holes = [hole(p.r, x + p.ring * cos(radians(p.first + i * p.step)), y + p.ring * sin(radians(p.first + i * p.step)))
             for i in range(p.count) if i not in p.out]
    return told(cut(plate(p.size), *holes))


RING = '''difference() { cube([size[0], size[1], 1]);
  for (i = [0:count - 1]) if (len(search(i, out)) == 0)
    translate([centre[0], centre[1], -1]) rotate(first + i * step) translate([ring, 0, 0]) cylinder(r = r, h = 3); }'''


def corners(p):
    if p.count < 3:
        raise Refused('a polygon needs three corners')
    x, y = p.centre
    return [(x + p.r * cos(radians(p.first + 360 * i / p.count)), y + p.r * sin(radians(p.first + 360 * i / p.count)))
            for i in range(p.count)]


def regular(p):
    return told(extrude(polygon(corners(p)), 1))


POLYGON = 'translate([centre[0], centre[1], 0]) rotate(first) cylinder(r = r, h = 1, $fn = count);'


def area_of(p):
    """A regular polygon around its centre: n r^2 sin(2 pi / n) / 2, and n r^4 sin(a) (2 + cos(a)) / 12."""
    a, n, r = 2 * pi / p.count, p.count, p.r
    return {'area': n * r ** 2 * sin(a) / 2, 'x': p.centre[0], 'y': p.centre[1],
            'turn': n * r ** 4 * sin(a) * (2 + cos(a)) / 12}


def triangle_beside(p):
    """Every side of a triangle moves outwards by d: the corners go out along the halves of the angles."""
    x, y = p.size
    long = (x * x + y * y) ** 0.5
    a, b = p.d * (1 + x / long) / (y / long), p.d * (1 + y / long) / (x / long)
    return told(extrude(polygon([(-p.d, -p.d), (x + a, -p.d), (-p.d, y + b)]), 1))


def slot_beside(p):
    """A slot whose outline goes outwards by d."""
    r = p.r + p.d
    return told(join(plate((p.length, 2 * r), (0, -r)), hole(r, 0, 0), hole(r, p.length, 0)))


def half_plate(p):
    """One half of a plate with a hole, and its mirrored copy at the line through the origin with this angle."""
    a = radians(p.angle)
    half = extrude(polygon(p.outline), 1)
    half = cut(half, hole(p.r, *p.hole))
    return told(join(half, mirrored(half, (-sin(a), cos(a), 0))))


def case(name, why, how, occt, scad, formula=None, refused=False, **given):
    if refused:
        return Case(name, why, dict(how=how, **given), occt=occt, refused=True)
    return Case(name, why, dict(how=how, **given), occt=occt, scad=scad, formula=formula,
                scad_is=lambda m: {'area': m.volume, 'x': m.centre[0], 'y': m.centre[1], 'turn': m.inertia[2]})


NONE = [-1]
CASES = [
    case('row_of_holes', 'Five holes in a row whose step is a dimension.', 'grid', grid, GRID, size=[90, 20],
         first=[10, 9], count=[5, 1], step=[16, 0], angle=0, r=3, out=NONE),
    case('row_with_a_gap', 'The third hole is left out: the fourth stays where it is.', 'grid', grid, GRID,
         size=[90, 20], first=[10, 9], count=[5, 1], step=[16, 0], angle=0, r=3, out=[2]),
    case('slanted_row', 'A row along a line at 20 degrees.', 'grid', grid, GRID, size=[90, 50], first=[10, 9],
         count=[4, 1], step=[18, 0], angle=20, r=4, out=NONE),
    case('grid_of_holes', 'Two rows make a grid.', 'grid', grid, GRID, size=[80, 60], first=[12, 11], count=[4, 3],
         step=[17, 16], angle=0, r=5, out=NONE),
    case('grid_with_gaps', 'A turned grid without its middle.', 'grid', grid, GRID, size=[90, 80], first=[24, 8],
         count=[4, 3], step=[17, 18], angle=12, r=5, out=[5, 6]),
    case('ring_of_holes', 'Six holes on a full circle.', 'ring', ring, RING, size=[70, 60], centre=[33, 29], ring=21,
         count=6, step=60, first=10, r=4, out=NONE),
    case('part_of_a_ring', 'Five holes over 140 degrees.', 'ring', ring, RING, size=[70, 60], centre=[33, 9], ring=24,
         count=5, step=35, first=15, r=3, out=NONE),
    case('ring_with_a_gap', 'One of nine holes is left out.', 'ring', ring, RING, size=[70, 60], centre=[33, 29],
         ring=21, count=9, step=40, first=0, r=4, out=[4]),
    case('tiny_ring', 'A plate and its ring of holes smaller than a millimetre.', 'ring', ring, RING, size=[0.7, 0.6],
         centre=[0.33, 0.09], ring=0.24, count=5, step=35, first=15, r=0.05, out=NONE),
    case('triangle', 'The smallest polygon.', 'polygon', regular, POLYGON, formula=area_of, centre=[5, 3], r=14,
         count=3, first=20),
    case('hexagon', 'Six corners.', 'polygon', regular, POLYGON, formula=area_of, centre=[5, 3], r=14, count=6,
         first=0),
    case('polygon_of_many', 'Forty corners are almost a circle.', 'polygon', regular, POLYGON, formula=area_of,
         centre=[5, 3], r=14, count=40, first=3),
    case('far_hexagon', 'Six corners a metre from the origin.', 'polygon', regular, POLYGON, formula=area_of,
         centre=[1000, -700], r=14, count=6, first=11),
    case('triangle_beside', 'All sides of a triangle go outwards, its corners stay sharp.', 'beside_triangle',
         triangle_beside, 'linear_extrude(1) offset(delta = d) polygon([[0, 0], [size[0], 0], [0, size[1]]]);',
         size=[40, 25], d=3),
    case('slot_beside', 'Lines and arcs go outwards together.', 'beside_slot', slot_beside,
         'hull() for (x = [0, length]) translate([x, 0, 0]) cylinder(r = r + d, h = 1);', length=30, r=6, d=2.5),
    case('mirrored_half', 'Outline and hole of one half, mirrored at a slanted line.', 'mirrored', half_plate,
         '''module half() { linear_extrude(1) difference() { polygon(outline); translate(hole) circle(r); } }
            half(); mirror([-sin(angle), cos(angle), 0]) half();''',
         outline=[[0, 0], [40, 14.5588093706480], [31, 34], [-4, 22]], hole=[18, 18], r=5, angle=20),
    case('polygon_of_two', 'Two corners are no polygon.', 'polygon', regular, POLYGON, refused=True, centre=[5, 3],
         r=14, count=2, first=0),
]
