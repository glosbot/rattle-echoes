# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Sweep: an outline that keeps its angle to a face on or beside which the path runs."""
from math import cos, hypot, pi, sin, sqrt

from ops.sweeps.parts import growing, pipe, sweep_case

SMALL = [0, -1, -1, 1, -1, 1, 1, -1, 1]
FIN = [0, 0, -0.5, 4, -0.5, 4, 0.5, 0, 0.5]
FLAT = [0, 0, 0, 1]
APART = 'BRepOffsetAPI_MakePipeShell needs a path that lies on the face'


def room(m):
    return {'volume': m.volume}


def on(name, why, path, rings, face, start, way, out, **rest):
    """`start`, `way` and `out`: where the path begins, its direction there, and the direction away from the face."""
    return sweep_case(name, why, path, rings, place=[*start, *way, *out], stand='face', face=face, **rest)


def level(radius, height, turn):
    """An arc around z."""
    return [[2, radius, 0, height, radius * cos(turn / 2), radius * sin(turn / 2), height,
             radius * cos(turn), radius * sin(turn), height]]


def long(area, length):
    return lambda p: {'volume': area * length}


def far(p):
    """A corner of the square stands before or behind the path, so its circle is a little larger than 9 mm."""
    whole = hypot(16 * pi, 12)
    r, c = hypot(9, 12 / whole), 16 * pi / whole
    return {'volume': 3 * whole, 'box': [-r, -r, -c, r, r, 9 + c]}


def turned(p):
    """The box around the four edges of a square that turns by a quarter on half a screw line."""
    whole, n = hypot(16 * pi, 12), 200000
    low, high = [1e9] * 3, [-1e9] * 3
    for a, b in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
        for i in range(n + 1):
            w, u = pi * i / n, pi / 2 * i / n
            out, side = a * cos(u) - b * sin(u), a * sin(u) + b * cos(u)
            # Across the path and level with the wall: the direction of the path times the one out of the cylinder
            along, up = 12 / whole, -16 * pi / whole
            at = [(8 + out) * cos(w) - side * along * sin(w), (8 + out) * sin(w) + side * along * cos(w),
                  6 * i / n + side * up]
            low, high = [min(q, r) for q, r in zip(low, at)], [max(q, r) for q, r in zip(high, at)]
    return {'volume': 2 * whole, 'box': low + high}


H = sqrt(0.5)
CASES = [
    on('face_flat_arc', 'An arc on a plane: a quarter of a ring.', level(10, 0, pi / 2), [SMALL], FLAT, [10, 0, 0],
       [0, 1, 0], [0, 0, 1], formula=long(4, 5 * pi)),
    on('face_flat_curve', 'A curve on a plane.', [[3, 0, 0, 0, 10, 0, 0, 20, 6, 0, 30, 6, 0]], [FIN], FLAT, [0, 0, 0],
       [1, 0, 0], [0, 0, 1], fn=(48, 96, 192)),
    on('face_beside', 'A curve in space above a plane: the outline stays upright.',
       [[3, 0, 0, 0, 12, 0, 0, 12, 14, 8, 24, 14, 8]], [SMALL], FLAT, [0, 0, 0], [1, 0, 0], [0, 0, 1], no_occt=APART),
    on('face_corner', 'Two lines on a plane: the walls are cut half way.', [[1, 0, 0, 0, 20, 0, 0], [1, 20, 0, 0, 30, 18, 0]],
       [FIN], FLAT, [0, 0, 0], [1, 0, 0], [0, 0, 1], mode=1, flat=True, formula=long(4, 20 + hypot(10, 18))),
    on('face_screw', 'A screw line on a cylinder: the outline points to the axis everywhere.', [[4, 8, 12, 0.75]], [SMALL],
       [1, 8], [8, 0, 0], [0, 16 * pi, 12], [1, 0, 0], scad_is=room, formula=long(4, 0.75 * hypot(16 * pi, 12))),
    on('face_screw_fin', 'A fin that stands on the cylinder along a steep screw line.', [[4, 5, 60, 0.4]], [FIN], [1, 5],
       [5, 0, 0], [0, 10 * pi, 60], [1, 0, 0], fn=(12, 24, 48), scad_is=room),
    on('face_screw_hole', 'A round pipe with a hole on a cylinder.', [[4, 8, 12, 0.6]], [[1, 2, 2, 0], [1, 1, 2.3, 0.2]],
       [1, 8], [8, 0, 0], [0, 16 * pi, 12], [1, 0, 0], fn=(48, 96, 192), scad_is=room),
    on('face_screw_far', 'The path runs beside the cylinder: the angle to the nearest place counts.', [[4, 8, 12, 0.75]],
       [SMALL], [1, 3], [8, 0, 0], [0, 16 * pi, 12], [1, 0, 0], no_occt=APART, formula=far, wider={'box': 6e-3},
       wider_why='the facets of OpenSCAD have no corner where the square reaches farthest'),
    on('face_axis_corner', 'Up a cylinder and then around it: a corner between a line and an arc on the face.',
       [[1, 10, 0, -15, 10, 0, 0], *level(10, 0, pi / 2)], [SMALL], [1, 10], [10, 0, -15], [0, 0, 1], [1, 0, 0], mode=2,
       fn=(48, 96, 192), no_occt='BRepOffsetAPI_MakePipeShell gives a shape that is not valid'),
    on('face_ball', 'A parallel on a ball: the outline leans outwards by 45 degrees.', level(10, 10, pi / 2), [FIN],
       [2, 10 * sqrt(2)], [10, 0, 10], [0, 1, 0], [H, 0, H], formula=long(4, (10 + 2 * H) * pi / 2)),
    on('face_ball_great', 'A great circle through the pole of a ball.', [[2, 10, 0, 0, 5, 0, 10 * sin(pi / 3), -5, 0, 10 * sin(pi / 3)]],
       [FIN], [2, 10], [10, 0, 0], [0, 0, 1], [1, 0, 0], formula=long(4, 12 * 2 * pi / 3),
       no_occt='the curve on the face runs through the pole, where OpenCascade does not follow it'),
    on('face_ring', 'Around a ring, on its shoulder.', level(20 + 5 * H, 5 * H, pi / 3), [FIN], [3, 20, 5],
       [20 + 5 * H, 0, 5 * H], [0, 1, 0], [H, 0, H], formula=long(4, (20 + 7 * H) * pi / 3)),
    on('face_grow', 'A fin on a screw line that gets one and a half times as large.', [[4, 8, 12, 0.5]], [FIN], [1, 8],
       [8, 0, 0], [0, 16 * pi, 12], [1, 0, 0], scale=1.5, occt=lambda p: pipe(p.path, p.rings, p.place, law=growing(1.5), on=p.face),
       fn=(12, 24, 48), scad_is=room),
    on('face_twist', 'The outline turns by a quarter against the face on the way.', [[4, 8, 12, 0.5]], [SMALL], [1, 8],
       [8, 0, 0], [0, 16 * pi, 12], [1, 0, 0], twist=90, formula=turned, wider={'box': 6e-3},
       wider_why='the facets of OpenSCAD have no corner where the square reaches farthest',
       no_occt='BRepOffsetAPI_MakePipeShell cannot turn an outline that follows a face'),
    on('face_through', 'A line that runs straight out of the face gives no angle to keep.', [[1, 0, 0, 0, 0, 0, 20]], [SMALL],
       FLAT, [0, 0, 0], [0, 0, 1], [1, 0, 0], refused=True),
]
