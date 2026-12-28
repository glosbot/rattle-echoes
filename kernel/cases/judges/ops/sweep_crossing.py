# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep whose path comes back to the body: refused when it crosses or touches it, made when it only comes close."""
from math import cos, pi, radians, sin

from ops.sweeps.parts import pipe, sweep_case
from occt import check
from OCP.gp import gp_Dir

SQUARE = [0, -2, -2, 2, -2, 2, 2, -2, 2]
ROUND = [1, 2, 0, 0]
HOLE = [0, -1, -1, 1, -1, 1, 1, -1, 1]
THIN = [0, -0.01, -0.01, 0.01, -0.01, 0.01, 0.01, -0.01, 0.01]
COIL = [3, 0, 0, 0, 1, 0, 1, 0, 0]


def lines(*points):
    return [[1, *a, *b] for a, b in zip(points, points[1:])]


def around(degrees):
    """A point of the circle of radius 10 in the plane of x and z that begins at the origin upwards."""
    return (10 - 10 * cos(radians(degrees)), 0, 10 * sin(radians(degrees)))


def hook(end, at=(0, 0, 0)):
    """Up, to the side, down and back towards the first leg, where it ends `end` millimetres from its middle."""
    corners = [(0, 0, 0), (0, 0, 20), (10, 0, 20), (10, 0, 10), (end, 0, 10)]
    return lines(*[[a + b for a, b in zip(p, at)] for p in corners])


def legs(apart):
    """Two legs of a U that end beside each other."""
    return lines((0, 0, 0), (0, 0, 20), (-5, 0, 30), (apart + 5, 0, 30), (apart, 0, 20), (apart, 0, 0))


def u_turn(apart):
    """Up, across and down with right angles."""
    return lines((0, 0, 0), (0, 0, 20), (apart, 0, 20), (apart, 0, 0))


def askew(apart):
    """Legs at right angles that pass each other at this distance."""
    return lines((0, 0, 0), (0, 0, 20), (10, 0, 20), (10, apart, 10), (-10, apart, 10))


def large(end):
    """A thin outline on a long way that comes back to its first leg."""
    return lines((0, 0, 0), (0, 0, 200), (100, 0, 200), (100, 0, 100), (end, 0, 100))


def upright(maker):
    maker.SetMode(gp_Dir(0, 0, 1))


def crossed(path, rings, place, setup=None):
    """OpenCascade builds the skin and then finds that faces of it cross."""
    def make(p):
        shape = pipe(path, rings, place, setup=setup)
        check(shape, deep=True)
        return shape
    return make


def case(name, why, path, rings, refused=False, place=(0, 0, 0, 0, 0, 1, 1, 0, 0), stand='across', setup=None, **rest):
    if stand == 'upright':
        rest['toward'] = [0, 0, 1]
    if refused:
        return sweep_case(name, why, path, rings, place=place, stand=stand, occt=crossed(path, rings, place, setup),
                          refused=True, **rest)
    return sweep_case(name, why, path, rings, place=place, stand=stand, setup=setup, **rest)


CASES = [
    case('loop_through', 'A loop of lines that runs through its first leg.', hook(-10), [SQUARE], True),
    case('loop_round', 'The same with a round outline: cylinders through each other.', hook(-10), [ROUND], True),
    case('end_touches', 'The path ends where its end face lies on the first leg.', hook(2), [SQUARE], True),
    case('end_overlaps', 'The end goes 0.01 mm into the first leg.', hook(1.99), [SQUARE], True),
    case('end_overlaps_round', 'A round end goes 0.01 mm into a round leg.', hook(1.99), [ROUND], True),
    case('legs_touch', 'The legs of a U turn lie on each other.', legs(4), [SQUARE], True),
    case('legs_overlap', 'The legs of a U turn overlap by 0.01 mm.', legs(3.99), [SQUARE], True),
    case('askew_hair', 'Two round legs cross by 0.001 mm.', askew(3.999), [ROUND], True),
    case('coil_tight', 'A coil whose turns overlap by 0.05 mm.', [[4, 3, 0.95, 1.25]], [[1, 0.5, 0, 0]], True,
         place=COIL, stand='upright', setup=upright),
    case('far_overlaps', 'The end 0.01 mm into the first leg, ten kilometres away.', hook(1.99, (1e4, -1e4, 5e3)),
         [SQUARE], True, place=[1e4, -1e4, 5e3, 0, 0, 1, 1, 0, 0]),
    case('huge_overlaps', 'A tiny outline goes 0.001 mm into itself after half a metre.', large(0.009), [THIN], True),
    case('end_gap_hair', 'The end stops 0.01 mm before the first leg.', hook(2.01), [SQUARE], mode=1),
    case('end_gap_round', 'A round end stops 0.01 mm before a round leg.', hook(2.01), [ROUND], mode=1),
    case('end_gap_hole', 'An outline with a hole stops 0.6 mm before the first leg.', hook(2.6), [SQUARE, HOLE], mode=1),
    case('end_gap_one', 'The end stops 1 mm before the first leg.', hook(3), [SQUARE], mode=1),
    case('legs_gap', 'The legs of a U turn are 0.01 mm apart.', u_turn(4.01), [SQUARE], mode=1),
    case('legs_gap_one', 'The legs of a U turn are 1 mm apart.', u_turn(5), [SQUARE], mode=1),
    case('askew_gap', 'Two round legs pass each other at 0.01 mm.', askew(4.01), [ROUND], mode=1),
    case('far_gap', 'The end 0.01 mm before the first leg, ten kilometres away.', hook(2.01, (1e4, -1e4, 5e3)),
         [SQUARE], place=[1e4, -1e4, 5e3, 0, 0, 1, 1, 0, 0], mode=1),
    case('huge_gap', 'A tiny outline that comes within 0.01 mm of itself after half a metre.', large(0.03), [THIN],
         no_scad='OpenSCAD moves every corner to a grid of 1/1048576 mm, too coarse for a side of 0.02 mm',
         formula=lambda p: {'volume': 0.0004 * (500 - 0.03)}),
    case('arc_almost', 'An arc of 345 degrees: its ends come close and do not meet.',
         [[2, *around(0), *around(172.5), *around(345)]], [SQUARE],
         scad_='multmatrix([[-1, 0, 0, 10], [0, 0, 1, 0], [0, 1, 0, 0]]) rotate_extrude(angle = 345) '
         'translate([8, -2]) square(4);',
         formula=lambda p: {'volume': 16 * 10 * 345 * pi / 180}),
    case('coil_wide', 'A coil whose turns are 0.01 mm apart.', [[4, 3, 1.01, 1.25]], [[1, 0.5, 0, 0]], place=COIL,
         stand='upright', setup=upright),
]
