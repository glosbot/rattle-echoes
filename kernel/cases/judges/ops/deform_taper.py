# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Tapered along the z axis of a frame: the cross-section at `end` is scaled by `factors` along x and y, those between
evenly less. Below `start` the body stays, above `end` it goes along. The factors are above 0.

The lists of the part are those of `deform_help`; they count in the frame.
"""
import math

import numpy as np

from judge import Case
from occt import Refused
from ops.deform_help import mapped
from ops.deform_help.course import FAR, FAR_WHY, SLANTED, case, clamped, heights, refused

pi = math.pi


def the_map(p):
    a, b = p.factors
    start, end = p.start, p.end

    def at(q, k):
        t = 0 if k == 0 else 1 if k == 2 else (q[..., 2] - start) / (end - start)
        found = q.copy()
        found[..., 0] = q[..., 0] * (1 + (a - 1) * t)
        found[..., 1] = q[..., 1] * (1 + (b - 1) * t)
        return found
    return mapped.Map(at, [start, end])


def build(p):
    heights(p)
    if not all(0 < f < 1e300 for f in p.factors):
        raise Refused('a factor of 0, below 0 or without an end')
    return mapped.solid(p, the_map(p))


def scad(given):
    function = '''function f(p) = let (t = min(max((p[2] - start) / (end - start), 0), 1))
  [p[0] * (1 + (factors[0] - 1) * t), p[1] * (1 + (factors[1] - 1) * t), p[2]];'''
    return mapped.scad(given, function, '[start, end]')


def taper(name, why, part, start, end, factors, **more):
    more.setdefault('fn', (16, 32, 64) if 'no_cones' in part else (32, 64, 128))
    return case(name, why, part, start, end, dict(factors=factors), build, scad,
                lambda p: mapped.volume(p, the_map(p)), **more)


BAR = dict(boxes=[[-6, -4, 0, 12, 8, 50]])
BORE = dict(BAR, no_cones=[[0, 0, -1, 0, 0, 1, 2, 2, 52]])
CASES = [
    taper('narrower', 'Half as wide at the upper end.', BAR, 10, 40, [0.5, 0.5]),
    taper('wider_and_flatter', 'Two different factors.', BAR, 10, 40, [2, 0.5]),
    taper('whole_length', 'Both heights lie on the end faces.', BAR, 0, 50, [1.5, 1.25]),
    taper('one_way', 'Only along x: the walls across y stay one face each.', BAR, 10, 40, [0.5, 1]),
    taper('below_the_body', 'Beside the body: all of it is scaled.', BAR, -20, -10, [0.5, 2]),
    taper('above_the_body', 'Beside the body on the other side: nothing changes.', BAR, 60, 70, [0.5, 2]),
    taper('bore_evenly', 'A bore on the axis becomes cylinder, cone and cylinder.', BORE, 10, 40, [0.6, 0.6]),
    taper('bore_unevenly', 'A bore on the axis that becomes oval on the way.', BORE, 10, 40, [2, 0.5]),
    taper('hole_beside_axis', 'A hole beside the axis leans and changes its size.',
          dict(boxes=[[-6, -4, 0, 12, 8, 50]], no_cones=[[3, 1, -1, 0, 0, 1, 1.5, 1.5, 52]]), 10, 40, [1.5, 1.5]),
    taper('pin', 'A round pin that gets thinner.', dict(cones=[[0, 0, 0, 0, 0, 1, 5, 5, 50]]), 10, 40, [0.4, 0.4]),
    taper('ball', 'A ball in the tapered part.', dict(balls=[[3, 0, 25, 6]]), 10, 40, [0.4, 0.7], fn=(64, 128, 256)),
    taper('ten_times', 'A large factor.', dict(boxes=[[-1, -1, 0, 2, 2, 30]]), 5, 25, [10, 10]),
    taper('to_a_needle', 'A factor of 1 / 64.', BAR, 10, 40, [0.015625, 0.015625]),
    taper('slanted', 'Along an axis that is aslant.', BORE, 10, 40, [0.5, 0.6], frame=SLANTED),
    taper('far_away', 'Along an axis ten metres from the origin.', BORE, 10, 40, [0.5, 0.6], frame=FAR, no_scad=FAR_WHY),
    refused('factor_zero', 'A factor of 0.', BAR, 10, 40, dict(factors=[1, 0]), build),
    refused('factor_below_zero', 'A factor below 0.', BAR, 10, 40, dict(factors=[-0.5, 1]), build),
    refused('heights_reversed', 'The end below the start.', BAR, 40, 10, dict(factors=[0.5, 0.5]), build),
]
