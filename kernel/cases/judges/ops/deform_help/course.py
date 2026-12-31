# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The cases of bend, twist, taper and stretch: a part in a frame, and a change between the heights `start` and `end`."""
import numpy as np

from judge import Case
from occt import Refused, merged
from ops.deform_help import mapped, placed, placing

LISTS = ('boxes', 'cones', 'balls', 'rings', 'outline', 'height', 'no_boxes', 'no_cones')


def heights(p):
    if not p.end - p.start >= 1e-6:
        raise Refused('the two heights do not rise')


def clamped(z, start, end):
    """The share of the way from the height `start` to `end` that a height has behind it."""
    return np.clip((z - start) / (end - start), 0, 1)


def case(name, why, part, start, end, change, build, scad, volume, frame=None, counts=None, **more):
    """`change` are the parameters of the change, `build(p)` the shape of OpenCascade in the frame, `scad(given)` the text
    for OpenSCAD, `volume(p)` the formula."""
    given = dict(part, start=start, end=end, **change, **(frame or {}))
    if 'no_scad' not in more:
        more['scad'] = scad(given)
    more['formula'] = lambda p: dict(counts or {}, volume=volume(p))
    return Case(name, why, given, occt=lambda p: placed(merged(build(p)), p), **more)


def refused(name, why, part, start, end, change, build):
    return Case(name, why, dict(part, start=start, end=end, **change), occt=lambda p: placed(build(p), p), refused=True)


SLANTED = dict(origin=[3, -2, 5], x=[0.7071067811865476, -0.7071067811865476, 0.0],
               z=[0.5773502691896258, 0.5773502691896258, 0.5773502691896258])
FAR = dict(origin=[10000, -8000, 6000])
FAR_WHY = 'OpenSCAD writes places with six digits, which leaves 0.1 mm there'
