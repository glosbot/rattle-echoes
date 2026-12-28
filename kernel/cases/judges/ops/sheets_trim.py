# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Trim: a sheet cut by a plane, by a solid, by the skin of one or by a sketch, and one side of it kept."""
from math import acos, degrees, pi, sqrt

import occt
from judge import Case
from ops.sheets_help import scad_trimmed, trimmed, windows

TILT = [0, 0, 8, 1, 2, 6]


def size(shape):
    x, y, z = occt.centre_of(occt.surface_of(shape))
    return {'area': occt.surface_of(shape).Mass(), 'x': x, 'y': y, 'z': z}


def case(name, why, sheet, s, tool, t, keep, area=None, seams=(0, 0), **more):
    given = dict(sheet=sheet, s=s, tool=tool, t=t, keep=keep)
    formula = area and (lambda p: {'area': area})
    if 'no_scad' in more:
        pass
    elif sheet == 'far_plate':
        more['no_scad'] = 'its files hold seven digits, too few for a tenth of a millimetre two metres away'
    else:
        more['scad'], more['scad_is'] = scad_trimmed(given)
    # Where two borders touch, OpenCascade has a corner on both and we have none: only the size is compared there
    what = size if name == 'hole_at_the_border' else lambda shape: shape
    return Case(name, why, given, occt=lambda p: what(trimmed(p, seams)), formula=formula, **more)


PLATE = ('plate', [-10, -8, 10, 8])
VIVIANI = 36 * (pi - 2)

