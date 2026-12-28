# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Extrude: several areas with holes in one step, areas that lie inside of each other, and areas that touch."""
import math

from judge import Case
from occt import compound, extrude, join
from ops.extrude_curves import ONLY, SCAD, face, leaning, rim, tan
from ops.extrude_events import loop, spots

# OpenSCAD writes six digits, too few for the points of the largest case: only volume and centre are compared there
HEIGHT = 'linear_extrude(height) for (a = areas) flat(a);'


def ring(area, x, y, r, border=0):
    ends = (360, 0) if border else (0, 360)
    return [area, border, 2, x, y, r, *ends]


def of(area, rows, border=0):
    return [[area, border, *row[2:]] for row in rows]


def back(rows):
    """The same border the other way around, for a hole."""
    return [[a, b, 1, x1, y1, x0, y0] for a, b, _, x0, y0, x1, y1 in reversed(rows)]


def each(p):
    count = p.outline[-1][0] + 1
    return [[[0, *row[1:]] for row in p.outline if row[0] == area] for area in range(count)]


def apart(p):
    """Bodies that do not touch, or only in points and along lines."""
    return compound([extrude(face(rows), p.height) for rows in each(p)])


def joined(p):
    return join(*[extrude(face(rows), p.height) for rows in each(p)])


def given(*rows, height=6, degrees=0):
    count = rows[-1][0] + 1
    return dict(outline=list(rows), areas=list(range(count)), height=height, degrees=degrees)


def square(x, y, size=10):
    return rim(x, y, x + size, y + size)


HOLES = [*rim(0, 0, 40, 20), ring(0, 8, 10, 4, 1), *of(0, back(rim(16, 5, 24, 15)), 2), [0, 3, 2, 32, 10, 5, 360, 0]]

CASES = [
    Case('two_apart', 'Two plates in one step.', given(*square(0, 0), *of(1, square(15, 3))), occt=apart,
         scad=SCAD + HEIGHT, formula=lambda p: {'volume': 1200, 'bodies': 2, 'faces': 12}),
    Case('three_holes', 'A plate with two round holes and a square one.', given(*HOLES), occt=apart,
         scad=SCAD + HEIGHT, formula=lambda p: {'volume': 6 * (800 - 80 - math.pi * 41), 'faces': 12, 'bodies': 1}),
    Case('two_with_holes', 'Two areas, each with its own hole.',
         given(*rim(0, 0, 20, 20), ring(0, 10, 10, 6, 1), *of(1, rim(30, 0, 50, 20)),
               *of(1, back(rim(35, 5, 45, 15)), 1)),
         occt=apart, scad=SCAD + HEIGHT,
         formula=lambda p: {'volume': 6 * (400 - 36 * math.pi + 300), 'bodies': 2, 'faces': 17}),
    Case('an_island', 'An area inside of the hole of another one.',
         given(ring(0, 0, 0, 10), ring(0, 0, 0, 7, 1), ring(1, 0, 0, 4)), occt=apart, scad=SCAD + HEIGHT,
         formula=lambda p: {'volume': 6 * math.pi * (100 - 49 + 16), 'bodies': 2, 'faces': 7}),
    Case('a_common_side', 'Two areas that share a part of a side become one body.',
         given(*square(0, 0), *of(1, rim(10, 4, 18, 22))), occt=joined, scad=SCAD + HEIGHT,
         formula=lambda p: {'volume': 6 * (100 + 144), 'bodies': 1}),
    Case('a_common_arc', 'A disc fills the hole of a plate: nothing is left of the hole.',
         given(*rim(-10, -10, 10, 10), ring(0, 0, 0, 6, 1), ring(1, 0, 0, 6)),
         occt=lambda p: extrude(face(rim(-10, -10, 10, 10)), p.height),
         scad='linear_extrude(height) square(20, true);',
         formula=lambda p: {'volume': 2400, 'faces': 6, 'bodies': 1}),
    Case('a_grid', 'Twenty-five plates in rows.',
         given(*[row for i in range(25) for row in of(i, square(i % 5 * 12, i // 5 * 12))]), occt=apart,
         scad=SCAD + HEIGHT, formula=lambda p: {'volume': 25 * 600, 'bodies': 25, 'faces': 150}),
    Case('a_hair_between', 'A gap of a hundredth of a millimetre stays open.',
         given(*rim(0, 0, 10, 10), *of(1, rim(10.01, 0, 20, 10))), occt=apart, scad=SCAD + HEIGHT,
         formula=lambda p: {'volume': 6 * 199.9, 'bodies': 2}),
    Case('tiny_beside_huge', 'A pin of a tenth of a millimetre beside a plate of half a metre.',
         given(*rim(0, 0, 500, 500), ring(1, 510, 250, 0.05), height=2), occt=apart,
         scad='cube([500, 500, 2]); translate([510, 250, 0]) cylinder(r = 0.05, h = 2);',
         formula=lambda p: {'volume': 2 * (250000 + math.pi * 0.0025), 'bodies': 2}, **ONLY),
    Case('far_away', 'Two areas with a hole, a metre beside the origin.',
         given(*rim(1000, -1000, 1020, -980), ring(0, 1010, -990, 5, 1), *of(1, rim(1030, -1000, 1040, -980))),
         occt=apart, no_scad='it writes six digits, which is a hundredth of a millimetre there',
         formula=lambda p: {'volume': 6 * (600 - 25 * math.pi), 'bodies': 2}),
    Case('grow_together', 'With a taper two areas grow into each other.',
         given(*rim(0, 0, 10, 10), *of(1, rim(14, 0, 24, 10)), height=5, degrees=45),
         occt=lambda p: join(*[leaning(spots(rows), p.height, tan(p.degrees)) for rows in each(p)]),
         scad=SCAD + '''leaning([[0, 0], [10, 0], [10, 10], [0, 10]], height, 1);
             translate([14, 0, 0]) leaning([[0, 0], [10, 0], [10, 10], [0, 10]], height, 1);''',
         formula=lambda p: {'volume': 2 * 5 * (100 + 400 + 4 * 225) / 6 - common_part(),
                            'bodies': 1}),
]


def common_part():
    """Above the height 2 both cover 2 h - 4 in x and 10 + 2 h in y."""
    return 4 * (5**3 - 2**3) / 3 + 6 * (5**2 - 2**2) - 40 * (5 - 2)
