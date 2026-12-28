# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep: open outlines, and closed ones without their inside, that leave surfaces behind."""
from math import asinh, hypot, pi, sqrt

from ops.sweeps.parts import CORNERS, rail, ring, sheet, sweep_case, through

UP = [1, 0, 0, 0, 0, 0, 20]
D = 50 ** 0.5
BEND = [2, 0, 0, 20, 10 - D, 0, 20 + D, 10, 0, 30]
RIGHT = [UP, [1, 0, 0, 20, 20, 0, 20]]
ACROSS, ALONG = [3, -3, 0, 3, 0], [3, 0, -3, 0, 3]
ANGLE = [3, 3, 0, 0, 0, 0, 2]
HALF = [4, 3, 0, 180]
ONLY = 'OpenSCAD knows no surfaces without a volume'


def case(name, why, path, rings, corners='cut', setup=None, occt=None, **rest):
    return sweep_case(name, why, path, rings, corners=corners, no_scad=ONLY,
                      occt=occt or (lambda p: sheet(p.path, p.rings, p.place, CORNERS[corners], setup)), **rest)


def area(value, **counts):
    return lambda p: {'area': value, **counts}


SCREW = [[4, 5, 80, 0.25]]
CASES = [
    case('sheet_line', 'An angle along a line: two flat faces.', [UP], [ANGLE], formula=area(100, faces=2, edges=7)),
    case('sheet_ring', 'A strip that stands along the radius of the bend: a flat piece of a ring.', [BEND], [ACROSS],
         place=[0, 0, 20, 0, 0, 1, 1, 0, 0], formula=area(30 * pi, faces=1, edges=4)),
    case('sheet_wall', 'A strip across the plane of the bend: a piece of a cylinder.', [BEND], [ALONG],
         place=[0, 0, 20, 0, 0, 1, 1, 0, 0], formula=area(30 * pi, faces=1, edges=4)),
    case('sheet_corner', 'A strip around a right angle, folded along a line.', RIGHT, [ALONG], formula=area(240, faces=2, edges=7)),
    case('sheet_angle_corner', 'An angle around a right angle: its flat side gets shorter by the slanted end.', RIGHT, [ANGLE],
         formula=area(2 * (3 * 20 - 4.5) + 80)),
    case('sheet_gutter', 'Half a pipe along a line and a bend.', [UP, BEND], [HALF]),
    case('sheet_gutter_corner', 'A third of a pipe around a sharp corner.', RIGHT, [[4, 3, 0, 120]]),
    case('sheet_tube', 'A circle without its inside: a pipe with open ends.', [UP, BEND], [[1, 2, 0, 0]],
         formula=area(4 * pi * (20 + 5 * pi))),
    case('sheet_wave', 'An angle along a curve in space that follows its bend.',
         [[3, 0, 0, 0, 0, 0, 12, 10, 4, 14, 20, 14, 10]], [ANGLE], stand='bent', setup=lambda m: m.SetMode(True)),
    case('sheet_two', 'Two strips at once stay two bodies.', [UP], [[3, 1, 0, 4, 0], [3, -1, 0, -4, 1]],
         formula=area(60 + 20 * hypot(3, 1), faces=2, edges=8)),
    case('sheet_turn', 'A strip that turns by a quarter on a line: a piece of a screw surface.', [UP], [ACROSS], stand='guide',
         guide=SCREW, setup=rail(SCREW), place=[0, 0, 0, 0, 0, 1, 1, 0, 0],
         formula=area(20 * (3 * sqrt(1 + (pi * 3 / 40) ** 2) + asinh(pi * 3 / 40) * 40 / pi))),
    case('sheet_grow', 'A strip that gets twice as wide.', [UP], [ACROSS], scale=2.0,
         occt=lambda p: through([ring(p.rings[0], p.place), ring([3, -6, 0, 6, 0], [0, 0, 20, 0, 0, 1, 1, 0, 0])], solid=False),
         formula=area(180, faces=1, edges=4)),
]