CASES = [
    # By a plane
    case('plane_across', 'A plate by a plane that stands on it: the simplest trim.', *PLATE,
         'plane', [3, 0, 0, 1, 0, 0], 'front', 7 * 16),
    case('plane_back', 'The other side of the same cut.', *PLATE, 'plane', [3, 0, 0, 1, 0, 0], 'back', 13 * 16),
    case('plane_aslant', 'A plane that leans and runs through two corners of the plate: no sliver may stay there.',
         *PLATE, 'plane', [0, 0, 0, 4, -5, 3], 'front', 160),
    case('plane_misses', 'A plane beside the plate: nothing is left in front of it.', *PLATE,
         'plane', [0, 0, 5, 0, 0, 1], 'front'),
    case('plane_misses_back', 'Behind the same plane the plate stays whole.', *PLATE,
         'plane', [0, 0, 5, 0, 0, 1], 'back', 320),
    case('plane_at_the_border', 'A plane that touches the plate along a side: all of it stays.', *PLATE,
         'plane', [10, 0, 0, 1, 0, 0], 'back', 320),
    case('tube_square', 'A tube cut square to its axis: a circle.', 'tube', [5, 20],
         'plane', [0, 0, 8, 0, 0, 1], 'back', 80 * pi),
    case('tube_aslant', 'A tube cut aslant: an ellipse, and the mean height counts.', 'tube', [5, 20],
         'plane', TILT, 'back', 80 * pi),
    case('tube_along', 'A tube cut along its axis: two lines, and a strip of a third of a turn.', 'tube', [5, 20],
         'plane', [2.5, 0, 0, 1, 0, 0], 'front', 200 / 3 * pi),
    case('tube_through_the_rim', 'An ellipse that leaves the tube through its rim.', 'tube', [5, 10],
         'plane', [0, 0, 8, 1, 0, 1], 'back', seams=(degrees(acos(-0.4)), 0)),
    case('tube_touched', 'A plane that touches the tube along a line: nothing is cut off.', 'tube', [5, 10],
         'plane', [5, 0, 0, 1, 0, 0], 'back', 100 * pi),
    case('ball_cap', 'A cap of a ball, off the axis on which the poles lie.', 'ball', [5],
         'plane', [1, 1, 1, 1, 1, 1], 'front', 10 * pi * (5 - sqrt(3))),
    case('ball_with_poles', 'A plane through both poles of the ball: half a turn.', 'ball', [5],
         'plane', [0, 0, 0, 1, 0, 0], 'front', 50 * pi, seams=(((1, 0, 0), (0, 0, 1)), 0)),
    case('ring_halved', 'A ring cut flat above its middle: two circles, one in the other.', 'ring', [8, 2],
         'plane', [0, 0, 1, 0, 0, 1], 'front', 64 / 3 * pi ** 2),
    case('ring_across', 'A ring cut through its axis: two circles far apart, and half a ring.', 'ring', [8, 2],
         'plane', [0, 0, 0, -1, 0, 0], 'front', 32 * pi ** 2),
    case('cone_foot', 'A cone below a plane.', 'cone', [6, 3, 4], 'plane', [0, 0, 2, 0, 0, 1], 'back',
         pi * (6 + 4.5) * 2.5),
    case('cone_tip', 'The tip of a cone, whose only border is the cut.', 'cone', [6, 0, 8],
         'plane', [0, 0, 4, 0, 0, 1], 'front', 15 * pi),
    case('cone_through_the_tip', 'A plane through the tip of a cone: two lines that meet there.', 'cone', [6, 0, 8],
         'plane', [0, 0, 0, 1, 0, 0], 'front', 30 * pi),
    case('walls_across', 'Three walls cut across: the piece goes on over the edges between them.',
         'walls', [10, 0, 6, 0, 0, 8, 0, 8, 6], 'plane', [0, 0, 4, 0, 1, 3], 'back'),
    case('walls_along', 'Three walls cut beside the middle one: two pieces stay, or one.',
         'walls', [10, 0, 6, 0, 0, 8, 0, 8, 6], 'plane', [0, 2, 0, 0, 1, 0], 'front', 80),
    # By a solid
    case('hole', 'A round hole in a plate: the cut touches no border.', *PLATE,
         'drill', [1, 2, -3, 0, 0, 1, 4, 6], 'outside', 320 - 16 * pi),
    case('disc_out_of_a_plate', 'The disc from the same hole.', *PLATE,
         'drill', [1, 2, -3, 0, 0, 1, 4, 6], 'inside', 16 * pi),
    case('hole_at_the_border', 'A hole that touches the border of the plate from inside in one point.', *PLATE,
         'drill', [6, 0, -3, 0, 0, 1, 4, 6], 'outside', 320 - 16 * pi,
         no_scad='the body with a hole that touches its side is no longer one to it'),
    case('bite', 'A drill half over the border.', *PLATE, 'drill', [10, 0, -3, 0, 0, 1, 4, 6], 'outside',
         320 - 8 * pi),
    case('drill_aslant', 'A drill that leans: an ellipse in the plate.', *PLATE,
         'drill', [-6, 0, -6, 1, 0, 1, 2, 20], 'outside', 320 - 4 * sqrt(2) * pi),
    case('flush_block', 'A block with one face in the sheet: that part counts as inside.', *PLATE,
         'block', [-2, -2, -4, 5, 22, 4], 'inside', 50),
    case('ball_and_drill', 'The window of Viviani: a curve that crosses itself, and is a spline.', 'ball', [6],
         'drill', [3, 0, 0, 0, 0, 1, 3, 10], 'inside', VIVIANI, seams=(((0, 1, 0), (-1, 0, -1)), 0),
         no_scad='near the point where ball and drill touch, its facets of both cannot be told apart'),
    case('tube_and_drill', 'Two tubes that cross: two windows with splines around them.', 'tube', [5, 20],
         'drill', [-20, 0, 10, 1, 0, 0, 3, 40], 'inside', windows(5, 3), seams=(90, 20)),
    case('tube_with_holes', 'What the two windows leave of the tube.', 'tube', [5, 20],
         'drill', [-20, 0, 10, 1, 0, 0, 3, 40], 'outside', 200 * pi - windows(5, 3), seams=(90, 20)),
    case('disc_and_ball', 'A disc by a ball that covers it in part.', 'disc', [6], 'ball', [6, 0, 0, 6], 'inside',
         2 * 36 * acos(0.5) - 3 * sqrt(4 * 36 - 36)),
    case('covered', 'A sheet inside of a solid: all of it stays.', 'disc', [6], 'block', [-7, -7, -7, 14, 14, 14],
         'inside', 36 * pi),
    case('walls_and_drill', 'A drill through the edge between two walls.', 'walls', [10, 0, 6, 0, 0, 8, 0],
         'drill', [0, 0, 5, 1, 1, 0, 2, 20], 'outside', seams=(0, (0, 0, 1))),
    case('tiny_disc', 'A disc of 0.1 mm out of a plate of 2 m, far from the origin.', 'far_plate',
         [1000, 1000, -2000, 300], 'drill', [1007, -1991, 299, 0, 0, 1, 0.05, 2], 'inside', 0.0025 * pi),
    # By a surface
    case('skin_of_a_drill', 'The cutter is a tube without ends: its front is outside.', *PLATE,
         'drill_skin', [1, 2, -3, 0, 0, 1, 4, 6], 'front', 320 - 16 * pi),
    case('skin_in_a_tube', 'A tube by another tube, a surface by a surface.', 'tube', [5, 20],
         'drill_skin', [-20, 0, 10, 1, 0, 0, 3, 40], 'back', windows(5, 3), seams=(90, 20)),
    case('skin_and_ball', 'A ball by a tube about its axis: two caps.', 'ball', [5],
         'drill_skin', [0, 0, -10, 0, 0, 1, 3, 20], 'back', 20 * pi),
    # By a sketch
    case('sketch_circle', 'A circle drawn on the plate.', *PLATE, 'circle', [0, 0, -5, 0, 0, 1, 6, 10], 'back',
         36 * pi),
    case('sketch_outline', 'A star with corners inside and at the border of the plate.', *PLATE,
         'outline', [-10, 0, -2, 1, 0, 8, 2, 1, 6, 0, 2, -1, 0, -5, -2, -1], 'back'),
    case('sketch_on_a_tube', 'An outline thrown onto a tube: it cuts the front and the back.', 'tube', [5, 20],
         'outline', [-2.5, -6, 2.5, -6, 2.5, 6, -2.5, 6], 'front', 400 / 3 * pi),
]
