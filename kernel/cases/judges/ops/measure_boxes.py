# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Packing boxes: the judges build the layout that a formula gives and measure it, so that our layout can be compared.

A case gives the boxes (length, width, height, count, pose: 0 any, 1 upright, 2 as given), the containers (length,
width, height, count, open axis or -1), the gap, the distance to the walls and the share of a base that is supported.
Neither judge can pack. So the layout is written here where it is forced (equal cubes on a grid from the lowest corner,
a completely filled container); containers stand side by side along x, 10 mm apart. Where the layout is free only what
does not depend on the places is compared: volume, area, number of boxes and the smallest gap.
"""
from judge import Case
from occt import Refused, box, compound, distance, join, merged, solids, surface_of

from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps

NO_PACKING = 'OpenSCAD cannot measure a distance'


def grid(p):
    """Equal cubes on a grid from the lowest corner, x first, then y, then z: the places of the first `count`."""
    side, count = p.boxes[0][0], int(p.boxes[0][3])
    gap, wall = p.gap, p.wall
    up = 0.0 if p.support > 0 else gap
    floor = 0.0 if p.support > 0 else wall
    places, x_base = [], 0.0
    for length, width, height, number, open_axis in p.containers:
        nx = int((length - 2 * wall + gap) // (side + gap))
        ny = int((width - 2 * wall + gap) // (side + gap))
        nz = int((height - wall - floor + up) // (side + up))
        for _ in range(int(number)):
            for k in range(nz):
                for j in range(ny):
                    for i in range(nx):
                        if len(places) < count:
                            places.append((x_base + wall + i * (side + gap), wall + j * (side + gap),
                                           floor + k * (side + up), side, side, side))
            x_base += length + 10
    return places


def union(places):
    shapes = [box(s[3:], s[:3]) for s in places]
    return merged(join(shapes[0], *shapes[1:])) if len(shapes) > 1 else shapes[0]


def cubes(places):
    return 'union() {\n%s\n}' % '\n'.join('translate([%r, %r, %r]) cube([%r, %r, %r]);' % tuple(map(float, s))
                                         for s in places)


def grid_case(name, why, boxes, containers, gap=0.0, wall=0.0, support=0.75, formula=None):
    given = dict(boxes=boxes, containers=containers, gap=gap, wall=wall, support=support)
    from types import SimpleNamespace
    return Case(name, why, given, occt=lambda p: union(grid(p)), scad=cubes(grid(SimpleNamespace(**given))),
                formula=formula)


def filled(p):
    """A container that is completely full is one block."""
    length, width, height = p.containers[0][:3]
    used = height if p.containers[0][4] < 0 else p.used
    return box((length, width, used))


def block_case(name, why, boxes, containers, used=0.0, formula=None):
    given = dict(boxes=boxes, containers=containers, gap=0.0, wall=0.0, support=0.75, used=used)
    size = containers[0][:2] + [used or containers[0][2]]
    return Case(name, why, given, occt=filled, scad='cube([%r, %r, %r]);' % tuple(map(float, size)), formula=formula)


def refused(size):
    """A box that OpenCascade cannot build."""
    try:
        return box(size)
    except Exception as error:
        raise Refused(str(type(error).__name__)) from None


def numbers(p):
    """The boxes in a row, the gap between neighbours: volume, area and number of them and the gap, measured by
    OpenCascade."""
    shapes, x = [], 0.0
    for length, width, height, count, _pose in p.boxes:
        for _ in range(int(count)):
            shapes.append(box((length, width, height), (x, 0, 0)))
            x += length + p.gap
    whole = compound(shapes)
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(whole, props)
    return {'volume': props.Mass(), 'area': surface_of(whole).Mass(), 'bodies': len(solids(whole)),
            'distance': min(distance(a, b) for a, b in zip(shapes, shapes[1:]))}


def number_case(name, why, boxes, containers, gap, wall, support):
    return Case(name, why, dict(boxes=boxes, containers=containers, gap=gap, wall=wall, support=support),
                occt=numbers, no_scad=NO_PACKING)


def squares(sides):
    return [[s, s, 1.0, 1, 2] for s in sides]


# The perfect squared square of order 21 (Duijvestijn 1978) in a square of 112.
SQUARED = [50, 35, 27, 8, 19, 15, 17, 11, 6, 24, 29, 25, 9, 2, 7, 18, 16, 42, 4, 37, 33]

CASES = [
    grid_case('cubes_exact', 'Cubes that fill a container without any room left.', [[10, 10, 10, 24, 2]],
              [[40, 30, 20, 1, -1]], formula=lambda p: {'volume': 24000, 'faces': 6, 'edges': 12, 'bodies': 1}),
    grid_case('cubes_gap_space', 'A build space: the gap and the walls hold on all sides.', [[10, 10, 10, 65, 0]],
              [[62, 50, 38, 1, -1]], gap=2.0, wall=2.0, support=0.0,
              formula=lambda p: {'volume': 60000, 'bodies': 60}),
    grid_case('cubes_gap_columns', 'Stacked cubes touch, and the columns keep the gap.', [[10, 10, 10, 18, 0]],
              [[34.5, 22, 30, 1, -1]], gap=1.5, support=0.75, formula=lambda p: {'volume': 18000, 'bodies': 6}),
    grid_case('cubes_gap_left', 'More cubes than the grid holds: the rest stays out.', [[10, 10, 10, 20, 0]],
              [[34, 34, 34, 1, -1]], gap=2.0, wall=2.0, support=0.0, formula=lambda p: {'volume': 8000, 'bodies': 8}),
    grid_case('three_containers', 'Nine cubes go into three containers of four each.', [[10, 10, 10, 9, 0]],
              [[20, 20, 10, 3, -1]], formula=lambda p: {'volume': 9000}),
    block_case('bricks_every_pose', 'Bricks of 1 x 2 x 2 fill a cube when they may stand in any way.',
               [[10, 20, 20, 16, 0]], [[40, 40, 40, 1, -1]], formula=lambda p: {'volume': 64000}),
    block_case('cut_up_box', 'A box cut into ten pieces, packed again completely.',
               [[55, 80, 33, 1, 0], [45, 80, 33, 1, 0], [55, 44, 27, 1, 0], [45, 47, 27, 1, 0], [30, 36, 27, 1, 0],
                [25, 36, 27, 1, 0], [45, 33, 12, 1, 0], [45, 33, 15, 1, 0], [55, 80, 6, 1, 0], [45, 80, 6, 1, 0]],
               [[100, 80, 66, 1, -1]]),
    block_case('squared_square', 'The squared square of order 21 as flat plates: every square has its one place.',
               squares(SQUARED), [[112, 112, 1, 1, -1]], formula=lambda p: {'volume': 12544}),
    block_case('open_height', 'A free height that the packing keeps small.', [[10, 10, 10, 8, 2]],
               [[20, 20, 500, 1, 2]], used=20.0, formula=lambda p: {'volume': 8000}),
    number_case('mixed_walls', 'Mixed boxes with gap and walls in a build space.',
                [[60, 40, 30, 4, 0], [35, 35, 35, 5, 0], [90, 20, 15, 3, 0]], [[200, 150, 120, 1, -1]], 3.0, 5.0, 0.0),
    number_case('mixed_supported', 'Mixed boxes standing on each other, the gap between neighbours.',
                [[60, 40, 30, 8, 1], [35, 35, 35, 4, 0], [25, 25, 60, 3, 2]], [[200, 150, 120, 1, -1]], 2.0, 0.0,
                0.75),
    number_case('small_in_large', 'Pieces of half a millimetre in a container of a kilometre.',
                [[0.5, 0.5, 0.5, 6, 0]], [[1000000, 1000000, 1000, 1, -1]], 0.1, 0.0, 0.0),
    Case('zero_size', 'A box without length.', dict(boxes=[[0, 10, 10, 1, 0]], containers=[[50, 50, 50, 1, -1]],
                                                     gap=0.0, wall=0.0, support=0.75),
         occt=lambda p: refused(p.boxes[0][:3]), refused=True),
    Case('flat_container', 'A container without width.', dict(boxes=[[10, 10, 10, 1, 0]],
                                                              containers=[[50, 0, 50, 1, -1]], gap=0.0, wall=0.0,
                                                              support=0.75),
         occt=lambda p: refused(p.containers[0][:3]), refused=True),
]
