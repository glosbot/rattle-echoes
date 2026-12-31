# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Twisted around the z axis of a frame: the cross-section at `end` is turned by `angle` degrees, those between evenly less.

Right-handed. Below `start` the body stays, above `end` it goes along. The volume stays the same. The lists of the part are
those of `deform_help`; they count in the frame.
"""
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.deform_help import mapped
from ops.deform_help.course import FAR, FAR_WHY, SLANTED, case, clamped, heights, refused

pi = math.pi


def the_map(p):
    w, start, end = math.radians(p.angle), p.start, p.end

    def at(q, k):
        t = w * (0 if k == 0 else 1 if k == 2 else (q[..., 2] - start) / (end - start))
        found = q.copy()
        found[..., 0] = q[..., 0] * np.cos(t) - q[..., 1] * np.sin(t)
        found[..., 1] = q[..., 0] * np.sin(t) + q[..., 1] * np.cos(t)
        return found
    return mapped.Map(at, [start, end], keeps)


def keeps(kind, row):
    """What turns around the axis stays what it is."""
    on_axis = kind != 'box' and row[0] == 0 and row[1] == 0
    return on_axis and (kind == 'ball' or mapped.is_upright(row))


def build(p):
    heights(p)
    if not math.isfinite(p.angle):
        raise Refused('an angle without an end')
    return mapped.solid(p, the_map(p))


def scad(given):
    function = '''function f(p) = let (w = angle * min(max((p[2] - start) / (end - start), 0), 1))
  [p[0] * cos(w) - p[1] * sin(w), p[0] * sin(w) + p[1] * cos(w), p[2]];'''
    return mapped.scad(given, function, '[start, end]', keeps)


def twist(name, why, part, start, end, angle, area=None, **more):
    known = {} if area is None else dict(counts={'area': area})
    more.update(known)
    more.setdefault('fn', (16, 32, 64) if 'no_cones' in part else (32, 64, 128))
    return case(name, why, part, start, end, dict(angle=angle), build, scad,
                lambda p: mapped.volume(p, the_map(p)), **more)


BAR = dict(boxes=[[-5, -5, 0, 10, 10, 50]])
BORE = dict(BAR, no_cones=[[0, 0, -1, 0, 0, 1, 2, 2, 52]])
CASES = [
    twist('square_bar', 'A quarter of a turn in the middle of a bar.', BAR, 10, 40, 90),
    twist('whole_length', 'Both heights lie on the end faces.', BAR, 0, 50, 180),
    twist('below_the_body', 'Beside the body: all of it turns as a rigid piece.', BAR, -30, -10, 90),
    twist('above_the_body', 'Beside the body on the other side: nothing changes.', BAR, 60, 70, 90),
    twist('bore_on_axis', 'A round hole along the axis stays one cylinder.', BORE, 10, 40, 90),
    twist('beside_the_axis', 'A bar that does not reach the axis swings around it.',
          dict(boxes=[[5, 0, 0, 6, 4, 40]]), 10, 30, 60),
    twist('hole_beside_axis', 'A hole beside the axis becomes a coil.',
          dict(boxes=[[-8, -8, 0, 16, 16, 40]], no_cones=[[5, 0, -1, 0, 0, 1, 2, 2, 42]]), 5, 35, 90),
    twist('left_handed', 'A negative angle turns the other way round.', BAR, 10, 40, -60),
    twist('thin_blade', 'A blade of half a millimetre.', dict(boxes=[[0, 0, 0, 20, 0.5, 30]]), 0, 30, 75, fn=(48, 96, 192)),
    twist('slanted', 'Around an axis that is aslant.', BORE, 10, 40, 90, frame=SLANTED),
    twist('far_away', 'Around an axis ten metres from the origin.', BORE, 10, 40, 90, frame=FAR, no_scad=FAR_WHY),
    twist('cross_hole', 'A hole across the axis, inside the twisted part.',
          dict(BAR, no_cones=[[-9, 0, 25, 1, 0, 0, 2, 2, 18]]), 10, 40, 90),
    twist('ball_beside_axis', 'A ball that does not sit on the axis is pulled long.', dict(balls=[[8, 0, 25, 4]]), 10, 40, 90,
          fn=(64, 128, 256), wider={'box': 2e-3},
          wider_why='the box is that of the facets, which can be 0.002 mm too small'),
    twist('wire_coil', 'A rod beside the axis becomes half a turn of a coil.',
          dict(cones=[[6, 0, 0, 0, 0, 1, 2, 2, 40]]), 0, 40, 180),
    twist('a_whole_turn', 'A full turn, after which the ends agree again.', dict(boxes=[[-2, -2, 0, 4, 4, 20]]), 0, 20, 360, fn=(48, 96, 192),
          area=4 * 20 * (2 * math.sqrt(1 + (pi / 5) ** 2) + math.asinh(pi / 5) * 10 / pi) + 32),
    twist('a_hair', 'Ten degrees only.', BAR, 10, 40, 10),
    refused('angle_without_end', 'An infinite angle.', BAR, 10, 40, dict(angle=float('inf')), build),
    refused('no_height', 'Both heights the same.', BAR, 20, 20, dict(angle=90), build),
    refused('heights_reversed', 'The end below the start.', BAR, 40, 10, dict(angle=90), build),
]
