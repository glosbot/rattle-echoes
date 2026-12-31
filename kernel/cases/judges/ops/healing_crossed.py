# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Repair: outlines that cross themselves or each other are cut where they cross.

`way` and `holes` are the damaged outlines as they stand in the file, a sheet or the bottom and top of a prism with
walls along `way`. What is left is what lies inside of the outline and outside of every hole, as for OpenSCAD's even and
odd rule; a figure eight gives two faces. OpenCascade has no exact repair of crossed outlines: it builds the right
answer with its own cut of the discs."""
from math import acos, pi, sqrt

from judge import Case
import occt as o
from ops.healing_outlines import BOX, area_of

NOTHING = [0]


def segment(r, d):
    """The part of a disc beyond a line d from its centre."""
    return r * r * acos(d / r) - d * sqrt(r * r - d * d)


def lens(r, d):
    """The part that two discs of radius r, d apart, have in common."""
    return 2 * r * r * acos(d / 2 / r) - d / 2 * sqrt(4 * r * r - d * d)


def given(shape, way, height, holes, at):
    moved = [[float(q[0] + at[0]), float(q[1] + at[1])] for q in way]
    return dict(shape=shape, way=moved, height=float(height), at=[0.0, 0.0, 0.0],
                holes=[[float(x + at[0]), float(y + at[1]), float(r)] for x, y, r in holes], damage='crossed', k=NOTHING,
                reach=0.05, fill=0)


def flat(ways, discs, at):
    """The right sheet: each of `ways` without the discs."""
    def occt(p):
        made = []
        for way in ways:
            face = o.polygon([(x + at[0], y + at[1], 0) for x, y in way])
            for x, y, r in discs:
                face = o.cut(face, o.disc(r, (x + at[0], y + at[1], 0)))
            made.append(face)
        return made[0] if len(made) == 1 else o.compound(made)
    return occt


def sheet_scad(ways, at):
    """Each face as a plate of 1 mm, each at a height of its own: two that touch in a point would be no solid."""
    cut = 'for (h = holes) if (len(h) == 3) translate([h[0], h[1]]) circle(r = h[2]);'
    return ''.join('translate([0, 0, %d]) linear_extrude(1) difference() { polygon(%s); %s }'
                   % (2 * i, [[x + at[0], y + at[1]] for x, y in way], cut) for i, way in enumerate(ways))


def sheet(name, why, way, right, area, holes=(), at=(0, 0), faces=None):
    """A sheet with crossed outlines. `right`: the outlines that stay; `area` in closed form."""
    return Case(name, why, given('sheet', way, 0, holes, at), occt=flat(right, holes, at),
                scad=sheet_scad(right, at),
                scad_is=lambda m: {'area': m.volume},
                formula=lambda p: {'area': area, 'faces': faces or len(right)}, fn=(96, 192, 384))


def prisms(name, why, way, right, height, at=(0, 0)):
    """A prism whose bottom and top have the crossed outline and whose walls go along it. Two that touch in a line are
    joined, so that they have one edge there for each judge."""
    flat_area = sum(abs(area_of(w)) for w in right)
    around = sum(sum(sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2) for a, b in zip(w, w[1:] + w[:1])) for w in right)

    def occt(p):
        made = [o.extrude(o.polygon([(x + at[0], y + at[1], 0) for x, y in w]), height) for w in right]
        return made[0] if len(made) == 1 else o.join(*made)

    scad = ''.join('linear_extrude(height) polygon(%s);' % [[x + at[0], y + at[1]] for x, y in w] for w in right)
    return Case(name, why, given('prism', way, height, [], at), occt=occt, scad=scad,
                formula=lambda p: {'volume': flat_area * height, 'area': 2 * flat_area + around * height,
                                   'bodies': len(right), 'faces': sum(2 + len(w) for w in right)})


SQUARE = [[0, 0], [20, 0], [20, 30], [0, 30]]
LOOP = [[0, 0], [20.03, 0], [20, -0.03], [20, 30], [0, 30]]
# The outline 0,0 - 20.03,0 - 20,-0.03 - 20,30 crosses itself 20,0
TWO_LOOPS = [[10, 0], [30.03, 0], [30, -0.03], [40, 17], [30, 34], [10, 34], [-0.03, 17], [0, 16.97], [0, 17]]
EIGHT = [[0, 0], [20, 20], [20, 0], [0, 20]]
EIGHT_PARTS = [[[0, 0], [10, 10], [0, 20]], [[10, 10], [20, 0], [20, 20]]]
UNEQUAL = [[0, 0], [30, 20], [30, 0], [0, 10]]
UNEQUAL_PARTS = [[[0, 0], [10, 20 / 3], [0, 10]], [[10, 20 / 3], [30, 0], [30, 20]]]
PLATE_AREA = 40.0 * 30

CASES = [
    sheet('loop_beside_corner', 'A side goes 0.03 mm past its corner and the next one begins as far below it.', LOOP,
          [SQUARE], 600),
    prisms('loop_beside_corner_prism', 'The same outline on the lids of a prism, with its walls along it.', LOOP,
           [SQUARE], 8),
    sheet('figure_eight', 'An outline like an eight of two equal triangles.', EIGHT, EIGHT_PARTS, 200),
    sheet('figure_eight_unequal', 'An eight of a small and a large triangle.', UNEQUAL, UNEQUAL_PARTS, 250),
    prisms('figure_eight_prism', 'An eight on the lids and walls along it: two prisms that touch in a line.', EIGHT,
           EIGHT_PARTS, 5),
    prisms('figure_eight_unequal_prism', 'Walls along an eight of a small and a large triangle.', UNEQUAL, UNEQUAL_PARTS,
           9),
    sheet('hole_over_edge', 'A hole whose centre lies on the edge: half a circle is cut out.', BOX, [BOX],
          PLATE_AREA - 12.5 * pi, holes=[[20, 0, 5]]),
    sheet('hole_over_corner', 'A hole at a corner: a quarter circle is cut out.', BOX, [BOX],
          PLATE_AREA - 25 * pi / 4, holes=[[0, 0, 5]]),
    sheet('hole_reaches_just_over', 'A hole reaches 0.1 mm over the edge.', BOX, [BOX],
          PLATE_AREA - (25 * pi - segment(5, 4.9)), holes=[[20, 4.9, 5]]),
    sheet('two_holes_over_each_other', 'Two holes of radius 5 with centres 6 apart.', BOX, [BOX],
          PLATE_AREA - (50 * pi - lens(5, 6)), holes=[[15, 15, 5], [21, 15, 5]]),
    sheet('three_holes_in_a_row', 'Three holes, each over the next one.', BOX, [BOX],
          PLATE_AREA - (75 * pi - 2 * lens(5, 8)), holes=[[10, 15, 5], [18, 15, 5], [26, 15, 5]]),
    sheet('hole_cuts_the_plate', 'A hole wider than a strip cuts it in two.', [[0, 0], [40, 0], [40, 10], [0, 10]],
          [[[0, 0], [40, 0], [40, 10], [0, 10]]], 400 - (36 * pi - 2 * segment(6, 5)), holes=[[20, 5, 6]], faces=2),
    sheet('far_away', 'The unequal eight ten metres away.', UNEQUAL, UNEQUAL_PARTS, 250, at=(7000, -6000)),
    sheet('tiny_on_huge', 'A loop of 0.03 mm beside the corner of a sheet of two metres.',
          [[0, 0], [2000.03, 0], [2000, -0.03], [2000, 1000], [0, 1000]], [[[0, 0], [2000, 0], [2000, 1000], [0, 1000]]],
          2000000),
]


def on_one_line(name, why, way):
    def occt(p):
        try:
            return o.polygon(p.way)
        except Exception as error:      # OpenCascade finds no plane for points on one line
            raise o.Refused(type(error).__name__) from None
    return Case(name, why, given('sheet', way, 0, [], (0, 0)), occt=occt, refused=True)


CASES += [
    on_one_line('outline_of_no_size', 'A square of a hundredth of a millionth of a millimetre: nothing is left.',
                [[0, 0], [1e-8, 0], [1e-8, 1e-8], [0, 1e-8]]),
    on_one_line('corners_on_one_line', 'All corners of the outline lie on one line.', [[0, 0], [10, 0], [20, 0]]),
]
