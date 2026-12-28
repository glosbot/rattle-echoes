# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Cut: a body without other bodies."""
from math import pi

from judge import Case
from occt import box, cut, cylinder, extrude, moved, polygon

CASES = [
    Case('square_hole', 'A square hole right through a plate: the simplest cut.',
         dict(size=[40, 30, 10], hole=[10, 8, 12], at=[5, 5, -1]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }',
         formula=lambda p: {'volume': 40 * 30 * 10 - 10 * 8 * 10, 'bodies': 1, 'faces': 10}),
    Case('flush_pocket', 'A pocket whose side lies in the side of the plate: no skin may stay behind.',
         dict(size=[40, 30, 10], hole=[10, 8, 6], at=[0, 5, 4]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }'),
    Case('two_halves', 'A slot right through a plate leaves two bodies.',
         dict(size=[40, 30, 10], hole=[4, 30, 10], at=[17, 0, 0]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }',
         formula=lambda p: {'volume': 36 * 30 * 10, 'bodies': 2, 'faces': 12}),
    Case('cavity', 'A body right inside another leaves a cavity.',
         dict(size=[20, 20, 20], hole=[6, 7, 8], at=[5, 6, 7]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }',
         formula=lambda p: {'volume': 20 ** 3 - 6 * 7 * 8, 'cavities': 1}),
    Case('nothing_left', 'A body that is covered by the other one: nothing is left.',
         dict(size=[10, 10, 10], hole=[12, 12, 12], at=[-1, -1, -1]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }'),
    Case('slanted_wedge', 'A wedge with slanted sides that cuts an edge of the block: faces in no main direction.',
         dict(size=[20, 20, 20], outline=[[-2, -4], [9, -4], [3, 11]], length=30, at=[0, -5, 12]),
         occt=lambda p: cut(box(p.size), moved(extrude(polygon(p.outline), p.length), p.at)),
         scad='difference() { cube(size); translate(at) linear_extrude(length) polygon(outline); }'),
    Case('drilled', 'A box minus a cylinder: the simplest cut with a round face.',
         dict(size=[20, 16, 10], r=4, at=[9, 7]),
         occt=lambda p: cut(box(p.size), cylinder(p.r, 12, (*p.at, -1))),
         scad='difference() { cube(size); translate([at[0], at[1], -1]) cylinder(r = r, h = 12); }',
         formula=lambda p: {'volume': 3200 - 160 * pi, 'area': 2 * (320 - 16 * pi) + 720 + 80 * pi, 'faces': 7}),
    Case('round_hole', 'A round hole through a plate, and one that crosses it from the side.',
         dict(size=[40, 30, 10], r=5, side=2, at=[20, 15]),
         occt=lambda p: cut(box(p.size), cylinder(p.r, 12, (*p.at, -1)),
                            cylinder(p.side, 42, (-1, p.at[1], 5), (1, 0, 0))),
         scad='''difference() { cube(size); translate([at[0], at[1], -1]) cylinder(r = r, h = 12);
                 translate([-1, at[1], 5]) rotate([0, 90, 0]) cylinder(r = side, h = 42); }'''),
]
